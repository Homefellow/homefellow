//! The blind mailbox in the hub's own process (feature `embedded-mailbox`): `homefellow_mailbox`'s SQLite
//! storage and HTTP server, exactly as `homefellow-mailbox` runs them, with a tidying thread.
//!
//! It holds only sealed bundles and files it can't read, like the hosted one. Self-hosted, it keeps everything
//! until every device has it (`limit_ms` left out) rather than for at most 30 days, and holds only one household
//! (`max_households`) unless told otherwise: starting another is refused (`Full`). A household uses the mailbox
//! it was started on: this one serves households started with its address, and moving a household from the
//! hosted mailbox to this one isn't possible yet.

use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, SqliteStorage, SystemClock};

use crate::config::MailboxConfig;
use crate::{NodeError, NodeResult};

/// How often every household is looked at for tidying, besides when its devices make requests.
const ROUND_EVERY: Duration = Duration::from_secs(60);
/// How many households one round looks at.
const ROUND_HOUSEHOLDS: usize = 200;

/// The mailbox's limits for this hub: the mailbox's defaults, keeping everything unless `limit_ms` is set, and
/// holding at most `max_households` households (the family's own, by default), so nobody else who can reach it can
/// start households on it until the disk is full.
pub fn mailbox_config(c: &MailboxConfig) -> Config {
    let defaults = Config::default();
    Config {
        limit_ms: c.limit_ms,
        max_household_bytes: c
            .max_household_bytes
            .unwrap_or(defaults.max_household_bytes),
        max_households: c.max_households.max(1),
        ..defaults
    }
}

/// The mailbox running in this process. Stops when [`EmbeddedMailbox::stop`] is called or it's dropped.
pub struct EmbeddedMailbox {
    server: Option<Server>,
    stop: Arc<AtomicBool>,
    tidier: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for EmbeddedMailbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddedMailbox")
            .field("addr", &self.addr())
            .finish_non_exhaustive()
    }
}

impl EmbeddedMailbox {
    /// Opens the database at `db` and serves it on `bind`.
    pub fn start(bind: &str, db: &std::path::Path, config: Config) -> NodeResult<EmbeddedMailbox> {
        if let Some(dir) = db.parent().filter(|d| !d.as_os_str().is_empty()) {
            crate::keystore::make_private_dir(dir)?;
        }
        let storage = SqliteStorage::open(db).map_err(|e| {
            NodeError::Config(format!(
                "can't open the mailbox's database {}: {e}",
                db.display()
            ))
        })?;
        let listener = TcpListener::bind(bind)
            .map_err(|e| NodeError::io(format!("listening for the mailbox on {bind}"), e))?;
        let service = Arc::new(MailboxService::new(storage, Arc::new(SystemClock), config));
        let stop = Arc::new(AtomicBool::new(false));
        let tidier = {
            let (service, stop) = (service.clone(), stop.clone());
            std::thread::Builder::new()
                .name("mailbox tidy".into())
                .spawn(move || {
                    while !stop.load(Ordering::SeqCst) {
                        // A round that found more to do is followed by another at once.
                        if service.tidy_round(ROUND_HOUSEHOLDS) > 0 {
                            continue;
                        }
                        for _ in 0..ROUND_EVERY.as_secs() {
                            if stop.load(Ordering::SeqCst) {
                                return;
                            }
                            std::thread::sleep(Duration::from_secs(1));
                        }
                    }
                })
                .map_err(|e| NodeError::io("starting the mailbox's tidying", e))?
        };
        let server = Server::start(listener, service, Logging::On)
            .map_err(|e| NodeError::io("starting the mailbox", e))?;
        Ok(EmbeddedMailbox {
            server: Some(server),
            stop,
            tidier: Some(tidier),
        })
    }

    /// The mailbox `node.toml` describes.
    pub fn from_config(c: &crate::config::NodeConfig) -> NodeResult<EmbeddedMailbox> {
        EmbeddedMailbox::start(&c.mailbox.bind, &c.mailbox_db(), mailbox_config(&c.mailbox))
    }

    /// Where it listens.
    pub fn addr(&self) -> Option<SocketAddr> {
        self.server.as_ref().map(Server::addr)
    }

    /// Stops serving and tidying.
    pub fn stop(mut self) {
        self.shut_down();
    }

    fn shut_down(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(s) = self.server.take() {
            s.stop();
        }
        if let Some(t) = self.tidier.take() {
            let _ = t.join();
        }
    }
}

impl Drop for EmbeddedMailbox {
    fn drop(&mut self) {
        self.shut_down();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_hosted_keeps_everything_unless_told() {
        let c = mailbox_config(&MailboxConfig::default());
        assert_eq!(c.limit_ms, None);
        assert_eq!(c.max_household_bytes, Config::default().max_household_bytes);
        assert_eq!(c.max_households, 1, "the family's own household only");
        let c = mailbox_config(&MailboxConfig {
            limit_ms: Some(1000),
            max_household_bytes: Some(5),
            max_households: 3,
            ..MailboxConfig::default()
        });
        assert_eq!(c.limit_ms, Some(1000));
        assert_eq!(c.max_household_bytes, 5);
        assert_eq!(c.max_households, 3);
    }

    #[test]
    fn it_serves_and_stops() {
        let dir = tempfile::tempdir().unwrap();
        let m = EmbeddedMailbox::start(
            "127.0.0.1:0",
            &dir.path().join("mb/mailbox.db"),
            mailbox_config(&MailboxConfig::default()),
        )
        .unwrap();
        let addr = m.addr().unwrap();
        assert!(std::net::TcpStream::connect(addr).is_ok());
        assert!(format!("{m:?}").contains("addr"));
        m.stop();
        assert!(dir.path().join("mb/mailbox.db").exists());
    }
}
