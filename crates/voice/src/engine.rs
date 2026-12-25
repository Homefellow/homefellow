//! Pluggable local voice engine traits, household keyterm sanitization, deterministic
//! scripted engines for CI, and the bidirectional [`VoiceTurnSession`] state machine.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::settings::VoiceSettings;
use crate::spoken::SentenceChunker;

/// Standard microphone input sample rate for Silero VAD, Zipformer KWS, and Moonshine STT.
pub const INPUT_SAMPLE_RATE_HZ: u32 = 16_000;
/// Standard output sample rate for Kyutai Pocket TTS.
pub const OUTPUT_SAMPLE_RATE_HZ: u32 = 24_000;
/// Maximum household keyterms forwarded to STT biasing (matches Moonshine best practices).
pub const MAX_KEYTERMS: usize = 64;

/// How a spoken turn was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListeningMode {
    /// Mic button inside the text composer: transcribes into the field, never auto-sends.
    Dictation,
    /// Bidirectional Voice Mode (tap-to-talk orb): auto-submits on speech pause and reads aloud.
    TapToTalk,
    /// Hands-free wake-word turn ("Hey Homefellow") on a Family Screen, desktop, or open app.
    WakeWord,
    /// Automatic short follow-up window right after a spoken answer ends.
    FollowUp,
}

/// Live state of a bidirectional voice session on this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum VoiceState {
    /// Not listening and not speaking.
    Idle,
    /// Low-power VAD + local wake-word listener active ("Hey Homefellow").
    ListeningWake,
    /// Actively transcribing a user's spoken question.
    ListeningTurn {
        mode: ListeningMode,
        final_text: String,
        partial_text: String,
    },
    /// Transcript submitted to Ask; waiting for tool lookups / first spoken sentence.
    Thinking {
        asked_by_voice: bool,
        transcript: String,
    },
    /// Streaming synthesized speech chunks out to the device speaker.
    Speaking {
        generation: u64,
        current_chunk: String,
        queued_chunks: usize,
    },
    /// Waiting briefly for a follow-up question after speaking finished.
    FollowUpWindow { seconds: u8 },
}

/// Typed voice pipeline errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceError {
    /// Required local voice asset has not been downloaded yet.
    ModelMissing(String),
    /// Model failed to initialize or run inference.
    EngineFailed(String),
    /// Audio format mismatch (for example wrong sample rate).
    BadAudio(String),
    /// Synthesis or recognition was cancelled (for example by user barge-in).
    Cancelled,
}

impl std::fmt::Display for VoiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ModelMissing(id) => write!(f, "voice model not downloaded: {id}"),
            Self::EngineFailed(msg) => write!(f, "voice engine failed: {msg}"),
            Self::BadAudio(msg) => write!(f, "bad audio input: {msg}"),
            Self::Cancelled => write!(f, "voice operation cancelled"),
        }
    }
}

impl std::error::Error for VoiceError {}

/// One synthesized PCM audio chunk ready for native speaker playback.
#[derive(Debug, Clone, PartialEq)]
pub struct PcmChunk {
    /// Mono 32-bit float PCM samples in `-1.0..=1.0`.
    pub samples: Vec<f32>,
    /// Sample rate in Hz (24 kHz for Pocket TTS).
    pub sample_rate_hz: u32,
    /// Generation counter for instant stale-chunk discard after barge-in.
    pub generation: u64,
}

/// Speech-activity decision emitted for a 16 kHz mono PCM frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadDecision {
    /// No active speech detected.
    Silence,
    /// Active speech detected.
    Speech,
    /// Continuous trailing silence crossed the end-of-utterance threshold.
    EndOfSpeech,
}

/// Incremental transcript emitted by an STT recognizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptDelta {
    /// Committed text so far.
    pub final_text: String,
    /// Uncommitted live guess for the words currently being spoken.
    pub partial_text: String,
}

/// Voice activity detector (Silero VAD v5 / Ten VAD in production; scripted in tests).
pub trait VadDetector: Send {
    fn process_frame(&mut self, pcm_16k: &[f32]) -> Result<VadDecision, VoiceError>;
    fn reset(&mut self);
}

/// Local wake-word spotter (`sherpa-onnx` Zipformer KWS 3.3M in production; scripted in tests).
pub trait WakeWordDetector: Send {
    fn set_phrase(&mut self, phrase: &str) -> Result<(), VoiceError>;
    fn accept_audio(&mut self, pcm_16k: &[f32]) -> Result<Option<String>, VoiceError>;
    fn reset(&mut self);
}

/// Streaming speech-to-text recognizer (Moonshine v2 in production; scripted in tests).
pub trait SttRecognizer: Send {
    fn set_keyterms(&mut self, keyterms: &[String]) -> Result<(), VoiceError>;
    fn accept_audio(&mut self, pcm_16k: &[f32]) -> Result<TranscriptDelta, VoiceError>;
    fn finish(&mut self) -> Result<String, VoiceError>;
    fn reset(&mut self);
}

/// Streaming text-to-speech synthesizer (Kyutai Pocket TTS in production; scripted in tests).
pub trait TtsSynthesizer: Send {
    fn synthesize_stream(
        &mut self,
        text: &str,
        voice_id: &str,
        speed: f32,
        generation: u64,
        on_chunk: &mut dyn FnMut(PcmChunk) -> bool,
    ) -> Result<(), VoiceError>;
}

/// Sanitizes household entity names into clean STT keyterms.
///
/// Strips commas (which `moonshine-voice` uses as an internal delimiter), trims whitespace,
/// deduplicates case-insensitively while preserving the household's preferred capitalization,
/// and caps the list at [`MAX_KEYTERMS`].
pub fn household_keyterms<S: AsRef<str>>(names: &[S]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in names {
        let cleaned: String = raw
            .as_ref()
            .replace(',', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if cleaned.len() < 2 || cleaned.len() > 64 {
            continue;
        }
        if seen.insert(cleaned.to_ascii_lowercase()) {
            out.push(cleaned);
            if out.len() >= MAX_KEYTERMS {
                break;
            }
        }
    }
    out
}

/// Events emitted by [`VoiceTurnSession`] for the UI and Ask controller to act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    /// Wake phrase detected — chime and start listening.
    WakeTriggered { phrase: String },
    /// Live words updated during listening.
    TranscriptUpdated {
        final_text: String,
        partial_text: String,
    },
    /// User's spoken turn is ready. `auto_send` is always `false` in `Dictation` mode.
    TranscriptReady {
        text: String,
        mode: ListeningMode,
        auto_send: bool,
    },
    /// One or more cleaned spoken sentences are ready to queue into Pocket TTS.
    SpeakChunks {
        generation: u64,
        chunks: Vec<String>,
    },
    /// Playback was interrupted (barge-in or user stop); native audio should halt immediately.
    PlaybackStopped { generation: u64 },
}

/// Platform-agnostic coordinator for one bidirectional voice conversation.
#[derive(Debug, Clone)]
pub struct VoiceTurnSession {
    settings: VoiceSettings,
    state: VoiceState,
    generation: u64,
    chunker: SentenceChunker,
    queued_chunks: Vec<String>,
}

impl VoiceTurnSession {
    /// Starts a new session in [`VoiceState::Idle`] (or [`VoiceState::ListeningWake`] if wake
    /// word is enabled and `arm_wake` is true).
    pub fn new(settings: VoiceSettings, arm_wake: bool) -> Self {
        let state = if arm_wake && settings.wake_word_enabled {
            VoiceState::ListeningWake
        } else {
            VoiceState::Idle
        };
        Self {
            settings,
            state,
            generation: 0,
            chunker: SentenceChunker::new(),
            queued_chunks: Vec::new(),
        }
    }

    pub fn state(&self) -> &VoiceState {
        &self.state
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn settings(&self) -> &VoiceSettings {
        &self.settings
    }

    pub fn update_settings(&mut self, settings: VoiceSettings) {
        self.settings = settings;
        if !self.settings.wake_word_enabled && self.state == VoiceState::ListeningWake {
            self.state = VoiceState::Idle;
        }
    }

    /// Arms the low-power wake-word listener if enabled in settings.
    pub fn arm_wake_word(&mut self) {
        if self.settings.wake_word_enabled {
            self.state = VoiceState::ListeningWake;
        }
    }

    /// Called when the local KWS engine detects the wake phrase.
    pub fn on_wake_detected(&mut self, phrase: String) -> Vec<VoiceEvent> {
        let mut events = Vec::new();
        if matches!(self.state, VoiceState::Speaking { .. }) {
            events.extend(self.interrupt_speaking());
        }
        self.state = VoiceState::ListeningTurn {
            mode: ListeningMode::WakeWord,
            final_text: String::new(),
            partial_text: String::new(),
        };
        events.push(VoiceEvent::WakeTriggered { phrase });
        events
    }

    /// Starts listening directly from a button tap (`Dictation` or `TapToTalk`).
    pub fn begin_listening(&mut self, mode: ListeningMode) -> Vec<VoiceEvent> {
        let mut events = Vec::new();
        if matches!(self.state, VoiceState::Speaking { .. }) {
            events.extend(self.interrupt_speaking());
        }
        self.state = VoiceState::ListeningTurn {
            mode,
            final_text: String::new(),
            partial_text: String::new(),
        };
        events
    }

    /// Feeds live STT text updates while in [`VoiceState::ListeningTurn`].
    pub fn on_transcript_delta(&mut self, delta: TranscriptDelta) -> Option<VoiceEvent> {
        if let VoiceState::ListeningTurn {
            final_text,
            partial_text,
            ..
        } = &mut self.state
        {
            *final_text = delta.final_text.clone();
            *partial_text = delta.partial_text.clone();
            Some(VoiceEvent::TranscriptUpdated {
                final_text: delta.final_text,
                partial_text: delta.partial_text,
            })
        } else {
            None
        }
    }

    /// Completes the current listening turn (on VAD end-of-speech or user pressing Stop).
    pub fn finish_listening(&mut self, final_transcript: &str) -> Option<VoiceEvent> {
        let mode = match self.state {
            VoiceState::ListeningTurn { mode, .. } => mode,
            _ => return None,
        };
        let text = final_transcript.trim().to_owned();
        if text.is_empty() {
            self.state = if self.settings.wake_word_enabled {
                VoiceState::ListeningWake
            } else {
                VoiceState::Idle
            };
            return None;
        }
        let auto_send = match mode {
            ListeningMode::Dictation => false,
            ListeningMode::TapToTalk | ListeningMode::WakeWord | ListeningMode::FollowUp => {
                self.settings.auto_send_on_pause
            }
        };
        if auto_send {
            self.chunker = SentenceChunker::new();
            self.queued_chunks.clear();
            self.state = VoiceState::Thinking {
                asked_by_voice: true,
                transcript: text.clone(),
            };
        } else {
            self.state = if self.settings.wake_word_enabled {
                VoiceState::ListeningWake
            } else {
                VoiceState::Idle
            };
        }
        Some(VoiceEvent::TranscriptReady {
            text,
            mode,
            auto_send,
        })
    }

    /// Feeds cumulative `partial` answer text from `ask_step` while Ask is working.
    pub fn on_ask_partial(
        &mut self,
        raw_partial: &str,
        asked_by_voice: bool,
    ) -> Option<VoiceEvent> {
        if !self.settings.should_speak(asked_by_voice) {
            return None;
        }
        let chunks = self.chunker.push_cumulative(raw_partial);
        self.enqueue_spoken(chunks)
    }

    /// Feeds the final answer from `ask_step` (`Progress::Done`).
    pub fn on_ask_done(&mut self, final_raw: &str, asked_by_voice: bool) -> Option<VoiceEvent> {
        if !self.settings.should_speak(asked_by_voice) {
            self.state = if self.settings.wake_word_enabled {
                VoiceState::ListeningWake
            } else {
                VoiceState::Idle
            };
            return None;
        }
        let chunks = self.chunker.finish(final_raw);
        let ev = self.enqueue_spoken(chunks);
        if ev.is_none() && !matches!(self.state, VoiceState::Speaking { .. }) {
            self.on_playback_finished(asked_by_voice);
        }
        ev
    }

    fn enqueue_spoken(&mut self, chunks: Vec<String>) -> Option<VoiceEvent> {
        if chunks.is_empty() {
            return None;
        }
        if !matches!(self.state, VoiceState::Speaking { .. }) {
            self.generation = self.generation.saturating_add(1);
            self.queued_chunks.clear();
        }
        self.queued_chunks.extend(chunks.iter().cloned());
        let current = self.queued_chunks.first().cloned().unwrap_or_default();
        self.state = VoiceState::Speaking {
            generation: self.generation,
            current_chunk: current,
            queued_chunks: self.queued_chunks.len(),
        };
        Some(VoiceEvent::SpeakChunks {
            generation: self.generation,
            chunks,
        })
    }

    /// Called by the native audio player once every queued PCM chunk finishes playing.
    pub fn on_playback_finished(&mut self, asked_by_voice: bool) {
        self.queued_chunks.clear();
        if asked_by_voice && self.settings.follow_up_window_secs > 0 {
            self.state = VoiceState::FollowUpWindow {
                seconds: self.settings.follow_up_window_secs,
            };
        } else if self.settings.wake_word_enabled {
            self.state = VoiceState::ListeningWake;
        } else {
            self.state = VoiceState::Idle;
        }
    }

    /// Immediately cancels active or queued TTS playback (barge-in or user Stop).
    pub fn interrupt_speaking(&mut self) -> Vec<VoiceEvent> {
        self.generation = self.generation.saturating_add(1);
        self.queued_chunks.clear();
        self.chunker = SentenceChunker::new();
        self.state = if self.settings.wake_word_enabled {
            VoiceState::ListeningWake
        } else {
            VoiceState::Idle
        };
        vec![VoiceEvent::PlaybackStopped {
            generation: self.generation,
        }]
    }
}

/// Deterministic scripted TTS synthesizer for unit and FFI round-trip tests (no model files).
#[derive(Debug, Default)]
pub struct ScriptedTts {
    /// Number of dummy PCM chunks emitted per spoken sentence.
    pub chunks_per_sentence: usize,
    /// Last synthesized `(text, voice_id)` pairs for assertions.
    pub spoken: Vec<(String, String)>,
}

impl ScriptedTts {
    pub fn new(chunks_per_sentence: usize) -> Self {
        Self {
            chunks_per_sentence: chunks_per_sentence.max(1),
            spoken: Vec::new(),
        }
    }
}

impl TtsSynthesizer for ScriptedTts {
    fn synthesize_stream(
        &mut self,
        text: &str,
        voice_id: &str,
        _speed: f32,
        generation: u64,
        on_chunk: &mut dyn FnMut(PcmChunk) -> bool,
    ) -> Result<(), VoiceError> {
        self.spoken.push((text.to_owned(), voice_id.to_owned()));
        for idx in 0..self.chunks_per_sentence {
            let keep_going = on_chunk(PcmChunk {
                samples: vec![0.01 * (idx as f32 + 1.0); 480],
                sample_rate_hz: OUTPUT_SAMPLE_RATE_HZ,
                generation,
            });
            if !keep_going {
                return Err(VoiceError::Cancelled);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyterms_strip_commas_dedup_and_preserve_case() {
        let terms = household_keyterms(&[
            "Biscuit",
            "biscuit",
            "Paws, and Claws",
            "Dr. Patel",
            "a",
            "  Nora  ",
        ]);
        assert_eq!(
            terms,
            vec!["Biscuit", "Paws and Claws", "Dr. Patel", "Nora"]
        );
    }

    #[test]
    fn full_wake_word_to_streaming_tts_and_barge_in_flow() {
        let settings = VoiceSettings {
            wake_word_enabled: true,
            ..Default::default()
        };
        let mut session = VoiceTurnSession::new(settings, true);
        assert_eq!(session.state(), &VoiceState::ListeningWake);

        // 1. Wake word fires
        let evs = session.on_wake_detected("Hey Homefellow".into());
        assert_eq!(
            evs,
            vec![VoiceEvent::WakeTriggered {
                phrase: "Hey Homefellow".into()
            }]
        );

        // 2. Live STT updates then finishes
        let upd = session.on_transcript_delta(TranscriptDelta {
            final_text: "When was Biscuit".into(),
            partial_text: "last groomed?".into(),
        });
        assert!(matches!(upd, Some(VoiceEvent::TranscriptUpdated { .. })));

        let ready = session.finish_listening("When was Biscuit last groomed?");
        assert_eq!(
            ready,
            Some(VoiceEvent::TranscriptReady {
                text: "When was Biscuit last groomed?".into(),
                mode: ListeningMode::WakeWord,
                auto_send: true,
            })
        );

        // 3. Ask streams thinking then sentence 1, then finishes sentence 2
        assert!(session
            .on_ask_partial("<think>Look up Biscuit</think>Biscuit was last", true)
            .is_none());
        let first = session.on_ask_partial(
            "<think>Look up Biscuit</think>**Biscuit** was last groomed March 12. Next due",
            true,
        );
        let gen1 = match first {
            Some(VoiceEvent::SpeakChunks { generation, chunks }) => {
                assert_eq!(chunks, vec!["Biscuit was last groomed March 12."]);
                generation
            }
            other => panic!("expected first SpeakChunks, got {other:?}"),
        };

        // 4. Scripted TTS streams chunks until mid-sentence barge-in cancels it
        let mut tts = ScriptedTts::new(4);
        let mut received = 0usize;
        let res = tts.synthesize_stream(
            "Biscuit was last groomed March 12.",
            "alba",
            1.0,
            gen1,
            &mut |_chunk| {
                received += 1;
                received < 2 // barge-in after chunk 2
            },
        );
        assert_eq!(res, Err(VoiceError::Cancelled));
        assert_eq!(received, 2);

        let stop_evs = session.interrupt_speaking();
        assert_eq!(
            stop_evs,
            vec![VoiceEvent::PlaybackStopped {
                generation: gen1 + 1
            }]
        );
        assert_eq!(session.state(), &VoiceState::ListeningWake);
    }

    #[test]
    fn dictation_mode_never_auto_sends() {
        let mut session = VoiceTurnSession::new(VoiceSettings::default(), false);
        session.begin_listening(ListeningMode::Dictation);
        let ev = session.finish_listening("What's on tomorrow?");
        assert_eq!(
            ev,
            Some(VoiceEvent::TranscriptReady {
                text: "What's on tomorrow?".into(),
                mode: ListeningMode::Dictation,
                auto_send: false,
            })
        );
    }
}
