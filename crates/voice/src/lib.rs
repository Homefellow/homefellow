//! Local bidirectional voice pipeline for Homefellow Ask.
//!
//! Holds the verified on-device voice model catalog (`assets/lists/voice_models.json`),
//! device-local voice settings, Markdown-safe streaming sentence chunking for TTS, household
//! keyterm sanitization for STT, and the platform-agnostic turn state machine.

#![forbid(unsafe_code)]

pub mod bpe;
pub mod catalog;
pub mod engine;
pub mod installer;
#[cfg(feature = "local-runtime")]
pub mod local;
pub mod settings;
pub mod spoken;

pub use bpe::BpeVocab;
pub use catalog::{
    voice_model_problems, voice_models, TtsStrategy, VoiceCatalog, VoiceModelEntry, VoicePlan,
    VoicePreset, VoiceRole, VOICE_MODELS_JSON,
};
pub use engine::{
    household_keyterms, ListeningMode, PcmChunk, ScriptedTts, SttRecognizer, TranscriptDelta,
    TtsSynthesizer, VadDecision, VadDetector, VoiceError, VoiceEvent, VoiceState, VoiceTurnSession,
    WakeWordDetector, INPUT_SAMPLE_RATE_HZ, MAX_KEYTERMS, OUTPUT_SAMPLE_RATE_HZ,
};
pub use installer::{install_voice_asset, is_asset_installed, marker_path, sha256_file};
#[cfg(feature = "local-runtime")]
pub use local::{
    LocalVoiceRuntime, RuntimeStatus, SherpaPocketTts, SherpaStt, SherpaVad, SherpaWakeWord,
};
pub use settings::{
    ReadAloud, VoiceSettings, VoiceSettingsError, DEFAULT_VOICE_ID, DEFAULT_WAKE_PHRASE,
    MAX_FOLLOW_UP_SECS, MAX_SPEECH_RATE, MIN_SPEECH_RATE, VOICE_SETTING_KEY,
};
pub use spoken::{clean_for_speech, strip_thinking, SentenceChunker};
