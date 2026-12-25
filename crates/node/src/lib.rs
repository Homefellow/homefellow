//! The Homefellow home hub (`homefellow-node`): an always-on computer that joins the household as one more
//! device — never a grown-up's — and does what phones can't do while they sleep.
//!
//! It is an ordinary member running `homefellow_core`: it joins with an invite for a device that isn't a
//! grown-up's (or side by side), keeps in step, answers other devices' copy requests and wanted files the moment
//! they're asked, and keeps a vault of backups. Optionally it hosts the blind mailbox in the same process, and it
//! serves a small local console. Nothing here is required: a household works the same with no hub at all.
//!
//! - [`keystore`][]: the device's keys at rest, sealed with a master key from a file (systemd credential, Docker
//!   secret).
//! - [`config`][]: `node.toml`.
//! - [`member`][]: opening the device, joining with an invite, and refusing a grown-up's admission.
//! - [`pairing`][]: joining side by side (`hfnear2:` codes).
//! - [`supervisor`][]: the loop that keeps in step, answers, heals and backs up, and the health it reports.
//! - [`backup`][]: the backup vault: sealed snapshots, a SHA-256 manifest, retention and restore.
//! - [`ops`][]: the local console and its JSON endpoints.
//! - `mailbox` (feature `embedded-mailbox`): the mailbox in process.
//! - [`http`][]: the small HTTP server the console and the API share, and the connectors' HTTP client.
//! - [`context`][]: what the API and connectors share — a read-only look at the household, its keys, and the way
//!   to hand the loop a write.
//! - [`hub_auth`][]: household devices' requests to the hub, signed with their device keys, and the hub's
//!   answers, sealed under the household key.
//! - [`connectors`][]: the Immich photo bridge and calendar feeds (`.ics` and CalDAV).
//! - [`api`][]: the hub's API — sealed photos, Ask's questions and answers, the scoped REST API and the MCP server.
//! - [`tunnel`][]: household devices away from home reaching the hub's photos and Ask over iroh.
//! - [`ask`][]: Ask on the hub — questions household devices leave, answered by the household's own model with
//!   Ask's lookups as its tools.
//! - [`webhooks`][]: signed JSON sent when something happens in the household.
//!
//! See `docs/home-node.md`.
#![forbid(unsafe_code)]

/// Writes one log line to standard error: `<level> <message>`. The journal (or Docker) adds the time.
macro_rules! log_line {
    ($level:literal, $($arg:tt)*) => {
        $crate::log::write($level, format_args!($($arg)*))
    };
}

pub mod api;
pub mod ask;
pub mod backup;
pub mod config;
pub mod connectors;
pub mod context;
pub mod http;
pub use homefellow_protocol::hub_auth;
pub mod keystore;
pub mod log;
#[cfg(feature = "embedded-mailbox")]
pub mod mailbox;
pub mod member;
pub mod ops;
pub mod pairing;
pub mod supervisor;
pub mod tunnel;
pub mod webhooks;

use std::fmt;
use std::path::PathBuf;

use homefellow_core::{KeyStoreError, SyncError};

/// This build's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Why the hub couldn't do something. Each says what to do about it.
#[derive(Debug)]
pub enum NodeError {
    /// `node.toml` is missing, unreadable or wrong.
    Config(String),
    /// A file or folder failed, with what was being done.
    Io {
        doing: String,
        error: std::io::Error,
    },
    /// The master key file is missing, unreadable or not a key.
    MasterKey(String),
    /// The keys kept at rest are from another mode or don't open with this master key.
    KeyFiles(String),
    /// The device's secure storage failed.
    Keys(KeyStoreError),
    /// The household's device refused or failed.
    Sync(SyncError),
    /// The device is (or would be) a grown-up's: the hub never runs as one.
    GrownUpsDevice,
    /// Another `homefellow-node` already has this data folder open.
    AlreadyRunning(PathBuf),
    /// The hub hasn't joined a household yet.
    NotJoined,
    /// The invite text isn't one.
    BadInvite,
    /// Joining side by side failed.
    Pairing(String),
    /// Writing, checking or restoring a backup failed.
    Backup(String),
}

impl NodeError {
    /// An I/O error with what was being done.
    pub fn io(doing: impl Into<String>, error: std::io::Error) -> NodeError {
        NodeError::Io {
            doing: doing.into(),
            error,
        }
    }
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeError::Config(m) => write!(f, "configuration: {m}"),
            NodeError::Io { doing, error } => write!(f, "{doing}: {error}"),
            NodeError::MasterKey(m) => write!(f, "master key: {m}"),
            NodeError::KeyFiles(m) => write!(f, "kept keys: {m}"),
            NodeError::Keys(e) => write!(f, "{e}"),
            NodeError::Sync(e) => write!(f, "{e}"),
            NodeError::GrownUpsDevice => f.write_str(
                "this was an invite for a grown-up's phone; the home hub only joins as a device that isn't a \
                 grown-up's. Remove it in Settings, then Devices, on a grown-up's phone, and invite it again as \
                 a child's device",
            ),
            NodeError::AlreadyRunning(p) => write!(
                f,
                "another homefellow-node is using {}; stop it first (or use its console)",
                p.display()
            ),
            NodeError::NotJoined => f.write_str(
                "not part of a household yet: run `homefellow-node join` or `homefellow-node join-near` first",
            ),
            NodeError::BadInvite => f.write_str("that isn't a Homefellow invite"),
            NodeError::Pairing(m) => write!(f, "side by side: {m}"),
            NodeError::Backup(m) => write!(f, "backup: {m}"),
        }
    }
}

impl std::error::Error for NodeError {}

impl From<SyncError> for NodeError {
    fn from(e: SyncError) -> Self {
        match e {
            SyncError::BadInvite => NodeError::BadInvite,
            e => NodeError::Sync(e),
        }
    }
}

impl From<KeyStoreError> for NodeError {
    fn from(e: KeyStoreError) -> Self {
        NodeError::Keys(e)
    }
}

impl From<homefellow_near::NearError> for NodeError {
    fn from(e: homefellow_near::NearError) -> Self {
        NodeError::Pairing(e.to_string())
    }
}

/// The result of the hub's operations.
pub type NodeResult<T> = Result<T, NodeError>;
