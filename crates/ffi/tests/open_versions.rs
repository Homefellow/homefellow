//! Reopen the same installed databases with and without simulator settings.
use std::path::Path;

use homefellow_core::MemoryKeyStore;
use homefellow_ffi::{Code, Failure, Session};
use rusqlite::{config::DbConfig, Connection};

fn open(path: &Path) -> Result<Session, Failure> {
    Session::open_with(path, Box::new(MemoryKeyStore::new()), None)
}

fn keep_wal(path: &Path, sql: &str) {
    let db = Connection::open(path).unwrap();
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .unwrap();
    db.execute_batch(sql).unwrap();
}

#[test]
fn unsupported_rules_refuse_before_opening_the_journal() {
    // The simulator can resume its own test setting one version ahead. The
    // ordinary app must reject even the next rules version.
    #[cfg(feature = "file-keys")]
    let future = homefellow_protocol::RULES_VERSION + 2;
    #[cfg(not(feature = "file-keys"))]
    let future = homefellow_protocol::RULES_VERSION + 1;
    for missing in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        drop(open(path).unwrap());
        let journal = path.join("commands.sqlite");
        if missing {
            std::fs::remove_file(journal).unwrap();
        } else {
            keep_wal(
                &journal,
                "INSERT INTO command(id,request) VALUES ('earlier','pending')",
            );
        }
        keep_wal(
            &path.join("household.sqlite"),
            &format!("UPDATE device_state SET rules_version = {future} WHERE one = 1"),
        );
        let files = || {
            std::fs::read_dir(path)
                .unwrap()
                .map(|entry| {
                    let file = entry.unwrap();
                    (file.file_name(), std::fs::read(file.path()).unwrap())
                })
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let before = files();
        for _ in 0..2 {
            assert!(matches!(open(path), Err(e) if e.code == Code::RulesVersionLower));
            assert!(
                files() == before,
                "refusal must preserve both databases and sidecars"
            );
        }
    }
}

#[cfg(feature = "file-keys")]
#[test]
fn a_simulated_upgrade_can_outlive_its_setting_but_must_stay_in_range() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let mut session = open(path).unwrap();
    let reply = session.run(r#"{"do":"set_rules_version","version":1002}"#);
    let response: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(response["rules_version"], 1002);
    drop(session);
    let journal = path.join("commands.sqlite");
    let removed = Connection::open(&journal)
        .unwrap()
        .execute("DELETE FROM setting WHERE name='rules_version'", [])
        .unwrap();
    assert_eq!(removed, 1);
    let mut reopened = open(path).unwrap();
    let reply = reopened.run(r#"{"do":"status"}"#);
    let status: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(status["rules_version"], 1002);
    drop(reopened);

    let db = path.join("household.sqlite");
    let before = std::fs::read(&db).unwrap();
    for (setting, reason) in [
        ("1000", Code::RulesVersionLower),
        ("1003", Code::RulesVersionLower),
        ("0", Code::Storage),
        ("incomplete", Code::Storage),
    ] {
        Connection::open(&journal)
            .unwrap()
            .execute(
                "INSERT OR REPLACE INTO setting(name,value) VALUES ('rules_version',?1)",
                [setting],
            )
            .unwrap();
        assert!(matches!(open(path), Err(e) if e.code == reason));
        assert!(std::fs::read(&db).unwrap() == before);
    }
}
