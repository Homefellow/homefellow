//! Real on-device VAD, Wake Word, STT, and Pocket TTS inference backed by `sherpa-onnx` 2.0
//! (Apache-2.0, zero GPLv3 `espeak-ng`). Compiled only when the `local-runtime` feature is
//! enabled so default workspace tests stay fast and zero-network.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use sherpa_onnx::{
    GenerationConfig, KeywordSpotter, KeywordSpotterConfig, OfflineModelConfig,
    OfflineMoonshineModelConfig, OfflineRecognizer, OfflineRecognizerConfig,
    OfflineTransducerModelConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig,
    OfflineTtsPocketModelConfig, OnlineStream, SileroVadModelConfig, VadModelConfig,
    VoiceActivityDetector, Wave,
};

use crate::bpe::BpeVocab;
use crate::engine::{
    PcmChunk, SttRecognizer, TranscriptDelta, TtsSynthesizer, VadDecision, VadDetector, VoiceError,
    WakeWordDetector, INPUT_SAMPLE_RATE_HZ, OUTPUT_SAMPLE_RATE_HZ,
};

const SILERO_WINDOW: usize = 512;
const DEFAULT_KWS_BOOST: f32 = 1.5;
const DEFAULT_KWS_THRESHOLD: f32 = 0.25;
const DEFAULT_POCKET_STEPS: i32 = 5;

fn path_str(p: &Path) -> Result<String, VoiceError> {
    p.to_str()
        .map(str::to_owned)
        .ok_or_else(|| VoiceError::EngineFailed(format!("non-UTF-8 model path: {}", p.display())))
}

fn require_file(p: &Path, label: &str) -> Result<String, VoiceError> {
    if !p.is_file() {
        return Err(VoiceError::ModelMissing(format!(
            "{label} ({})",
            p.display()
        )));
    }
    path_str(p)
}

/// On-device Silero VAD v5 detector implementing [`VadDetector`].
pub struct SherpaVad {
    vad: VoiceActivityDetector,
    pending: Vec<f32>,
    in_speech: bool,
    last_segment: Option<Vec<f32>>,
}

impl SherpaVad {
    /// Creates a Silero VAD v5 detector from `model_path` (`silero_vad_v5.onnx`).
    pub fn open(model_path: &Path, num_threads: i32) -> Result<Self, VoiceError> {
        let model = require_file(model_path, "silero-vad-v5")?;
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(model),
                threshold: 0.5,
                min_silence_duration: 0.45,
                min_speech_duration: 0.20,
                window_size: SILERO_WINDOW as i32,
                max_speech_duration: 20.0,
            },
            sample_rate: INPUT_SAMPLE_RATE_HZ as i32,
            num_threads: num_threads.max(1),
            provider: Some("cpu".into()),
            ..Default::default()
        };

        let vad = VoiceActivityDetector::create(&config, 30.0)
            .ok_or_else(|| VoiceError::EngineFailed("failed to initialize Silero VAD v5".into()))?;
        Ok(Self {
            vad,
            pending: Vec::with_capacity(SILERO_WINDOW * 2),
            in_speech: false,
            last_segment: None,
        })
    }

    /// Takes the most recently completed speech segment (16 kHz mono PCM), if any.
    pub fn take_segment(&mut self) -> Option<Vec<f32>> {
        self.last_segment.take()
    }
}

impl VadDetector for SherpaVad {
    fn process_frame(&mut self, pcm_16k: &[f32]) -> Result<VadDecision, VoiceError> {
        self.pending.extend_from_slice(pcm_16k);
        let mut ended = false;
        while self.pending.len() >= SILERO_WINDOW {
            let chunk: Vec<f32> = self.pending.drain(..SILERO_WINDOW).collect();
            self.vad.accept_waveform(&chunk);
            if let Some(seg) = self.vad.front() {
                self.last_segment = Some(seg.samples().to_vec());
                self.vad.pop();
                ended = true;
            }
        }
        if ended {
            self.in_speech = false;
            return Ok(VadDecision::EndOfSpeech);
        }
        let speaking = self.vad.detected();
        self.in_speech = speaking;
        Ok(if speaking {
            VadDecision::Speech
        } else {
            VadDecision::Silence
        })
    }

    fn reset(&mut self) {
        self.pending.clear();
        self.in_speech = false;
        self.last_segment = None;
        self.vad.clear();
        self.vad.reset();
    }
}

/// On-device open-vocabulary Zipformer KWS wake-word spotter (`"Hey Homefellow"`).
pub struct SherpaWakeWord {
    model_dir: PathBuf,
    num_threads: i32,
    vocab: BpeVocab,
    phrase: String,
    kws: KeywordSpotter,
    stream: OnlineStream,
}

impl SherpaWakeWord {
    /// Opens a Zipformer KWS directory (`sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01/`).
    pub fn open(model_dir: &Path, phrase: &str, num_threads: i32) -> Result<Self, VoiceError> {
        let tokens_path = model_dir.join("tokens.txt");
        let tokens_raw = std::fs::read_to_string(&tokens_path).map_err(|_| {
            VoiceError::ModelMissing(format!("kws tokens.txt ({})", tokens_path.display()))
        })?;
        let vocab = BpeVocab::from_tokens_txt(&tokens_raw);
        let (kws, stream) = Self::build_spotter(model_dir, &vocab, phrase, num_threads)?;
        Ok(Self {
            model_dir: model_dir.to_path_buf(),
            num_threads: num_threads.max(1),
            vocab,
            phrase: phrase.to_owned(),
            kws,
            stream,
        })
    }

    fn build_spotter(
        model_dir: &Path,
        vocab: &BpeVocab,
        phrase: &str,
        num_threads: i32,
    ) -> Result<(KeywordSpotter, OnlineStream), VoiceError> {
        let kw_line = vocab
            .format_keyword_line(phrase, DEFAULT_KWS_BOOST, DEFAULT_KWS_THRESHOLD)
            .ok_or_else(|| {
                VoiceError::EngineFailed(format!(
                    "wake phrase {phrase:?} could not be BPE-encoded for KWS"
                ))
            })?;

        let encoder = Self::find_component(model_dir, "encoder", ".int8.onnx")
            .or_else(|_| Self::find_component(model_dir, "encoder", ".onnx"))?;
        let decoder = Self::find_component(model_dir, "decoder", ".onnx")?;
        let joiner = Self::find_component(model_dir, "joiner", ".int8.onnx")
            .or_else(|_| Self::find_component(model_dir, "joiner", ".onnx"))?;
        let tokens = require_file(&model_dir.join("tokens.txt"), "kws tokens")?;

        let mut cfg = KeywordSpotterConfig::default();
        cfg.model_config.transducer.encoder = Some(encoder);
        cfg.model_config.transducer.decoder = Some(decoder);
        cfg.model_config.transducer.joiner = Some(joiner);
        cfg.model_config.tokens = Some(tokens);
        cfg.model_config.num_threads = num_threads.max(1);
        cfg.model_config.provider = Some("cpu".into());
        cfg.keywords_buf = Some(format!("{kw_line}\n"));
        cfg.keywords_score = DEFAULT_KWS_BOOST;
        cfg.keywords_threshold = DEFAULT_KWS_THRESHOLD;

        let kws = KeywordSpotter::create(&cfg).ok_or_else(|| {
            VoiceError::EngineFailed("failed to initialize sherpa-onnx KeywordSpotter".into())
        })?;
        let stream = kws.create_stream();
        Ok((kws, stream))
    }

    fn find_component(dir: &Path, prefix: &str, suffix: &str) -> Result<String, VoiceError> {
        let entries = std::fs::read_dir(dir)
            .map_err(|_| VoiceError::ModelMissing(format!("kws dir ({})", dir.display())))?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with(prefix) && s.ends_with(suffix) {
                return path_str(&entry.path());
            }
        }
        Err(VoiceError::ModelMissing(format!(
            "kws {prefix}*{suffix} in {}",
            dir.display()
        )))
    }
}

impl WakeWordDetector for SherpaWakeWord {
    fn set_phrase(&mut self, phrase: &str) -> Result<(), VoiceError> {
        let (kws, stream) =
            Self::build_spotter(&self.model_dir, &self.vocab, phrase, self.num_threads)?;
        self.kws = kws;
        self.stream = stream;
        self.phrase = phrase.to_owned();
        Ok(())
    }

    fn accept_audio(&mut self, pcm_16k: &[f32]) -> Result<Option<String>, VoiceError> {
        if pcm_16k.is_empty() {
            return Ok(None);
        }
        self.stream
            .accept_waveform(INPUT_SAMPLE_RATE_HZ as i32, pcm_16k);
        while self.kws.is_ready(&self.stream) {
            self.kws.decode(&self.stream);
        }
        if let Some(res) = self.kws.get_result(&self.stream) {
            if !res.keyword.is_empty() {
                self.kws.reset(&self.stream);
                return Ok(Some(self.phrase.clone()));
            }
        }
        Ok(None)
    }

    fn reset(&mut self) {
        self.kws.reset(&self.stream);
    }
}

/// On-device STT recognizer supporting Moonshine v2 (`.ort`) and Parakeet TDT (`.onnx`).
pub struct SherpaStt {
    recognizer: OfflineRecognizer,
    buffer: Vec<f32>,
    keyterms: Vec<String>,
}

impl SherpaStt {
    /// Opens an extracted Moonshine v2 (`encoder_model.ort` + `decoder_model_merged.ort`) or
    /// Parakeet TDT (`encoder.int8.onnx` + `decoder.int8.onnx` + `joiner.int8.onnx`) folder.
    pub fn open(model_dir: &Path, num_threads: i32) -> Result<Self, VoiceError> {
        let tokens = require_file(&model_dir.join("tokens.txt"), "stt tokens.txt")?;
        let mut model_config = OfflineModelConfig {
            tokens: Some(tokens),
            num_threads: num_threads.max(1),
            provider: Some("cpu".into()),
            ..Default::default()
        };

        let ms_enc = model_dir.join("encoder_model.ort");
        let ms_dec = model_dir.join("decoder_model_merged.ort");
        if ms_enc.is_file() && ms_dec.is_file() {
            model_config.moonshine = OfflineMoonshineModelConfig {
                encoder: Some(path_str(&ms_enc)?),
                merged_decoder: Some(path_str(&ms_dec)?),
                ..Default::default()
            };
        } else {
            let pk_enc = model_dir.join("encoder.int8.onnx");
            let pk_dec = model_dir.join("decoder.int8.onnx");
            let pk_join = model_dir.join("joiner.int8.onnx");
            if pk_enc.is_file() && pk_dec.is_file() && pk_join.is_file() {
                model_config.transducer = OfflineTransducerModelConfig {
                    encoder: Some(path_str(&pk_enc)?),
                    decoder: Some(path_str(&pk_dec)?),
                    joiner: Some(path_str(&pk_join)?),
                };
                model_config.model_type = Some("nemo_transducer".into());
            } else {
                return Err(VoiceError::ModelMissing(format!(
                    "recognized STT files in {}",
                    model_dir.display()
                )));
            }
        }

        let cfg = OfflineRecognizerConfig {
            model_config,
            ..Default::default()
        };
        let recognizer = OfflineRecognizer::create(&cfg).ok_or_else(|| {
            VoiceError::EngineFailed(format!(
                "failed to initialize STT model in {}",
                model_dir.display()
            ))
        })?;
        Ok(Self {
            recognizer,
            buffer: Vec::new(),
            keyterms: Vec::new(),
        })
    }

    /// Transcribes a complete 16 kHz mono PCM buffer in one call.
    pub fn transcribe_pcm(&self, pcm_16k: &[f32]) -> Result<String, VoiceError> {
        if pcm_16k.is_empty() {
            return Ok(String::new());
        }
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(INPUT_SAMPLE_RATE_HZ as i32, pcm_16k);
        self.recognizer.decode(&stream);
        Ok(stream
            .get_result()
            .map(|r| r.text.trim().to_owned())
            .unwrap_or_default())
    }

    /// Currently configured household keyterms.
    pub fn keyterms(&self) -> &[String] {
        &self.keyterms
    }
}

impl SttRecognizer for SherpaStt {
    fn set_keyterms(&mut self, keyterms: &[String]) -> Result<(), VoiceError> {
        self.keyterms = keyterms.to_vec();
        Ok(())
    }

    fn accept_audio(&mut self, pcm_16k: &[f32]) -> Result<TranscriptDelta, VoiceError> {
        self.buffer.extend_from_slice(pcm_16k);
        // Cap single-turn audio at 60 seconds of 16 kHz audio to bound mobile RAM.
        const MAX_SAMPLES: usize = INPUT_SAMPLE_RATE_HZ as usize * 60;
        if self.buffer.len() > MAX_SAMPLES {
            let drop = self.buffer.len() - MAX_SAMPLES;
            self.buffer.drain(..drop);
        }
        Ok(TranscriptDelta {
            final_text: String::new(),
            partial_text: String::new(),
        })
    }

    fn finish(&mut self) -> Result<String, VoiceError> {
        let text = self.transcribe_pcm(&self.buffer)?;
        self.buffer.clear();
        Ok(text)
    }

    fn reset(&mut self) {
        self.buffer.clear();
    }
}

/// Cached reference audio for a Pocket TTS preset voice (encoded once into `sherpa-onnx`'s
/// internal voice embedding cache).
struct CachedVoicePrompt {
    samples: Vec<f32>,
    sample_rate: i32,
}

/// On-device Kyutai Pocket TTS INT8 synthesizer with mid-sentence PCM streaming and instant
/// barge-in cancellation.
pub struct SherpaPocketTts {
    model_dir: PathBuf,
    tts: OfflineTts,
    prompts: HashMap<String, CachedVoicePrompt>,
}

impl SherpaPocketTts {
    /// Opens an extracted `sherpa-onnx-pocket-tts-int8-*` directory.
    pub fn open(model_dir: &Path, num_threads: i32) -> Result<Self, VoiceError> {
        let pocket = OfflineTtsPocketModelConfig {
            lm_flow: Some(require_file(
                &model_dir.join("lm_flow.int8.onnx"),
                "pocket lm_flow",
            )?),
            lm_main: Some(require_file(
                &model_dir.join("lm_main.int8.onnx"),
                "pocket lm_main",
            )?),
            encoder: Some(require_file(
                &model_dir.join("encoder.onnx"),
                "pocket encoder",
            )?),
            decoder: Some(require_file(
                &model_dir.join("decoder.int8.onnx"),
                "pocket decoder",
            )?),
            text_conditioner: Some(require_file(
                &model_dir.join("text_conditioner.onnx"),
                "pocket text_conditioner",
            )?),
            vocab_json: Some(require_file(&model_dir.join("vocab.json"), "pocket vocab")?),
            token_scores_json: Some(require_file(
                &model_dir.join("token_scores.json"),
                "pocket token_scores",
            )?),
            voice_embedding_cache_capacity: 16,
        };
        let cfg = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                pocket,
                num_threads: num_threads.max(1),
                provider: Some("cpu".into()),
                ..Default::default()
            },
            max_num_sentences: 1,
            ..Default::default()
        };
        let tts = OfflineTts::create(&cfg).ok_or_else(|| {
            VoiceError::EngineFailed(format!(
                "failed to initialize Pocket TTS in {}",
                model_dir.display()
            ))
        })?;
        Ok(Self {
            model_dir: model_dir.to_path_buf(),
            tts,
            prompts: HashMap::new(),
        })
    }

    fn resolve_prompt(&mut self, voice_id: &str) -> Result<&CachedVoicePrompt, VoiceError> {
        if !self.prompts.contains_key(voice_id) {
            // Look for `<model_dir>/voices/<voice_id>.wav`, falling back to bundled `test_wavs/bria.wav`.
            let candidates = [
                self.model_dir
                    .join("voices")
                    .join(format!("{voice_id}.wav")),
                self.model_dir
                    .join("test_wavs")
                    .join(format!("{voice_id}.wav")),
                self.model_dir.join("test_wavs").join("bria.wav"),
            ];
            let wav_path = candidates.iter().find(|p| p.is_file()).ok_or_else(|| {
                VoiceError::ModelMissing(format!(
                    "Pocket TTS voice prompt for {voice_id:?} in {}",
                    self.model_dir.display()
                ))
            })?;
            let wave = Wave::read(&path_str(wav_path)?).ok_or_else(|| {
                VoiceError::EngineFailed(format!(
                    "failed to read voice prompt WAV {}",
                    wav_path.display()
                ))
            })?;
            self.prompts.insert(
                voice_id.to_owned(),
                CachedVoicePrompt {
                    samples: wave.samples().to_vec(),
                    sample_rate: wave.sample_rate(),
                },
            );
        }
        Ok(&self.prompts[voice_id])
    }

    /// Synthesizes `text` into a complete 24 kHz mono PCM buffer, stopping early if `cancel` is set.
    pub fn synthesize_with_cancel(
        &mut self,
        text: &str,
        voice_id: &str,
        speed: f32,
        generation: u64,
        cancel: Arc<AtomicBool>,
        on_chunk: Arc<dyn Fn(PcmChunk) -> bool + Send + Sync>,
    ) -> Result<Vec<f32>, VoiceError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let prompt = self.resolve_prompt(voice_id)?;
        let gcfg = GenerationConfig {
            speed: speed.clamp(0.75, 1.5),
            reference_audio: Some(prompt.samples.clone()),
            reference_sample_rate: prompt.sample_rate,
            num_steps: DEFAULT_POCKET_STEPS,
            ..Default::default()
        };

        let sample_rate_hz = (self.tts.sample_rate().max(1) as u32).max(OUTPUT_SAMPLE_RATE_HZ);
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_flag = cancel.clone();
        let cancelled_inner = cancelled.clone();
        let emitted = Arc::new(Mutex::new(Vec::<f32>::new()));
        let emitted_inner = emitted.clone();

        let audio = self.tts.generate_with_config(
            trimmed,
            &gcfg,
            Some(move |samples: &[f32], _progress: f32| -> bool {
                if cancel_flag.load(Ordering::Relaxed) {
                    cancelled_inner.store(true, Ordering::Relaxed);
                    return false;
                }
                if !samples.is_empty() {
                    if let Ok(mut buf) = emitted_inner.lock() {
                        buf.extend_from_slice(samples);
                    }
                    let keep = on_chunk(PcmChunk {
                        samples: samples.to_vec(),
                        sample_rate_hz,
                        generation,
                    });
                    if !keep {
                        cancelled_inner.store(true, Ordering::Relaxed);
                        return false;
                    }
                }
                true
            }),
        );

        if cancelled.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) {
            return Err(VoiceError::Cancelled);
        }

        let audio = audio
            .ok_or_else(|| VoiceError::EngineFailed("Pocket TTS returned empty audio".into()))?;
        Ok(audio.samples().to_vec())
    }
}

impl TtsSynthesizer for SherpaPocketTts {
    fn synthesize_stream(
        &mut self,
        text: &str,
        voice_id: &str,
        speed: f32,
        generation: u64,
        on_chunk: &mut dyn FnMut(PcmChunk) -> bool,
    ) -> Result<(), VoiceError> {
        let collected = Arc::new(Mutex::new(Vec::<PcmChunk>::new()));
        let collected_cb = collected.clone();
        let cancel = Arc::new(AtomicBool::new(false));

        // Note: sherpa-onnx's C callback requires `'static`, so trait callers receive chunks
        // immediately after generation; async/UniFFI callers use `synthesize_with_cancel` for
        // live chunk-by-chunk speaker streaming and mid-sentence barge-in.
        let _ = self.synthesize_with_cancel(
            text,
            voice_id,
            speed,
            generation,
            cancel,
            Arc::new(move |chunk| {
                if let Ok(mut list) = collected_cb.lock() {
                    list.push(chunk);
                }
                true
            }),
        )?;

        let chunks = collected
            .lock()
            .map(|mut list| std::mem::take(&mut *list))
            .unwrap_or_default();
        for chunk in chunks {
            if !on_chunk(chunk) {
                return Err(VoiceError::Cancelled);
            }
        }
        Ok(())
    }
}

/// Snapshot of which local voice engines are currently loaded in memory.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RuntimeStatus {
    pub vad_loaded: bool,
    pub kws_loaded: bool,
    pub stt_loaded: bool,
    pub tts_loaded: bool,
    pub active_stt_dir: Option<String>,
    pub active_tts_dir: Option<String>,
}

/// Unified on-device voice runtime holding lazily-loaded `sherpa-onnx` models with explicit
/// sequential unload helpers for 4 GB phones and budget Android tablets.
pub struct LocalVoiceRuntime {
    num_threads: i32,
    vad: Option<SherpaVad>,
    kws: Option<SherpaWakeWord>,
    stt: Option<(PathBuf, SherpaStt)>,
    tts: Option<(PathBuf, SherpaPocketTts)>,
    tts_cancel: Arc<AtomicBool>,
}

impl LocalVoiceRuntime {
    /// Creates an empty runtime; models load lazily on first use or explicit warm call.
    pub fn new(num_threads: i32) -> Self {
        Self {
            num_threads: num_threads.max(1),
            vad: None,
            kws: None,
            stt: None,
            tts: None,
            tts_cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Reports which models are currently resident in memory.
    pub fn status(&self) -> RuntimeStatus {
        RuntimeStatus {
            vad_loaded: self.vad.is_some(),
            kws_loaded: self.kws.is_some(),
            stt_loaded: self.stt.is_some(),
            tts_loaded: self.tts.is_some(),
            active_stt_dir: self.stt.as_ref().map(|(p, _)| p.display().to_string()),
            active_tts_dir: self.tts.as_ref().map(|(p, _)| p.display().to_string()),
        }
    }

    /// Loads (or replaces) Silero VAD v5.
    pub fn load_vad(&mut self, model_path: &Path) -> Result<(), VoiceError> {
        self.vad = Some(SherpaVad::open(model_path, 1)?);
        Ok(())
    }

    /// Loads (or replaces) the local Zipformer wake-word detector for `phrase`.
    pub fn load_kws(&mut self, model_dir: &Path, phrase: &str) -> Result<(), VoiceError> {
        self.kws = Some(SherpaWakeWord::open(model_dir, phrase, 1)?);
        Ok(())
    }

    /// Loads (or replaces) the local STT model (`moonshine-*` or `parakeet-*`).
    pub fn load_stt(&mut self, model_dir: &Path) -> Result<(), VoiceError> {
        if self.stt.as_ref().is_some_and(|(p, _)| p == model_dir) {
            return Ok(());
        }
        let stt = SherpaStt::open(model_dir, self.num_threads)?;
        self.stt = Some((model_dir.to_path_buf(), stt));
        Ok(())
    }

    /// Loads (or replaces) Kyutai Pocket TTS.
    pub fn load_tts(&mut self, model_dir: &Path) -> Result<(), VoiceError> {
        if self.tts.as_ref().is_some_and(|(p, _)| p == model_dir) {
            return Ok(());
        }
        let tts = SherpaPocketTts::open(model_dir, self.num_threads)?;
        self.tts = Some((model_dir.to_path_buf(), tts));
        Ok(())
    }

    /// Releases STT weights from RAM (used for sequential unload on ≤4.5 GB mobile devices).
    pub fn unload_stt(&mut self) {
        self.stt = None;
    }

    /// Releases TTS weights from RAM.
    pub fn unload_tts(&mut self) {
        self.tts = None;
    }

    /// Releases every loaded voice model (called on app backgrounding or memory pressure).
    pub fn release_all(&mut self) {
        self.cancel_tts();
        self.vad = None;
        self.kws = None;
        self.stt = None;
        self.tts = None;
    }

    /// Signals any active Pocket TTS synthesis to stop at the next streaming chunk (barge-in).
    pub fn cancel_tts(&self) {
        self.tts_cancel.store(true, Ordering::Relaxed);
    }

    /// Shared cancellation flag for callers cancelling synthesis from another thread.
    pub fn tts_cancel_handle(&self) -> Arc<AtomicBool> {
        self.tts_cancel.clone()
    }

    /// Feeds one 16 kHz mono PCM frame through Silero VAD.
    pub fn process_vad(&mut self, pcm_16k: &[f32]) -> Result<VadDecision, VoiceError> {
        let vad = self
            .vad
            .as_mut()
            .ok_or_else(|| VoiceError::ModelMissing("silero-vad-v5 not loaded".into()))?;
        vad.process_frame(pcm_16k)
    }

    /// Feeds one 16 kHz mono PCM frame through the local wake-word spotter.
    pub fn process_wake_word(&mut self, pcm_16k: &[f32]) -> Result<Option<String>, VoiceError> {
        let kws = self
            .kws
            .as_mut()
            .ok_or_else(|| VoiceError::ModelMissing("sherpa-kws-zipformer-en not loaded".into()))?;
        kws.accept_audio(pcm_16k)
    }

    /// Transcribes a 16 kHz mono PCM buffer using the loaded STT model.
    pub fn transcribe_pcm(&self, pcm_16k: &[f32]) -> Result<String, VoiceError> {
        let (_, stt) = self
            .stt
            .as_ref()
            .ok_or_else(|| VoiceError::ModelMissing("STT model not loaded".into()))?;
        stt.transcribe_pcm(pcm_16k)
    }

    /// Streams Pocket TTS audio chunks for `text` using `voice_id` and `speed`.
    pub fn synthesize_stream(
        &mut self,
        text: &str,
        voice_id: &str,
        speed: f32,
        generation: u64,
        on_chunk: Arc<dyn Fn(PcmChunk) -> bool + Send + Sync>,
    ) -> Result<Vec<f32>, VoiceError> {
        self.tts_cancel.store(false, Ordering::Relaxed);
        let cancel = self.tts_cancel.clone();
        let (_, tts) = self
            .tts
            .as_mut()
            .ok_or_else(|| VoiceError::ModelMissing("pocket-tts-int8 not loaded".into()))?;
        tts.synthesize_with_cancel(text, voice_id, speed, generation, cancel, on_chunk)
    }
}
