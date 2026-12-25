//! Lists, chores, family screens, private to-dos and person colours as an older build meets them. The entries are
//! built by hand in exactly the shape the build that adds them writes, so this file ran first on the build before
//! them (main at 6c3bf48) and passed there: an older phone takes them, keeps their lines in its record, agrees with
//! any other device, and shows everything it already knew. `before-lists.sqlite` is that build's store after
//! taking them, for the newer build to open.

use homefellow_protocol::{Change, EntryId, Kind, Value};

use super::raw::{ch, clock_at_start, dev, diff, incoming, opts, raw, rid};
use crate::{Outcome, Store};

/// Sam, Nora, the Groceries list, an item, a chore, a reward, a screen and a calendar.
pub fn sam() -> homefellow_protocol::RowId {
    rid(0x5a)
}
pub fn nora() -> homefellow_protocol::RowId {
    rid(0x40)
}

fn by_screen(id: u8, number: u64, time: u64, changes: Vec<Change>) -> homefellow_protocol::Entry {
    let mut e = raw(
        EntryId::from_bytes([id; 16]),
        Kind::Add,
        None,
        dev(3),
        number,
        time,
        0,
        None,
        1,
        changes,
    );
    e.actor = Some("screen".into());
    e
}

/// The entries, as the newer build writes them: Sam's phone (device 1) adds the family, a private to-do, colours,
/// a list with an item, a chore for Nora, a reward and the screen's settings; Nora's iPad (device 2) ticks her
/// chore; the kitchen screen (device 3) joins as a screen, adds to the list and ticks it.
pub fn entries() -> Vec<homefellow_protocol::Entry> {
    let t = super::harness::START as u64;
    let (groceries, milk, chore, reward, screen, family) = (
        rid(0x61),
        rid(0x62),
        rid(0x63),
        rid(0x64),
        rid(0x03),
        rid(0x66),
    );
    let (todo, note, given, done, cal) = (rid(0x67), rid(0x68), rid(0x69), rid(0x6a), rid(0x6b));
    let sam_e = |id: u8, n: u64, changes: Vec<Change>| {
        raw(
            EntryId::from_bytes([id; 16]),
            Kind::Add,
            Some(sam()),
            dev(1),
            n,
            t + n * 1000,
            0,
            None,
            1,
            changes,
        )
    };
    vec![
        sam_e(1, 1, vec![
            ch("entity", &sam(), "type", Value::text("person")),
            ch("entity", &sam(), "name", Value::text("Sam")),
            ch("entity", &sam(), "left", homefellow_core_group(&[("gone", Value::Bool(false)), ("gone_on", Value::Null), ("gone_why", Value::Null)])),
            ch("person", &sam(), "colour", Value::text("teal")),
            ch("entity", &nora(), "type", Value::text("person")),
            ch("entity", &nora(), "name", Value::text("Nora")),
            ch("entity", &nora(), "left", homefellow_core_group(&[("gone", Value::Bool(false)), ("gone_on", Value::Null), ("gone_why", Value::Null)])),
            ch("person", &nora(), "role", Value::text("child")),
            ch("person", &nora(), "colour", Value::text("orange")),
        ]),
        sam_e(2, 2, vec![
            ch("todo", &todo, "title", Value::text("Call Dr. Osei about the results")),
            ch("todo", &todo, "private", Value::Bool(true)),
            ch("todo", &todo, "gone", Value::Bool(false)),
            ch("note", &note, "entity", Value::text(&sam().to_text())),
            ch("note", &note, "text", Value::text("Locker code 4417")),
            ch("note", &note, "private", Value::Bool(true)),
            ch("note", &note, "gone", Value::Bool(false)),
        ]),
        sam_e(3, 3, vec![
            ch("list", &groceries, "name", Value::text("Groceries")),
            ch("list", &groceries, "icon", Value::text("cart")),
            ch("list", &groceries, "gone", Value::Bool(false)),
            ch("list_item", &milk, "list", Value::text(&groceries.to_text())),
            ch("list_item", &milk, "text", Value::text("Milk")),
            ch("list_item", &milk, "ticked", Value::Bool(false)),
            ch("list_item", &milk, "gone", Value::Bool(false)),
        ]),
        sam_e(4, 4, vec![
            ch("chores_chore", &chore, "title", Value::text("Feed Biscuit")),
            ch("chores_chore", &chore, "icon", Value::text("bowl")),
            ch("chores_chore", &chore, "days", Value::Number(127)),
            ch("chores_chore", &chore, "stars", Value::Number(1)),
            ch("chores_chore", &chore, "gone", Value::Bool(false)),
            ch("chores_for", &rid(0x6c), "chore", Value::text(&chore.to_text())),
            ch("chores_for", &rid(0x6c), "child", Value::text(&nora().to_text())),
            ch("chores_for", &rid(0x6c), "gone", Value::Bool(false)),
            ch("chores_reward", &reward, "title", Value::text("Movie night")),
            ch("chores_reward", &reward, "icon", Value::text("film")),
            ch("chores_reward", &reward, "stars", Value::Number(20)),
            ch("chores_reward", &reward, "child", Value::text(&nora().to_text())),
            ch("chores_reward", &reward, "gone", Value::Bool(false)),
            ch("chores_reward", &family, "title", Value::text("Pancake Saturday")),
            ch("chores_reward", &family, "stars", Value::Number(40)),
            ch("chores_reward", &family, "gone", Value::Bool(false)),
        ]),
        sam_e(5, 5, vec![
            ch("screen", &screen, "device", Value::text(&screen.to_text())),
            ch("screen", &screen, "name", Value::text("The kitchen screen")),
            ch("screen", &screen, "chores", Value::Bool(true)),
            ch("screen", &screen, "night_from", Value::Number(21 * 60)),
            ch("screen", &screen, "code", Value::text("s1:00112233445566778899aabbccddeeff:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08")),
            ch("screen", &screen, "gone", Value::Bool(false)),
            ch("screen_calendar", &rid(0x6d), "screen", Value::text(&screen.to_text())),
            ch("screen_calendar", &rid(0x6d), "calendar", Value::text(&cal.to_text())),
            ch("screen_calendar", &rid(0x6d), "shown_as", Value::text("busy_only")),
            ch("screen_calendar", &rid(0x6d), "gone", Value::Bool(false)),
        ]),
        raw(EntryId::from_bytes([20; 16]), Kind::Done, Some(nora()), dev(2), 1, t + 9000, 0, None, 1, vec![
            ch("chores_done", &done, "chore", Value::text(&chore.to_text())),
            ch("chores_done", &done, "child", Value::text(&nora().to_text())),
            ch("chores_done", &done, "on", Value::text("2026-12-02")),
            ch("chores_done", &done, "stars", Value::Number(1)),
            ch("chores_done", &done, "gone", Value::Bool(false)),
        ]),
        {
            let mut j = raw(EntryId::from_bytes([30; 16]), Kind::Join, None, dev(3), 1, t + 10_000, 0, None, 1, vec![
                ch("device", &screen, "name", Value::text("iPad")),
                ch("device", &screen, "adult", Value::Bool(false)),
                ch("device", &screen, "kind", Value::text("screen")),
            ]);
            j.actor = Some("homefellow".into());
            j
        },
        by_screen(31, 2, t + 11_000, vec![
            ch("list_item", &rid(0x6e), "list", Value::text(&groceries.to_text())),
            ch("list_item", &rid(0x6e), "text", Value::text("Apples")),
            ch("list_item", &rid(0x6e), "ticked", Value::Bool(false)),
            ch("list_item", &rid(0x6e), "gone", Value::Bool(false)),
        ]),
        {
            let mut e = by_screen(32, 3, t + 12_000, vec![ch("list_item", &milk, "ticked", Value::Bool(true))]);
            e.kind = Kind::Edit;
            e
        },
        sam_e(6, 6, vec![
            ch("chores_given", &given, "reward", Value::text(&reward.to_text())),
            ch("chores_given", &given, "on", Value::text("2026-12-02")),
            ch("chores_given", &given, "stars", Value::Number(1)),
            ch("chores_given", &given, "gone", Value::Bool(false)),
        ]),
    ]
}

/// A group's value, as `crate::group` makes it (kept local so this file reads the same on the build before).
fn homefellow_core_group(members: &[(&str, Value)]) -> Value {
    crate::group(members.iter().cloned())
}

fn take(store: &mut Store, order: &[usize]) {
    let all = entries();
    for i in order {
        // Each entry's bundle number is its own, whatever order it's handed over in.
        let out = store.receive(&[incoming(
            &all[*i],
            *i as u64 + 1,
            super::harness::START + 60_000,
        )]);
        for o in out {
            let o = o.expect("an older build takes the entry");
            assert!(matches!(o, Outcome::Applied | Outcome::Waiting), "{o:?}");
        }
    }
}

#[test]
fn an_older_build_takes_lists_chores_and_screens_and_agrees() {
    let dir = super::harness::test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let mut b = Store::open(dir.path().join("b.sqlite"), opts(&time, 1)).unwrap();
    let n = entries().len();
    take(&mut a, &(0..n).collect::<Vec<_>>());
    take(&mut b, &(0..n).rev().collect::<Vec<_>>());
    assert!(diff(&a, &b).is_empty(), "{:?}", diff(&a, &b));
    // What it already knew shows as before: the people and the to-do.
    let names: Vec<String> = a
        .rows("entity", false)
        .unwrap()
        .iter()
        .filter_map(|r| r.get("name").as_text().map(str::to_owned))
        .collect();
    assert_eq!(names.len(), 2);
    let todo = a.rows("todo", false).unwrap();
    assert_eq!(todo.len(), 1);
    assert_eq!(
        todo[0].get("title").as_text(),
        Some("Call Dr. Osei about the results")
    );
    // Every line it doesn't show is in its record, ready for the build that does.
    let kept: i64 = a.conn.query_row(r#"SELECT count(*) FROM "change" WHERE "table" LIKE 'list%' OR "table" LIKE 'chores_%' OR "table" LIKE 'screen%'"#, [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 47);
    let rebuilt = a.rebuild(dir.path().join("r.sqlite")).unwrap();
    assert!(diff(&a, &rebuilt).is_empty(), "{:?}", diff(&a, &rebuilt));
}

/// Writes `tests/fixtures/before-lists.sqlite`: run once, on the build before lists, with
/// `cargo test -p homefellow-core write_before_lists_fixture -- --ignored`.
#[test]
#[ignore]
fn write_before_lists_fixture() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/before-lists.sqlite"
    );
    let _ = std::fs::remove_file(path);
    let time = clock_at_start();
    let mut a = Store::open(path, opts(&time, 1)).unwrap();
    take(&mut a, &(0..entries().len()).collect::<Vec<_>>());
    a.conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
}
