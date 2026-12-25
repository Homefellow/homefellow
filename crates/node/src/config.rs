//! `node.toml`: where the hub keeps things, how often it keeps in step, the backup vault, the mailbox in
//! process, the local console, and the connectors: the hub's API (`[api]`, `[[api_tokens]]`), the tunnel for
//! phones away from home (`[tunnel]`), Ask on the hub (`[ask]`), what the hub may write (`[writes]`), the Immich
//! photo bridge (`[immich]`), calendar feeds (`[[calendars]]`) and webhooks (`[[webhooks]]`). Everything but
//! `data_dir` has a default; unknown keys are refused so a typo isn't silently ignored. Relative paths are relative
//! to the folder holding the file. Secrets (Immich's API key, a feed's password, a webhook's signing secret, the
//! model's API key) live in their own files, named here; only the API tokens' salted hashes are written in this
//! file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{NodeError, NodeResult};

/// Where the configuration is looked for when `--config` isn't given and `HOMEFELLOW_NODE_CONFIG` isn't set.
pub const DEFAULT_CONFIG_PATH: &str = "/etc/homefellow/node.toml";
/// The environment variable naming the configuration file.
pub const CONFIG_ENV: &str = "HOMEFELLOW_NODE_CONFIG";
/// The console's address unless the file says otherwise: this computer only.
pub const DEFAULT_OPS_BIND: &str = "127.0.0.1:7420";
/// The mailbox's address unless the file says otherwise.
pub const DEFAULT_MAILBOX_BIND: &str = "127.0.0.1:7421";
/// The hub's API's address unless the file says otherwise: this computer only.
pub const DEFAULT_API_BIND: &str = "127.0.0.1:7422";
/// The model Ask on the hub calls unless the file says otherwise: an OpenAI-compatible one on this computer.
pub const DEFAULT_ASK_ENDPOINT: &str = "http://127.0.0.1:8080/v1";
/// The most model calls one question on the hub may take, whatever the file says.
pub const MAX_ASK_STEPS: usize = 16;

/// What an API token may be allowed, each named in `[[api_tokens]] scopes`.
pub const API_SCOPES: &[&str] = &[
    "read:today",
    "read:home",
    "read:lists",
    "read:todos",
    "read:contacts",
    "read:mcp",
    "write:lists",
    "write:todos",
];

/// What a webhook may be sent for, each named in `[[webhooks]] events`.
pub const WEBHOOK_EVENTS: &[&str] = &[
    "list.item_added",
    "list.item_ticked",
    "chore.ticked",
    "todo.added",
    "todo.completed",
    "contact.changed",
];

/// The largest secret file read, in bytes.
const MAX_SECRET_BYTES: u64 = 4096;

/// The whole file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeConfig {
    /// The hub's folder: the household's database, its files, its keys (sealed) and its status.
    pub data_dir: PathBuf,
    /// What the household sees this device called (Settings, then Devices).
    #[serde(default = "default_device_name")]
    pub device_name: String,
    /// How often it keeps in step, in seconds, when all is well. It backs off while the mailbox can't be
    /// reached, and goes again at once while there's more to do.
    #[serde(default = "default_sync_interval")]
    pub sync_interval_secs: u64,
    /// The backup vault.
    #[serde(default)]
    pub backup: BackupConfig,
    /// The mailbox in this process.
    #[serde(default)]
    pub mailbox: MailboxConfig,
    /// The local console.
    #[serde(default)]
    pub ops: OpsConfig,
    /// The hub's API: the Immich photo bridge's sealed answers, Ask's, the REST API and the MCP server.
    #[serde(default)]
    pub api: ApiConfig,
    /// The tunnel: household devices away from home reach the hub's photos and Ask over iroh.
    #[serde(default)]
    pub tunnel: TunnelConfig,
    /// Ask on the hub: questions household devices leave with it, answered by the household's own model.
    #[serde(default)]
    pub ask: AskConfig,
    /// What the hub may write into the household, on its own or when asked through its API. All off unless
    /// turned on.
    #[serde(default)]
    pub writes: WritesConfig,
    /// The Immich photo bridge.
    #[serde(default)]
    pub immich: ImmichConfig,
    /// Calendar feeds the hub reads into the household.
    #[serde(default)]
    pub calendars: Vec<CalendarFeedConfig>,
    /// Tokens for the REST API and the MCP server, each with what it may do.
    #[serde(default)]
    pub api_tokens: Vec<ApiTokenConfig>,
    /// Webhooks: signed JSON sent when something happens in the household.
    #[serde(default)]
    pub webhooks: Vec<WebhookConfig>,
}

/// `[backup]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BackupConfig {
    /// Whether it backs up on its own (a backup can always be asked for).
    pub enabled: bool,
    /// Where snapshots go. Default: `backups` in the data folder.
    pub dir: Option<PathBuf>,
    /// Hours between backups.
    pub interval_hours: u64,
    /// The newest snapshots always kept.
    pub keep_last: usize,
    /// The newest snapshot of each of this many days kept.
    pub keep_daily: usize,
    /// The newest snapshot of each of this many weeks kept.
    pub keep_weekly: usize,
    /// The newest snapshot of each of this many months kept.
    pub keep_monthly: usize,
    /// A program to run after each snapshot (`["rclone", "copy", …]`), with `HOMEFELLOW_BACKUP_SNAPSHOT` and
    /// `HOMEFELLOW_BACKUP_DIR` set. No shell: `["sh", "-c", "…"]` for one.
    pub post_hook: Vec<String>,
}

impl Default for BackupConfig {
    fn default() -> Self {
        BackupConfig {
            enabled: true,
            dir: None,
            interval_hours: 24,
            keep_last: 3,
            keep_daily: 7,
            keep_weekly: 4,
            keep_monthly: 6,
            post_hook: Vec::new(),
        }
    }
}

/// `[mailbox]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MailboxConfig {
    /// Whether the mailbox runs in this process (feature `embedded-mailbox`).
    pub enabled: bool,
    /// Where it listens. Phones must reach it: a LAN or Tailscale address, usually behind HTTPS.
    pub bind: String,
    /// Its database. Default: `mailbox.db` in the data folder.
    pub db_path: Option<PathBuf>,
    /// How long after it arrived a bundle or file is kept at most, in milliseconds. Left out: kept until every
    /// device has it (and the grace period after), however long that takes.
    pub limit_ms: Option<i64>,
    /// The most one household may keep there, in bytes. Left out: the mailbox's own default.
    pub max_household_bytes: Option<u64>,
    /// The most households it holds: the family's own, unless set higher. Anyone who reaches it could otherwise
    /// start households until the disk is full.
    pub max_households: u64,
}

/// How many households the mailbox in the hub's process holds unless `node.toml` says otherwise: the family's own.
pub const DEFAULT_MAILBOX_HOUSEHOLDS: u64 = 1;

impl Default for MailboxConfig {
    fn default() -> Self {
        MailboxConfig {
            enabled: false,
            bind: DEFAULT_MAILBOX_BIND.to_owned(),
            db_path: None,
            limit_ms: None,
            max_household_bytes: None,
            max_households: DEFAULT_MAILBOX_HOUSEHOLDS,
        }
    }
}

/// `[ops]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OpsConfig {
    /// Whether the console runs.
    pub enabled: bool,
    /// Where it listens. Default: this computer only.
    pub bind: String,
    /// The console token's salted SHA-256 (`sha256:<salt>:<hash>`), from `init` or `ops-token`.
    pub token_hash: Option<String>,
}

impl Default for OpsConfig {
    fn default() -> Self {
        OpsConfig {
            enabled: true,
            bind: DEFAULT_OPS_BIND.to_owned(),
            token_hash: None,
        }
    }
}

/// `[api]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApiConfig {
    /// Whether the hub's API runs.
    pub enabled: bool,
    /// Where it listens. Family screens and Home Assistant must reach it: a LAN or Tailscale address.
    pub bind: String,
}

impl Default for ApiConfig {
    fn default() -> Self {
        ApiConfig {
            enabled: false,
            bind: DEFAULT_API_BIND.to_owned(),
        }
    }
}

/// `[tunnel]`: the hub reached from away from home, over iroh: no port forwarding, no VPN. Only what household
/// devices sign for (photos and Ask) is reached this way, never the console nor the token API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TunnelConfig {
    /// Whether the tunnel runs.
    pub enabled: bool,
    /// The relays it's reached through when it can't be reached directly. Empty: Homefellow's relay. `["none"]`:
    /// direct addresses only (the LAN, or a forwarded port).
    pub relay_urls: Vec<String>,
    /// The UDP address it listens on. Default: any free port on every interface.
    pub bind: Option<String>,
    /// The most requests it answers at once; more wait.
    pub max_concurrent: usize,
}

impl Default for TunnelConfig {
    fn default() -> Self {
        TunnelConfig {
            enabled: false,
            relay_urls: Vec::new(),
            bind: None,
            max_concurrent: 16,
        }
    }
}

/// `[ask]`: Ask on the hub. A question a household device leaves is answered by an OpenAI-compatible model the hub
/// calls (llama-server, Ollama, a Spark on the LAN), using Ask's lookups as its tools, while the device sleeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AskConfig {
    /// Whether the hub takes questions.
    pub enabled: bool,
    /// The model's OpenAI-compatible address, up to `/v1`: `http://127.0.0.1:8080/v1`.
    pub endpoint: String,
    /// The model's name, as the address knows it.
    pub model: String,
    /// The file holding the model's API key, if it takes one. Never logged.
    pub api_key_file: Option<PathBuf>,
    /// The most model calls one question may take (each may run lookups); at most 16.
    pub max_steps: usize,
    /// The longest one question may take, in seconds.
    pub timeout_secs: u64,
    /// How long a question and its answer are kept for the device that asked, in seconds.
    pub job_ttl_secs: u64,
    /// The most questions kept at once (asked, being answered, or answered and not yet let go).
    pub max_jobs: usize,
    /// How many questions are answered at once; the rest wait their turn.
    pub workers: usize,
}

impl Default for AskConfig {
    fn default() -> Self {
        AskConfig {
            enabled: false,
            endpoint: DEFAULT_ASK_ENDPOINT.to_owned(),
            model: String::new(),
            api_key_file: None,
            max_steps: 8,
            timeout_secs: 300,
            job_ttl_secs: 3600,
            max_jobs: 64,
            workers: 1,
        }
    }
}

/// `[writes]`: the hub's own guardrails on what it writes into the household. A guardrail against a connector
/// gone wrong, not a lock: anything that controls the hub's computer could change this file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WritesConfig {
    /// Calendar feeds' events are written into the household.
    pub calendars: bool,
    /// The REST API may add to lists and tick items (with a token allowed `write:lists`).
    pub lists: bool,
    /// The REST API may add to-dos and mark them done (with a token allowed `write:todos`).
    pub todos: bool,
}

/// A secret given in the file itself, for a test hub: never shown in a log or a debug print.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// The secret.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

impl Serialize for Secret {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str("…")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.0);
    }
}

/// `[immich]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImmichConfig {
    /// Whether the bridge runs.
    pub enabled: bool,
    /// Immich's address on the LAN or Tailscale: `http://immich:2283`.
    pub base_url: String,
    /// The file holding Immich's API key (a Docker secret, a systemd credential). The key never leaves the hub.
    pub api_key_file: Option<PathBuf>,
    /// The API key itself, for a test hub only: prefer `api_key_file`.
    pub api_key: Option<Secret>,
    /// The albums shown. Empty: every album shared with the key's user.
    pub album_ids: Vec<String>,
    /// How often the albums are read again, in seconds.
    pub refresh_interval_secs: u64,
    /// Where thumbnails and display-size pictures are kept. Default: `immich-cache` in the data folder.
    pub cache_dir: Option<PathBuf>,
    /// The most the cache keeps, in bytes; the pictures used longest ago go first.
    pub cache_max_bytes: u64,
    /// The largest original fetched for printing, in bytes.
    pub max_original_bytes: u64,
    /// Whether a household phone's photo search may reach Immich's whole library (`POST /api/search/metadata`,
    /// `/api/search/smart`). Off: search looks only through the albums shown.
    pub allow_library_search: bool,
    /// Immich's people to the household's: Immich person id to the person's id in Homefellow. A person not named
    /// here is matched by name to the one person in Home of that name, when there's just one.
    pub person_map: BTreeMap<String, String>,
}

impl Default for ImmichConfig {
    fn default() -> Self {
        ImmichConfig {
            enabled: false,
            base_url: String::new(),
            api_key_file: None,
            api_key: None,
            album_ids: Vec::new(),
            refresh_interval_secs: 900,
            cache_dir: None,
            cache_max_bytes: 512 * 1024 * 1024,
            max_original_bytes: 64 * 1024 * 1024,
            allow_library_search: false,
            person_map: BTreeMap::new(),
        }
    }
}

/// How a calendar feed is read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedKind {
    /// A subscribed `.ics` file, fetched whole.
    #[default]
    Ics,
    /// A CalDAV calendar, asked for the events in a range.
    Caldav,
}

/// `[[calendars]]`: one feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarFeedConfig {
    /// What the household sees the calendar called: "School".
    pub name: String,
    /// The feed's address: the `.ics` file, or the CalDAV calendar's collection.
    pub url: String,
    /// `ics` or `caldav`.
    #[serde(default)]
    pub kind: FeedKind,
    /// The user name, for a feed that asks for one (HTTP Basic).
    #[serde(default)]
    pub username: Option<String>,
    /// The file holding the password.
    #[serde(default)]
    pub password_file: Option<PathBuf>,
    /// How often it's read, in seconds.
    #[serde(default = "default_feed_interval")]
    pub interval_secs: u64,
    /// How many days ahead it's read.
    #[serde(default = "default_horizon_days")]
    pub horizon_days: u32,
    /// How many days back it's read.
    #[serde(default = "default_past_days")]
    pub past_days: u32,
}

fn default_feed_interval() -> u64 {
    900
}

fn default_horizon_days() -> u32 {
    90
}

fn default_past_days() -> u32 {
    7
}

/// `[[api_tokens]]`: one token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiTokenConfig {
    /// Its name, said in what it writes ("Via Home Hub API (home-assistant)").
    pub name: String,
    /// The token's salted SHA-256 (`sha256:<salt>:<hash>`), from `homefellow-node api-token`.
    pub hash: String,
    /// What it may do, from [`API_SCOPES`].
    pub scopes: Vec<String>,
}

/// `[[webhooks]]`: one webhook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebhookConfig {
    /// Its name.
    pub name: String,
    /// Where it's sent (a POST of JSON).
    pub url: String,
    /// The file holding the secret each delivery is signed with (HMAC-SHA256).
    pub secret_file: PathBuf,
    /// What it's sent for, from [`WEBHOOK_EVENTS`].
    pub events: Vec<String>,
}

fn default_device_name() -> String {
    "Home hub".to_owned()
}

fn default_sync_interval() -> u64 {
    60
}

fn bad(message: impl Into<String>) -> NodeError {
    NodeError::Config(message.into())
}

impl NodeConfig {
    /// The configuration file to use: `--config`, else `HOMEFELLOW_NODE_CONFIG`, else
    /// `/etc/homefellow/node.toml`.
    pub fn path_from(flag: Option<&str>) -> PathBuf {
        if let Some(p) = flag {
            return PathBuf::from(p);
        }
        match std::env::var_os(CONFIG_ENV).filter(|p| !p.is_empty()) {
            Some(p) => PathBuf::from(p),
            None => PathBuf::from(DEFAULT_CONFIG_PATH),
        }
    }

    /// Reads and checks the file at `path`.
    pub fn load(path: &Path) -> NodeResult<NodeConfig> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| bad(format!("can't read {}: {e}", path.display())))?;
        let base = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        NodeConfig::parse(&text, base).map_err(|e| match e {
            NodeError::Config(m) => bad(format!("{}: {m}", path.display())),
            e => e,
        })
    }

    /// Reads and checks a configuration's text, with relative paths taken from `base`.
    pub fn parse(text: &str, base: &Path) -> NodeResult<NodeConfig> {
        let mut c: NodeConfig = toml::from_str(text).map_err(|e| bad(e.to_string()))?;
        c.data_dir = absolute(base, &c.data_dir);
        c.backup.dir = c.backup.dir.as_deref().map(|d| absolute(base, d));
        c.mailbox.db_path = c.mailbox.db_path.as_deref().map(|d| absolute(base, d));
        c.immich.api_key_file = c.immich.api_key_file.as_deref().map(|d| absolute(base, d));
        c.immich.cache_dir = c.immich.cache_dir.as_deref().map(|d| absolute(base, d));
        c.ask.api_key_file = c.ask.api_key_file.as_deref().map(|d| absolute(base, d));
        for f in &mut c.calendars {
            f.password_file = f.password_file.as_deref().map(|d| absolute(base, d));
        }
        for w in &mut c.webhooks {
            w.secret_file = absolute(base, &w.secret_file);
        }
        c.check()?;
        Ok(c)
    }

    fn check(&self) -> NodeResult<()> {
        let name = self.device_name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err(bad("device_name is 1 to 64 characters"));
        }
        if !(1..=3600).contains(&self.sync_interval_secs) {
            return Err(bad("sync_interval_secs is 1 to 3600"));
        }
        if !(1..=24 * 366).contains(&self.backup.interval_hours) {
            return Err(bad("backup.interval_hours is 1 to 8784"));
        }
        if self.backup.keep_last == 0 {
            return Err(bad("backup.keep_last is at least 1"));
        }
        if self
            .backup
            .post_hook
            .first()
            .is_some_and(|p| p.trim().is_empty())
        {
            return Err(bad("backup.post_hook starts with the program to run"));
        }
        if self.mailbox.limit_ms.is_some_and(|l| l < 0) {
            return Err(bad("mailbox.limit_ms can't be negative"));
        }
        if !(1..=10_000).contains(&self.mailbox.max_households) {
            return Err(bad(
                "mailbox.max_households is 1 (the family's own household) to 10000",
            ));
        }
        if self.mailbox.enabled {
            parse_bind("mailbox.bind", &self.mailbox.bind)?;
        }
        if self.ops.enabled {
            parse_bind("ops.bind", &self.ops.bind)?;
        }
        if let Some(h) = &self.ops.token_hash {
            if !crate::ops::is_token_hash(h) {
                return Err(bad(
                    "ops.token_hash isn't one; make one with `homefellow-node ops-token`",
                ));
            }
        }
        if self.api.enabled {
            parse_bind("api.bind", &self.api.bind)?;
        }
        self.check_tunnel()?;
        self.check_ask()?;
        self.check_immich()?;
        self.check_calendars()?;
        self.check_tokens()?;
        self.check_webhooks()?;
        Ok(())
    }

    fn check_tunnel(&self) -> NodeResult<()> {
        let t = &self.tunnel;
        if !t.enabled {
            return Ok(());
        }
        if let Some(b) = &t.bind {
            parse_bind("tunnel.bind", b)?;
        }
        if !(1..=256).contains(&t.max_concurrent) {
            return Err(bad("tunnel.max_concurrent is 1 to 256"));
        }
        if t.relay_urls.len() > 8 {
            return Err(bad("tunnel.relay_urls names at most 8 relays"));
        }
        let none = t
            .relay_urls
            .iter()
            .filter(|u| matches!(u.trim(), "none" | "off"))
            .count();
        if none > 0 && t.relay_urls.len() > 1 {
            return Err(bad(
                "tunnel.relay_urls is [\"none\"] alone, or relays' addresses",
            ));
        }
        for u in &t.relay_urls {
            if homefellow_protocol::hub::TunnelRelay::parse(u).is_none() {
                return Err(bad(format!(
                    "tunnel.relay_urls: {u:?} isn't a relay's address (https://…), or \"none\""
                )));
            }
        }
        Ok(())
    }

    fn check_ask(&self) -> NodeResult<()> {
        let a = &self.ask;
        if !a.enabled {
            return Ok(());
        }
        if !is_http_url(&a.endpoint) || a.endpoint.contains(['?', '#']) {
            return Err(bad(
                "ask.endpoint is the model's OpenAI-compatible address, such as http://127.0.0.1:8080/v1",
            ));
        }
        // The question, the chat and what the lookups found go to this address: in plain text only on the home
        // network, as Ask on a phone allows (homefellow_core::ask::on_home_network).
        if let Some(rest) = a.endpoint.trim().strip_prefix("http://") {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            if !homefellow_core::ask::on_home_network(host) {
                return Err(bad(
                    "ask.endpoint: plain http:// is only for a model on the home network (this computer, a LAN \
                     or Tailscale address, a .local name); a model anywhere else needs https://",
                ));
            }
        }
        let model = a.model.trim();
        if model.is_empty() || model.chars().count() > 200 {
            return Err(bad(
                "ask.model is the model's name as its address knows it (1 to 200 characters)",
            ));
        }
        if !(1..=MAX_ASK_STEPS).contains(&a.max_steps) {
            return Err(bad(format!("ask.max_steps is 1 to {MAX_ASK_STEPS}")));
        }
        if !(10..=3600).contains(&a.timeout_secs) {
            return Err(bad("ask.timeout_secs is 10 to 3600"));
        }
        if !(60..=7 * 86_400).contains(&a.job_ttl_secs) {
            return Err(bad("ask.job_ttl_secs is 60 to 604800 (a week)"));
        }
        if !(1..=1024).contains(&a.max_jobs) {
            return Err(bad("ask.max_jobs is 1 to 1024"));
        }
        if !(1..=8).contains(&a.workers) {
            return Err(bad("ask.workers is 1 to 8"));
        }
        Ok(())
    }

    fn check_immich(&self) -> NodeResult<()> {
        let i = &self.immich;
        if !i.enabled {
            return Ok(());
        }
        if !is_http_url(&i.base_url) {
            return Err(bad(
                "immich.base_url is Immich's address, such as http://immich:2283",
            ));
        }
        if i.api_key_file.is_none() && i.api_key.is_none() {
            return Err(bad(
                "immich needs api_key_file: a file holding an API key made in Immich (Account settings, then \
                 API keys)",
            ));
        }
        if !(60..=86_400).contains(&i.refresh_interval_secs) {
            return Err(bad("immich.refresh_interval_secs is 60 to 86400"));
        }
        if i.cache_max_bytes < 1024 * 1024 {
            return Err(bad("immich.cache_max_bytes is at least 1048576 (1 MiB)"));
        }
        self.check_immich_cache_dir()?;
        if i.max_original_bytes < 1024 * 1024 || i.max_original_bytes > 1024 * 1024 * 1024 {
            return Err(bad(
                "immich.max_original_bytes is 1048576 to 1073741824 (1 MiB to 1 GiB)",
            ));
        }
        for a in &i.album_ids {
            if !is_immich_id(a) {
                return Err(bad(format!(
                    "immich.album_ids: {a:?} isn't an album id (copy it from the album's address in Immich)"
                )));
            }
        }
        for (person, entity) in &i.person_map {
            if !is_immich_id(person) {
                return Err(bad(format!(
                    "immich.person_map: {person:?} isn't an Immich person id"
                )));
            }
            if homefellow_protocol::RowId::parse(entity).is_err() {
                return Err(bad(format!(
                    "immich.person_map: {entity:?} isn't the id of a person in Homefellow"
                )));
            }
        }
        Ok(())
    }

    /// The cache lets old pictures go on its own, so it's a folder of its own: never the data folder or one
    /// holding it, and never in or around the keys, the household's files or the backups.
    fn check_immich_cache_dir(&self) -> NodeResult<()> {
        let cache = resolved(&self.immich_cache_dir());
        let data = resolved(&self.data_dir);
        if data.starts_with(&cache) {
            return Err(bad(format!(
                "immich.cache_dir is {}, which holds the data folder; give the cache a folder of its own (the \
                 default is immich-cache in the data folder)",
                cache.display()
            )));
        }
        let store = self.store_path();
        for (what, dir) in [
            ("the hub's keys", self.keys_dir()),
            ("the household's files", store.with_extension("files")),
            ("the backups (backup.dir)", self.backup_dir()),
        ] {
            let dir = resolved(&dir);
            if dir.starts_with(&cache) || cache.starts_with(&dir) {
                return Err(bad(format!(
                    "immich.cache_dir is {}, which overlaps {what} at {}; give the cache a folder of its own",
                    cache.display(),
                    dir.display()
                )));
            }
        }
        Ok(())
    }

    fn check_calendars(&self) -> NodeResult<()> {
        let mut names = BTreeSet::new();
        for f in &self.calendars {
            let name = f.name.trim();
            if name.is_empty() || name.chars().count() > 64 {
                return Err(bad("each calendar's name is 1 to 64 characters"));
            }
            if !names.insert(name.to_lowercase()) {
                return Err(bad(format!("two calendars are called {name:?}")));
            }
            if !is_http_url(&f.url) {
                return Err(bad(format!(
                    "calendar {name:?}: url is the feed's http:// or https:// address (for webcal://, write \
                     https://)"
                )));
            }
            if !(60..=86_400).contains(&f.interval_secs) {
                return Err(bad(format!(
                    "calendar {name:?}: interval_secs is 60 to 86400"
                )));
            }
            if !(1..=730).contains(&f.horizon_days) {
                return Err(bad(format!("calendar {name:?}: horizon_days is 1 to 730")));
            }
            if f.past_days > 365 {
                return Err(bad(format!("calendar {name:?}: past_days is 0 to 365")));
            }
            if f.password_file.is_some() && f.username.as_deref().is_none_or(|u| u.is_empty()) {
                return Err(bad(format!(
                    "calendar {name:?}: a password_file needs a username"
                )));
            }
        }
        Ok(())
    }

    fn check_tokens(&self) -> NodeResult<()> {
        let mut names = BTreeSet::new();
        for t in &self.api_tokens {
            if !is_plain_name(&t.name) {
                return Err(bad(
                    "each API token's name is 1 to 64 letters, digits, spaces, dots, dashes or underscores",
                ));
            }
            if !names.insert(t.name.as_str()) {
                return Err(bad(format!("two API tokens are called {:?}", t.name)));
            }
            if !crate::api::is_token_hash(&t.hash) {
                return Err(bad(format!(
                    "API token {:?}: hash isn't one; make one with `homefellow-node api-token`",
                    t.name
                )));
            }
            if t.scopes.is_empty() {
                return Err(bad(format!(
                    "API token {:?}: scopes names what it may do, from {}",
                    t.name,
                    API_SCOPES.join(", ")
                )));
            }
            for s in &t.scopes {
                if !API_SCOPES.contains(&s.as_str()) {
                    return Err(bad(format!(
                        "API token {:?}: {s:?} isn't a scope; they are {}",
                        t.name,
                        API_SCOPES.join(", ")
                    )));
                }
            }
        }
        Ok(())
    }

    fn check_webhooks(&self) -> NodeResult<()> {
        let mut names = BTreeSet::new();
        for w in &self.webhooks {
            if !is_plain_name(&w.name) {
                return Err(bad(
                    "each webhook's name is 1 to 64 letters, digits, spaces, dots, dashes or underscores",
                ));
            }
            if !names.insert(w.name.as_str()) {
                return Err(bad(format!("two webhooks are called {:?}", w.name)));
            }
            if !is_http_url(&w.url) {
                return Err(bad(format!(
                    "webhook {:?}: url is an http:// or https:// address",
                    w.name
                )));
            }
            if w.events.is_empty() {
                return Err(bad(format!(
                    "webhook {:?}: events names what it's sent for, from {}",
                    w.name,
                    WEBHOOK_EVENTS.join(", ")
                )));
            }
            for e in &w.events {
                if !WEBHOOK_EVENTS.contains(&e.as_str()) {
                    return Err(bad(format!(
                        "webhook {:?}: {e:?} isn't an event; they are {}",
                        w.name,
                        WEBHOOK_EVENTS.join(", ")
                    )));
                }
            }
        }
        Ok(())
    }

    /// Where Immich's pictures are kept.
    pub fn immich_cache_dir(&self) -> PathBuf {
        self.immich
            .cache_dir
            .clone()
            .unwrap_or_else(|| self.data_dir.join("immich-cache"))
    }

    /// The household's database.
    pub fn store_path(&self) -> PathBuf {
        crate::member::store_path(&self.data_dir)
    }

    /// The folder of sealed keys.
    pub fn keys_dir(&self) -> PathBuf {
        crate::member::keys_dir(&self.data_dir)
    }

    /// Where snapshots go.
    pub fn backup_dir(&self) -> PathBuf {
        self.backup
            .dir
            .clone()
            .unwrap_or_else(|| self.data_dir.join("backups"))
    }

    /// The mailbox's database.
    pub fn mailbox_db(&self) -> PathBuf {
        self.mailbox
            .db_path
            .clone()
            .unwrap_or_else(|| self.data_dir.join("mailbox.db"))
    }

    /// Where the running hub writes its health for `homefellow-node status`.
    pub fn status_file(&self) -> PathBuf {
        self.data_dir.join("status.json")
    }

    /// Where `homefellow-node backup-now` asks the running hub for a backup.
    pub fn backup_request_file(&self) -> PathBuf {
        self.data_dir.join("backup-now.request")
    }

    /// Where files arriving side by side wait.
    pub fn temp_dir(&self) -> PathBuf {
        self.data_dir.join("tmp")
    }

    /// The vault's settings.
    pub fn vault(&self) -> crate::backup::VaultSettings {
        crate::backup::VaultSettings {
            dir: self.backup_dir(),
            retention: crate::backup::Retention {
                keep_last: self.backup.keep_last,
                keep_daily: self.backup.keep_daily,
                keep_weekly: self.backup.keep_weekly,
                keep_monthly: self.backup.keep_monthly,
            },
            post_hook: self.backup.post_hook.clone(),
        }
    }
}

/// Reads a secret from its own file: trimmed, at most 4 KiB, not empty. Never logged. A file others can read is
/// said as a warning (a credential or secret mount is better).
pub fn read_secret(path: &Path, what: &str) -> NodeResult<Zeroizing<String>> {
    use std::io::Read as _;
    let file = std::fs::File::open(path)
        .map_err(|e| bad(format!("{what}: can't read {}: {e}", path.display())))?;
    #[cfg(unix)]
    if let Ok(m) = file.metadata() {
        use std::os::unix::fs::PermissionsExt;
        if m.permissions().mode() & 0o077 != 0 {
            log_line!(
                "warn",
                "{what}: {} can be read by other users; make it readable only by the hub (chmod 600)",
                path.display()
            );
        }
    }
    let mut text = Zeroizing::new(String::new());
    file.take(MAX_SECRET_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| bad(format!("{what}: can't read {}: {e}", path.display())))?;
    if text.len() as u64 > MAX_SECRET_BYTES {
        return Err(bad(format!(
            "{what}: {} is longer than a secret",
            path.display()
        )));
    }
    let trimmed = Zeroizing::new(text.trim().to_owned());
    if trimmed.is_empty() {
        return Err(bad(format!("{what}: {} is empty", path.display())));
    }
    Ok(trimmed)
}

fn is_http_url(u: &str) -> bool {
    let rest = u
        .strip_prefix("http://")
        .or_else(|| u.strip_prefix("https://"));
    rest.is_some_and(|r| {
        !r.is_empty()
            && !r.starts_with('/')
            && !u.chars().any(|c| c.is_whitespace() || c.is_control())
    })
}

/// An Immich id: a UUID, or anything of the same letters.
fn is_immich_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn is_plain_name(s: &str) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= 64
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_'))
}

/// Reads a `host:port` to listen on.
pub fn parse_bind(what: &str, text: &str) -> NodeResult<SocketAddr> {
    text.parse().map_err(|_| {
        bad(format!(
            "{what} is an address and port, such as 127.0.0.1:7420"
        ))
    })
}

fn absolute(base: &Path, p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base.join(p)
    }
}

/// A path as it lands on the disk, to compare one folder with another: `.` and `..` worked out, and the links
/// along the part of it that's there already followed (the rest, not made yet, as written).
fn resolved(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut lexical = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !lexical.pop() {
                    lexical.push(c);
                }
            }
            other => lexical.push(other),
        }
    }
    let mut existing = lexical.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(existing) {
            let mut out = real;
            out.extend(rest.iter().rev());
            return out;
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                existing = parent;
            }
            _ => return lexical,
        }
    }
}

/// A string written as a TOML basic string (JSON's escapes are TOML's).
fn quoted(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_owned())
}

/// Where `init` has the console and the mailbox listen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binds<'a> {
    /// The console's address.
    pub ops: &'a str,
    /// The mailbox's address (used once it's turned on).
    pub mailbox: &'a str,
}

impl Default for Binds<'_> {
    fn default() -> Self {
        Binds {
            ops: DEFAULT_OPS_BIND,
            mailbox: DEFAULT_MAILBOX_BIND,
        }
    }
}

/// The file `init` writes: every setting, with what it does.
pub fn template(data_dir: &Path, device_name: &str, token_hash: &str, binds: Binds<'_>) -> String {
    let data_dir = quoted(&data_dir.to_string_lossy());
    let device_name = quoted(device_name);
    let token_hash = quoted(token_hash);
    let mailbox_bind = quoted(binds.mailbox);
    let ops_bind = quoted(binds.ops);
    let ops_shown = binds.ops;
    format!(
        r#"# The Homefellow home hub (docs/home-node.md). Relative paths are relative to this file's folder.

# The household's database, its files, the sealed keys and the hub's status. Keep it on an encrypted disk.
data_dir = {data_dir}
# What the household sees this device called, in Settings, then Devices.
device_name = {device_name}
# How often it keeps in step, in seconds. It backs off while the mailbox can't be reached.
sync_interval_secs = 60

[backup]
enabled = true
# Where snapshots go (default: backups in the data folder). Point it at a NAS or a second disk.
# dir = "/mnt/nas/homefellow-backups"
interval_hours = 24
# Retention: the newest few, then the newest of each day, week and month.
keep_last = 3
keep_daily = 7
keep_weekly = 4
keep_monthly = 6
# Run after each snapshot, with HOMEFELLOW_BACKUP_SNAPSHOT and HOMEFELLOW_BACKUP_DIR set. No shell is used;
# write ["sh", "-c", "..."] for one. Everything in a snapshot is sealed to the household's recovery code.
# post_hook = ["rclone", "copy", "/var/lib/homefellow/backups", "nas:homefellow"]

[mailbox]
# The blind mailbox in this same process, for a household started on it (docs/home-node.md).
enabled = false
bind = {mailbox_bind}
# db_path = "mailbox.db"
# Left out: keep everything until every device has it. Set to keep at most this many milliseconds.
# limit_ms = 2592000000
# max_household_bytes = 2147483648
# The most households it holds: the family's own. Starting another on it is refused.
max_households = 1

[ops]
# The local console: http://{ops_shown}/ (the token `init` printed is its password).
enabled = true
bind = {ops_bind}
token_hash = {token_hash}

[api]
# The hub's API: sealed photos for family screens, the REST API and the MCP server (docs/home-node.md).
enabled = false
bind = "127.0.0.1:7422"

[tunnel]
# Phones away from home reach the hub's photos and Ask over iroh: no port forwarding, no VPN. The hub's address
# (iroh://...) is in `homefellow-node status` and the console. Only signed, sealed household requests go this way.
enabled = false
# relay_urls = []           # empty: Homefellow's relay; ["none"]: direct addresses only
# bind = "0.0.0.0:7423"     # default: any free UDP port
# max_concurrent = 16

[ask]
# Ask on the hub: phones leave a question and pick up the answer later, from the household's own model.
enabled = false
# Plain http:// only on the home network (this computer, the LAN, Tailscale, a .local name); https:// elsewhere.
endpoint = "http://127.0.0.1:8080/v1"
# model = "qwen3-30b-a3b"
# api_key_file = "/run/secrets/ask_api_key"
# max_steps = 8
# timeout_secs = 300
# job_ttl_secs = 3600
# max_jobs = 64
# workers = 1

[writes]
# What the hub may write into the household. All off until you turn them on.
calendars = false
lists = false
todos = false

[immich]
# Photos from Immich for family screens and holiday cards. The API key never leaves the hub.
enabled = false
# base_url = "http://immich:2283"
# api_key_file = "/run/secrets/immich_api_key"
# album_ids = []            # empty: every album shared with the key's user
# refresh_interval_secs = 900
# cache_max_bytes = 536870912
# allow_library_search = false  # true: phones' photo search reaches the whole library, not just these albums
# [immich.person_map]       # Immich person id = the person's id in Home (the console lists both)

# A calendar feed the hub reads into the household (needs [writes] calendars = true). One block per feed.
# [[calendars]]
# name = "School"
# url = "https://school.example/calendar.ics"
# kind = "ics"              # or "caldav"
# interval_secs = 900
# horizon_days = 90
# past_days = 7

# A token for the REST API or the MCP server: make one with `homefellow-node api-token --name ... --scopes ...`.
# [[api_tokens]]
# name = "home-assistant"
# hash = "sha256:..."
# scopes = ["read:today", "read:todos", "write:lists"]

# A webhook: signed JSON sent when something happens.
# [[webhooks]]
# name = "home-assistant"
# url = "http://homeassistant.local:8123/api/webhook/homefellow"
# secret_file = "/etc/homefellow/webhook.secret"
# events = ["list.item_added", "todo.completed"]
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_file_takes_every_default() {
        let c = NodeConfig::parse("data_dir = \"/srv/riveras\"\n", Path::new("/etc/x")).unwrap();
        assert_eq!(c.data_dir, PathBuf::from("/srv/riveras"));
        assert_eq!(c.device_name, "Home hub");
        assert_eq!(c.sync_interval_secs, 60);
        assert_eq!(c.backup, BackupConfig::default());
        assert_eq!(c.mailbox, MailboxConfig::default());
        assert_eq!(c.ops.bind, "127.0.0.1:7420");
        assert!(c.ops.enabled);
        assert_eq!(c.ops.token_hash, None);
        assert_eq!(c.backup_dir(), PathBuf::from("/srv/riveras/backups"));
        assert_eq!(c.mailbox_db(), PathBuf::from("/srv/riveras/mailbox.db"));
        assert_eq!(
            c.store_path(),
            PathBuf::from("/srv/riveras/household.sqlite")
        );
        assert_eq!(c.keys_dir(), PathBuf::from("/srv/riveras/keys"));
        assert_eq!(c.mailbox.limit_ms, None, "self-hosted keeps everything");
        assert_eq!(c.tunnel, TunnelConfig::default());
        assert!(!c.tunnel.enabled);
        assert_eq!(c.tunnel.max_concurrent, 16);
        assert_eq!(c.ask, AskConfig::default());
        assert!(!c.ask.enabled);
        assert_eq!(
            (c.ask.max_steps, c.ask.job_ttl_secs, c.ask.max_jobs),
            (8, 3600, 64)
        );
    }

    #[test]
    fn the_tunnel_and_ask_read_every_key() {
        let text = r#"
            data_dir = "data"
            [tunnel]
            enabled = true
            relay_urls = ["https://relay.example"]
            bind = "0.0.0.0:7423"
            max_concurrent = 4
            [ask]
            enabled = true
            endpoint = "http://192.168.1.30:8080/v1"
            model = "riveras-test-model"
            api_key_file = "ask.key"
            max_steps = 4
            timeout_secs = 60
            job_ttl_secs = 600
            max_jobs = 8
            workers = 2
        "#;
        let c = NodeConfig::parse(text, Path::new("/etc/hf")).unwrap();
        assert_eq!(c.tunnel.relay_urls, vec!["https://relay.example"]);
        assert_eq!(c.tunnel.bind.as_deref(), Some("0.0.0.0:7423"));
        assert_eq!(c.tunnel.max_concurrent, 4);
        assert_eq!(c.ask.api_key_file, Some(PathBuf::from("/etc/hf/ask.key")));
        assert_eq!(c.ask.model, "riveras-test-model");
        assert_eq!((c.ask.max_steps, c.ask.workers), (4, 2));
        let direct = NodeConfig::parse(
            "data_dir = \"d\"\n[tunnel]\nenabled = true\nrelay_urls = [\"none\"]\n",
            Path::new("/"),
        )
        .unwrap();
        assert_eq!(direct.tunnel.relay_urls, vec!["none"]);
    }

    #[test]
    fn relative_paths_are_from_the_files_folder_and_every_key_reads() {
        let text = r#"
            data_dir = "data"
            device_name = "The Riveras' hub"
            sync_interval_secs = 30
            [backup]
            enabled = false
            dir = "../vault"
            interval_hours = 6
            keep_last = 2
            keep_daily = 1
            keep_weekly = 0
            keep_monthly = 12
            post_hook = ["rclone", "copy", "/vault", "nas:hf"]
            [mailbox]
            enabled = true
            bind = "0.0.0.0:7421"
            db_path = "mb.db"
            limit_ms = 86400000
            max_household_bytes = 1000
            max_households = 2
            [ops]
            enabled = true
            bind = "192.0.2.10:7420"
        "#;
        let c = NodeConfig::parse(text, Path::new("/etc/hf")).unwrap();
        assert_eq!(c.data_dir, PathBuf::from("/etc/hf/data"));
        assert_eq!(c.backup_dir(), PathBuf::from("/etc/hf/../vault"));
        assert_eq!(c.mailbox_db(), PathBuf::from("/etc/hf/mb.db"));
        assert_eq!(c.backup.post_hook[0], "rclone");
        assert_eq!(c.mailbox.limit_ms, Some(86_400_000));
        assert_eq!(c.mailbox.max_household_bytes, Some(1000));
        assert_eq!(c.mailbox.max_households, 2);
        assert_eq!(
            MailboxConfig::default().max_households,
            1,
            "the family's own household, unless set"
        );
        assert_eq!(c.vault().retention.keep_monthly, 12);
        assert_eq!(c.device_name, "The Riveras' hub");
    }

    #[test]
    fn mistakes_are_refused_with_what_is_wrong() {
        for (text, says) in [
            ("", "data_dir"),
            (
                "data_dir = \"/d\"\nsync_intervall_secs = 5",
                "sync_intervall_secs",
            ),
            (
                "data_dir = \"/d\"\nsync_interval_secs = 0",
                "sync_interval_secs",
            ),
            ("data_dir = \"/d\"\ndevice_name = \"  \"", "device_name"),
            (
                "data_dir = \"/d\"\n[backup]\ninterval_hours = 0",
                "interval_hours",
            ),
            ("data_dir = \"/d\"\n[backup]\nkeep_last = 0", "keep_last"),
            (
                "data_dir = \"/d\"\n[backup]\npost_hook = \"rclone sync\"",
                "post_hook",
            ),
            (
                "data_dir = \"/d\"\n[backup]\npost_hook = [\"\"]",
                "post_hook",
            ),
            (
                "data_dir = \"/d\"\n[mailbox]\nenabled = true\nbind = \"nowhere\"",
                "mailbox.bind",
            ),
            ("data_dir = \"/d\"\n[mailbox]\nlimit_ms = -1", "limit_ms"),
            (
                "data_dir = \"/d\"\n[mailbox]\nmax_households = 0",
                "max_households",
            ),
            ("data_dir = \"/d\"\n[ops]\nbind = \"localhost\"", "ops.bind"),
            (
                "data_dir = \"/d\"\n[ops]\ntoken_hash = \"hunter2\"",
                "token_hash",
            ),
            (
                "data_dir = \"/d\"\n[tunnel]\nenabled = true\nbind = \"anywhere\"",
                "tunnel.bind",
            ),
            (
                "data_dir = \"/d\"\n[tunnel]\nenabled = true\nmax_concurrent = 0",
                "max_concurrent",
            ),
            (
                "data_dir = \"/d\"\n[tunnel]\nenabled = true\nrelay_urls = [\"http://relay.example\"]",
                "relay_urls",
            ),
            (
                "data_dir = \"/d\"\n[tunnel]\nenabled = true\nrelay_urls = [\"none\", \"https://relay.example\"]",
                "relay_urls",
            ),
            (
                "data_dir = \"/d\"\n[ask]\nenabled = true\nendpoint = \"ftp://x\"\nmodel = \"m\"",
                "ask.endpoint",
            ),
            ("data_dir = \"/d\"\n[ask]\nenabled = true", "ask.model"),
            (
                "data_dir = \"/d\"\n[ask]\nenabled = true\nmodel = \"m\"\nmax_steps = 17",
                "max_steps",
            ),
            (
                "data_dir = \"/d\"\n[ask]\nenabled = true\nmodel = \"m\"\nmax_jobs = 0",
                "max_jobs",
            ),
            (
                "data_dir = \"/d\"\n[ask]\nenabled = true\nmodel = \"m\"\njob_ttl_secs = 5",
                "job_ttl_secs",
            ),
        ] {
            let err = NodeConfig::parse(text, Path::new("/")).unwrap_err();
            assert!(matches!(err, NodeError::Config(_)), "{text}: {err}");
            assert!(err.to_string().contains(says), "{text}: {err}");
        }
        // A mailbox that's off isn't checked for its address.
        NodeConfig::parse(
            "data_dir = \"/d\"\n[mailbox]\nbind = \"nowhere\"",
            Path::new("/"),
        )
        .unwrap();
    }

    #[test]
    fn the_template_reads_back_as_written() {
        let (_, hash) = crate::ops::new_token();
        let text = template(
            Path::new("/var/lib/home \"hub\""),
            "Riveras' hub",
            &hash,
            Binds::default(),
        );
        let c = NodeConfig::parse(&text, Path::new("/etc/homefellow")).unwrap();
        assert_eq!(c.data_dir, PathBuf::from("/var/lib/home \"hub\""));
        assert_eq!(c.device_name, "Riveras' hub");
        assert_eq!(c.ops.token_hash.as_deref(), Some(hash.as_str()));
        assert!(!c.mailbox.enabled);
        assert!(c.backup.enabled);
        assert_eq!(c.ops.bind, DEFAULT_OPS_BIND);
        let docker = template(
            Path::new("/data"),
            "Home hub",
            &hash,
            Binds {
                ops: "0.0.0.0:7420",
                mailbox: "0.0.0.0:7421",
            },
        );
        let c = NodeConfig::parse(&docker, Path::new("/data")).unwrap();
        assert_eq!(c.ops.bind, "0.0.0.0:7420");
        assert_eq!(c.mailbox.bind, "0.0.0.0:7421");
    }

    #[test]
    fn a_file_on_disk_names_itself_in_its_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("node.toml");
        std::fs::write(&path, "data_dir = \"data\"\n").unwrap();
        let c = NodeConfig::load(&path).unwrap();
        assert_eq!(c.data_dir, dir.path().join("data"));
        std::fs::write(&path, "data_dir = 3\n").unwrap();
        let err = NodeConfig::load(&path).unwrap_err().to_string();
        assert!(err.contains("node.toml"), "{err}");
        assert!(NodeConfig::load(&dir.path().join("none.toml")).is_err());
        assert_eq!(
            NodeConfig::path_from(Some("/x/node.toml")),
            PathBuf::from("/x/node.toml")
        );
    }

    #[test]
    fn asks_endpoint_is_plain_http_only_on_the_home_network() {
        let ask = |endpoint: &str| {
            NodeConfig::parse(
                &format!(
                    "data_dir = \"/d\"\n[ask]\nenabled = true\nmodel = \"m\"\nendpoint = {}",
                    quoted(endpoint)
                ),
                Path::new("/"),
            )
        };
        for fine in [
            "http://127.0.0.1:8080/v1",
            "http://localhost:11434/v1",
            "http://192.168.1.50:8080/v1",
            "http://10.0.0.7/v1",
            "http://100.64.0.7:8080/v1",
            "http://spark.local:8080/v1",
            "http://[::1]:8080/v1",
            "https://example.com/v1",
            "https://203.0.113.9/v1",
        ] {
            ask(fine).unwrap_or_else(|e| panic!("{fine}: {e}"));
        }
        for refused in [
            "http://example.com/v1",
            "http://203.0.113.9:8080/v1",
            "http://198.51.100.7/v1",
            "http://user@example.com/v1",
            "http://models.example.org.:80/v1",
        ] {
            let err = ask(refused).unwrap_err().to_string();
            assert!(
                err.contains("ask.endpoint") && err.contains("https://"),
                "{refused}: {err}"
            );
        }
        // Off, it isn't looked at.
        NodeConfig::parse(
            "data_dir = \"/d\"\n[ask]\nendpoint = \"http://example.com/v1\"",
            Path::new("/"),
        )
        .unwrap();
    }

    #[test]
    fn immichs_cache_is_a_folder_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("keys")).unwrap();
        let immich = |extra: &str| {
            NodeConfig::parse(
                &format!(
                    "data_dir = {}\n{extra}\n[immich]\nenabled = true\nbase_url = \"http://immich:2283\"\n\
                     api_key_file = \"immich.key\"\n",
                    quoted(&data.to_string_lossy())
                ),
                dir.path(),
            )
        };
        // The default, and a folder elsewhere, are fine.
        assert_eq!(
            immich("").unwrap().immich_cache_dir(),
            data.join("immich-cache")
        );
        immich("[backup]\ndir = \"vault\"").unwrap();
        let elsewhere = dir.path().join("cache");
        let ok = NodeConfig::parse(
            &format!(
                "data_dir = {}\n[immich]\nenabled = true\nbase_url = \"http://immich:2283\"\n\
                 api_key_file = \"immich.key\"\ncache_dir = {}\n",
                quoted(&data.to_string_lossy()),
                quoted(&elsewhere.to_string_lossy())
            ),
            dir.path(),
        );
        ok.unwrap();
        let with_cache = |c: &Path, backup: Option<&str>| {
            NodeConfig::parse(
                &format!(
                    "data_dir = {}\n{}[immich]\nenabled = true\nbase_url = \"http://immich:2283\"\n\
                     api_key_file = \"immich.key\"\ncache_dir = {}\n",
                    quoted(&data.to_string_lossy()),
                    backup.map_or(String::new(), |b| format!("[backup]\ndir = {}\n", quoted(b))),
                    quoted(&c.to_string_lossy())
                ),
                dir.path(),
            )
        };
        for (c, backup, says) in [
            (data.clone(), None, "holds the data folder"),
            (data.join("."), None, "holds the data folder"),
            (data.join("keys/../"), None, "holds the data folder"),
            (dir.path().to_path_buf(), None, "holds the data folder"),
            (PathBuf::from("/"), None, "holds the data folder"),
            (data.join("keys"), None, "the hub's keys"),
            (data.join("keys/immich"), None, "the hub's keys"),
            (data.join("household.files"), None, "the household's files"),
            (data.join("backups"), None, "backups"),
            (dir.path().join("vault/cache"), Some("vault"), "backups"),
            (dir.path().join("shared"), Some("shared/vault"), "backups"),
        ] {
            let err = with_cache(&c, backup).unwrap_err().to_string();
            assert!(
                err.contains("immich.cache_dir") && err.contains(says),
                "{}: {err}",
                c.display()
            );
        }
        // A link to the data folder is the data folder.
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(&data, &link).unwrap();
            let err = with_cache(&link, None).unwrap_err().to_string();
            assert!(err.contains("holds the data folder"), "{err}");
        }
        // Off, it isn't looked at.
        NodeConfig::parse(
            &format!(
                "data_dir = {}\n[immich]\ncache_dir = {}\n",
                quoted(&data.to_string_lossy()),
                quoted(&data.to_string_lossy())
            ),
            dir.path(),
        )
        .unwrap();
    }
}
