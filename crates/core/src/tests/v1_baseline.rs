//! Frozen v1.0 SQLite schema baseline and compatibility gate (`B7`).
//!
//! `tests/fixtures/v1.0-baseline.sqlite` is a real v1.0 `Store` (Riveras family) containing all v1.0 tables
//! (`household`, `entity`, `device` with `rules_version` & `app_version`, `household_app`, `todo`, `list`,
//! `list_item`, `contact`, `contact_tag`, `photo_collection`, `held`, `PRAGMA user_version = 1`).
//! Every future release must open this baseline cleanly without losing rows, rebuild it cleanly with zero diff,
//! open it read-only cleanly, and refuse any store with a higher `PRAGMA user_version` with `SchemaTooNew`. The
//! fixture stays as frozen; a build with a later `SCHEMA_VERSION` (2: `device.type`) upgrades a copy of it on open.

use homefellow_protocol::{EntryId, Kind, RowId, Value};

use super::harness::{jo, sam, START};
use super::raw::{ch, clock_at_start, dev, diff, incoming, opts, raw};
use crate::{
    CoreError, Field, HouseholdChange, NewContact, NewPhotoCollection, NewTodo, Outcome,
    SaveOptions, Store, Who, Write,
};

fn build_v1_baseline(path: &std::path::Path) -> Store {
    let time = clock_at_start();
    let mut store = Store::open(path, opts(&time, 1)).expect("open v1.0 baseline");
    let sam_id = sam();
    let jo_id = jo();
    let me = RowId::from_bytes(*store.device_id().unwrap().as_bytes());

    // Own device row via save_membership (advertising rules_version & app_version).
    store
        .save_membership(
            Who::actor("homefellow"),
            Kind::Join,
            vec![Write::add_with_id(
                "device",
                me,
                vec![
                    ("name", Value::text("Sam's iPhone")),
                    ("adult", Value::Bool(true)),
                    ("person", Value::text(&sam_id.to_text())),
                    ("rules_version", Value::Number(1)),
                    ("app_version", Value::text("0.1.0")),
                ],
            )],
        )
        .unwrap();

    // People (Riveras family).
    store
        .save_with(
            Who::person(sam_id.clone()),
            Kind::Add,
            vec![
                Write::add_with_id(
                    "entity",
                    sam_id.clone(),
                    vec![
                        ("type", Value::text("person")),
                        ("name", Value::text("Sam Rivera")),
                    ],
                ),
                Write::add_with_id(
                    "entity",
                    jo_id.clone(),
                    vec![
                        ("type", Value::text("person")),
                        ("name", Value::text("Jo Rivera")),
                    ],
                ),
            ],
            &SaveOptions::default(),
        )
        .unwrap();

    store
        .set_household(
            &sam_id,
            &HouseholdChange {
                name: Field::Set("The Riveras".into()),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();

    // Built-in household_app toggles (deterministic made_from IDs).
    for app in ["lists", "contacts", "photos"] {
        store
            .set_household_app(&sam_id, app, true, &SaveOptions::default())
            .unwrap();
    }

    // Todo.
    store
        .add_todo(
            &sam_id,
            &NewTodo {
                title: "Renew library card".into(),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();

    // Family list + item.
    let list = store
        .add_list(
            &Who::person(sam_id.clone()),
            "Groceries",
            Some("cart"),
            &SaveOptions::default(),
        )
        .unwrap();
    store
        .add_list_items(
            &Who::person(sam_id.clone()),
            &list.id,
            &["Apples".to_string(), "Oat milk".to_string()],
            &SaveOptions::default(),
        )
        .unwrap();

    // Address book contact + tag.
    store
        .add_contact(
            &sam_id,
            &NewContact {
                label: "The Okafors".into(),
                greeting: Some("Ada & Tunde".into()),
                members: Some("Ada, Tunde, Maya".into()),
                person: None,
                street1: Some("42 Maple Lane".into()),
                street2: None,
                city: Some("Portland".into()),
                region: Some("OR".into()),
                postal_code: Some("97205".into()),
                country: Some("US".into()),
                phone: None,
                email: Some("okafors@example.org".into()),
                notes: Some("Holiday card list".into()),
                verified_on: None,
                tags: vec!["holiday_cards".into()],
            },
            &SaveOptions::default(),
        )
        .unwrap();

    // Shared photo collection.
    store
        .add_photo_collection(
            &sam_id,
            &NewPhotoCollection {
                title: "Summer coast trip".into(),
                kind: Some("collection".into()),
                year: Some("2026".into()),
                note: Some("Favorites from Cannon Beach".into()),
                external_source: None,
            },
            &SaveOptions::default(),
        )
        .unwrap();

    // Reserved entry (rules_version = 2) must stay held even after upgrade.
    let future_entry = raw(
        EntryId::from_bytes([0xfe; 16]),
        Kind::Add,
        Some(jo_id),
        dev(2),
        1,
        START as u64 + 60_000,
        0,
        None,
        2,
        vec![ch(
            "future_table",
            &RowId::from_bytes([0xf1; 16]),
            "label",
            Value::text("v2 feature"),
        )],
    );
    let outcomes = store.receive(&[incoming(&future_entry, 99, START + 60_000)]);
    assert_eq!(outcomes.len(), 1);
    assert!(matches!(outcomes[0], Ok(Outcome::Held)));

    store
        .conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    store
}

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

/// Regenerates `tests/fixtures/v1.0-baseline.sqlite`. Run once before freezing v1.0:
/// `cargo test --locked -p homefellow-core write_v1_baseline_fixture -- --ignored`
#[test]
#[ignore]
fn write_v1_baseline_fixture() {
    let path = std::path::Path::new(FIXTURE);
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(format!("{FIXTURE}-wal"));
    let _ = std::fs::remove_file(format!("{FIXTURE}-shm"));
    let store = build_v1_baseline(path);
    drop(store);
    let _ = std::fs::remove_file(format!("{FIXTURE}-wal"));
    let _ = std::fs::remove_file(format!("{FIXTURE}-shm"));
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
