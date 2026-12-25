//! Regression tests from the review of this package (its tests/cases.rs and tests/gap.rs), asserting what the
//! contract says, plus a test for each wrong variant of the code the review found the suite let through.

use std::sync::atomic::Ordering;

use homefellow_protocol::{Clock, EntryId, HeldEntry, Kind, Moment, Received, RowId, Value};

use super::harness::{test_dir, START};
use super::raw::*;
use crate::{group, CoreError, Outcome, Store, TimingProblem, Who, Write};

fn t(s: &str) -> Value {
    Value::text(s)
}
fn sam() -> RowId {
    rid(0x5a)
}
fn jo() -> RowId {
    rid(0x70)
}

// Finding 6.

#[test]
fn a_store_equals_its_rebuild_when_a_devices_first_entry_is_missing() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let e = raw(
        EntryId::from_bytes([1; 16]),
        Kind::Add,
        Some(sam()),
        dev(0xa1),
        2,
        START as u64,
        0,
        None,
        1,
        vec![ch("todo", &rid(0x11), "title", t("x"))],
    );
    assert_eq!(
        a.receive(&[incoming(&e, 1, START)])[0].as_ref().unwrap(),
        &Outcome::Waiting
    );
    let r = a.rebuild(dir.path().join("r.sqlite")).unwrap();
    assert!(diff(&a, &r).is_empty(), "{:?}", diff(&a, &r));
}

// Finding 2: one entry for each number.

#[test]
fn two_entries_claiming_one_number_the_lower_bundle_counts_in_either_order() {
    let dir = test_dir();
    let time = clock_at_start();
    let d = dev(0xa1);
    let todo = rid(0x11);
    let e1 = raw(
        EntryId::from_bytes([1; 16]),
        Kind::Add,
        Some(sam()),
        d,
        1,
        START as u64,
        0,
        None,
        1,
        vec![
            ch("todo", &todo, "title", t("one")),
            ch("todo", &todo, "gone", Value::Bool(false)),
        ],
    );
    let x = raw(
        EntryId::from_bytes([2; 16]),
        Kind::Edit,
        Some(sam()),
        d,
        2,
        START as u64 + 10,
        0,
        None,
        1,
        vec![ch("todo", &todo, "title", t("X"))],
    );
    let y = raw(
        EntryId::from_bytes([3; 16]),
        Kind::Edit,
        Some(sam()),
        d,
        2,
        START as u64 + 20,
        0,
        None,
        1,
        vec![ch("todo", &todo, "title", t("Y"))],
    );
    let e3 = raw(
        EntryId::from_bytes([4; 16]),
        Kind::Edit,
        Some(sam()),
        d,
        3,
        START as u64 + 30,
        0,
        None,
        1,
        vec![ch("todo", &todo, "note", t("three"))],
    );
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let mut b = Store::open(dir.path().join("b.sqlite"), opts(&time, 1)).unwrap();
    let ra: Vec<_> = a
        .receive(&[
            incoming(&e1, 1, START),
            incoming(&x, 2, START),
            incoming(&y, 3, START),
            incoming(&e3, 4, START),
        ])
        .into_iter()
        .map(|r| r.unwrap())
        .collect();
    // B gets Y first and applies it, then X, from the lower bundle, replaces it.
    let rb: Vec<_> = b
        .receive(&[
            incoming(&e1, 1, START),
            incoming(&y, 3, START),
            incoming(&e3, 4, START),
            incoming(&x, 2, START),
        ])
        .into_iter()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(
        ra,
        vec![
            Outcome::Applied,
            Outcome::Applied,
            Outcome::Ignored,
            Outcome::Applied
        ]
    );
    assert_eq!(rb[1], Outcome::Applied);
    for s in [&a, &b] {
        let row = s.row("todo", &todo).unwrap().unwrap();
        assert_eq!((row.get("title"), row.get("note")), (&t("X"), &t("three")));
    }
    assert!(diff(&a, &b).is_empty(), "{:?}", diff(&a, &b));
    let r = b.rebuild(dir.path().join("r.sqlite")).unwrap();
    assert!(diff(&b, &r).is_empty(), "{:?}", diff(&b, &r));
}

// Finding 1: a lost commit.

#[test]
fn a_device_that_lost_its_last_save_takes_its_own_entry_back_and_saves_again() {
    let dir = test_dir();
    let time = clock_at_start();
    let path = dir.path().join("a.sqlite");
    let mut a = Store::open(&path, opts(&time, 1)).unwrap();
    let todo = RowId::random();
    a.save(
        Who::person(sam()),
        Kind::Add,
        vec![Write::add_with_id(
            "todo",
            todo.clone(),
            [("title", t("one"))],
        )],
    )
    .unwrap();
    a.save(
        Who::person(sam()),
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("note", t("two"))])],
    )
    .unwrap();
    drop(a);
    // The state the disk falls back to.
    let old = dir.path().join("old.sqlite");
    std::fs::copy(&path, &old).unwrap();
    let mut a = Store::open(&path, opts(&time, 1)).unwrap();
    time.fetch_add(1000, Ordering::SeqCst);
    let third = a
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set("todo", todo.clone(), [("title", t("three"))])],
        )
        .unwrap()
        .entry
        .unwrap();
    drop(a);
    // Power loss: the file is back at entry 2, and the mailbox has entry 3, sent.
    let mut a = Store::open(&old, opts(&time, 1)).unwrap();
    assert_eq!(
        a.receive(&[incoming(&third, 1, START + 1000)])[0]
            .as_ref()
            .unwrap(),
        &Outcome::Applied
    );
    assert_eq!(a.clock_state().unwrap().1, 3);
    assert!(
        a.unsent().unwrap().iter().all(|e| e.id != third.id),
        "the mailbox has it"
    );
    assert_eq!(
        a.row("todo", &todo).unwrap().unwrap().get("title"),
        &t("three")
    );
    // Even with its clock behind, the next entry is numbered 4 and comes after 3.
    time.fetch_sub(60_000, Ordering::SeqCst);
    let fourth = a
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set("todo", todo.clone(), [("note", t("four"))])],
        )
        .unwrap()
        .entry
        .unwrap();
    assert_eq!(fourth.number, 4);
    assert!(fourth.clock > third.clock);
    let fifth = a
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set("todo", todo, [("note", t("five"))])],
        )
        .unwrap()
        .entry
        .unwrap();
    assert_eq!(fifth.number, 5);
}

#[test]
fn a_device_that_lost_its_last_save_and_made_a_new_one_agrees_with_the_others() {
    let dir = test_dir();
    let time = clock_at_start();
    let path = dir.path().join("a.sqlite");
    let mut a = Store::open(&path, opts(&time, 1)).unwrap();
    let todo = RowId::random();
    let first = a
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add_with_id(
                "todo",
                todo.clone(),
                [("title", t("one"))],
            )],
        )
        .unwrap()
        .entry
        .unwrap();
    a.stamped(&[first.id], Moment::from_millis(START).unwrap(), 1)
        .unwrap();
    drop(a);
    let old = dir.path().join("old.sqlite");
    std::fs::copy(&path, &old).unwrap();
    let mut a = Store::open(&path, opts(&time, 1)).unwrap();
    let sent = a
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set("todo", todo.clone(), [("title", t("sent"))])],
        )
        .unwrap()
        .entry
        .unwrap();
    drop(a);
    let mut a = Store::open(&old, opts(&time, 1)).unwrap();
    time.fetch_add(5000, Ordering::SeqCst);
    // A new entry 2 before collecting; the mailbox has the old 2 in bundle 2.
    let new = a
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set("todo", todo.clone(), [("title", t("new"))])],
        )
        .unwrap()
        .entry
        .unwrap();
    assert_eq!(new.number, 2);
    assert_eq!(
        a.receive(&[incoming(&sent, 2, START)])[0].as_ref().unwrap(),
        &Outcome::Applied
    );
    // The new 2 is displaced and will never be sent; the mailbox refuses a second entry 2 anyway.
    assert!(a.unsent().unwrap().iter().all(|e| e.id != new.id));
    let mut b = Store::open(dir.path().join("b.sqlite"), opts(&time, 1)).unwrap();
    b.receive(&[
        incoming(&first, 1, START),
        incoming(&sent, 2, START),
        incoming(&new, 3, START + 5000),
    ]);
    for s in [&a, &b] {
        assert_eq!(
            s.row("todo", &todo).unwrap().unwrap().get("title"),
            &t("sent")
        );
    }
    let next = a
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set("todo", todo, [("note", t("after"))])],
        )
        .unwrap()
        .entry
        .unwrap();
    assert_eq!(next.number, 3);
}

// Finding 3: when a row is there.

fn about_eli(
    a: &mut Store,
    time: &std::sync::Arc<std::sync::atomic::AtomicI64>,
) -> (RowId, impl Fn() -> Vec<(&'static str, Value)>) {
    let (todo, eli) = (RowId::random(), rid(0xe1));
    a.save(
        Who::person(sam()),
        Kind::Add,
        vec![Write::add_with_id(
            "todo",
            todo.clone(),
            [("title", t("Dentist"))],
        )],
    )
    .unwrap();
    time.fetch_add(1000, Ordering::SeqCst);
    (RowId::todo_about(&todo, &eli), move || {
        vec![("todo", t(&todo.to_text())), ("entity", t(&eli.to_text()))]
    })
}

#[test]
fn a_row_added_again_survives_the_undo_of_the_first_add() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let (id, parts) = about_eli(&mut a, &time);
    let add1 = a
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add("todo_about", parts())],
        )
        .unwrap();
    time.fetch_add(1000, Ordering::SeqCst);
    a.save(
        Who::person(sam()),
        Kind::Edit,
        vec![Write::gone("todo_about", id.clone())],
    )
    .unwrap();
    time.fetch_add(1000, Ordering::SeqCst);
    let add2 = a
        .save(
            Who::person(jo()),
            Kind::Add,
            vec![Write::add("todo_about", parts())],
        )
        .unwrap();
    assert!(add2.entry.is_some());
    time.fetch_add(1000, Ordering::SeqCst);
    a.undo(add1.entry.unwrap().id, sam()).unwrap();
    assert!(
        a.row("todo_about", &id).unwrap().is_some(),
        "Jo's add stands"
    );
}

#[test]
fn a_second_add_of_a_row_already_there_is_recorded_and_keeps_it_there() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let (id, parts) = about_eli(&mut a, &time);
    let add1 = a
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add("todo_about", parts())],
        )
        .unwrap();
    let add2 = a
        .save(
            Who::person(jo()),
            Kind::Add,
            vec![Write::add("todo_about", parts())],
        )
        .unwrap();
    let e2 = add2.entry.expect("an add is always recorded");
    assert_eq!(
        e2.changes
            .iter()
            .map(|c| c.line.column().to_text())
            .collect::<Vec<_>>(),
        vec!["gone"]
    );
    a.undo(add1.entry.unwrap().id, sam()).unwrap();
    assert!(a.row("todo_about", &id).unwrap().is_some());
    a.undo(e2.id, jo()).unwrap();
    assert!(a.row("todo_about", &id).unwrap().is_none());
}

#[test]
fn an_undone_add_edited_by_someone_else_is_not_there() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let (t1, t2) = (RowId::random(), RowId::random());
    a.save(
        Who::person(sam()),
        Kind::Add,
        vec![
            Write::add_with_id("todo", t1.clone(), [("title", t("A"))]),
            Write::add_with_id("todo", t2.clone(), [("title", t("B"))]),
        ],
    )
    .unwrap();
    let tick = a
        .save(
            Who::person(sam()),
            Kind::Done,
            vec![Write::add(
                "todo_done",
                [("todo", t(&t1.to_text())), ("on", t("2026-12-02"))],
            )],
        )
        .unwrap();
    time.fetch_add(1000, Ordering::SeqCst);
    a.save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "todo_done",
            tick.ids[0].clone(),
            [("todo", t(&t2.to_text()))],
        )],
    )
    .unwrap();
    a.undo(tick.entry.unwrap().id, sam()).unwrap();
    assert!(a.row("todo_done", &tick.ids[0]).unwrap().is_none());
    // The same for an add recorded under kind edit.
    let n = a
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::add(
                "note",
                [("text", t("hello")), ("entity", t(&rid(0xe1).to_text()))],
            )],
        )
        .unwrap();
    time.fetch_add(1000, Ordering::SeqCst);
    a.save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "note",
            n.ids[0].clone(),
            [("text", t("hello!"))],
        )],
    )
    .unwrap();
    a.undo(n.entry.unwrap().id, sam()).unwrap();
    assert!(a.row("note", &n.ids[0]).unwrap().is_none());
}

#[test]
fn when_a_row_is_there_does_not_depend_on_arrival_order() {
    // Sam adds, Jo adds the same made-from row, Sam undoes: there. Sam ticks, Jo edits the tick, Sam undoes: not.
    let dir = test_dir();
    let time = clock_at_start();
    let (sd, jd) = (dev(0x5d), dev(0x7d));
    let (todo, other, eli) = (rid(0x11), rid(0x12), rid(0xe1));
    let about = RowId::todo_about(&todo, &eli);
    let tick = rid(0x31);
    let s = START as u64;
    let es = [
        raw(
            EntryId::from_bytes([1; 16]),
            Kind::Add,
            Some(sam()),
            sd,
            1,
            s,
            0,
            None,
            1,
            vec![
                ch("todo_about", &about, "todo", t(&todo.to_text())),
                ch("todo_about", &about, "entity", t(&eli.to_text())),
                ch("todo_about", &about, "gone", Value::Bool(false)),
            ],
        ),
        raw(
            EntryId::from_bytes([2; 16]),
            Kind::Add,
            Some(jo()),
            jd,
            1,
            s + 10,
            0,
            None,
            1,
            vec![ch("todo_about", &about, "gone", Value::Bool(false))],
        ),
        raw(
            EntryId::from_bytes([3; 16]),
            Kind::Undo,
            Some(sam()),
            sd,
            2,
            s + 20,
            0,
            Some(EntryId::from_bytes([1; 16])),
            1,
            vec![],
        ),
        raw(
            EntryId::from_bytes([4; 16]),
            Kind::Done,
            Some(sam()),
            sd,
            3,
            s + 30,
            0,
            None,
            1,
            vec![
                ch("todo_done", &tick, "todo", t(&todo.to_text())),
                ch("todo_done", &tick, "gone", Value::Bool(false)),
            ],
        ),
        raw(
            EntryId::from_bytes([5; 16]),
            Kind::Edit,
            Some(jo()),
            jd,
            2,
            s + 40,
            0,
            None,
            1,
            vec![ch("todo_done", &tick, "todo", t(&other.to_text()))],
        ),
        raw(
            EntryId::from_bytes([6; 16]),
            Kind::Undo,
            Some(sam()),
            sd,
            4,
            s + 50,
            0,
            Some(EntryId::from_bytes([4; 16])),
            1,
            vec![],
        ),
    ];
    let ins: Vec<_> = es
        .iter()
        .enumerate()
        .map(|(i, e)| incoming(e, i as u64 + 1, START))
        .collect();
    let mut rng = super::harness::Rng::new(7);
    let mut first: Option<Store> = None;
    for k in 0..12 {
        let mut order = ins.clone();
        rng.shuffle(&mut order);
        let mut st = Store::open(dir.path().join(format!("s{k}.sqlite")), opts(&time, 1)).unwrap();
        for r in st.receive(&order) {
            r.unwrap();
        }
        assert!(st.row("todo_about", &about).unwrap().is_some());
        assert!(st.row("todo_done", &tick).unwrap().is_none());
        let rb = st.rebuild(dir.path().join(format!("r{k}.sqlite"))).unwrap();
        assert!(diff(&st, &rb).is_empty());
        match &first {
            None => first = Some(st),
            Some(f) => assert!(diff(&st, f).is_empty(), "{:?}", diff(&st, f)),
        }
    }
}

// Finding 4.

#[test]
fn query_is_read_only_in_fact() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let vac = dir.path().join("vac.sqlite");
    for sql in [
        "BEGIN".to_string(),
        "BEGIN IMMEDIATE".into(),
        "PRAGMA journal_mode=DELETE".into(),
        "PRAGMA user_version=7".into(),
        "ATTACH DATABASE ':memory:' AS x".into(),
        "PRAGMA writable_schema=ON".into(),
        "PRAGMA foreign_keys=ON".into(),
        format!("VACUUM INTO '{}'", vac.display()),
        "DELETE FROM todo".into(),
        "WITH x AS (SELECT 1) DELETE FROM todo".into(),
        "/* hi */ INSERT INTO setting VALUES ('a', 'b')".into(),
    ] {
        assert!(
            matches!(a.query(&sql, &[]), Err(CoreError::NotReadOnly)),
            "{sql}"
        );
    }
    assert!(matches!(
        a.query("SELECT 1; DELETE FROM todo", &[]),
        Err(CoreError::NotOneStatement)
    ));
    assert!(matches!(
        a.query("SELECT 1; SELECT 2", &[]),
        Err(CoreError::NotOneStatement)
    ));
    assert!(!vac.exists());
    assert!(a
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("x"))])]
        )
        .is_ok());
    assert_eq!(
        a.query("-- a comment\n  select count(*) from todo", &[])
            .unwrap(),
        vec![vec![Value::Number(1)]]
    );
    assert_eq!(
        a.query("WITH x AS (SELECT 2) SELECT * FROM x", &[])
            .unwrap(),
        vec![vec![Value::Number(2)]]
    );
    assert_eq!(
        a.query("VALUES (3)", &[]).unwrap(),
        vec![vec![Value::Number(3)]]
    );
}

// Finding 5: the door.

fn refused(a: &mut Store, who: Who, kind: Kind, writes: Vec<Write>) -> CoreError {
    let before = (
        a.snapshot().unwrap(),
        a.clock_state().unwrap(),
        a.unsent().unwrap().len(),
    );
    let e = a.save(who, kind, writes).expect_err("refused");
    assert_eq!(
        (
            a.snapshot().unwrap(),
            a.clock_state().unwrap(),
            a.unsent().unwrap().len()
        ),
        before,
        "{e:?} left something behind"
    );
    e
}

#[test]
fn the_door_refuses_what_the_schema_refuses() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let (person, todo, car) = (RowId::random(), RowId::random(), RowId::random());
    a.save(
        Who::person(sam()),
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                person.clone(),
                [("type", t("person")), ("name", t("Eli"))],
            ),
            Write::add_with_id(
                "entity",
                car.clone(),
                [("type", t("vehicle")), ("name", t("the Honda"))],
            ),
            Write::add_with_id("vehicle", car.clone(), [("kind", t("car"))]),
            Write::add_with_id("todo", todo.clone(), [("title", t("Buy stamps"))]),
        ],
    )
    .unwrap();
    let timing = |set: &[(&'static str, Value)]| {
        let all = [
            "due",
            "before_event",
            "before_occurrence",
            "before_todo",
            "days_before",
            "repeats_every",
            "first_due",
            "appointment",
        ];
        group(all.iter().map(|k| {
            (
                *k,
                set.iter()
                    .find(|(n, _)| n == k)
                    .map(|(_, v)| v.clone())
                    .unwrap_or(Value::Null),
            )
        }))
    };
    let sam_ = || Who::person(sam());
    let set_timing = |v: Value| vec![Write::set("todo", todo.clone(), [("timing", v)])];
    let bad_timing = |a: &mut Store, v: Value| match refused(a, sam_(), Kind::Edit, set_timing(v)) {
        CoreError::BadTiming(p) => p,
        e => panic!("{e:?}"),
    };
    let other = t(&RowId::random().to_text());
    assert_eq!(
        bad_timing(
            &mut a,
            timing(&[("due", t("2027-01-01")), ("repeats_every", t("P8W"))])
        ),
        TimingProblem::MoreThanOneWay
    );
    assert_eq!(
        bad_timing(
            &mut a,
            timing(&[
                ("before_todo", other.clone()),
                ("before_event", other.clone())
            ])
        ),
        TimingProblem::MoreThanOneWay
    );
    assert_eq!(
        bad_timing(&mut a, timing(&[("days_before", Value::Number(3))])),
        TimingProblem::DaysBefore
    );
    assert_eq!(
        bad_timing(
            &mut a,
            timing(&[
                ("before_todo", other.clone()),
                ("days_before", Value::Number(-5))
            ])
        ),
        TimingProblem::DaysBefore
    );
    assert_eq!(
        bad_timing(&mut a, timing(&[("before_occurrence", t("2027-01-01"))])),
        TimingProblem::OccurrenceWithoutEvent
    );
    assert_eq!(
        bad_timing(&mut a, timing(&[("first_due", t("2027-01-01"))])),
        TimingProblem::NotRepeating
    );
    assert!(a
        .save(
            sam_(),
            Kind::Edit,
            set_timing(timing(&[
                ("before_todo", other),
                ("days_before", Value::Number(14))
            ]))
        )
        .is_ok());

    assert!(matches!(
        refused(&mut a, sam_(), Kind::Add, vec![Write::add_with_id("vehicle", person.clone(), [("make", t("Honda"))])]),
        CoreError::WrongEntityType { ref entity_type, .. } if entity_type == "person"
    ));
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Add,
            vec![Write::add_with_id(
                "vehicle",
                RowId::random(),
                [("make", t("Honda"))]
            )]
        ),
        CoreError::NoEntity { .. }
    ));
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Edit,
            vec![Write::set(
                "vehicle",
                person.clone(),
                [("make", t("Honda"))]
            )]
        ),
        CoreError::WrongEntityType { .. }
    ));
    let empty_time = group([
        ("starts", Value::Null),
        ("ends", Value::Null),
        ("all_day", Value::Null),
        ("time_zone", Value::Null),
        ("repeats", Value::Null),
    ]);
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Add,
            vec![Write::add("event", [("time", empty_time)])]
        ),
        CoreError::EmptyEventTime
    ));
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Edit,
            vec![Write::set("todo", RowId::random(), [("note", t("x"))])]
        ),
        CoreError::RowNotThere { .. }
    ));
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Edit,
            vec![Write::gone("todo", RowId::random())]
        ),
        CoreError::RowNotThere { .. }
    ));
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Join,
            vec![Write::set("todo", todo.clone(), [("note", t("j"))])]
        ),
        CoreError::BadKind(_)
    ));
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Remove,
            vec![Write::set("todo", todo.clone(), [("note", t("j"))])]
        ),
        CoreError::BadKind(_)
    ));
    assert!(matches!(
        refused(
            &mut a,
            sam_(),
            Kind::Calendar,
            vec![Write::set("todo", todo.clone(), [("note", t("c"))])]
        ),
        CoreError::CalendarByPerson
    ));
    assert!(matches!(
        refused(
            &mut a,
            Who::default(),
            Kind::Edit,
            vec![Write::set("todo", todo.clone(), [("note", t("n"))])]
        ),
        CoreError::NoWho
    ));
    // A set and an add of the same row in one save is fine; membership goes through its own door.
    let fresh = RowId::random();
    assert!(a
        .save(
            sam_(),
            Kind::Add,
            vec![
                Write::set("todo", fresh.clone(), [("note", t("n"))]),
                Write::add_with_id("todo", fresh, [("title", t("T"))])
            ]
        )
        .is_ok());
    // A join makes its own device's row (another device's isn't its to make).
    let device = RowId::from_bytes(*a.device_id().unwrap().as_bytes());
    let joined = a
        .save_membership(
            sam_(),
            Kind::Join,
            vec![Write::add_with_id(
                "device",
                device.clone(),
                [("name", t("Jo's iPhone")), ("adult", Value::Bool(true))],
            )],
        )
        .unwrap();
    assert_eq!(joined.entry.unwrap().kind, Kind::Join);
    assert!(a.row("device", &device).unwrap().is_some());
    assert!(matches!(
        a.save_membership(sam_(), Kind::Edit, vec![]),
        Err(CoreError::BadKind(_))
    ));
}

// Odd entries from elsewhere: no panic, and the store equals its rebuild.

#[test]
fn odd_entries_from_elsewhere_are_kept_without_harm() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let d = dev(0xa1);
    let row = rid(0x11);
    let changes = [
        vec![ch("chores_chore", &row, "title", t("x"))],
        vec![ch("device_state", &row, "device", t("x"))],
        vec![ch("log", &row, "kind", t("x"))],
        vec![ch("sqlite_master", &row, "sql", t("x"))],
        vec![
            ch("todo", &row, "colour", t("x")),
            ch("todo", &row, "title", t("T")),
        ],
        vec![ch("todo", &row, "id", t("zzz"))],
        vec![
            ch("vehicle", &row, "entity", t("zzz")),
            ch("vehicle", &row, "make", t("Honda")),
        ],
        vec![ch("entity", &row, "details", t("{}"))],
        vec![
            ch("todo", &row, "gone", t("maybe")),
            ch("todo", &row, "note", Value::Number(5)),
            ch("todo", &row, "who", Value::Bool(true)),
        ],
        vec![ch("todo", &RowId::HOUSEHOLD, "title", t("hh"))],
        vec![ch("todo", &row, "note", t(&"x".repeat(200_000)))],
    ];
    for (i, c) in changes.into_iter().enumerate() {
        let n = i as u64 + 1;
        let e = raw(
            EntryId::random(),
            Kind::Add,
            Some(sam()),
            d,
            n,
            START as u64 + n,
            0,
            None,
            1,
            c,
        );
        a.receive(&[incoming(&e, n, START)])[0].as_ref().unwrap();
    }
    let far = raw(
        EntryId::random(),
        Kind::Edit,
        Some(sam()),
        dev(0xb2),
        9_007_199_254_740_991,
        START as u64,
        0,
        None,
        1,
        vec![ch("todo", &row, "note", t("far"))],
    );
    assert_eq!(
        a.receive(&[incoming(&far, 99, START)])[0].as_ref().unwrap(),
        &Outcome::Waiting
    );
    let held = |json: &str, needs: u32, number: u64, id: u8| crate::Incoming {
        entry: Received::Held(HeldEntry {
            id: EntryId::from_bytes([id; 16]),
            device: dev(0xc3),
            number,
            clock: Clock::new(START as u64 + number, 0, dev(0xc3)).unwrap(),
            needs,
            json: json.into(),
        }),
        mailbox_number: 100 + number,
        stamp: Moment::from_millis(START).unwrap(),
    };
    a.receive(&[held("not json", 2, 1, 0x42)])[0]
        .as_ref()
        .unwrap();
    a.upgrade(2).unwrap();
    assert_eq!(a.held_count().unwrap(), 1);
    a.receive(&[held("{}", 1, 2, 0x43)])[0].as_ref().unwrap();
    let r = a.rebuild(dir.path().join("rb.sqlite")).unwrap();
    assert!(diff(&a, &r).is_empty(), "{:?}", diff(&a, &r));
}

#[test]
fn a_held_entry_whose_json_disagrees_with_its_fields_stays_held() {
    let dir = test_dir();
    let time = clock_at_start();
    let row = rid(0x11);
    let inner = raw(
        EntryId::from_bytes([0x42; 16]),
        Kind::Add,
        Some(sam()),
        dev(0xc3),
        7,
        START as u64 + 999,
        0,
        None,
        2,
        vec![ch("todo", &row, "title", t("x"))],
    );
    let json = String::from_utf8(inner.to_canonical_json().unwrap()).unwrap();
    let inc = crate::Incoming {
        entry: Received::Held(HeldEntry {
            id: inner.id,
            device: dev(0xc3),
            number: 1,
            clock: Clock::new(START as u64, 0, dev(0xc3)).unwrap(),
            needs: 2,
            json,
        }),
        mailbox_number: 1,
        stamp: Moment::from_millis(START).unwrap(),
    };
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    assert_eq!(a.receive(&[inc])[0].as_ref().unwrap(), &Outcome::Held);
    a.upgrade(2).unwrap();
    assert_eq!(a.held_count().unwrap(), 1);
    assert!(a.row("todo", &row).unwrap().is_none());
    let r = a.rebuild(dir.path().join("rb.sqlite")).unwrap();
    assert!(diff(&a, &r).is_empty());
}

// Finding 7: wrong variants of the code that the suite must catch.

fn todo_row(changes_title: &str, row: &RowId) -> Vec<homefellow_protocol::Change> {
    vec![
        ch("todo", row, "title", t(changes_title)),
        ch("todo", row, "gone", Value::Bool(false)),
    ]
}

#[test]
fn an_ignored_undo_takes_nothing_back() {
    let dir = test_dir();
    let time = clock_at_start();
    let (d, row) = (dev(0xa1), rid(0x11));
    let add = raw(
        EntryId::from_bytes([1; 16]),
        Kind::Add,
        Some(sam()),
        d,
        1,
        START as u64 + 100,
        0,
        None,
        1,
        todo_row("Buy stamps", &row),
    );
    // Its clock doesn't rise above the add's: ignored, so it counts for nothing.
    let undo = raw(
        EntryId::from_bytes([2; 16]),
        Kind::Undo,
        Some(sam()),
        d,
        2,
        START as u64 + 50,
        0,
        Some(add.id),
        1,
        vec![],
    );
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let out: Vec<_> = a
        .receive(&[incoming(&undo, 2, START), incoming(&add, 1, START)])
        .into_iter()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(out, vec![Outcome::Waiting, Outcome::Applied]);
    assert!(a.row("todo", &row).unwrap().is_some());
    assert!(a.snapshot().unwrap().tables["taken_back"].is_empty());
}

#[test]
fn upgrade_leaves_an_ignored_held_entry_unapplied() {
    let dir = test_dir();
    let time = clock_at_start();
    let (d, row) = (dev(0xa1), rid(0x11));
    let one = raw(
        EntryId::from_bytes([1; 16]),
        Kind::Add,
        Some(sam()),
        d,
        1,
        START as u64 + 100,
        0,
        None,
        1,
        todo_row("one", &row),
    );
    let two = raw(
        EntryId::from_bytes([2; 16]),
        Kind::Edit,
        Some(sam()),
        d,
        2,
        START as u64 + 50,
        0,
        None,
        2,
        vec![ch("todo", &row, "note", t("two"))],
    );
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let out: Vec<_> = a
        .receive(&[incoming(&one, 1, START), incoming(&two, 2, START)])
        .into_iter()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(out, vec![Outcome::Applied, Outcome::Ignored]);
    a.upgrade(2).unwrap();
    assert_eq!(
        a.row("todo", &row).unwrap().unwrap().get("note"),
        &Value::Null
    );
}

/// An entry a day ahead and an honest one, where the ahead entry's earliest stamp decides the winner.
fn stamp_case(first_stamp: i64, second_stamp: i64) -> Value {
    let dir = test_dir();
    let time = clock_at_start();
    let row = rid(0x11);
    let ahead = raw(
        EntryId::from_bytes([1; 16]),
        Kind::Add,
        Some(sam()),
        dev(0xa1),
        1,
        START as u64 + 86_400_000,
        0,
        None,
        1,
        todo_row("ahead", &row),
    );
    let honest = raw(
        EntryId::from_bytes([2; 16]),
        Kind::Edit,
        Some(jo()),
        dev(0xb2),
        1,
        START as u64 + 400_000,
        0,
        None,
        1,
        vec![ch("todo", &row, "title", t("honest"))],
    );
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    a.receive(&[
        incoming(&ahead, 1, first_stamp),
        incoming(&honest, 2, START + 400_000),
    ]);
    assert_eq!(
        a.receive(&[incoming(&ahead, 1, second_stamp)])[0]
            .as_ref()
            .unwrap(),
        &Outcome::Duplicate
    );
    let title = a.row("todo", &row).unwrap().unwrap().get("title").clone();
    let r = a.rebuild(dir.path().join("rb.sqlite")).unwrap();
    assert!(diff(&a, &r).is_empty());
    title
}

#[test]
fn of_two_stamps_the_earliest_is_kept() {
    // Told the early stamp first: a later one changes nothing.
    assert_eq!(stamp_case(START, START + 90_000_000), t("honest"));
}

#[test]
fn a_duplicate_teaches_its_earlier_stamp() {
    // Told a late stamp first: the duplicate's earlier stamp caps the entry ahead, and the honest one wins.
    assert_eq!(stamp_case(START + 90_000_000, START), t("honest"));
}

#[test]
fn receiving_a_held_entry_moves_the_clock_past_it() {
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    a.save(
        Who::person(sam()),
        Kind::Add,
        vec![Write::add("todo", [("title", t("x"))])],
    )
    .unwrap();
    let ahead = START as u64 + 60_000;
    let held = raw(
        EntryId::random(),
        Kind::Edit,
        Some(jo()),
        dev(0xb2),
        1,
        ahead,
        4,
        None,
        2,
        vec![ch("todo", &rid(1), "note", t("v2"))],
    );
    assert_eq!(
        a.receive(&[incoming(&held, 1, START + 60_000)])[0]
            .as_ref()
            .unwrap(),
        &Outcome::Held
    );
    let (hlc, _) = a.clock_state().unwrap();
    assert!((hlc.time(), hlc.counter()) > (ahead, 4), "{hlc:?}");
    let next = a
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("y"))])],
        )
        .unwrap()
        .entry
        .unwrap();
    assert!(next.clock.effective(None) > held.clock.effective(None));
}

#[test]
fn a_row_marked_gone_by_someone_else_is_not_there_once_its_add_is_undone() {
    // Only a standing `gone` = false keeps a row there; Jo's `gone` = true doesn't.
    let dir = test_dir();
    let time = clock_at_start();
    let mut a = Store::open(dir.path().join("a.sqlite"), opts(&time, 1)).unwrap();
    let add = a
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("Buy stmps"))])],
        )
        .unwrap();
    let id = add.ids[0].clone();
    time.fetch_add(1000, Ordering::SeqCst);
    a.save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::gone("todo", id.clone())],
    )
    .unwrap();
    assert_eq!(
        a.row("todo", &id).unwrap().unwrap().get("gone"),
        &Value::Bool(true)
    );
    a.undo(add.entry.unwrap().id, sam()).unwrap();
    assert!(a.row("todo", &id).unwrap().is_none());
}
