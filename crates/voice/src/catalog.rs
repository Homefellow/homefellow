//! Bundled on-device voice model catalog (`assets/lists/voice_models.json`) and
//! hardware-tier planner for phones, tablets, Macs, and low-RAM Android picture frames.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// `assets/lists/voice_models.json`, as shipped.
pub const VOICE_MODELS_JSON: &str = include_str!("../../../assets/lists/voice_models.json");

const KNOWN_PLATFORMS: &[&str] = &["ios", "android", "macos"];

/// Role a voice asset plays in the local Ask voice pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceRole {
    /// Voice activity detection (speech start/stop and barge-in).
    Vad,
    /// Local wake-word spotting ("Hey Homefellow").
    Kws,
    /// Speech-to-text recognition.
    Stt,
    /// Text-to-speech synthesis.
    Tts,
}

/// One curated preset voice offered by a TTS model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoicePreset {
    /// Stable voice identifier (`alba`, `marius`, ...).
    pub id: String,
    /// Plain display name (`Alba`).
    pub name: String,
    /// Short description shown in Settings (`Warm and steady`).
    pub line: String,
}

/// One downloadable on-device voice asset in `assets/lists/voice_models.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceModelEntry {
    /// Short stable identifier (`pocket-tts-int8`).
    pub id: String,
    /// Pipeline role (`vad`, `kws`, `stt`, `tts`).
    pub role: VoiceRole,
    /// Human-readable display name.
    pub name: String,
    /// File name stored in the device's voice models folder.
    pub file: String,
    /// Exact byte length of the downloaded file or archive.
    pub bytes: u64,
    /// Expected lowercase 64-character hex SHA-256 digest.
    pub sha256: String,
    /// Human-readable size (`about 98 MB`).
    pub size_words: String,
    /// Short description line shown in Settings.
    pub line: String,
    /// Attribution and license notice shown in Settings -> About.
    pub notice: String,
    /// Minimum total device RAM in bytes needed to run comfortably on-device.
    pub memory_needed: u64,
    /// BCP-47 / short language tags (`en`, `fr`, `multi`).
    pub languages: Vec<String>,
    /// Whether this entry is the recommended default for its role and hardware tier.
    pub recommended: bool,
    /// Platforms this entry targets (`ios`, `android`, `macos`). Omitted means all platforms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platforms: Option<Vec<String>>,
    /// Optional direct HTTPS URL. Omitted means hosted under Homefellow's R2 base URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Curated preset voices (only populated for `tts` models).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<VoicePreset>,
}

impl VoiceModelEntry {
    /// Whether this model is eligible on `platform` (`"ios"`, `"android"`, `"macos"`).
    pub fn supports_platform(&self, platform: &str) -> bool {
        match &self.platforms {
            None => true,
            Some(list) => list.iter().any(|p| p == platform),
        }
    }
}

/// Top-level `assets/lists/voice_models.json` document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceCatalog {
    /// Every downloadable voice asset, in display order.
    pub models: Vec<VoiceModelEntry>,
}

/// How TTS audio should be produced when a device cannot run local neural TTS comfortably
/// (for example a 1 GB 32-bit Android digital picture frame).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TtsStrategy {
    /// Run the recommended local TTS model (`pocket-tts-int8`) directly on-device.
    OnDevice,
    /// Stream synthesized Pocket TTS audio from the household's paired Home Node.
    HomeNode,
    /// Fall back to the operating system's built-in TTS engine.
    SystemTts,
}

/// Recommended voice setup for a specific device's platform, RAM, ABI, and Home Node pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicePlan {
    /// Recommended VAD model id, if any.
    pub vad_id: Option<String>,
    /// Recommended wake-word model id, if any.
    pub kws_id: Option<String>,
    /// Recommended STT model id, if any.
    pub stt_id: Option<String>,
    /// Recommended local TTS model id when `tts_strategy == OnDevice`.
    pub tts_id: Option<String>,
    /// Where TTS runs for this device tier.
    pub tts_strategy: TtsStrategy,
    /// Whether the device should unload STT weights before running local LLM/TTS to stay inside RAM limits.
    pub sequential_unload: bool,
    /// Total download bytes for the recommended on-device voice pack.
    pub total_download_bytes: u64,
}

/// Parses the embedded `assets/lists/voice_models.json` catalog.
pub fn voice_models() -> Result<VoiceCatalog, serde_json::Error> {
    serde_json::from_str(VOICE_MODELS_JSON)
}

impl VoiceCatalog {
    /// Looks up an asset by its stable id.
    pub fn by_id(&self, id: &str) -> Option<&VoiceModelEntry> {
        self.models.iter().find(|m| m.id == id)
    }

    /// Returns all entries matching `role` and `platform`.
    pub fn for_role<'a>(&'a self, role: VoiceRole, platform: &str) -> Vec<&'a VoiceModelEntry> {
        self.models
            .iter()
            .filter(|m| m.role == role && m.supports_platform(platform))
            .collect()
    }

    /// Returns all curated TTS voice presets available across the catalog.
    pub fn tts_voices(&self) -> Vec<&VoicePreset> {
        self.models
            .iter()
            .filter(|m| m.role == VoiceRole::Tts)
            .flat_map(|m| m.voices.iter())
            .collect()
    }

    /// Whether `voice_id` is a known curated preset on any TTS model in the catalog.
    pub fn has_voice_preset(&self, voice_id: &str) -> bool {
        self.tts_voices().iter().any(|v| v.id == voice_id)
    }

    /// Computes the recommended on-device voice pack for a device.
    ///
    /// - Modern phones, iPads, 64-bit Android tablets (2.5 GB+ RAM), and Macs run the full
    ///   local cascade (Silero VAD + Zipformer KWS + Moonshine Base + Pocket TTS), with
    ///   `sequential_unload` enabled on devices at or under 4.5 GB RAM.
    /// - Low-RAM or 32-bit `armeabi-v7a` picture frames (< 2.5 GB RAM or 32-bit ARM) keep
    ///   VAD + KWS + Moonshine Tiny (~50 MB) locally and route TTS through the paired Home
    ///   Node (or OS system TTS when unpaired).
    pub fn recommend_plan(
        &self,
        platform: &str,
        memory_bytes: u64,
        is_32bit_arm: bool,
        has_home_node: bool,
    ) -> VoicePlan {
        let pick = |role: VoiceRole, max_ram: u64| -> Option<&VoiceModelEntry> {
            let eligible: Vec<_> = self
                .for_role(role, platform)
                .into_iter()
                .filter(|m| m.memory_needed <= max_ram)
                .collect();
            eligible
                .iter()
                .copied()
                .find(|m| m.recommended)
                .or_else(|| eligible.into_iter().max_by_key(|m| m.memory_needed))
        };

        let vad = pick(VoiceRole::Vad, memory_bytes);
        let kws = pick(VoiceRole::Kws, memory_bytes);

        // 32-bit Android picture frames stay on Moonshine Tiny and offload TTS.
        let stt = if is_32bit_arm {
            self.for_role(VoiceRole::Stt, platform)
                .into_iter()
                .filter(|m| m.memory_needed <= memory_bytes)
                .min_by_key(|m| m.bytes)
        } else {
            pick(VoiceRole::Stt, memory_bytes)
        };

        let local_tts = if is_32bit_arm {
            None
        } else {
            pick(VoiceRole::Tts, memory_bytes)
        };

        let (tts_id, tts_strategy, tts_bytes) = match local_tts {
            Some(m) => (Some(m.id.clone()), TtsStrategy::OnDevice, m.bytes),
            None if has_home_node => (None, TtsStrategy::HomeNode, 0),
            None => (None, TtsStrategy::SystemTts, 0),
        };

        let total_download_bytes = vad.map_or(0, |m| m.bytes)
            + kws.map_or(0, |m| m.bytes)
            + stt.map_or(0, |m| m.bytes)
            + tts_bytes;

        VoicePlan {
            vad_id: vad.map(|m| m.id.clone()),
            kws_id: kws.map(|m| m.id.clone()),
            stt_id: stt.map(|m| m.id.clone()),
            tts_id,
            tts_strategy,
            sequential_unload: memory_bytes <= 4_500_000_000,
            total_download_bytes,
        }
    }
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_safe_filename(file: &str) -> bool {
    !file.is_empty()
        && file.len() <= 200
        && !file.starts_with('.')
        && file
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && (file.ends_with(".onnx")
            || file.ends_with(".ort")
            || file.ends_with(".tar.bz2")
            || file.ends_with(".tar.gz"))
}

/// Returns every problem found in a [`VoiceCatalog`]; empty when sound.
pub fn voice_model_problems(catalog: &VoiceCatalog) -> Vec<String> {
    let mut out = Vec::new();
    if catalog.models.is_empty() {
        out.push("voice model catalog is empty".into());
        return out;
    }

    let mut seen_ids = BTreeSet::new();
    let mut seen_files = BTreeSet::new();

    for m in &catalog.models {
        if m.id.trim().is_empty() || m.id.trim() != m.id || !seen_ids.insert(m.id.to_lowercase()) {
            out.push(format!(
                "voice model id {:?} blank, untrimmed or duplicated",
                m.id
            ));
        }
        if m.name.trim().is_empty() || m.name.trim() != m.name {
            out.push(format!("{}: name {:?} blank or untrimmed", m.id, m.name));
        }
        if !seen_files.insert(m.file.to_lowercase()) {
            out.push(format!("{}: file {:?} duplicated", m.id, m.file));
        }
        if !is_safe_filename(&m.file) {
            out.push(format!(
                "{}: file {:?} is not a valid voice asset filename",
                m.id, m.file
            ));
        }
        if m.bytes == 0 {
            out.push(format!("{}: bytes must be positive", m.id));
        }
        if m.memory_needed == 0 {
            out.push(format!("{}: memory_needed must be positive", m.id));
        }
        if !is_sha256_hex(&m.sha256) {
            out.push(format!(
                "{}: sha256 {:?} is not 64 lowercase hex chars",
                m.id, m.sha256
            ));
        }
        if m.languages.is_empty() {
            out.push(format!("{}: languages must not be empty", m.id));
        }
        for (field, val) in [
            ("size_words", &m.size_words),
            ("line", &m.line),
            ("notice", &m.notice),
        ] {
            if val.trim().is_empty() || val.trim() != val {
                out.push(format!("{}: {field} {:?} blank or untrimmed", m.id, val));
            }
        }
        if let Some(platforms) = &m.platforms {
            if platforms.is_empty() {
                out.push(format!("{}: platforms must not be empty when set", m.id));
            }
            let mut seen_p = BTreeSet::new();
            for p in platforms {
                if !KNOWN_PLATFORMS.contains(&p.as_str()) || !seen_p.insert(p.as_str()) {
                    out.push(format!("{}: unknown or duplicate platform {:?}", m.id, p));
                }
            }
        }
        if let Some(url) = &m.url {
            if !url.starts_with("https://")
                || url.trim() != url
                || url.chars().any(char::is_whitespace)
                || !url.ends_with(&format!("/{}", m.file))
            {
                out.push(format!(
                    "{}: url {:?} must be an https:// URL ending in /{}",
                    m.id, url, m.file
                ));
            }
        }
        if m.role == VoiceRole::Tts {
            if m.voices.is_empty() {
                out.push(format!(
                    "{}: TTS model must declare at least one preset voice",
                    m.id
                ));
            }
            let mut seen_v = BTreeSet::new();
            for v in &m.voices {
                if v.id.trim().is_empty() || !seen_v.insert(v.id.to_lowercase()) {
                    out.push(format!(
                        "{}: preset voice id {:?} blank or duplicated",
                        m.id, v.id
                    ));
                }
                if v.name.trim().is_empty() || v.line.trim().is_empty() {
                    out.push(format!(
                        "{}: preset voice {:?} missing name or line",
                        m.id, v.id
                    ));
                }
            }
        } else if !m.voices.is_empty() {
            out.push(format!("{}: non-TTS model must not declare voices", m.id));
        }
    }

    for role in [
        VoiceRole::Vad,
        VoiceRole::Kws,
        VoiceRole::Stt,
        VoiceRole::Tts,
    ] {
        let count = catalog
            .models
            .iter()
            .filter(|m| m.role == role && m.recommended && m.platforms.is_none())
            .count();
        if count != 1 {
            out.push(format!(
                "expected exactly 1 universal recommended model for role {role:?}, found {count}"
            ));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_models_json_is_valid_and_complete() {
        let catalog = voice_models().expect("assets/lists/voice_models.json parses");
        assert_eq!(voice_model_problems(&catalog), Vec::<String>::new());
        assert!(catalog.has_voice_preset("alba"));
        assert!(catalog.has_voice_preset("marius"));
    }

    #[test]
    fn plan_matches_every_device_tier() {
        let catalog = voice_models().unwrap();

        // iPhone / 4 GB Android phone: full local cascade with sequential unload
        let phone = catalog.recommend_plan("ios", 4_000_000_000, false, false);
        assert_eq!(phone.vad_id.as_deref(), Some("silero-vad-v5"));
        assert_eq!(phone.kws_id.as_deref(), Some("sherpa-kws-zipformer-en"));
        assert_eq!(phone.stt_id.as_deref(), Some("moonshine-base-en"));
        assert_eq!(phone.tts_id.as_deref(), Some("pocket-tts-int8"));
        assert_eq!(phone.tts_strategy, TtsStrategy::OnDevice);
        assert!(phone.sequential_unload);

        // 16 GB Mac: full local cascade kept warm in memory
        let mac = catalog.recommend_plan("macos", 16_000_000_000, false, false);
        assert_eq!(mac.tts_strategy, TtsStrategy::OnDevice);
        assert!(!mac.sequential_unload);

        // 1 GB 32-bit Android picture frame with Home Node: local VAD+KWS+Moonshine Tiny, Home Node TTS
        let frame_hub = catalog.recommend_plan("android", 1_000_000_000, true, true);
        assert_eq!(frame_hub.vad_id.as_deref(), Some("silero-vad-v5"));
        assert_eq!(frame_hub.kws_id.as_deref(), Some("sherpa-kws-zipformer-en"));
        assert_eq!(frame_hub.stt_id.as_deref(), Some("moonshine-tiny-en"));
        assert_eq!(frame_hub.tts_id, None);
        assert_eq!(frame_hub.tts_strategy, TtsStrategy::HomeNode);
        assert!(frame_hub.total_download_bytes < 55_000_000);

        // 1 GB 32-bit Android picture frame without Home Node: falls back to OS TTS
        let frame_solo = catalog.recommend_plan("android", 1_000_000_000, true, false);
        assert_eq!(frame_solo.tts_strategy, TtsStrategy::SystemTts);
    }

    #[test]
    fn broken_voice_catalog_is_caught() {
        let mut catalog = voice_models().unwrap();
        let mut bad = catalog.models[0].clone();
        bad.sha256 = "short".into();
        bad.bytes = 0;
        bad.url = Some("http://insecure/bad.bin".into());
        bad.platforms = Some(vec!["toaster".into()]);
        catalog.models.push(bad);
        let problems = voice_model_problems(&catalog);
        assert!(problems.len() >= 5, "problems: {problems:?}");
    }
}
