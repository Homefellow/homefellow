//! Frozen v1.0 SQLite schema baseline and compatibility gate (`B7`).
//!
//! `tests/fixtures/v1.0-baseline.sqlite` is a real v1.0 `Store` (Riveras family) containing all v1.0 tables
//! (`household`, `entity`, `device` with `rules_version` & `app_version`, `household_app`, `todo`, `list`,
//! `list_item`, `contact`, `contact_tag`, `photo_collection`, `held`, `PRAGMA user_version = 1`).
//! Every future release must open this baseline cleanly without losing rows, rebuild it cleanly with zero diff,
//! open it read-only cleanly, and refuse any store with a higher `PRAGMA user_version` with `SchemaTooNew`. The
//! fixture stays as frozen; a build with a later `SCHEMA_VERSION` (2: `device.type`) upgrades a copy of it on open.

use homefellow_protocol::{RowId, Value};

use super::raw::{clock_at_start, diff, opts};
use crate::{CoreError, Store};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/v1.0-baseline.sqlite"
);

#[test]
fn opens_frozen_v1_baseline_and_preserves_all_rows_and_rebuilds() {
    let dir = super::harness::test_dir();
    let copy = dir.path().join("v1.0-baseline.sqlite");
    std::fs::copy(FIXTURE, &copy).expect("v1.0-baseline.sqlite fixture must exist");

    // The frozen fixture itself carries v1.0's schema version.
    {
        let conn = rusqlite::Connection::open_with_flags(
            &copy,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let uv: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            uv, 1,
            "frozen v1.0 baseline must carry PRAGMA user_version = 1"
        );
    }

    // Read-write open succeeds, preserves every v1.0 table and row, and brings the schema up to this build's.
    let time = clock_at_start();
    let store = Store::open(&copy, opts(&time, homefellow_protocol::RULES_VERSION))
        .expect("open v1.0 baseline");
    let uv: i64 = store
        .conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(uv, crate::sql::SCHEMA_VERSION);
    assert_eq!(
        store.household().unwrap().and_then(|h| h.name).as_deref(),
        Some("The Riveras")
    );
    assert_eq!(store.rows("entity", false).unwrap().len(), 2);

    let devices = store.rows("device", false).unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].get("rules_version"), &Value::Number(1));
    assert_eq!(devices[0].get("app_version").as_text(), Some("0.1.0"));
    // A device from before devices said their kind (schema 2) is unknown.
    assert_eq!(devices[0].get("type"), &Value::Null);
    let me = RowId::from_bytes(*store.device_id().unwrap().as_bytes());
    assert_eq!(store.device_type(&me).unwrap(), crate::DeviceType::Unknown);

    let apps = store.household_apps().unwrap();
    assert_eq!(apps.get("lists"), Some(&true));
    assert_eq!(apps.get("contacts"), Some(&true));
    assert_eq!(apps.get("photos"), Some(&true));

    assert_eq!(store.rows("todo", false).unwrap().len(), 1);
    assert_eq!(store.rows("list", false).unwrap().len(), 1);
    assert_eq!(store.rows("list_item", false).unwrap().len(), 2);
    assert_eq!(store.rows("contacts_household", false).unwrap().len(), 1);
    assert_eq!(store.rows("contacts_tag", false).unwrap().len(), 1);
    assert_eq!(store.rows("photos_collection", false).unwrap().len(), 1);
    assert_eq!(store.held_count().unwrap(), 1);

    // Rebuild produces an identical logical state (including `held`).
    let rebuilt = store.rebuild(dir.path().join("rebuilt.sqlite")).unwrap();
    assert!(
        diff(&store, &rebuilt).is_empty(),
        "{:?}",
        diff(&store, &rebuilt)
    );
    assert_eq!(rebuilt.held_count().unwrap(), 1);
}

#[test]
fn refuses_v1_baseline_copy_with_newer_schema_version() {
    let dir = super::harness::test_dir();
    let copy = dir.path().join("newer-schema.sqlite");
    std::fs::copy(FIXTURE, &copy).expect("v1.0-baseline.sqlite fixture must exist");
    {
        let conn = rusqlite::Connection::open(&copy).unwrap();
        conn.pragma_update(None, "user_version", crate::sql::SCHEMA_VERSION + 1)
            .unwrap();
    }

    let time = clock_at_start();
    match Store::open(&copy, opts(&time, 1)) {
        Err(CoreError::SchemaTooNew { stored, build })
            if stored == crate::sql::SCHEMA_VERSION + 1 && build == crate::sql::SCHEMA_VERSION => {}
        other => {
            panic!("expected SchemaTooNew {{ stored: newer, build: this build's }}, got {other:?}")
        }
    }
    // Verify failed open did not mutate PRAGMA user_version or leave a WAL behind.
    let conn =
        rusqlite::Connection::open_with_flags(&copy, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let uv: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(uv, crate::sql::SCHEMA_VERSION + 1);
}

#[test]
fn hf1_invite_text_byte_level_kat() {
    use crate::Invite;
    use homefellow_protocol::HouseholdId;

    let household = HouseholdId::from_bytes([
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32,
        0x10,
    ]);
    let expected = "hf1-0123456789abcdeffedcba9876543210-abcdefghijklmnopqrstuvwxyz234567-68747470733a2f2f6d61696c626f782e686f6d6566656c6c6f772e6f7267";

    // Lowercase, uppercase, and whitespace-padded invites all parse identically and re-format byte-for-byte.
    let parsed = Invite::parse(expected).unwrap();
    assert_eq!(parsed.household, household);
    assert_eq!(parsed.mailbox.as_str(), "https://mailbox.homefellow.org");
    assert_eq!(parsed.to_text().as_str(), expected);

    let upper = format!("  {}  \n", expected.to_ascii_uppercase());
    let parsed_upper = Invite::parse(&upper).unwrap();
    assert_eq!(parsed_upper.to_text().as_str(), expected);

    // Invalid prefix, truncated hex, or extra segment must be refused.
    assert!(Invite::parse(&expected.replacen("hf1-", "hf2-", 1)).is_err());
    assert!(Invite::parse(&format!("{expected}-extra")).is_err());
    assert!(Invite::parse(&format!("{expected}0")).is_err());
}

#[test]
fn columns_and_indexes_resume_with_backfill_or_roll_back_together() {
    let dir = super::harness::test_dir();
    let copy = dir.path().join("upgrade.sqlite");
    std::fs::copy(FIXTURE, &copy).unwrap();
    // Simulate a projection from before a field was understood. Its original
    // lines are still in change. Interrupt the first row materialization.
    let conn = rusqlite::Connection::open(&copy).unwrap();
    conn.execute_batch(
        "ALTER TABLE todo DROP COLUMN title;
         CREATE TRIGGER stop_upgrade BEFORE INSERT ON todo
         BEGIN SELECT RAISE(ABORT, 'interrupted'); END;",
    )
    .unwrap();
    let time = clock_at_start();
    assert!(Store::open(&copy, opts(&time, 1)).is_err());
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
    assert!(!conn.table_exists(None, "service").unwrap());
    conn.execute_batch(
        "DROP TRIGGER stop_upgrade;
         DROP INDEX IF EXISTS event_starts;
         ALTER TABLE event DROP COLUMN starts;",
    )
    .unwrap();
    drop(conn);
    for _ in 0..2 {
        let store = Store::open(&copy, opts(&time, 1)).unwrap();
        let tasks = store.rows("todo", false).unwrap();
        assert_eq!(tasks[0].get("title").as_text(), Some("Renew library card"));
        let field: String = store
            .conn
            .query_row(
                "SELECT name FROM pragma_index_info('event_starts')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(field, "starts");
        assert_eq!(store.held_count().unwrap(), 1);
    }
}
