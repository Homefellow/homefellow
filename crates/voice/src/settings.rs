//! Per-device voice settings for Ask (kept in this device's local `setting` table, never synced).

use serde::{Deserialize, Serialize};

use crate::catalog::{VoiceCatalog, VoiceRole};

/// Key in the core's device-local `setting` table.
pub const VOICE_SETTING_KEY: &str = "ask.voice";

/// Default curated preset voice id.
pub const DEFAULT_VOICE_ID: &str = "alba";
/// Default wake-word phrase.
pub const DEFAULT_WAKE_PHRASE: &str = "Hey Homefellow";
/// Minimum allowed speaking rate multiplier.
pub const MIN_SPEECH_RATE: f32 = 0.75;
/// Maximum allowed speaking rate multiplier.
pub const MAX_SPEECH_RATE: f32 = 1.50;
/// Maximum follow-up listening window after a spoken answer, in seconds.
pub const MAX_FOLLOW_UP_SECS: u8 = 15;

/// When Ask reads answers aloud on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadAloud {
    /// Never speak answers automatically.
    Off,
    /// Speak answers when the question was asked by voice (tap-to-talk or wake word).
    VoiceTurns,
    /// Speak every answer, including typed questions.
    Always,
}

/// Device-local voice settings for Ask.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceSettings {
    /// When Ask speaks answers aloud.
    #[serde(default = "default_read_aloud")]
    pub read_aloud: ReadAloud,
    /// Selected curated preset voice id (`alba`, `marius`, ...).
    #[serde(default = "default_voice_id")]
    pub voice_id: String,
    /// Playback / synthesis speed multiplier (`0.75..=1.50`).
    #[serde(default = "default_speech_rate")]
    pub speech_rate: f32,
    /// Whether the local wake-word listener is enabled on this device.
    #[serde(default)]
    pub wake_word_enabled: bool,
    /// Local wake phrase (default `"Hey Homefellow"`).
    #[serde(default = "default_wake_phrase")]
    pub wake_phrase: String,
    /// In Voice Mode, submit automatically when VAD detects end-of-speech.
    /// Dictation mode in the text composer never auto-sends regardless of this setting.
    #[serde(default = "default_true")]
    pub auto_send_on_pause: bool,
    /// Seconds to stay open for a spoken follow-up after finishing an answer (`0` disables).
    #[serde(default = "default_follow_up_secs")]
    pub follow_up_window_secs: u8,
    /// Optional explicit STT model id from `voice_models.json`; `None` uses the recommended tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stt_model_id: Option<String>,
    /// Optional explicit TTS model id from `voice_models.json`; `None` uses the recommended tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts_model_id: Option<String>,
}

fn default_read_aloud() -> ReadAloud {
    ReadAloud::VoiceTurns
}
fn default_voice_id() -> String {
    DEFAULT_VOICE_ID.into()
}
fn default_speech_rate() -> f32 {
    1.0
}
fn default_wake_phrase() -> String {
    DEFAULT_WAKE_PHRASE.into()
}
fn default_true() -> bool {
    true
}
fn default_follow_up_secs() -> u8 {
    5
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            read_aloud: default_read_aloud(),
            voice_id: default_voice_id(),
            speech_rate: default_speech_rate(),
            wake_word_enabled: false,
            wake_phrase: default_wake_phrase(),
            auto_send_on_pause: true,
            follow_up_window_secs: default_follow_up_secs(),
            stt_model_id: None,
            tts_model_id: None,
        }
    }
}

/// Validation failures for [`VoiceSettings`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceSettingsError {
    /// Unknown preset voice id.
    UnknownVoice(String),
    /// Speaking rate outside `0.75..=1.50` or non-finite.
    BadSpeechRate,
    /// Wake phrase blank, too long, or contains unsupported characters.
    BadWakePhrase,
    /// Follow-up window exceeds `15` seconds.
    BadFollowUpWindow,
    /// Explicit model override does not exist or has the wrong role.
    UnknownModel { role: VoiceRole, id: String },
}

impl std::fmt::Display for VoiceSettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownVoice(v) => write!(f, "unknown voice preset {v:?}"),
            Self::BadSpeechRate => write!(
                f,
                "speech_rate must be between {MIN_SPEECH_RATE} and {MAX_SPEECH_RATE}"
            ),
            Self::BadWakePhrase => {
                write!(f, "wake_phrase must be 2 to 48 ASCII letters and spaces")
            }
            Self::BadFollowUpWindow => {
                write!(
                    f,
                    "follow_up_window_secs must be at most {MAX_FOLLOW_UP_SECS}"
                )
            }
            Self::UnknownModel { role, id } => {
                write!(f, "unknown {role:?} model id {id:?}")
            }
        }
    }
}

impl std::error::Error for VoiceSettingsError {}

impl VoiceSettings {
    /// Normalizes and validates settings against `catalog`.
    pub fn checked(mut self, catalog: &VoiceCatalog) -> Result<Self, VoiceSettingsError> {
        self.voice_id = self.voice_id.trim().to_ascii_lowercase();
        if !catalog.has_voice_preset(&self.voice_id) {
            return Err(VoiceSettingsError::UnknownVoice(self.voice_id));
        }
        if !self.speech_rate.is_finite()
            || self.speech_rate < MIN_SPEECH_RATE
            || self.speech_rate > MAX_SPEECH_RATE
        {
            return Err(VoiceSettingsError::BadSpeechRate);
        }
        // Collapse repeated internal spaces while preserving user casing.
        let cleaned_phrase = self
            .wake_phrase
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if cleaned_phrase.len() < 2
            || cleaned_phrase.len() > 48
            || !cleaned_phrase
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == ' ')
        {
            return Err(VoiceSettingsError::BadWakePhrase);
        }
        self.wake_phrase = cleaned_phrase;
        if self.follow_up_window_secs > MAX_FOLLOW_UP_SECS {
            return Err(VoiceSettingsError::BadFollowUpWindow);
        }
        if let Some(id) = self.stt_model_id.take() {
            let id = id.trim().to_owned();
            if !id.is_empty() {
                match catalog.by_id(&id) {
                    Some(m) if m.role == VoiceRole::Stt => self.stt_model_id = Some(id),
                    _ => {
                        return Err(VoiceSettingsError::UnknownModel {
                            role: VoiceRole::Stt,
                            id,
                        })
                    }
                }
            }
        }
        if let Some(id) = self.tts_model_id.take() {
            let id = id.trim().to_owned();
            if !id.is_empty() {
                match catalog.by_id(&id) {
                    Some(m) if m.role == VoiceRole::Tts => self.tts_model_id = Some(id),
                    _ => {
                        return Err(VoiceSettingsError::UnknownModel {
                            role: VoiceRole::Tts,
                            id,
                        })
                    }
                }
            }
        }
        Ok(self)
    }

    /// Whether a completed Ask turn should be spoken aloud under these settings.
    pub fn should_speak(&self, asked_by_voice: bool) -> bool {
        match self.read_aloud {
            ReadAloud::Off => false,
            ReadAloud::VoiceTurns => asked_by_voice,
            ReadAloud::Always => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::voice_models;

    #[test]
    fn default_settings_validate_and_roundtrip() {
        let catalog = voice_models().unwrap();
        let s = VoiceSettings::default().checked(&catalog).unwrap();
        let json = serde_json::to_string(&s).unwrap();
        let back: VoiceSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
        assert!(s.should_speak(true));
        assert!(!s.should_speak(false));
    }

    #[test]
    fn invalid_settings_are_rejected() {
        let catalog = voice_models().unwrap();

        let bad_voice = VoiceSettings {
            voice_id: "nonexistent".into(),
            ..Default::default()
        };
        assert!(matches!(
            bad_voice.checked(&catalog),
            Err(VoiceSettingsError::UnknownVoice(_))
        ));

        let bad_rate = VoiceSettings {
            speech_rate: 2.5,
            ..Default::default()
        };
        assert_eq!(
            bad_rate.checked(&catalog),
            Err(VoiceSettingsError::BadSpeechRate)
        );

        let bad_phrase = VoiceSettings {
            wake_phrase: "Hey! 123".into(),
            ..Default::default()
        };
        assert_eq!(
            bad_phrase.checked(&catalog),
            Err(VoiceSettingsError::BadWakePhrase)
        );

        let wrong_role = VoiceSettings {
            stt_model_id: Some("pocket-tts-int8".into()),
            ..Default::default()
        };
        assert!(matches!(
            wrong_role.checked(&catalog),
            Err(VoiceSettingsError::UnknownModel {
                role: VoiceRole::Stt,
                ..
            })
        ));
    }
}
