//! The mailbox server: `homefellow-mailbox <address to listen on> <database file> [configuration file]`.
//! Plain HTTP, for a private network. The configuration file is the `Config` as JSON (anything left out takes its
//! default), such as `{"grace_ms": 259200000, "limit_ms": null, "wake_relays": ["https://wake.example"]}`.

use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{
    Config, MailboxService, NoRing, RelayRinger, Ringer, SqliteStorage, SystemClock,
};

/// How often every household is looked at, a few at a time, besides when its devices make requests.
const ROUND_EVERY: Duration = Duration::from_secs(60);
/// How many households one round looks at.
const ROUND_HOUSEHOLDS: usize = 200;
/// How many wake rings may wait at once before more are let go.
const RINGS_WAITING: usize = 1024;

fn fail(message: String) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (address, database, config) = match args.as_slice() {
        [_, address, database] => (address, database, Config::default()),
        [_, address, database, config] => {
            let text = std::fs::read_to_string(config)
                .unwrap_or_else(|e| fail(format!("can't read {config}: {e}")));
            let (parsed, unknown) = Config::parse_json(&text)
                .unwrap_or_else(|e| fail(format!("{config} isn't a configuration: {e}")));
            if !unknown.is_empty() {
                eprintln!(
                    "warning: unknown mailbox config key(s) ignored: {}",
                    unknown.join(", ")
                );
            }
            (address, database, parsed)
        }
        _ => {
            eprintln!(
                "usage: homefellow-mailbox <address:port> <database file> [configuration file]"
            );
            std::process::exit(2);
        }
    };
    let storage = SqliteStorage::open(Path::new(database))
        .unwrap_or_else(|e| fail(format!("can't open {database}: {e}")));
    let listener = TcpListener::bind(address)
        .unwrap_or_else(|e| fail(format!("can't listen on {address}: {e}")));
    let ringer: Arc<dyn Ringer> = if config.wake_relays.is_empty() {
        Arc::new(NoRing)
    } else {
        Arc::new(
            RelayRinger::start(config.wake_relays.clone(), RINGS_WAITING)
                .unwrap_or_else(|e| fail(format!("can't start ringing: {e}"))),
        )
    };
    let service =
        Arc::new(MailboxService::new(storage, Arc::new(SystemClock), config).with_ringer(ringer));
    let tidier = service.clone();
    std::thread::Builder::new()
        .name("tidy".into())
        .spawn(move || loop {
            // A round that found more to do is followed by another at once.
            if tidier.tidy_round(ROUND_HOUSEHOLDS) == 0 {
                std::thread::sleep(ROUND_EVERY);
            }
        })
        .unwrap_or_else(|e| fail(format!("can't start tidying: {e}")));
    let server = Server::start(listener, service, Logging::On)
        .unwrap_or_else(|e| fail(format!("can't start: {e}")));
    eprintln!("mailbox listening on {}", server.addr());
    // Serve until the process is stopped.
    loop {
        std::thread::park();
    }
}
