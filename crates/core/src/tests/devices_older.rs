//! Shared devices and each device's family-screen settings as an older build meets them. The entries are built by
//! hand in the shape the build that adds them writes, so this file ran first on the build before them (pkg/lists at
//! d4c6473, where a screen was a kind of device) and passed there: it takes them, keeps their lines in its record,
//! agrees with another device whatever the order, and rebuilds to itself. `before-devices.sqlite` is that build's
//! store after taking them, for the newer build to open.

use homefellow_protocol::{EntryId, Kind, Value};

use super::raw::{ch, clock_at_start, dev, diff, incoming, opts, raw, rid};
use crate::{Outcome, Store};

/// Sam's phone (device 1) adds Sam and a calendar, then, having scanned the kitchen iPad (device 3), says it's the
/// household's, shared, named and in the family-screen layout, with a calendar shown busy only on it and a code;
/// Nora's iPad (device 2) turns its own family-screen layout on. The kitchen iPad joins with no person.
pub fn entries() -> Vec<homefellow_protocol::Entry> {
    let t = super::harness::START as u64;
    let (sam, nora, kitchen, noras_ipad, cal) =
        (rid(0x5a), rid(0x40), rid(0x03), rid(0x02), rid(0x6b));
    let sam_e = |id: u8, n: u64, changes| {
        raw(
            EntryId::from_bytes([id; 16]),
            Kind::Add,
            Some(sam.clone()),
            dev(1),
            n,
            t + n * 1000,
            0,
            None,
            1,
            changes,
        )
    };
    let mut join = raw(
        EntryId::from_bytes([30; 16]),
        Kind::Join,
        None,
        dev(3),
        1,
        t + 10_000,
        0,
        None,
        1,
        vec![
            ch("device", &kitchen, "name", Value::text("iPad")),
            ch("device", &kitchen, "adult", Value::Bool(false)),
        ],
    );
    join.actor = Some("homefellow".into());
    vec![
        sam_e(1, 1, vec![
            ch("entity", &sam, "type", Value::text("person")),
            ch("entity", &sam, "name", Value::text("Sam")),
            ch("entity", &sam, "left", crate::group([("gone", Value::Bool(false)), ("gone_on", Value::Null), ("gone_why", Value::Null)])),
            ch("calendar", &cal, "name", Value::text("Work")),
            ch("calendar", &cal, "gone", Value::Bool(false)),
        ]),
        join,
        sam_e(2, 2, vec![
            ch("device_settings", &kitchen, "device", Value::text(&kitchen.to_text())),
            ch("device_settings", &kitchen, "shared", Value::Bool(true)),
            ch("device_settings", &kitchen, "name", Value::text("The kitchen screen")),
            ch("device_settings", &kitchen, "family_screen", Value::Bool(true)),
            ch("device_settings", &kitchen, "night_from", Value::Number(21 * 60)),
            ch("device_settings", &kitchen, "code", Value::text("s1:00112233445566778899aabbccddeeff:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08")),
            ch("device_settings", &kitchen, "gone", Value::Bool(false)),
            ch("screen_calendar", &rid(0x6d), "device", Value::text(&kitchen.to_text())),
            ch("screen_calendar", &rid(0x6d), "calendar", Value::text(&cal.to_text())),
            ch("screen_calendar", &rid(0x6d), "shown_as", Value::text("busy_only")),
            ch("screen_calendar", &rid(0x6d), "gone", Value::Bool(false)),
        ]),
        raw(EntryId::from_bytes([20; 16]), Kind::Edit, Some(nora.clone()), dev(2), 1, t + 9000, 0, None, 1, vec![
            ch("device_settings", &noras_ipad, "device", Value::text(&noras_ipad.to_text())),
            ch("device_settings", &noras_ipad, "family_screen", Value::Bool(true)),
            ch("device_settings", &noras_ipad, "gone", Value::Bool(false)),
        ]),
    ]
}

fn take(store: &mut Store, order: &[usize]) {
    let all = entries();
    for i in order {
        for o in store.receive(&[incoming(
            &all[*i],
            *i as u64 + 1,
            super::harness::START + 60_000,
        )]) {
            let o = o.expect("an older build takes the entry");
            assert!(matches!(o, Outcome::Applied | Outcome::Waiting), "{o:?}");
        }
    }
}

#[test]
fn an_older_build_takes_shared_devices_and_their_settings_and_agrees() {
    let dir = super::harness::test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let mut b = Store::open(dir.path().join("b.sqlite"), opts(&time, 1)).unwrap();
    let n = entries().len();
    take(&mut a, &(0..n).collect::<Vec<_>>());
    take(&mut b, &(0..n).rev().collect::<Vec<_>>());
    assert!(diff(&a, &b).is_empty(), "{:?}", diff(&a, &b));
    // What it already knew shows as before.
    assert_eq!(a.rows("entity", false).unwrap().len(), 1);
    assert_eq!(a.rows("calendar", false).unwrap().len(), 1);
    let kept: i64 = a.conn.query_row(r#"SELECT count(*) FROM "change" WHERE "table" IN ('device_settings', 'screen_calendar')"#, [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 14);
    let rebuilt = a.rebuild(dir.path().join("r.sqlite")).unwrap();
    assert!(diff(&a, &rebuilt).is_empty(), "{:?}", diff(&a, &rebuilt));
}

/// Writes `tests/fixtures/before-devices.sqlite`: run once, on the build before shared devices, with
/// `cargo test -p homefellow-core write_before_devices_fixture -- --ignored`.
#[test]
#[ignore]
fn write_before_devices_fixture() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/before-devices.sqlite"
    );
    let _ = std::fs::remove_file(path);
    let time = clock_at_start();
    let mut a = Store::open(path, opts(&time, 1)).unwrap();
    take(&mut a, &(0..entries().len()).collect::<Vec<_>>());
    a.conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
}
