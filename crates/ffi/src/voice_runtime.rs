//! Typed UniFFI runtime bridge (`VoiceEngine`) for streaming 16 kHz microphone PCM into
//! on-device VAD / Wake Word / STT and streaming 24 kHz Pocket TTS PCM chunks back to Swift
//! (`apps/ios`, `apps/macos`) and Kotlin (`apps/android`) without base64/JSON overhead.
//!
//! When compiled with `--features voice-local`, calls execute against `sherpa-onnx` 2.0 inside
//! `homefellow_voice::LocalVoiceRuntime`. Without `voice-local`, the same UniFFI surface stays
//! intact and reports `available = false` / `VoiceRuntimeError::Unavailable`.

#[cfg(feature = "voice-local")]
use std::path::{Path, PathBuf};
#[cfg(feature = "voice-local")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(feature = "voice-local")]
use std::sync::{Mutex, PoisonError};

#[cfg(feature = "voice-local")]
use homefellow_voice::{
    PcmChunk, SherpaPocketTts, SherpaStt, SherpaVad, SherpaWakeWord, VadDecision, VadDetector,
    VoiceError, WakeWordDetector,
};

/// Errors returned across UniFFI by [`VoiceEngine`].
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum VoiceRuntimeError {
    /// This build does not include the local `sherpa-onnx` voice runtime (`voice-local`).
    Unavailable,
    /// A required voice model file or folder is missing from disk.
    ModelMissing { reason: String },
    /// The underlying ONNX engine failed to load or execute.
    EngineFailed { reason: String },
    /// Audio input had an invalid format or length.
    BadAudio { reason: String },
    /// Synthesis was cancelled mid-utterance (for example by user barge-in).
    Cancelled,
}

impl std::fmt::Display for VoiceRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable => write!(f, "local voice runtime is not compiled into this build"),
            Self::ModelMissing { reason } => write!(f, "voice model missing: {reason}"),
            Self::EngineFailed { reason } => write!(f, "voice engine failed: {reason}"),
            Self::BadAudio { reason } => write!(f, "bad audio input: {reason}"),
            Self::Cancelled => write!(f, "voice synthesis cancelled"),
        }
    }
}

impl std::error::Error for VoiceRuntimeError {}

#[cfg(feature = "voice-local")]
impl From<VoiceError> for VoiceRuntimeError {
    fn from(err: VoiceError) -> Self {
        match err {
            VoiceError::ModelMissing(reason) => Self::ModelMissing { reason },
            VoiceError::EngineFailed(reason) => Self::EngineFailed { reason },
            VoiceError::BadAudio(reason) => Self::BadAudio { reason },
            VoiceError::Cancelled => Self::Cancelled,
        }
    }
}

/// Snapshot of loaded on-device voice models.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VoiceRuntimeStatus {
    /// Whether this binary includes the `voice-local` runtime.
    pub available: bool,
    pub vad_loaded: bool,
    pub kws_loaded: bool,
    pub stt_loaded: bool,
    pub tts_loaded: bool,
}

/// Speech-activity decision emitted for a 16 kHz mono PCM frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum VoiceVadDecision {
    Silence,
    Speech,
    EndOfSpeech,
}

/// Callback implemented by Swift (`AVAudioPlayerNode`) and Kotlin (`AudioTrack`) to play
/// synthesized 24 kHz mono PCM chunks as Pocket TTS emits them. Return `false` to stop
/// synthesis immediately (barge-in).
#[uniffi::export(callback_interface)]
pub trait VoicePcmSink: Send + Sync {
    fn on_chunk(&self, samples: Vec<f32>, sample_rate_hz: u32, generation: u64) -> bool;
}

/// Process-local on-device voice inference engine exposed across UniFFI.
///
/// Each model stage (VAD, KWS, STT, TTS) holds its own independent lock so real-time VAD /
/// barge-in frames never block behind long-running Moonshine STT or Pocket TTS synthesis.
#[derive(uniffi::Object)]
pub struct VoiceEngine {
    #[cfg(feature = "voice-local")]
    num_threads: i32,
    #[cfg(feature = "voice-local")]
    vad: Mutex<Option<SherpaVad>>,
    #[cfg(feature = "voice-local")]
    kws: Mutex<Option<SherpaWakeWord>>,
    #[cfg(feature = "voice-local")]
    stt: Mutex<Option<(PathBuf, SherpaStt)>>,
    #[cfg(feature = "voice-local")]
    tts: Mutex<Option<(PathBuf, SherpaPocketTts)>>,
    #[cfg(feature = "voice-local")]
    vad_loaded: AtomicBool,
    #[cfg(feature = "voice-local")]
    kws_loaded: AtomicBool,
    #[cfg(feature = "voice-local")]
    stt_loaded: AtomicBool,
    #[cfg(feature = "voice-local")]
    tts_loaded: AtomicBool,
    /// Lock-free cancellation flag so `cancel_tts()` aborts an in-flight `synthesize_stream()`
    /// immediately without waiting for the TTS mutex.
    #[cfg(feature = "voice-local")]
    tts_cancel: Arc<AtomicBool>,
}

#[uniffi::export]
impl VoiceEngine {
    /// Creates a new voice engine configured to use `num_threads` CPU threads for STT/TTS.
    #[uniffi::constructor]
    pub fn new(num_threads: u32) -> Arc<Self> {
        #[cfg(feature = "voice-local")]
        {
            Arc::new(Self {
                num_threads: num_threads.clamp(1, 8) as i32,
                vad: Mutex::new(None),
                kws: Mutex::new(None),
                stt: Mutex::new(None),
                tts: Mutex::new(None),
                vad_loaded: AtomicBool::new(false),
                kws_loaded: AtomicBool::new(false),
                stt_loaded: AtomicBool::new(false),
                tts_loaded: AtomicBool::new(false),
                tts_cancel: Arc::new(AtomicBool::new(false)),
            })
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = num_threads;
            Arc::new(Self {})
        }
    }

    /// Reports whether local voice inference is compiled in and which models are resident (lock-free).
    pub fn status(&self) -> VoiceRuntimeStatus {
        #[cfg(feature = "voice-local")]
        {
            VoiceRuntimeStatus {
                available: true,
                vad_loaded: self.vad_loaded.load(Ordering::Relaxed),
                kws_loaded: self.kws_loaded.load(Ordering::Relaxed),
                stt_loaded: self.stt_loaded.load(Ordering::Relaxed),
                tts_loaded: self.tts_loaded.load(Ordering::Relaxed),
            }
        }
        #[cfg(not(feature = "voice-local"))]
        {
            VoiceRuntimeStatus {
                available: false,
                vad_loaded: false,
                kws_loaded: false,
                stt_loaded: false,
                tts_loaded: false,
            }
        }
    }

    /// Loads Silero VAD v5 from `model_path` (`silero_vad_v5.onnx`).
    pub fn load_vad(&self, model_path: String) -> Result<(), VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let opened = SherpaVad::open(Path::new(&model_path), 1)?;
            let mut slot = self.vad.lock().unwrap_or_else(PoisonError::into_inner);
            *slot = Some(opened);
            self.vad_loaded.store(true, Ordering::Relaxed);
            Ok(())
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = model_path;
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Loads the Zipformer KWS wake-word spotter from `model_dir` tuned to `phrase`.
    pub fn load_kws(&self, model_dir: String, phrase: String) -> Result<(), VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let opened = SherpaWakeWord::open(Path::new(&model_dir), &phrase, 1)?;
            let mut slot = self.kws.lock().unwrap_or_else(PoisonError::into_inner);
            *slot = Some(opened);
            self.kws_loaded.store(true, Ordering::Relaxed);
            Ok(())
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = (model_dir, phrase);
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Loads the STT model (Moonshine v2 or Parakeet TDT) from `model_dir`.
    pub fn load_stt(&self, model_dir: String) -> Result<(), VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let target = PathBuf::from(&model_dir);
            {
                let slot = self.stt.lock().unwrap_or_else(PoisonError::into_inner);
                if slot.as_ref().is_some_and(|(p, _)| p == &target) {
                    return Ok(());
                }
            }
            let opened = SherpaStt::open(&target, self.num_threads)?;
            let mut slot = self.stt.lock().unwrap_or_else(PoisonError::into_inner);
            *slot = Some((target, opened));
            self.stt_loaded.store(true, Ordering::Relaxed);
            Ok(())
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = model_dir;
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Loads Kyutai Pocket TTS INT8 from `model_dir`.
    pub fn load_tts(&self, model_dir: String) -> Result<(), VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let target = PathBuf::from(&model_dir);
            {
                let slot = self.tts.lock().unwrap_or_else(PoisonError::into_inner);
                if slot.as_ref().is_some_and(|(p, _)| p == &target) {
                    return Ok(());
                }
            }
            let opened = SherpaPocketTts::open(&target, self.num_threads)?;
            let mut slot = self.tts.lock().unwrap_or_else(PoisonError::into_inner);
            *slot = Some((target, opened));
            self.tts_loaded.store(true, Ordering::Relaxed);
            Ok(())
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = model_dir;
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Feeds one 16 kHz mono PCM frame into Silero VAD v5.
    pub fn process_vad(&self, pcm_16k: Vec<f32>) -> Result<VoiceVadDecision, VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let mut slot = self.vad.lock().unwrap_or_else(PoisonError::into_inner);
            let vad = slot
                .as_mut()
                .ok_or_else(|| VoiceError::ModelMissing("silero-vad-v5 not loaded".into()))?;
            let dec = vad.process_frame(&pcm_16k)?;
            Ok(match dec {
                VadDecision::Silence => VoiceVadDecision::Silence,
                VadDecision::Speech => VoiceVadDecision::Speech,
                VadDecision::EndOfSpeech => VoiceVadDecision::EndOfSpeech,
            })
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = pcm_16k;
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Feeds one 16 kHz mono PCM frame into the local wake-word spotter.
    pub fn process_wake_word(
        &self,
        pcm_16k: Vec<f32>,
    ) -> Result<Option<String>, VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let mut slot = self.kws.lock().unwrap_or_else(PoisonError::into_inner);
            let kws = slot.as_mut().ok_or_else(|| {
                VoiceError::ModelMissing("sherpa-kws-zipformer-en not loaded".into())
            })?;
            kws.accept_audio(&pcm_16k).map_err(Into::into)
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = pcm_16k;
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Transcribes a 16 kHz mono PCM buffer into text.
    pub fn transcribe_pcm(&self, pcm_16k: Vec<f32>) -> Result<String, VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let slot = self.stt.lock().unwrap_or_else(PoisonError::into_inner);
            let (_, stt) = slot
                .as_ref()
                .ok_or_else(|| VoiceError::ModelMissing("STT model not loaded".into()))?;
            stt.transcribe_pcm(&pcm_16k).map_err(Into::into)
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = pcm_16k;
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Synthesizes `text` using Pocket TTS and streams 24 kHz PCM chunks into `sink`.
    pub fn synthesize_stream(
        &self,
        text: String,
        voice_id: String,
        speed: f32,
        generation: u64,
        sink: Box<dyn VoicePcmSink>,
    ) -> Result<(), VoiceRuntimeError> {
        #[cfg(feature = "voice-local")]
        {
            let sink: Arc<dyn VoicePcmSink> = Arc::from(sink);
            self.tts_cancel.store(false, Ordering::Relaxed);
            let cancel = self.tts_cancel.clone();
            let mut slot = self.tts.lock().unwrap_or_else(PoisonError::into_inner);
            let (_, tts) = slot
                .as_mut()
                .ok_or_else(|| VoiceError::ModelMissing("pocket-tts-int8 not loaded".into()))?;
            let _ = tts.synthesize_with_cancel(
                &text,
                &voice_id,
                speed,
                generation,
                cancel,
                Arc::new(move |chunk: PcmChunk| {
                    sink.on_chunk(chunk.samples, chunk.sample_rate_hz, chunk.generation)
                }),
            )?;
            Ok(())
        }
        #[cfg(not(feature = "voice-local"))]
        {
            let _ = (text, voice_id, speed, generation, sink);
            Err(VoiceRuntimeError::Unavailable)
        }
    }

    /// Immediately cancels an active `synthesize_stream` call (barge-in / Stop) without blocking.
    pub fn cancel_tts(&self) {
        #[cfg(feature = "voice-local")]
        self.tts_cancel.store(true, Ordering::Relaxed);
    }

    /// Unloads STT weights from RAM (used for sequential unload on ≤4.5 GB mobile devices).
    pub fn unload_stt(&self) {
        #[cfg(feature = "voice-local")]
        {
            *self.stt.lock().unwrap_or_else(PoisonError::into_inner) = None;
            self.stt_loaded.store(false, Ordering::Relaxed);
        }
    }

    /// Unloads TTS weights from RAM.
    pub fn unload_tts(&self) {
        #[cfg(feature = "voice-local")]
        {
            *self.tts.lock().unwrap_or_else(PoisonError::into_inner) = None;
            self.tts_loaded.store(false, Ordering::Relaxed);
        }
    }

    /// Releases every loaded voice model (app backgrounding or low-memory warning).
    pub fn release_all(&self) {
        #[cfg(feature = "voice-local")]
        {
            self.tts_cancel.store(true, Ordering::Relaxed);
            *self.vad.lock().unwrap_or_else(PoisonError::into_inner) = None;
            *self.kws.lock().unwrap_or_else(PoisonError::into_inner) = None;
            *self.stt.lock().unwrap_or_else(PoisonError::into_inner) = None;
            *self.tts.lock().unwrap_or_else(PoisonError::into_inner) = None;
            self.vad_loaded.store(false, Ordering::Relaxed);
            self.kws_loaded.store(false, Ordering::Relaxed);
            self.stt_loaded.store(false, Ordering::Relaxed);
            self.tts_loaded.store(false, Ordering::Relaxed);
        }
    }
}

/// Verifies a downloaded voice asset's SHA-256 digest and installs it atomically into `dest_dir`
/// (unpacking `.tar.bz2` archives safely with path-traversal protection and removing the archive).
#[uniffi::export]
pub fn voice_install_asset(
    downloaded_path: String,
    model_id: String,
    expected_sha256: String,
    dest_dir: String,
) -> Result<String, VoiceRuntimeError> {
    homefellow_voice::install_voice_asset(
        std::path::Path::new(&downloaded_path),
        &model_id,
        &expected_sha256,
        std::path::Path::new(&dest_dir),
    )
    .map(|p| p.display().to_string())
    .map_err(|e| match e {
        homefellow_voice::VoiceError::ModelMissing(reason) => {
            VoiceRuntimeError::ModelMissing { reason }
        }
        homefellow_voice::VoiceError::EngineFailed(reason) => {
            VoiceRuntimeError::EngineFailed { reason }
        }
        homefellow_voice::VoiceError::BadAudio(reason) => VoiceRuntimeError::BadAudio { reason },
        homefellow_voice::VoiceError::Cancelled => VoiceRuntimeError::Cancelled,
    })
}

/// Returns whether `model_id` is already installed in `dest_dir` with matching `expected_sha256`.
#[uniffi::export]
pub fn voice_asset_installed(dest_dir: String, model_id: String, expected_sha256: String) -> bool {
    homefellow_voice::is_asset_installed(
        std::path::Path::new(&dest_dir),
        &model_id,
        &expected_sha256,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_engine_reports_availability_cleanly() {
        let engine = VoiceEngine::new(2);
        let st = engine.status();
        #[cfg(feature = "voice-local")]
        assert!(st.available);
        #[cfg(not(feature = "voice-local"))]
        {
            assert!(!st.available);
            assert_eq!(
                engine.transcribe_pcm(vec![0.0; 160]),
                Err(VoiceRuntimeError::Unavailable)
            );
        }
        engine.cancel_tts();
        engine.release_all();
    }

    #[test]
    fn voice_install_asset_and_installed_check_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("silero_vad_v5.onnx");
        std::fs::write(&src, b"fake onnx payload").unwrap();
        let sha = homefellow_voice::sha256_file(&src).unwrap();
        let dest = dir.path().join("installed");

        assert!(!voice_asset_installed(
            dest.display().to_string(),
            "silero-vad-v5".into(),
            sha.clone()
        ));

        let installed = voice_install_asset(
            src.display().to_string(),
            "silero-vad-v5".into(),
            sha.clone(),
            dest.display().to_string(),
        )
        .unwrap();
        assert!(std::path::Path::new(&installed).is_file());
        assert!(voice_asset_installed(
            dest.display().to_string(),
            "silero-vad-v5".into(),
            sha
        ));

        // Wrong checksum is rejected cleanly with EngineFailed.
        let bad = dir.path().join("bad.onnx");
        std::fs::write(&bad, b"corrupt").unwrap();
        let err = voice_install_asset(
            bad.display().to_string(),
            "bad-model".into(),
            "0".repeat(64),
            dest.display().to_string(),
        )
        .unwrap_err();
        assert!(matches!(err, VoiceRuntimeError::EngineFailed { .. }));
    }
}
