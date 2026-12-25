//! The mailbox (formats sections 9 to 11 and 14 to 18): it holds sealed bundles and files it can't read until
//! every device has them, keeps each household's member list, takes membership changes one at a time, hands back
//! what a device hasn't seen, holds copies of the household on their way, and rings wake addresses.
//!
//! The rules are written once ([`rules`]), over a small storage trait ([`Storage`], [`Tx`]), with two storages
//! here: [`MemoryStorage`] for tests and [`SqliteStorage`] for a real server. [`MailboxService`] implements the
//! protocol crate's `Mailbox` trait in process; [`http`] serves the same service over plain HTTP; [`wire`] is how
//! a request is read and answered over HTTP, shared with the Cloudflare Worker (`cloudflare/`), which runs the
//! same rules over a Durable Object's storage.
//!
//! The default `server` feature enables HTTP and `sqlite`. The WASI browser uses just `sqlite`.
//! Without either, the rules, wire and memory storage also build for workers.
#![forbid(unsafe_code)]

#[cfg(feature = "server")]
pub mod http;
mod memory;
pub mod rules;
mod service;
#[cfg(feature = "sqlite")]
mod sqlite;
mod storage;
pub mod wire;
#[cfg(feature = "server")]
pub(crate) mod ws;

use std::sync::atomic::{AtomicI64, Ordering};

use homefellow_protocol::mailbox::{
    QueueSettings, Request as _, COPY_TTL_MS, DEFAULT_GRACE_MS, DEFAULT_LIMIT_MS,
    DEFAULT_MAX_COPY_AT_MAILBOX, MAX_REQUEST_SKEW_MS, MAX_WAKE_ADDRESS,
};
use homefellow_protocol::{Moment, MAX_BUNDLE_BYTES};

pub use memory::MemoryStorage;
#[cfg(feature = "server")]
pub use service::RelayRinger;
pub use service::{rate_step, MailboxService, NoRing, RateWindow, Ringer, IN_PROCESS_SOURCE};
#[cfg(feature = "sqlite")]
pub use sqlite::SqliteStorage;
pub use storage::{
    CopyKind, FileMeta, HouseholdState, ItemHead, NonceState, Page, QueueState, RecoveryState,
    Storage, StorageError, StoreResult, StoredBundle, StoredCopy, StoredInvite, StoredItem, Tx,
    Want,
};

/// The mailbox's limits. Every one has a sensible default. Written as JSON, any field left out takes its
/// default, so a deployment names only what it changes. Unknown fields are ignored (and reported by
/// [`Config::parse_json`]) so rolling back a Worker or server binary never breaks on newer config keys.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Config {
    /// The largest bundle, as written out. Never above the protocol's 256 KB.
    pub max_bundle_bytes: u64,
    /// The largest sealed file.
    pub max_file_bytes: u64,
    /// The most a household may store, bundles and files together.
    pub max_household_bytes: u64,
    /// How far a request's time may be from the mailbox's clock, either way. Never above the protocol's five
    /// minutes, which `RequestAuth::verify` enforces in any case.
    pub request_skew_ms: i64,
    /// How many request nonces are remembered per device within the window. Past that, the device's requests
    /// are refused as too many until older ones leave the window.
    pub nonces_per_device: usize,
    /// The largest sealed welcome package an invite may leave.
    pub max_welcome_bytes: u64,
    /// How many invites a household may have waiting at once.
    pub max_waiting_invites: usize,
    /// How many devices may belong to one household at once.
    pub max_devices: usize,
    /// How many devices may ever have joined one household, removed ones included, so its member list stays
    /// bounded.
    pub max_devices_ever: usize,
    /// How many households this mailbox may hold.
    pub max_households: u64,
    /// How many households one source may start per window.
    pub starts_per_window: u32,
    /// The window for starting households.
    pub start_window_ms: i64,
    /// How many joins one source may attempt per window.
    pub joins_per_window: u32,
    /// The window for joining households.
    pub join_window_ms: i64,
    /// How many `SetRecovery` updates one household may make per `mutation_window_ms`.
    pub recovery_sets_per_window: u32,
    /// How many `SetWake` updates one device may make per `mutation_window_ms`.
    pub wake_sets_per_window: u32,
    /// How many `LeaveInvite` or `CancelInvite` mutations one household may make per `mutation_window_ms`.
    pub invite_ops_per_window: u32,
    /// The window for per-household/per-device zero-storage-growth mutation limits.
    pub mutation_window_ms: i64,
    /// How many `/v1/watch` WebSocket upgrades one device may open per `watch_window_ms`.
    pub watch_upgrades_per_window: u32,
    /// The window for `/v1/watch` upgrade limits.
    pub watch_window_ms: i64,
    /// How many HTTP connections are served at once; more are closed at once.
    pub http_max_connections: usize,
    /// How long one read from or write to a connection may wait.
    pub http_io_timeout_ms: u64,
    /// How long a connection may take to send its whole request.
    pub http_request_ms: u64,
    /// The longest notification address.
    pub max_wake_bytes: usize,
    /// The most items one collect returns.
    pub collect_max_items: usize,
    /// Roughly the most bytes one collect returns (at least one item is always returned).
    pub collect_max_bytes: u64,
    /// How many recovery lookups or uses one source may make per window.
    pub recovery_attempts_per_window: u32,
    /// The rate limit's window.
    pub recovery_window_ms: i64,
    /// How many sources each rate limit (recovery, starting) tracks at once; beyond that, new sources are
    /// refused until some expire.
    pub recovery_sources: usize,
    /// How long a bundle or file is kept after every device that belongs has stored it (formats section 14).
    pub grace_ms: i64,
    /// How long after it was received a bundle or file is kept at most; `null`: keep everything.
    pub limit_ms: Option<i64>,
    /// How many bundles, and how many files, one step of tidying looks at.
    pub tidy_batch: usize,
    /// How long after one step of tidying a request runs the next (an alarm or a server round may come sooner).
    pub tidy_every_ms: i64,
    /// The most a copy at the mailbox may be (formats section 15).
    pub max_copy_bytes: u64,
    /// The most parts a copy at the mailbox may come in.
    pub max_copy_parts: u32,
    /// How many copies may wait at a household at once: invites' copies and answers, whole or coming.
    pub max_waiting_copies: usize,
    /// How long a request for a copy, and a note that a file is wanted, stands.
    pub want_ttl_ms: i64,
    /// How many files may be wanted at once in a household.
    pub max_wanted_files: usize,
    /// The wake relays whose addresses this mailbox keeps and rings, as origins (`https://wake.example`). Empty:
    /// no waking, and every wake address is refused.
    pub wake_relays: Vec<String>,
    /// Minimum `Homefellow-Protocol` header version accepted (`None`: accept any). Requests with a lower
    /// version are refused with `upgrade_required` (HTTP 426).
    pub min_protocol: Option<u32>,
    /// When `true`, every request is refused with `maintenance` (HTTP 503) before reading bodies or touching
    /// storage.
    pub maintenance: bool,
    /// Optional `Retry-After` duration (in seconds) sent with `maintenance` (HTTP 503) responses.
    pub maintenance_retry_after_secs: Option<u64>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_bundle_bytes: MAX_BUNDLE_BYTES as u64,
            max_file_bytes: 16 * 1024 * 1024,
            max_household_bytes: 2 * 1024 * 1024 * 1024,
            request_skew_ms: MAX_REQUEST_SKEW_MS,
            nonces_per_device: 4096,
            max_welcome_bytes: MAX_BUNDLE_BYTES as u64,
            max_waiting_invites: 16,
            max_devices: 32,
            max_devices_ever: 1024,
            max_households: 10_000,
            starts_per_window: 10,
            start_window_ms: 3_600_000,
            joins_per_window: 30,
            join_window_ms: 3_600_000,
            recovery_sets_per_window: 30,
            wake_sets_per_window: 30,
            invite_ops_per_window: 60,
            mutation_window_ms: 3_600_000,
            watch_upgrades_per_window: 30,
            watch_window_ms: 300_000,
            http_max_connections: 64,
            http_io_timeout_ms: 10_000,
            http_request_ms: 30_000,
            max_wake_bytes: MAX_WAKE_ADDRESS,
            collect_max_items: 500,
            collect_max_bytes: 4 * 1024 * 1024,
            recovery_attempts_per_window: 10,
            recovery_window_ms: 60_000,
            recovery_sources: 10_000,
            grace_ms: DEFAULT_GRACE_MS,
            limit_ms: Some(DEFAULT_LIMIT_MS),
            tidy_batch: 64,
            tidy_every_ms: 10 * 60 * 1000,
            max_copy_bytes: DEFAULT_MAX_COPY_AT_MAILBOX,
            max_copy_parts: 4096,
            max_waiting_copies: 8,
            want_ttl_ms: COPY_TTL_MS,
            max_wanted_files: 256,
            wake_relays: Vec::new(),
            min_protocol: None,
            maintenance: false,
            maintenance_retry_after_secs: None,
        }
    }
}

impl Config {
    /// Parses a JSON configuration while tolerating unknown keys (so rolling back across a config addition
    /// keeps serving) and returning any unknown top-level key names sorted so the caller can warn on typos.
    pub fn parse_json(text: &str) -> Result<(Config, Vec<String>), serde_json::Error> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        let mut unknown = Vec::new();
        if let Some(map) = value.as_object() {
            if let Ok(serde_json::Value::Object(known)) = serde_json::to_value(Config::default()) {
                for key in map.keys() {
                    if !known.contains_key(key) {
                        unknown.push(key.clone());
                    }
                }
                unknown.sort();
            }
        }
        let config: Config = serde_json::from_value(value)?;
        Ok((config, unknown))
    }

    /// Evaluates operator-controlled request gates (`maintenance`, `min_protocol`) before reading bodies or
    /// waking storage.
    pub fn check_gate(
        &self,
        protocol_header: Option<&str>,
    ) -> Result<(), homefellow_protocol::MailboxError> {
        if self.maintenance {
            return Err(homefellow_protocol::MailboxError::Maintenance {
                retry_after_secs: self.maintenance_retry_after_secs,
                message: "mailbox unavailable for maintenance".into(),
            });
        }
        if let Some(min) = self.min_protocol {
            let client_version = protocol_header
                .and_then(|v| v.trim().parse::<u32>().ok())
                .unwrap_or(1);
            if client_version < min {
                return Err(homefellow_protocol::MailboxError::UpgradeRequired {
                    min_version: None,
                    message: "this app needs an update to talk to this mailbox".into(),
                });
            }
        }
        Ok(())
    }
    /// The bundle limit actually applied: the configured one, capped by the protocol's.
    pub fn bundle_limit(&self) -> u64 {
        self.max_bundle_bytes.min(MAX_BUNDLE_BYTES as u64)
    }
    /// The request window actually applied: the configured one, capped by the protocol's.
    pub fn skew_limit(&self) -> i64 {
        self.request_skew_ms.clamp(0, MAX_REQUEST_SKEW_MS)
    }
    /// The largest request body any path takes: a file's, base64 and all. Each path's own limit is
    /// [`wire::body_limit`].
    pub fn max_body_bytes(&self) -> u64 {
        wire::body_limit(homefellow_protocol::mailbox::PutFile::PATH, self)
    }
    /// The recovery attempts allowed per window, and the window.
    pub fn recovery_rate(&self) -> (u32, i64) {
        (self.recovery_attempts_per_window, self.recovery_window_ms)
    }
    /// How long bundles and files are kept: the grace period and the limit, as the protocol crate decides by them.
    pub fn queue(&self) -> QueueSettings {
        QueueSettings {
            grace_ms: self.grace_ms.max(0),
            limit_ms: self.limit_ms.map(|l| l.max(0)),
        }
    }
    /// The household starts allowed per window, and the window.
    pub fn start_rate(&self) -> (u32, i64) {
        (self.starts_per_window, self.start_window_ms)
    }
    /// The join attempts allowed per window, and the window.
    pub fn join_rate(&self) -> (u32, i64) {
        (self.joins_per_window, self.join_window_ms)
    }
    /// The `SetRecovery` updates allowed per household per window, and the window.
    pub fn recovery_set_rate(&self) -> (u32, i64) {
        (self.recovery_sets_per_window, self.mutation_window_ms)
    }
    /// The `SetWake` updates allowed per device per window, and the window.
    pub fn wake_set_rate(&self) -> (u32, i64) {
        (self.wake_sets_per_window, self.mutation_window_ms)
    }
    /// The invite create/cancel mutations allowed per household per window, and the window.
    pub fn invite_op_rate(&self) -> (u32, i64) {
        (self.invite_ops_per_window, self.mutation_window_ms)
    }
    /// The `/v1/watch` WebSocket upgrades allowed per device per window, and the window.
    pub fn watch_upgrade_rate(&self) -> (u32, i64) {
        (self.watch_upgrades_per_window, self.watch_window_ms)
    }
}

/// Where the mailbox reads "now" from, so tests can control time.
pub trait WallClock: Send + Sync {
    /// The current time.
    fn now(&self) -> Moment;
}

/// The system clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl WallClock for SystemClock {
    fn now(&self) -> Moment {
        Moment::now()
    }
}

/// A clock that reads whatever it was last set to, for tests.
#[derive(Debug)]
pub struct ManualClock(AtomicI64);

impl ManualClock {
    /// A clock reading `at`.
    pub fn new(at: Moment) -> Self {
        ManualClock(AtomicI64::new(at.as_millis()))
    }
    /// Sets the time.
    pub fn set(&self, at: Moment) {
        self.0.store(at.as_millis(), Ordering::SeqCst);
    }
    /// Moves the time on by `ms` (or back, if negative), staying within the moments the protocol allows.
    pub fn advance(&self, ms: i64) {
        let next = self.now().plus_millis(ms).unwrap_or_else(|_| self.now());
        self.set(next);
    }
}

impl WallClock for ManualClock {
    fn now(&self) -> Moment {
        // Only ever set from a Moment, so it is always a valid one.
        Moment::from_millis(self.0.load(Ordering::SeqCst)).unwrap_or_else(|_| Moment::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use homefellow_protocol::MailboxError;

    #[test]
    fn config_parse_json_tolerates_and_reports_unknown_keys() {
        let (cfg, unknown) = Config::parse_json(
            r#"{"max_devices": 16, "future_knob": true, "another_flag": 42, "maintenance": true, "maintenance_retry_after_secs": 120, "min_protocol": 2}"#,
        )
        .unwrap();
        assert_eq!(cfg.max_devices, 16);
        assert!(cfg.maintenance);
        assert_eq!(cfg.maintenance_retry_after_secs, Some(120));
        assert_eq!(cfg.min_protocol, Some(2));
        assert_eq!(unknown, vec!["another_flag", "future_knob"]);
    }

    #[test]
    fn config_check_gate_enforces_maintenance_and_min_protocol() {
        let default = Config::default();
        assert_eq!(default.check_gate(None), Ok(()));
        assert_eq!(default.check_gate(Some("1")), Ok(()));

        let maint = Config {
            maintenance: true,
            maintenance_retry_after_secs: Some(90),
            ..Config::default()
        };
        assert_eq!(
            maint.check_gate(Some("1")),
            Err(MailboxError::Maintenance {
                retry_after_secs: Some(90),
                message: "mailbox unavailable for maintenance".into(),
            })
        );

        let min2 = Config {
            min_protocol: Some(2),
            ..Config::default()
        };
        assert!(matches!(
            min2.check_gate(Some("1")),
            Err(MailboxError::UpgradeRequired { .. })
        ));
        assert!(matches!(
            min2.check_gate(None),
            Err(MailboxError::UpgradeRequired { .. })
        ));
        assert_eq!(min2.check_gate(Some("2")), Ok(()));
    }
}
