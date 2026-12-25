//! The promises in docs/sync.md, "What's promised, and tested", that need no network: one test each, named
//! after the promise. Also the order-and-repeats cases, crashes and restarts.

use homefellow_protocol::{
    Change, Clock, DeviceId, Entry, EntryId, Hlc, Kind, Line, Moment, NewEntry, Received, RowId,
    Value,
};

use super::harness::*;
use crate::store::{FailAt, FailPoint};
use crate::{group, schema, CoreError, Incoming, Outcome, Who, Write};

fn add_todo(w: &mut World, d: usize, title: &str) -> (RowId, Entry) {
    let s = w.save(
        d,
        Kind::Add,
        vec![Write::add("todo", [("title", t(title))])],
    );
    (s.ids[0].clone(), made(s))
}

fn incoming(e: &Entry, n: u64) -> Incoming {
    Incoming {
        entry: Received::Known(e.clone()),
        mailbox_number: n,
        stamp: Moment::from_millis(START + n as i64 * 1000).unwrap(),
    }
}

fn permutations<T: Clone>(v: &[T]) -> Vec<Vec<T>> {
    if v.len() <= 1 {
        return vec![v.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..v.len() {
        let mut rest = v.to_vec();
        let first = rest.remove(i);
        for mut p in permutations(&rest) {
            p.insert(0, first.clone());
            out.push(p);
        }
    }
    out
}

/// A small history delivered in every order to fresh devices (or, past four entries, in thirty seeded orders).
fn every_order_gives_one_result(entries: &[Incoming]) {
    let mut first = None;
    let orders = if entries.len() <= 4 {
        permutations(entries)
    } else {
        let mut rng = Rng::new(entries.len() as u64);
        (0..30)
            .map(|_| {
                let mut v = entries.to_vec();
                rng.shuffle(&mut v);
                v
            })
            .collect()
    };
    for order in orders {
        let mut w = World::new(&[eli()]);
        deliver(w.store(0), &order);
        let snap = w.devices[0].store.snapshot().unwrap();
        match &first {
            None => first = Some(snap),
            Some(f) => assert!(&snap == f, "differs in {:?}", snap.differences(f)),
        }
    }
}

#[test]
fn the_same_entries_give_the_same_tables_on_every_device() {
    let mut w = World::new(&[sam(), jo(), sam()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    w.save(
        1,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("note", t("at the post office"))],
        )],
    );
    w.save(
        2,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo,
            [("title", t("Buy forever stamps"))],
        )],
    );
    w.sync();
    w.assert_converged();
}

#[test]
fn the_order_entries_arrive_in_doesnt_matter() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Buy stmps");
    w.sync();
    let jos = made(w.save(
        1,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Buy stamps"))],
        )],
    ));
    let about = made(w.save(
        1,
        Kind::Add,
        vec![Write::add(
            "todo_about",
            [
                ("todo", t(&todo.to_text())),
                ("entity", t(&eli().to_text())),
            ],
        )],
    ));
    let undo = w.store(0).undo(add.id, sam()).unwrap();
    every_order_gives_one_result(&[
        incoming(&add, 1),
        incoming(&jos, 2),
        incoming(&about, 3),
        incoming(&undo, 4),
    ]);
}

#[test]
fn applying_an_entry_twice_changes_nothing() {
    let mut w = World::new(&[sam(), jo()]);
    let (_, add) = add_todo(&mut w, 0, "Buy stamps");
    assert_eq!(
        deliver(w.store(1), &[incoming(&add, 1)]),
        vec![Outcome::Applied]
    );
    let before = w.devices[1].store.snapshot().unwrap();
    let clock = w.devices[1].store.clock_state().unwrap();
    assert_eq!(
        deliver(w.store(1), &[incoming(&add, 1), incoming(&add, 1)]),
        vec![Outcome::Duplicate, Outcome::Duplicate]
    );
    assert_eq!(w.devices[1].store.snapshot().unwrap(), before);
    assert_eq!(w.devices[1].store.clock_state().unwrap(), clock);
}

#[test]
fn undo_never_takes_back_someone_elses_work() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    let sams = made(w.save(
        0,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("note", t("Sam's note"))],
        )],
    ));
    w.advance(10);
    let jos = made(w.save(
        1,
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("note", t("Jo's note"))])],
    ));
    let jos_title = made(w.save(
        1,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Buy forever stamps"))],
        )],
    ));
    let sams_undo = w.store(0).undo(sams.id, sam()).unwrap();
    // Jo tries to undo Sam's: it counts for nothing.
    let jos_bad_undo = w.store(1).undo(sams.id, jo()).unwrap();
    let all = [
        incoming(&add, 1),
        incoming(&sams, 2),
        incoming(&jos, 3),
        incoming(&jos_title, 4),
        incoming(&sams_undo, 5),
        incoming(&jos_bad_undo, 6),
    ];
    every_order_gives_one_result(&all);
    let mut fresh = World::new(&[eli()]);
    deliver(fresh.store(0), &all);
    let row = fresh.row(0, "todo", &todo).unwrap();
    assert_eq!(
        (row.get("note"), row.get("title")),
        (&t("Jo's note"), &t("Buy forever stamps"))
    );
}

#[test]
fn checking_for_a_prior_undo_does_not_scan_unrelated_entries() {
    let mut w = World::new(&[sam()]);
    let (_, added) = add_todo(&mut w, 0, "Pears");
    let undo = w.store(0).undo(added.id, sam()).unwrap();
    let probe = |w: &mut World| {
        let mut statement = w
            .store(0)
            .conn
            .prepare(crate::apply::APPLIED_UNDOS)
            .unwrap();
        let matches = statement
            .query_map([added.id.to_text()], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(matches, [undo.id.to_text()]);
        statement.get_status(rusqlite::StatementStatus::VmStep)
    };
    let before = probe(&mut w);
    for i in 0..128 {
        add_todo(&mut w, 0, &format!("Unrelated task {i}"));
    }
    let after = probe(&mut w);
    // A VM step count is independent of disk timing and host load. Allow
    // planner differences but reject a lookup growing with every task.
    println!("Undo lookup {before} to {after} SQLite steps");
    assert!(
        after <= before * 2,
        "Undo lookup grew from {before} to {after}"
    );
}

#[test]
fn undoing_an_add_removes_the_row() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Buy stmps");
    w.sync();
    let jos = made(w.save(
        1,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Buy stamps")), ("note", t("x"))],
        )],
    ));
    let undo = w.store(0).undo(add.id, sam()).unwrap();
    every_order_gives_one_result(&[incoming(&add, 1), incoming(&jos, 2), incoming(&undo, 3)]);
    w.sync();
    for d in 0..2 {
        assert!(w.row(d, "todo", &todo).is_none());
    }
}

#[test]
fn values_that_belong_together_stay_together() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Groom Biscuit");
    deliver(w.store(1), &[incoming(&add, 1)]);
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
    let timing = |set: &[(&str, Value)]| {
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
    let a = made(w.save(
        0,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("timing", timing(&[("due", t("2027-01-15"))]))],
        )],
    ));
    let b = made(w.save(
        1,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("timing", timing(&[("repeats_every", t("P8W"))]))],
        )],
    ));
    let all_in = [incoming(&add, 1), incoming(&a, 2), incoming(&b, 3)];
    every_order_gives_one_result(&all_in);
    let mut fresh = World::new(&[eli()]);
    deliver(fresh.store(0), &all_in);
    let row = fresh.row(0, "todo", &todo).unwrap();
    let whole_a = row.get("due") == &t("2027-01-15") && row.get("repeats_every") == &Value::Null;
    let whole_b = row.get("due") == &Value::Null && row.get("repeats_every") == &t("P8W");
    assert!(
        whole_a ^ whole_b,
        "one whole timing, never half of each: {row:?}"
    );
}

#[test]
fn a_device_can_tell_when_its_missing_something() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, e1) = add_todo(&mut w, 0, "Buy stamps");
    let e2 = made(w.save(
        0,
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("note", t("2"))])],
    ));
    let e3 = made(w.save(
        0,
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("note", t("3"))])],
    ));
    let sams = e1.device;
    // The second is withheld.
    assert_eq!(
        deliver(w.store(1), &[incoming(&e1, 1), incoming(&e3, 3)]),
        vec![Outcome::Applied, Outcome::Waiting]
    );
    let p = w.devices[1].store.progress().unwrap()[&sams];
    assert_eq!((p.in_order, p.highest), (1, 3));
    assert_eq!(
        w.row(1, "todo", &todo).unwrap().get("note"),
        &Value::Null,
        "the third waits for the second"
    );
    assert_eq!(
        deliver(w.store(1), &[incoming(&e2, 2)]),
        vec![Outcome::Applied]
    );
    let p = w.devices[1].store.progress().unwrap()[&sams];
    assert_eq!((p.in_order, p.highest), (3, 3));
    assert_eq!(w.row(1, "todo", &todo).unwrap().get("note"), &t("3"));
}

#[test]
fn a_stamp_that_preserves_the_effective_clock_does_not_rewrite_the_todo() {
    let mut w = World::new(&[sam()]);
    let (_, added) = add_todo(&mut w, 0, "Pears");
    let now = w.now();
    let s = w.store(0);
    let before = s.conn.total_changes();
    s.stamped(&[added.id], now, 10).unwrap();
    let writes = s.conn.total_changes() - before;
    let recorded = |s: &crate::Store| {
        s.conn
            .query_row(
                "SELECT stamp, mailbox FROM entry_state WHERE log = ?1",
                [added.id.to_text()],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
            )
            .unwrap()
    };
    assert_eq!(recorded(s), (now.as_millis(), 10));
    assert!(
        writes <= 2,
        "wrote {writes} rows for one stamp and mailbox number"
    );
    let earlier = Moment::from_millis(now.as_millis() - 1000).unwrap();
    let before = s.conn.total_changes();
    s.stamped(&[added.id], earlier, 11).unwrap();
    assert_eq!(recorded(s), (earlier.as_millis(), 10));
    assert_eq!(s.conn.total_changes() - before, 1);
}

#[test]
fn a_clock_set_ahead_doesnt_win_for_long() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    w.devices[1]
        .offset
        .store(60 * 60 * 1000, std::sync::atomic::Ordering::SeqCst);
    w.save(
        1,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("an hour ahead"))],
        )],
    );
    w.sync();
    w.advance(6 * 60 * 1000);
    w.save(
        0,
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("six minutes later"))],
        )],
    );
    w.sync();
    for d in 0..2 {
        assert_eq!(
            text_of(&w.row(d, "todo", &todo), "title").as_deref(),
            Some("six minutes later")
        );
    }
    w.assert_converged();
}

#[test]
fn an_older_version_holds_what_it_doesnt_understand() {
    let mut w = World::new(&[sam()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    let device = DeviceId::random();
    let mut newer = NewEntry::edit(
        jo(),
        vec![Change::new(
            Line::plain("todo", todo.clone(), "title").unwrap(),
            "newer",
        )],
    )
    .finish(device, 1, &mut Hlc::default(), w.now())
    .unwrap();
    newer.needs = 2;
    let before = w.devices[0].store.snapshot().unwrap();
    assert_eq!(
        deliver(w.store(0), &[incoming(&newer, 1)]),
        vec![Outcome::Held]
    );
    let after = w.devices[0].store.snapshot().unwrap();
    // Only the record of what's held changed: no table, no winner, nothing in `log`.
    assert_eq!(
        after.differences(&before),
        vec![
            "device_seq".to_string(),
            "entry_state".into(),
            "held".into()
        ]
    );
    assert_eq!(
        text_of(&w.row(0, "todo", &todo), "title").as_deref(),
        Some("Buy stamps")
    );
}

#[test]
fn a_new_device_ends_up_the_same_as_the_others() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    w.save(
        1,
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("note", t("x"))])],
    );
    w.store(0).undo(add.id, sam()).unwrap();
    add_todo(&mut w, 1, "Change the filter");
    w.sync();
    let late = w.add_device(eli(), 1);
    w.collect(late);
    w.assert_converged();
}

#[test]
fn private_tables_never_leave_the_device() {
    let mut w = World::new(&[sam(), jo()]);
    w.store(0).local_set("ask_model", "small").unwrap();
    add_todo(&mut w, 0, "Buy stamps");
    w.save(
        0,
        Kind::Add,
        vec![Write::add(
            "entity",
            [("type", t("person")), ("name", t("Eli"))],
        )],
    );
    w.sync();
    let shared: Vec<&str> = schema::TABLES.iter().map(|t| t.name).collect();
    for i in &w.mailbox {
        let Received::Known(e) = &i.entry else {
            panic!()
        };
        for c in &e.changes {
            assert!(
                shared.contains(&c.line.table()),
                "{} was sent",
                c.line.table()
            );
        }
    }
    assert_eq!(w.devices[1].store.local_get("ask_model").unwrap(), None);
}

// Order and repeats.

#[test]
fn an_entry_about_a_row_that_arrives_before_the_row_is_kept_and_shows_once_it_does() {
    let mut w = World::new(&[sam(), jo(), eli()]);
    let honda = RowId::random();
    let add = made(w.save(
        0,
        Kind::Add,
        vec![Write::add_with_id(
            "entity",
            honda.clone(),
            [("type", t("vehicle")), ("name", t("the Honda"))],
        )],
    ));
    // Jo, having seen the Honda, adds a to-do about it.
    deliver(w.store(1), &[incoming(&add, 1)]);
    let (todo, todo_add) = add_todo(&mut w, 1, "Renew the Honda's registration");
    let about = made(w.save(
        1,
        Kind::Add,
        vec![Write::add(
            "todo_about",
            [
                ("todo", t(&todo.to_text())),
                ("entity", t(&honda.to_text())),
            ],
        )],
    ));
    let plate = made(w.save(
        1,
        Kind::Edit,
        vec![Write::add_with_id(
            "vehicle",
            honda.clone(),
            [("plate", t("ABC 123"))],
        )],
    ));
    // Eli's device gets Jo's first.
    deliver(
        w.store(2),
        &[
            incoming(&todo_add, 2),
            incoming(&about, 3),
            incoming(&plate, 4),
        ],
    );
    assert!(
        w.row(2, "vehicle", &honda).is_none(),
        "the vehicle row follows its entity"
    );
    assert!(w
        .row(2, "todo_about", &RowId::todo_about(&todo, &honda))
        .is_some());
    deliver(w.store(2), &[incoming(&add, 1)]);
    assert_eq!(
        text_of(&w.row(2, "vehicle", &honda), "plate").as_deref(),
        Some("ABC 123")
    );
}

#[test]
fn an_undo_that_arrives_before_its_entry_waits_for_it() {
    // Sam's phone adds; Sam's tablet, having seen it, undoes it; Jo's device hears of the undo first.
    let mut w = World::new(&[sam(), sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Buy stamps");
    deliver(w.store(1), &[incoming(&add, 1)]);
    let undo = w.store(1).undo(add.id, sam()).unwrap();
    assert_eq!(
        deliver(w.store(2), &[incoming(&undo, 2)]),
        vec![Outcome::Applied]
    );
    assert_eq!(
        deliver(w.store(2), &[incoming(&add, 1)]),
        vec![Outcome::Applied]
    );
    assert!(w.row(2, "todo", &todo).is_none());
    assert!(w.row(0, "todo", &todo).is_some());
    deliver(w.store(0), &[incoming(&undo, 2)]);
    assert!(w.row(0, "todo", &todo).is_none());
}

#[test]
fn two_devices_given_the_same_out_of_order_clocks_ignore_the_same_entries() {
    // A device whose second and third entries don't rise above its first.
    let device = DeviceId::random();
    let todo = RowId::random();
    let entry = |number: u64, time: u64, title: &str| Entry {
        id: EntryId::random(),
        kind: if number == 1 { Kind::Add } else { Kind::Edit },
        by: Some(jo()),
        actor: None,
        device,
        number,
        at: Moment::from_millis(START).unwrap(),
        clock: Clock::new(time, 0, device).unwrap(),
        undoes: None,
        needs: 1,
        audience: homefellow_protocol::Audience::Household,
        rank: 0,
        changes: vec![Change::new(
            Line::plain("todo", todo.clone(), "title").unwrap(),
            title,
        )],
    };
    let base = START as u64;
    let es = [
        entry(1, base + 100, "one"),
        entry(2, base + 50, "two"),
        entry(3, base + 100, "three"),
        entry(4, base + 101, "four"),
    ];
    let ins: Vec<_> = es
        .iter()
        .enumerate()
        .map(|(i, e)| incoming(e, i as u64 + 1))
        .collect();
    let mut w = World::new(&[sam(), eli()]);
    let mut reversed = ins.clone();
    reversed.reverse();
    deliver(w.store(0), &ins);
    deliver(w.store(1), &reversed);
    w.assert_converged();
    let h = w.devices[0]
        .store
        .history(&Line::plain("todo", todo.clone(), "title").unwrap())
        .unwrap();
    let standing: Vec<_> = h.iter().map(|i| (i.value.clone(), i.standing)).collect();
    assert!(standing.contains(&(t("two"), crate::Standing::Ignored)));
    assert!(standing.contains(&(t("three"), crate::Standing::Ignored)));
    assert!(standing.contains(&(t("four"), crate::Standing::Winning)));
    // An ignored entry is still in the record.
    assert!(w.devices[0].store.entry(&es[1].id).unwrap().is_some());
}

// Crashes and restarts.

#[test]
fn a_save_interrupted_part_way_leaves_nothing() {
    for at in [FailAt::AfterRecord, FailAt::BeforeCommit] {
        let mut w = World::new(&[sam()]);
        let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
        let before = (
            w.devices[0].store.snapshot().unwrap(),
            w.devices[0].store.clock_state().unwrap(),
        );
        w.store(0).fail = Some(FailPoint::Save(at));
        let r = w.store(0).save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set("todo", todo.clone(), [("note", t("x"))])],
        );
        assert!(matches!(r, Err(CoreError::Injected)));
        assert!(matches!(
            w.store(0).undo(EntryId::random(), sam()),
            Err(CoreError::Injected)
        ));
        assert_eq!(
            (
                w.devices[0].store.snapshot().unwrap(),
                w.devices[0].store.clock_state().unwrap()
            ),
            before
        );
        assert_eq!(w.devices[0].store.unsent().unwrap().len(), 1);
        w.store(0).fail = None;
        let e = made(w.save(
            0,
            Kind::Edit,
            vec![Write::set("todo", todo, [("note", t("x"))])],
        ));
        assert_eq!(e.number, 2);
    }
}

#[test]
fn a_receive_interrupted_part_way_leaves_nothing() {
    for at in [FailAt::AfterRecord, FailAt::BeforeCommit] {
        let mut w = World::new(&[sam(), jo()]);
        let (todo, add) = add_todo(&mut w, 0, "Buy stamps");
        let before = (
            w.devices[1].store.snapshot().unwrap(),
            w.devices[1].store.clock_state().unwrap(),
        );
        w.store(1).fail = Some(FailPoint::Receive(at));
        assert!(matches!(
            w.store(1).receive(&[incoming(&add, 1)])[0],
            Err(CoreError::Injected)
        ));
        assert_eq!(
            (
                w.devices[1].store.snapshot().unwrap(),
                w.devices[1].store.clock_state().unwrap()
            ),
            before
        );
        w.store(1).fail = None;
        assert_eq!(
            deliver(w.store(1), &[incoming(&add, 1)]),
            vec![Outcome::Applied]
        );
        assert!(w.row(1, "todo", &todo).is_some());
    }
}

#[test]
fn after_a_restart_the_device_id_clock_and_count_carry_on_and_nothing_is_lost() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    w.save(
        0,
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("note", t("x"))])],
    );
    w.sync();
    w.save(
        0,
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("note", t("unsent"))])],
    );
    let id = w.devices[0].store.device_id().unwrap();
    let (clock, count) = w.devices[0].store.clock_state().unwrap();
    let snap = w.devices[0].store.snapshot().unwrap();
    w.restart(0, 1);
    assert_eq!(w.devices[0].store.device_id().unwrap(), id);
    assert_eq!(w.devices[0].store.clock_state().unwrap(), (clock, count));
    assert_eq!(w.devices[0].store.snapshot().unwrap(), snap);
    assert_eq!(w.devices[0].store.unsent().unwrap().len(), 1);
    // The device's clock went back while it was off: its next entry still comes after its last.
    w.devices[0]
        .offset
        .store(-60_000, std::sync::atomic::Ordering::SeqCst);
    let e = made(w.save(
        0,
        Kind::Edit,
        vec![Write::set("todo", todo, [("note", t("after"))])],
    ));
    assert_eq!(e.number, count + 1);
    assert!(e.clock > Clock::new(clock.time(), clock.counter(), id).unwrap());
    w.sync();
    w.assert_converged();
}
