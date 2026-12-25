//! The Keychain wrapper the app really uses (`KeychainStore` over the foreign `Keychain`), with a Keychain that
//! is locked or refuses: ported from the independent review's K1, K2 and K4.

mod common;
#[path = "common/exchange.rs"]
mod exchange;
use common::go;
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use homefellow_core::{KeyItem, KeyStore, KeyStoreError};
use homefellow_ffi::{Keychain, KeychainError, KeychainStore, Session};
use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
use serde_json::json;

/// A Keychain as Swift supplies it, with switches: locked (every call errSecInteractionNotAllowed) and failing puts.
#[derive(Default)]
struct FakeKeychain {
    items: Mutex<HashMap<String, Vec<u8>>>,
    locked: AtomicBool,
    fail_puts: AtomicBool,
    following: Mutex<std::collections::HashSet<String>>,
}

const LOCKED: i64 = -25308;

impl Keychain for FakeKeychain {
    fn get(&self, name: String) -> Result<Option<Vec<u8>>, KeychainError> {
        if self.locked.load(Ordering::SeqCst) {
            return Err(KeychainError::Failed { status: LOCKED });
        }
        Ok(self.items.lock().unwrap().get(&name).cloned())
    }
    fn put(&self, name: String, bytes: Vec<u8>) -> Result<(), KeychainError> {
        if self.locked.load(Ordering::SeqCst) || self.fail_puts.load(Ordering::SeqCst) {
            return Err(KeychainError::Failed { status: LOCKED });
        }
        self.items.lock().unwrap().insert(name, bytes);
        Ok(())
    }
    fn delete(&self, name: String) -> Result<(), KeychainError> {
        if self.locked.load(Ordering::SeqCst) {
            return Err(KeychainError::Failed { status: LOCKED });
        }
        self.items.lock().unwrap().remove(&name);
        self.following.lock().unwrap().remove(&name);
        Ok(())
    }
    fn put_following(&self, name: String, bytes: Vec<u8>) -> Result<(), KeychainError> {
        // As the app's Keychain: only the recovery key may follow the person.
        assert_eq!(
            name, "recovery_key",
            "only the recovery key follows the person"
        );
        self.put(name.clone(), bytes)?;
        self.following.lock().unwrap().insert(name);
        Ok(())
    }
    fn follows(&self, name: String) -> Result<bool, KeychainError> {
        Ok(self.following.lock().unwrap().contains(&name))
    }
}

fn mailbox() -> (Server, String) {
    let service = Arc::new(MailboxService::new(
        MemoryStorage::new(),
        Arc::new(SystemClock),
        Config::default(),
    ));
    let server = Server::start(
        TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        Logging::Off,
    )
    .unwrap();
    let url = format!("http://{}", server.addr());
    (server, url)
}

fn open(folder: &Path, kc: &Arc<FakeKeychain>) -> Result<Session, homefellow_ffi::Failure> {
    Session::open_with(folder, Box::new(KeychainStore(kc.clone())), None)
}

#[test]
fn the_wrapper_reads_back_what_it_keeps_and_refuses_an_oversized_item() {
    let kc = Arc::new(FakeKeychain::default());
    let mut store = KeychainStore(kc.clone());
    store.put(KeyItem::Identity, b"abc").unwrap();
    assert_eq!(
        store.get(KeyItem::Identity).unwrap().unwrap().as_slice(),
        b"abc"
    );
    assert_eq!(
        kc.items.lock().unwrap().get("identity").map(Vec::len),
        Some(3),
        "named by KeyItem::name"
    );
    kc.items
        .lock()
        .unwrap()
        .insert("identity".into(), vec![0u8; 70_000]);
    assert_eq!(
        store.get(KeyItem::Identity).map(|o| o.map(|b| b.len())),
        Err(KeyStoreError::Damaged(KeyItem::Identity))
    );
    store.delete(KeyItem::Identity).unwrap();
    store.delete(KeyItem::Identity).unwrap();
    assert!(store.get(KeyItem::Identity).unwrap().is_none());
    kc.locked.store(true, Ordering::SeqCst);
    assert_eq!(
        store.get(KeyItem::Identity).map(|o| o.is_some()),
        Err(KeyStoreError::Platform(LOCKED))
    );
}

#[test]
fn a_locked_keychain_is_a_typed_failure_never_a_lost_household() {
    let (_server, url) = mailbox();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("sam");
    let kc = Arc::new(FakeKeychain::default());
    let mut sam = open(&folder, &kc).unwrap();
    let r = go(
        &mut sam,
        json!({"do": "start", "mailbox": url, "household": "The Riveras", "name": "Sam"}),
    );
    assert_eq!(r["ok"], true, "{r}");
    drop(sam);
    // Opened before the phone's first unlock: a typed failure, and nothing is taken for "needs an invite".
    kc.locked.store(true, Ordering::SeqCst);
    match open(&folder, &kc) {
        Err(f) => assert_eq!(f.code.as_str(), "keys"),
        Ok(mut s) => {
            let st = go(&mut s, json!({"do": "status"}));
            assert_ne!(st["state"], "needs_invite", "{st}");
        }
    }
    // Unlocked again: everything is as it was.
    kc.locked.store(false, Ordering::SeqCst);
    let mut sam = open(&folder, &kc).unwrap();
    assert_eq!(go(&mut sam, json!({"do": "status"}))["state"], "member");
    // Puts failing mid-way through setting a recovery code: a typed refusal, and the household still opens.
    kc.fail_puts.store(true, Ordering::SeqCst);
    let r = go(&mut sam, json!({"do": "set_recovery"}));
    assert_eq!(
        (r["ok"].clone(), r["error"].clone()),
        (json!(false), json!("keys")),
        "{r}"
    );
    kc.fail_puts.store(false, Ordering::SeqCst);
    drop(sam);
    let mut sam = open(&folder, &kc).unwrap();
    assert_eq!(go(&mut sam, json!({"do": "status"}))["state"], "member");
}

#[test]
fn a_restored_phone_answers_every_change_with_its_own_code() {
    let (_server, url) = mailbox();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("sam");
    let kc = Arc::new(FakeKeychain::default());
    let mut sam = open(&folder, &kc).unwrap();
    go(
        &mut sam,
        json!({"do": "start", "mailbox": url, "household": "The Riveras", "name": "Sam", "time_zone": "America/Chicago"}),
    );
    let todo = go(&mut sam, json!({"do": "add_todo", "title": "Buy stamps"}))["id"].clone();
    drop(sam);
    let mut r = open(&folder, &Arc::new(FakeKeychain::default())).unwrap();
    assert_eq!(go(&mut r, json!({"do": "status"}))["state"], "needs_invite");
    let reading = json!({"calendar": {"key": "k1", "name": "Family"}, "from": "2026-11-01", "to": "2026-12-31",
        "from_at": "2026-11-01T05:00:00.000Z", "to_at": "2027-01-01T06:00:00.000Z", "permission": true, "finished": true, "events": []});
    for c in [
        json!({"do": "add_todo", "title": "x"}),
        json!({"do": "tick", "todo": todo, "on": "2026-11-24"}),
        json!({"do": "take_calendar_reading", "reading": reading}),
        json!({"do": "add_event", "title": "Dentist", "starts": "2026-11-24T09:00", "ends": "2026-11-24T10:00"}),
    ] {
        let x = go(&mut r, c.clone());
        assert_eq!(
            (x["ok"].clone(), x["error"].clone()),
            (json!(false), json!("device_needs_invite")),
            "{c}: {x}"
        );
    }
    // Reads still work.
    assert_eq!(go(&mut r, json!({"do": "home_lists"}))["ok"], true);
}

#[test]
fn newer_household_refusal_does_not_create_a_missing_journal() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    let db = path.join("household.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA user_version=1000000")
        .unwrap();
    drop(conn);
    let before = std::fs::read(&db).unwrap();
    assert!(matches!(
        open(path, &Arc::new(FakeKeychain::default())),
        Err(error) if error.code == homefellow_ffi::Code::SchemaTooNew
    ));
    assert!(std::fs::read(&db).unwrap() == before);
    assert_eq!(std::fs::read_dir(path).unwrap().count(), 1);
}

/// The previous process has committed both files but has not checkpointed
/// either. The only indication of the newer schema is in the household WAL.
#[test]
fn newer_household_refusal_keeps_both_uncheckpointed_databases() {
    use rusqlite::{config::DbConfig, Connection};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    let kc = Arc::new(FakeKeychain::default());
    drop(open(path, &kc).unwrap());
    for (name, statement) in [
        ("household.sqlite", "PRAGMA user_version = 1000000"),
        (
            "commands.sqlite",
            "INSERT INTO command(id,request) VALUES('earlier', 'pending')",
        ),
    ] {
        let conn = Connection::open(path.join(name)).unwrap();
        conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
            .unwrap();
        conn.execute_batch(statement).unwrap();
        drop(conn);
        assert!(path.join(format!("{name}-wal")).metadata().unwrap().len() > 32);
    }
    let files = || {
        std::fs::read_dir(path)
            .unwrap()
            .filter_map(|item| {
                let file = item.unwrap();
                file.path()
                    .is_file()
                    .then(|| (file.file_name(), std::fs::read(file.path()).unwrap()))
            })
            .collect::<HashMap<_, _>>()
    };
    let before = files();
    for _ in 0..2 {
        assert!(matches!(
            open(path, &kc),
            Err(error) if error.code == homefellow_ffi::Code::SchemaTooNew
        ));
        let after = files();
        for (name, bytes) in &before {
            assert!(after.get(name) == Some(bytes), "refusal changed {name:?}");
        }
        assert_eq!(after.len(), before.len());
    }
}
