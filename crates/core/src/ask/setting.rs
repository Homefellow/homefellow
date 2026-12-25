//! Which model Ask uses, kept on this device only: a small model on the device, or a model at an address.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AskError, ProposalDomain};
use crate::limits::Role;
use crate::store::Store;

/// The context the model on the device is given, in tokens: guidance, read+write tools, and multi-hop results.
pub const ON_DEVICE_CONTEXT: u32 = 6144;
/// The setting's name in the `setting` table (this device only).
pub(super) const SETTING: &str = "ask.model";
/// The changes-policy setting's name in the `setting` table (this device only).
pub(super) const CHANGES_SETTING: &str = "ask.changes_policy";
/// The longest address or model name taken, in bytes.
const MAX_ADDRESS: usize = 512;
/// The longest model name or file name taken, in bytes.
const MAX_NAME: usize = 200;

/// How much a model on the device that can think does so before it answers, chosen on this device. Passed to the
/// model as a setting of every call: the same for every question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Thinking {
    /// It answers straight away.
    Off,
    /// It thinks briefly: at most a few hundred tokens a call.
    Short,
    /// It thinks as long as it likes, up to the answer's limit.
    Full,
}

/// Which model Ask uses, kept on this device only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ModelSetting {
    /// A small model on this device: its file's name, inside the folder the app keeps models in.
    OnDevice {
        /// "Qwen3.5-2B-Q4_K_M.gguf".
        file: String,
        /// How much it thinks, for a model that can; None: as the model is shipped.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thinking: Option<Thinking>,
    },
    /// A model at an address: an OpenAI-compatible endpoint and the model's name there.
    Address {
        /// "http://192.0.2.10:8080/v1". An address with no path is given `/v1`.
        url: String,
        /// "qwen3.5:2b".
        model: String,
    },
}

impl ModelSetting {
    /// The setting as it's kept: a file name that is a plain `.gguf` name, or an address with no spaces and a model
    /// name that isn't blank. `https://` may be anywhere; plain `http://` only on the home network, since the
    /// question and the home's names go to it unsealed. An address with no path gets `/v1`.
    pub fn checked(self) -> Result<ModelSetting, AskError> {
        match self {
            ModelSetting::OnDevice { file, thinking } => {
                let plain = !file.is_empty()
                    && file.len() <= MAX_NAME
                    && !file.starts_with('.')
                    && file
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                    && file.to_ascii_lowercase().ends_with(".gguf");
                if plain {
                    Ok(ModelSetting::OnDevice { file, thinking })
                } else {
                    Err(AskError::NoModel)
                }
            }
            ModelSetting::Address { url, model } => {
                let url = url.trim().trim_end_matches('/').to_owned();
                let model = model.trim().to_owned();
                let (plain, rest) =
                    match (url.strip_prefix("http://"), url.strip_prefix("https://")) {
                        (Some(r), _) => (true, r),
                        (_, Some(r)) => (false, r),
                        _ => (false, ""),
                    };
                let host = rest.split(['/', '?', '#']).next().unwrap_or("");
                if host.is_empty()
                    || url.len() > MAX_ADDRESS
                    || url.chars().any(|c| c.is_whitespace() || c.is_control())
                    || model.is_empty()
                    || model.len() > MAX_NAME
                    || model.chars().any(char::is_control)
                {
                    return Err(AskError::BadAddress);
                }
                if plain && !on_home_network(host) {
                    return Err(AskError::NotHomeNetwork);
                }
                let url = if rest.contains('/') {
                    url
                } else {
                    format!("{url}/v1")
                };
                Ok(ModelSetting::Address { url, model })
            }
        }
    }

    /// The model chosen on this device, if any. A setting that no longer reads back is treated as none.
    pub fn load(store: &Store) -> Result<Option<ModelSetting>, AskError> {
        Ok(store
            .local_get(&super::ownership::key(&store.conn, SETTING)?)?
            .and_then(|s| serde_json::from_str::<ModelSetting>(&s).ok())
            .and_then(|m| m.checked().ok()))
    }

    /// A download or address test can finish after the person has made
    /// another choice. Compare and change this local setting together.
    /// The outer option preserves the unconditional V1 request. An explicit
    /// empty choice requires that no model has been chosen in the meantime.
    pub fn replace(
        store: &mut Store,
        expected: Option<Option<Self>>,
        next: Option<Self>,
    ) -> Result<Option<Self>, AskError> {
        crate::edit_group(store, |store| {
            if let Some(expected) = expected {
                if Self::load(store)? != expected {
                    return Err(crate::CoreError::Refused(crate::Refusal::RecordChanged).into());
                }
            }
            match next {
                Some(setting) => setting.save(store).map(Some),
                None => {
                    Self::clear(store)?;
                    Ok(None)
                }
            }
        })
    }

    /// Chooses the model, after checking it. Returns it as kept.
    pub fn save(self, store: &mut Store) -> Result<ModelSetting, AskError> {
        let m = self.checked()?;
        let text = serde_json::to_string(&m).map_err(|_| AskError::BadAddress)?;
        store.local_set(&super::ownership::key(&store.conn, SETTING)?, &text)?;
        Ok(m)
    }

    /// Forgets the choice (the download was removed).
    pub fn clear(store: &mut Store) -> Result<(), AskError> {
        store.local_remove(&super::ownership::key(&store.conn, SETTING)?)?;
        Ok(())
    }
}

/// How Ask applies proposed household changes on this device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskChangesMode {
    /// Every write renders a Draft Action Card for explicit confirmation (default).
    #[default]
    ConfirmAll,
    /// Eligible additions apply immediately with Undo. Calendar events always need confirmation.
    AutoAdd,
}

/// Device-local policy governing when Ask may auto-apply changes.
///
/// Designed as an extensible struct so future releases can expose per-domain rules (e.g., auto-apply
/// Shared Lists while always confirming Calendar edits) without migrating stored settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskChangesPolicy {
    /// Default mode across all domains.
    #[serde(default)]
    pub mode: AskChangesMode,
    /// Optional per-domain overrides (`"calendar"`, `"todo"`, `"list"`, `"home"`, `"contact"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub domain_overrides: BTreeMap<String, AskChangesMode>,
}

impl AskChangesPolicy {
    /// Loads the policy from the local `setting` table, defaulting to `ConfirmAll`.
    pub fn load(store: &Store) -> Result<AskChangesPolicy, AskError> {
        Ok(store
            .local_get(&super::ownership::key(&store.conn, CHANGES_SETTING)?)?
            .and_then(|s| serde_json::from_str::<AskChangesPolicy>(&s).ok())
            .unwrap_or_default())
    }

    /// Saves the policy locally on this device.
    pub fn save(self, store: &mut Store) -> Result<AskChangesPolicy, AskError> {
        let text = serde_json::to_string(&self).map_err(|_| AskError::BadAddress)?;
        crate::edit_group(store, |store| {
            let key = super::ownership::key(&store.conn, CHANGES_SETTING)?;
            store.local_set(&key, &text)
        })?;
        Ok(self)
    }

    /// Stored preference for a domain. Eligibility is checked separately by `allows_auto_apply`.
    pub fn effective_mode(&self, domain: &str) -> AskChangesMode {
        self.domain_overrides
            .get(domain)
            .copied()
            .unwrap_or(self.mode)
    }

    /// Whether Ask should immediately commit this proposal without waiting for a confirmation tap.
    ///
    /// A plausible event time can be a guess. Require review even with an
    /// earlier calendar override, without rewriting anyone's preferences.
    pub fn allows_auto_apply(&self, domain: &str, is_additive: bool, role: Role) -> bool {
        if !is_additive || domain == ProposalDomain::Calendar.as_str() {
            return false;
        }
        if !matches!(role, Role::GrownUp | Role::Child) {
            return false;
        }
        self.effective_mode(domain) == AskChangesMode::AutoAdd
    }
}

/// Whether an address's host part (`192.0.2.10:8080`, `[fe80::1]`, `studio.local`) names a computer on the home
/// network: a private, link-local, loopback or carrier-grade (a tailnet's 100.64.0.0/10) address, or a `.local`
/// name. Anything else could be anywhere on the internet.
pub fn on_home_network(host: &str) -> bool {
    use std::net::IpAddr;
    let host = host.rsplit('@').next().unwrap_or(host);
    let name = if let Some(inner) = host.strip_prefix('[') {
        inner.split(']').next().unwrap_or("")
    } else {
        // A port follows the last colon of a name or an IPv4 address.
        host.rsplit_once(':').map_or(host, |(h, _)| h)
    };
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    if name == "localhost" || (name.ends_with(".local") && name.len() > ".local".len()) {
        return true;
    }
    match name.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            let [a, b, ..] = ip.octets();
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || (a == 100 && (64..=127).contains(&b))
        }
        Ok(IpAddr::V6(ip)) => {
            let first = ip.segments()[0];
            ip.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
        Err(_) => false,
    }
}
