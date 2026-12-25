//! All thirteen household steps, in order, inside one process with the real mailbox: once on a
//! clean line, and once with every answer at risk of being delayed, lost or repeated, collecting cut off in
//! the middle, and every device restarted between steps. Both must end the same way.

use homefellow_core::{keys::key_ring, Event, Status, SyncError, Write};
use homefellow_protocol::mailbox::{Request, SendBundle};
use homefellow_protocol::{Bundle, Kind, RowId, Value};
use homefellow_sim::{is_offline, retry, timing, Interference, Sim, SimDevice};

use crate::common::*;

const DAY: i64 = 24 * 60 * 60 * 1000;

struct Line {
    interference: Interference,
    restart: bool,
    seed: u64,
}

/// What the run ends with, to compare a clean run with a rough one.
#[derive(Debug, PartialEq)]
struct End {
    titles: Vec<Option<String>>,
    ticks: usize,
    timing: Value,
    held_before_update: u64,
    note: Value,
    members: usize,
    key_number: u32,
}

fn tries(line: &Line) -> usize {
    if line.interference == Interference::NONE {
        1
    } else {
        200
    }
}

fn set_line(line: &Line, devices: &mut [&mut SimDevice]) {
    for d in devices {
        d.wire.set_interference(line.interference);
    }
}

/// Between steps: on the rough line, every device is closed and opened again.
fn between(line: &Line, devices: &mut [&mut SimDevice]) {
    if line.restart {
        for d in devices.iter_mut() {
            d.restart();
        }
    }
}

fn run(line: Line) -> End {
    let n = tries(&line);
    let mut sim = Sim::new(line.seed, 2);
    let mut sam = sim.device("sam");
    let mut jo = sim.device("jo");
    set_line(&line, &mut [&mut sam, &mut jo]);

    // 1. Sam's device starts a household, adds the family and sets the recovery code.
    retry(n, || {
        sam.dev()
            .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
            .map(|_| ())
    })
    .unwrap();
    save(
        &mut sam,
        sam_p(),
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                sam_p(),
                [("type", t("person")), ("name", t("Sam"))],
            ),
            Write::add_with_id("entity", jo_p(), [("type", t("person")), ("name", t("Jo"))]),
        ],
    );
    let words = retry(n, || sam.dev().set_recovery()).unwrap();
    assert_eq!(words.split(' ').count(), 24);
    assert_eq!(
        sam.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(words.as_str())
    );
    sam.dev().recovery_shown().unwrap();
    // No longer waiting to be written down, but still to be had on request: the key is kept on Sam's device.
    assert!(!sam.dev().recovery_waiting().unwrap());
    assert_eq!(
        sam.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(words.as_str())
    );
    settle(&mut [&mut sam]);
    assert!(matches!(
        sam.status(),
        Status::Member {
            adult: Some(true),
            ..
        }
    ));
    between(&line, &mut [&mut sam]);

    // 2. Sam invites Jo with a one-time code. Jo's device joins and has what Sam's has.
    let invite = retry(n, || sam.dev().invite(true)).unwrap();
    let text = invite.to_text();
    retry(n, || {
        jo.dev()
            .join(&text, "Jo's iPhone", Some(jo_p()).into())
            .map(|_| ())
    })
    .unwrap();
    let reports = settle(&mut [&mut sam, &mut jo]);
    assert!(reports
        .iter()
        .flat_map(|r| &r.events)
        .any(|e| matches!(e, Event::Joined { adult: true, .. })));
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(
        row(jo.dev().store(), "household", &RowId::HOUSEHOLD)
            .unwrap()
            .get("name"),
        &t("The Riveras")
    );
    assert_eq!(jo.dev().store().rows("device", false).unwrap().len(), 2);
    between(&line, &mut [&mut sam, &mut jo]);

    // 3. Sam adds a to-do. It appears on Jo's.
    sim.advance(60_000);
    let todo = save(
        &mut sam,
        sam_p(),
        Kind::Add,
        vec![Write::add(
            "todo",
            [("title", t("Take Biscuit to the vet"))],
        )],
    )
    .ids[0]
        .clone();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        title(&mut jo, &todo).as_deref(),
        Some("Take Biscuit to the vet")
    );
    agree(&mut [&mut sam, &mut jo]);
    between(&line, &mut [&mut sam, &mut jo]);

    // 4. Both go offline. Sam ticks it. Jo renames it. Both come back and agree.
    sim.advance(60_000);
    sam.wire.set_offline(true);
    jo.wire.set_offline(true);
    let tick = save(
        &mut sam,
        sam_p(),
        Kind::Done,
        vec![Write::add(
            "todo_done",
            [
                ("todo", t(&todo.to_text())),
                ("on", t("2026-12-02")),
                ("by", t(&sam_p().to_text())),
            ],
        )],
    );
    let tick = tick.entry.unwrap().id;
    sim.advance(1_000);
    save(
        &mut jo,
        jo_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Take Biscuit to the vet, Tuesday"))],
        )],
    );
    assert!(sam.dev().sync().unwrap().stopped.is_some());
    sam.wire.set_offline(false);
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(
        title(&mut sam, &todo).as_deref(),
        Some("Take Biscuit to the vet, Tuesday")
    );
    assert_eq!(jo.dev().store().rows("todo_done", false).unwrap().len(), 1);
    between(&line, &mut [&mut sam, &mut jo]);

    // 5. Both go offline. Both rename it. Both come back and agree on the later one.
    sim.advance(60_000);
    sam.wire.set_offline(true);
    jo.wire.set_offline(true);
    save(
        &mut sam,
        sam_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Vet: Biscuit's shots"))],
        )],
    );
    sim.advance(1_000);
    save(
        &mut jo,
        jo_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Vet: Biscuit's booster"))],
        )],
    );
    sam.wire.set_offline(false);
    jo.wire.set_offline(false);
    settle(&mut [&mut jo, &mut sam]);
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(
        title(&mut sam, &todo).as_deref(),
        Some("Vet: Biscuit's booster")
    );
    between(&line, &mut [&mut sam, &mut jo]);

    // 6. Both go offline. Sam changes its timing to a date. Jo changes it to repeat. One whole timing wins.
    sim.advance(60_000);
    sam.wire.set_offline(true);
    jo.wire.set_offline(true);
    let dated = timing(&[("due", t("2027-01-15"))]);
    let repeating = timing(&[("repeats_every", t("P8W")), ("first_due", t("2027-02-01"))]);
    save(
        &mut sam,
        sam_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("timing", dated.clone())],
        )],
    );
    sim.advance(1_000);
    save(
        &mut jo,
        jo_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("timing", repeating.clone())],
        )],
    );
    sam.wire.set_offline(false);
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let row6 = row(sam.dev().store(), "todo", &todo).unwrap();
    assert_eq!(row6.get("repeats_every"), &t("P8W"));
    assert_eq!(
        row6.get("due"),
        &Value::Null,
        "one whole timing, never half of each"
    );
    between(&line, &mut [&mut sam, &mut jo]);

    // 7. Sam adds a second to-do by mistake. Jo edits it. Sam undoes the add. It's gone on both.
    sim.advance(60_000);
    let oops = save(
        &mut sam,
        sam_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Buy dog fod"))])],
    );
    let (oops_id, oops_entry) = (oops.ids[0].clone(), oops.entry.unwrap().id);
    settle(&mut [&mut sam, &mut jo]);
    save(
        &mut jo,
        jo_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            oops_id.clone(),
            [("title", t("Buy dog food"))],
        )],
    );
    settle(&mut [&mut jo, &mut sam]);
    sam.dev().store_mut().undo(oops_entry, sam_p()).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert!(title(&mut sam, &oops_id).is_none());
    assert!(title(&mut jo, &oops_id).is_none());
    agree(&mut [&mut sam, &mut jo]);
    between(&line, &mut [&mut sam, &mut jo]);

    // 8. Sam undoes his tick while Jo's device is off. Jo's comes back and agrees.
    sim.advance(60_000);
    jo.wire.set_offline(true);
    sam.dev().store_mut().undo(tick, sam_p()).unwrap();
    settle(&mut [&mut sam]);
    jo.wire.set_offline(false);
    settle(&mut [&mut jo, &mut sam]);
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(jo.dev().store().rows("todo_done", false).unwrap().len(), 0);

    // 9. Both apps are closed and reopened. Nothing is lost.
    let before = (sam.snapshot(), jo.snapshot());
    sam.restart();
    jo.restart();
    assert_eq!((sam.snapshot(), jo.snapshot()), before);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);

    // 10. A third device is invited: Sam's new phone. Sam's old phone is removed while Jo is offline with an
    // unsent change, already sealed with the old key. Jo's change still arrives, sealed with the new key, and
    // the removed phone can read nothing sent after.
    sim.advance(60_000);
    let mut new = sim.device("sam-new");
    new.wire.set_interference(line.interference);
    let invite = retry(n, || sam.dev().invite(true)).unwrap();
    let text = invite.to_text();
    retry(n, || {
        new.dev()
            .join(&text, "Sam's new iPhone", Some(sam_p()).into())
            .map(|_| ())
    })
    .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut new]);
    agree(&mut [&mut sam, &mut jo, &mut new]);
    let jos_change = save(
        &mut jo,
        jo_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("note", t("Bring the vaccination card"))],
        )],
    )
    .entry
    .unwrap()
    .id;
    jo.wire.block(&[SendBundle::PATH]);
    let _ = jo.dev().sync();
    jo.wire.set_offline(true);
    jo.wire.block(&[]);
    let old_id = sam.dev().device_id().unwrap();
    let removal_at = sim.bundles().len();
    retry(n, || {
        new.dev().remove_device(old_id, Some(sam_p())).map(|_| ())
    })
    .unwrap();
    settle(&mut [&mut new]);
    jo.wire.set_offline(false);
    settle(&mut [&mut jo, &mut new]);
    agree(&mut [&mut jo, &mut new]);
    assert_eq!(
        row(new.dev().store(), "todo", &todo).unwrap().get("note"),
        &t("Bring the vaccination card")
    );
    assert!(new.dev().store().entry(&jos_change).unwrap().is_some());
    let after: Vec<Bundle> = sim.bundles().split_off(removal_at);
    let jo_id = jo.dev().device_id().unwrap();
    assert!(
        after.iter().any(|b| b.device == jo_id && b.key_number == 2),
        "Jo's change went out under the new key"
    );
    // Once Jo knew of the removal, nothing sealed with the old key left it.
    assert!(
        !after.iter().any(|b| b.device == jo_id && b.key_number < 2),
        "no old-key bytes from Jo after the removal"
    );
    // The removed phone holds everything it ever had, the old key included, and every bundle sent since: it
    // opens none of them.
    let old_ring = key_ring(&sam.keys).unwrap();
    assert!(old_ring.get(1).is_ok());
    assert!(!after.is_empty());
    for b in &after {
        assert!(
            b.open(&old_ring).is_err(),
            "the removed phone can open nothing sent after its removal"
        );
    }
    // The removed phone can't collect or send any more.
    save(
        &mut sam,
        sam_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("From the old phone"))],
        )],
    );
    let mut r = sam.dev().sync().unwrap();
    for _ in 0..n {
        if r.stopped != Some(homefellow_core::Stop::Offline) {
            break;
        }
        r = sam.dev().sync().unwrap();
    }
    assert!(
        r.sent.is_empty()
            && matches!(
                r.stopped,
                Some(homefellow_core::Stop::NotAMember | homefellow_core::Stop::Removed)
            ),
        "expected removed phone to learn it is no longer a member, got {r:?}"
    );
    settle(&mut [&mut jo, &mut new]);
    assert_eq!(
        title(&mut jo, &todo).as_deref(),
        Some("Vet: Biscuit's booster")
    );
    between(&line, &mut [&mut jo, &mut new]);

    // 11. Jo's device, with its clock set a day ahead, makes a change. It doesn't win forever.
    sim.advance(60_000);
    jo.set_clock_offset(DAY);
    save(
        &mut jo,
        jo_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Jo, from tomorrow"))],
        )],
    );
    settle(&mut [&mut jo, &mut new]);
    assert_eq!(title(&mut new, &todo).as_deref(), Some("Jo, from tomorrow"));
    sim.advance(10 * 60_000);
    save(
        &mut new,
        sam_p(),
        Kind::Edit,
        vec![Write::set(
            "todo",
            todo.clone(),
            [("title", t("Vet on Tuesday at 9"))],
        )],
    );
    settle(&mut [&mut new, &mut jo]);
    agree(&mut [&mut jo, &mut new]);
    assert_eq!(
        title(&mut jo, &todo).as_deref(),
        Some("Vet on Tuesday at 9")
    );
    jo.set_clock_offset(0);
    between(&line, &mut [&mut jo, &mut new]);

    // 12. One device runs an older version of the rules and holds, without applying, an entry it doesn't
    // understand. Jo's app is updated first and makes an entry needing the next version.
    sim.advance(60_000);
    let next_rules = homefellow_protocol::RULES_VERSION + 1;
    jo.upgrade(next_rules);
    jo.dev()
        .store_mut()
        .save_needing(
            homefellow_core::Who::person(jo_p()),
            Kind::Edit,
            vec![Write::set(
                "todo",
                todo.clone(),
                [("note", t("Ask about the booster"))],
            )],
            next_rules,
        )
        .unwrap();
    let reports = settle(&mut [&mut jo, &mut new]);
    assert!(reports
        .iter()
        .flat_map(|r| &r.events)
        .any(|e| matches!(e, Event::EntryHeld { .. })));
    let held_before_update = new.dev().store().held_count().unwrap();
    assert_eq!(
        row(new.dev().store(), "todo", &todo).unwrap().get("note"),
        &t("Bring the vaccination card")
    );
    assert_eq!(
        row(jo.dev().store(), "todo", &todo).unwrap().get("note"),
        &t("Ask about the booster")
    );
    new.upgrade(next_rules);
    agree(&mut [&mut jo, &mut new]);
    between(&line, &mut [&mut jo, &mut new]);

    // 13. Every device is lost. A new one recovers the household with the recovery code alone: the code as it is
    // now, since removing Sam's old phone (an adult's) replaced it. Every adult's device holds it: Jo's and Sam's
    // new phone show the same words.
    let words = new
        .dev()
        .recovery_words()
        .unwrap()
        .expect("an adult's device shows the words")
        .to_string();
    assert_eq!(
        jo.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(words.as_str())
    );
    assert!(
        sam.dev().recovery_words().unwrap().is_none(),
        "the removed phone shows nothing"
    );
    sim.advance(60_000);
    let mut found = sim.device("sam-replacement");
    found.wire.set_interference(line.interference);
    found.rules_version = next_rules;
    found.restart();
    // Recovering is rate-limited at the mailbox: a device asked to wait waits.
    for attempt in 0.. {
        match found.dev().recover(
            ADDRESS,
            &words,
            "Sam's replacement iPhone",
            Some(sam_p()).into(),
        ) {
            Ok(_) => break,
            Err(SyncError::WaitUntil(until)) => {
                sim.advance(until.as_millis() - sim.now().as_millis() + 1)
            }
            Err(e) if is_offline(&e) && attempt < n => {}
            Err(e) => panic!("recovering failed: {e}"),
        }
    }
    // The lost devices are only looked at, to compare: Jo's collects the replacement's joining.
    settle(&mut [&mut found, &mut jo]);
    agree(&mut [&mut found, &mut jo]);
    assert!(matches!(
        found.status(),
        Status::Member {
            adult: Some(true),
            ..
        }
    ));

    let list = found.dev().members().unwrap().unwrap();
    End {
        titles: vec![title(&mut found, &todo), title(&mut found, &oops_id)],
        ticks: found.dev().store().rows("todo_done", false).unwrap().len(),
        timing: row(found.dev().store(), "todo", &todo)
            .unwrap()
            .get("repeats_every")
            .clone(),
        held_before_update,
        note: row(found.dev().store(), "todo", &todo)
            .unwrap()
            .get("note")
            .clone(),
        members: list.current().count(),
        key_number: list.key_number,
    }
}

fn expected() -> End {
    End {
        titles: vec![Some("Vet on Tuesday at 9".into()), None],
        ticks: 0,
        timing: t("P8W"),
        held_before_update: 1,
        note: t("Ask about the booster"),
        members: 3,
        key_number: 2,
    }
}

#[test]
fn the_run_on_a_clean_line() {
    assert_eq!(
        run(Line {
            interference: Interference::NONE,
            restart: false,
            seed: 1
        }),
        expected()
    );
}

#[test]
fn the_run_on_a_rough_line_with_restarts_ends_the_same() {
    let seeds = std::env::var("HOMEFELLOW_ROUGH_RUNS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2u64);
    for seed in 0..seeds {
        let end = run(Line {
            interference: Interference::ROUGH,
            restart: true,
            seed: 100 + seed,
        });
        assert_eq!(end, expected(), "seed {}", 100 + seed);
    }
}
