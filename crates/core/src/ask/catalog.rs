//! The bundled on-device model catalog (`assets/lists/models.json`), as shipped.
//!
//! The app reads the same file to list downloadable on-device models; the core holds it here so its shape,
//! SHA-256 digests, sizes and thinking flags are checked alongside the rest of the core's tests.

use std::collections::BTreeSet;

use serde::Deserialize;

use super::setting::ModelSetting;

/// `assets/lists/models.json`, as shipped.
pub const MODELS_JSON: &str = include_str!("../../../../assets/lists/models.json");

/// `assets/lists/models.json`: the on-device models offered to download.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelsCatalog {
    /// Every downloadable model, in the order shown.
    pub models: Vec<ModelEntry>,
}

/// One downloadable on-device model in `assets/lists/models.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelEntry {
    /// Short stable identifier (`homefellow-ask-0.8b`).
    pub id: String,
    /// Display name (`Homefellow Ask 0.8B`).
    pub name: String,
    /// File name in the device's models folder (`homefellow-ask-0.8b-v1-q4_k_m-split.gguf`).
    pub file: String,
    /// Exact byte length of the GGUF file.
    pub bytes: u64,
    /// Expected lowercase 64-character hex SHA-256 of the GGUF file.
    pub sha256: String,
    /// Human-readable size (`about 530 MB`).
    pub size_words: String,
    /// Short description line shown in the picker.
    pub line: String,
    /// Attribution and license notice.
    pub notice: String,
    /// Minimum device RAM in bytes needed to run the model comfortably.
    pub memory_needed: u64,
    /// Whether this model is trained to think and offers thinking controls.
    pub can_think: bool,
    /// Whether this model is marked as a recommended choice for its platform and RAM tier.
    pub recommended: bool,
    /// Platforms this model targets (`"ios"`, `"android"`, `"macos"`). Omitted means all platforms.
    #[serde(default)]
    pub platforms: Option<Vec<String>>,
    /// Optional direct HTTPS download URL (e.g. Hugging Face). Omitted means hosted under `HF_MODEL_BASE_URL` (R2).
    #[serde(default)]
    pub url: Option<String>,
}

const KNOWN_PLATFORMS: &[&str] = &["ios", "android", "macos"];

impl ModelEntry {
    /// Whether this model is eligible on `platform` (`"ios"`, `"android"`, `"macos"`).
    pub fn supports_platform(&self, platform: &str) -> bool {
        match &self.platforms {
            None => true,
            Some(list) => list.iter().any(|p| p == platform),
        }
    }
}

/// Whether the model in a file can be asked to think: read directly from the bundled `assets/lists/models.json`
/// catalog (single source of truth), falling back to filename patterns (`botpsy`, `think-adaptive`, `thinkshort`)
/// for local benchmark or experimental GGUFs outside the catalog.
pub fn can_think(model: &str) -> bool {
    let file = model
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(model)
        .to_ascii_lowercase();
    if let Ok(catalog) = models() {
        if let Some(entry) = catalog
            .models
            .iter()
            .find(|m| m.file.eq_ignore_ascii_case(&file))
        {
            return entry.can_think;
        }
    }
    file.starts_with("botpsy") || file.contains("think-adaptive") || file.contains("thinkshort")
}

/// The model catalog, parsed from the embedded `assets/lists/models.json`.
pub fn models() -> Result<ModelsCatalog, serde_json::Error> {
    serde_json::from_str(MODELS_JSON)
}

/// Whether `s` is a valid 64-character lowercase hexadecimal SHA-256 digest.
fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Everything wrong with the model catalog, in words; empty when sound.
pub fn model_problems(catalog: &ModelsCatalog) -> Vec<String> {
    let mut out = Vec::new();
    if catalog.models.is_empty() {
        out.push("model catalog is empty".into());
        return out;
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_files = BTreeSet::new();
    for m in &catalog.models {
        if m.id.trim().is_empty() || m.id.trim() != m.id || !seen_ids.insert(m.id.to_lowercase()) {
            out.push(format!(
                "model id {:?} blank, untrimmed or duplicated",
                m.id
            ));
        }
        if m.name.trim().is_empty() || m.name.trim() != m.name {
            out.push(format!("{}: name {:?} blank or untrimmed", m.id, m.name));
        }
        if !seen_files.insert(m.file.to_lowercase()) {
            out.push(format!("{}: file {:?} duplicated", m.id, m.file));
        }
        if (ModelSetting::OnDevice {
            file: m.file.clone(),
            thinking: None,
        })
        .checked()
        .is_err()
        {
            out.push(format!(
                "{}: file {:?} is not a valid on-device model filename",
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
        for (field, val) in [
            ("size_words", &m.size_words),
            ("line", &m.line),
            ("notice", &m.notice),
        ] {
            if val.trim().is_empty() || val.trim() != val {
                out.push(format!("{}: {field} {:?} blank or untrimmed", m.id, val));
            }
        }
        if m.can_think != can_think(&m.file) {
            out.push(format!(
                "{}: can_think ({}) disagrees with can_think({:?})",
                m.id, m.can_think, m.file
            ));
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
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_json_reads_and_is_sound() {
        let catalog = models().expect("assets/lists/models.json parses");
        assert_eq!(model_problems(&catalog), Vec::<String>::new());
        assert!(
            catalog
                .models
                .iter()
                .any(|m| m.recommended && m.platforms.is_none()),
            "at least one universal model is recommended"
        );
        assert!(
            catalog.models.iter().any(|m| m.recommended
                && m.supports_platform("macos")
                && !m.supports_platform("ios")),
            "macOS desktop RAM tiers are present"
        );
        for m in &catalog.models {
            assert!(m.bytes > 0, "{} bytes", m.id);
            assert!(m.memory_needed > 0, "{} memory_needed", m.id);
            assert_eq!(m.sha256.len(), 64, "{} sha256 length", m.id);
            assert_eq!(m.can_think, can_think(&m.file), "{} can_think", m.id);
            if let Some(url) = &m.url {
                assert!(url.starts_with("https://"), "{} https url", m.id);
                assert!(
                    url.ends_with(&format!("/{}", m.file)),
                    "{} url filename",
                    m.id
                );
            }
            #[cfg(any(target_os = "ios", feature = "local-model"))]
            assert_eq!(
                m.can_think,
                crate::ask::model::device::can_think(&m.file),
                "{} device::can_think",
                m.id
            );
        }
    }

    #[test]
    fn broken_model_catalog_is_caught() {
        let mut catalog = models().unwrap();
        let mut bad = catalog.models[0].clone();
        bad.sha256 = "not-a-hash".into();
        bad.bytes = 0;
        bad.can_think = !bad.can_think;
        bad.platforms = Some(vec!["fridgeos".into()]);
        bad.url = Some("http://insecure.example/wrong.gguf".into());
        catalog.models.push(bad);
        let problems = model_problems(&catalog);
        assert!(
            problems.len() >= 7,
            "expected id dup, file dup, bytes, sha256, can_think, platforms, url: {problems:?}"
        );
    }
}
