//! The review of Q1's probes, P1 to P10, each turned into a test of what must hold. Each failed before the fixes
//! it names (formats sections 9, 14 and 15): a device too far behind always has a way out; loading a copy is a
//! union; a gap is recorded and other devices' entries carry on across it; a removed adult's device can't let
//! itself back in; a recovery key belongs to one household. P10 is the property over random histories.

use homefellow_core::keys::KeyItem;
use homefellow_core::{CopyState, KeyStore, Person, Status, Stop, Write};
use homefellow_protocol::mailbox::{QueueSettings, Request, SendBundle, DAY_MS};
use homefellow_protocol::{Kind, RowId};
use homefellow_sim::{Rng, Sim, SimDevice};

use crate::common::*;

fn queued(seed: u64, others: &[(&str, bool)]) -> (Sim, Vec<SimDevice>, String) {
    let mut sim = Sim::new(seed, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, words) = family(&mut sim, others);
    for i in 0..3 {
        add_todo(&mut d[0], &format!("Before {i}"));
    }
    {
        let mut all: Vec<&mut SimDevice> = d.iter_mut().collect();
        settle(&mut all);
    }
    (sim, d, words)
}

fn household(d: &mut SimDevice) -> homefellow_protocol::HouseholdId {
    d.dev().household().unwrap().unwrap()
}

fn pos(d: &mut SimDevice) -> u64 {
    d.dev()
        .store()
        .local_get("sync.collected_to")
        .unwrap()
        .unwrap()
        .parse()
        .unwrap()
}

/// P1: one phone, its own last bundle stored but never collected back, a month idle. What was dropped was its own:
/// no gap, no waiting.
#[test]
fn p1_a_lone_device_whose_own_bundle_was_dropped_carries_on_with_no_gap() {
    let (sim, mut d, _) = queued(901, &[]);
    let sam = &mut d[0];
    hide_own_bundles(sam);
    let mine = add_todo(sam, "Sent, never seen back");
    sam.dev().sync().unwrap();
    sam.wire.set_tamper(None);
    sam.restart();
    sim.advance(31 * DAY_MS);
    sim.queue.prune();
    assert!(
        sim.queue.held_after(&household(sam)) > pos(sam),
        "the mailbox dropped its own bundle"
    );
    let r = sam.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(sam.dev().copy_state().unwrap(), CopyState::Filled);
    assert_eq!(title(sam, &mine).as_deref(), Some("Sent, never seen back"));
}

/// P2: Jo's last change is sent, Jo's phone is gone, Sam opens a month later. Sam waits a day, then carries on
/// keeping everything; the backup it then loads (older) takes nothing away.
#[test]
fn p2_the_survivor_carries_on_and_an_older_backup_takes_nothing_away() {
    let (sim, mut d, words) = queued(902, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let backup = sim.dir().join("sam.backup");
    sam.dev().write_backup(&backup).unwrap();
    let jo1 = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo 1, which Sam holds"))])],
    )
    .ids[0]
        .clone();
    settle(&mut [sam, jo]);
    sam.wire.set_offline(true);
    save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add(
            "todo",
            [("title", t("Jo 2, only at the mailbox"))],
        )],
    );
    settle(&mut [jo]);
    sim.advance(31 * DAY_MS);
    sim.queue.prune();
    sam.wire.set_offline(false);
    assert_eq!(
        sam.dev().sync().unwrap().stopped,
        Some(Stop::WaitingForCopy)
    );
    sim.advance(DAY_MS + 60_000);
    let r = sam.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "after a day it carries on: {r:?}");
    assert!(matches!(
        sam.dev().copy_state().unwrap(),
        CopyState::Gap { .. }
    ));
    assert!(title(sam, &jo1).is_some());
    let own = add_todo(sam, "Sam's, made after carrying on");
    let loaded = sam.dev().load_backup(&backup, Some(&words)).unwrap();
    assert_eq!(loaded.added, 0, "the older backup has nothing Sam lacks");
    let r = sam.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(
        title(sam, &jo1).is_some(),
        "loading the backup deleted nothing"
    );
    assert!(title(sam, &own).is_some());
}

/// P3: a copy from a device that is behind, loaded by a device that is ahead (side by side): nothing taken away,
/// and its position never moves back.
#[test]
fn p3_a_stale_copy_takes_nothing_away_and_never_moves_a_device_back() {
    let (sim, mut d, _) = queued(903, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    sam.wire.set_offline(true);
    let elis = add_todo(eli, "Eli's, which Jo holds and Sam doesn't");
    settle(&mut [jo, eli]);
    sim.advance(31 * DAY_MS);
    add_todo(jo, "A month on");
    settle(&mut [jo]);
    sim.queue.prune();
    let before = pos(jo);
    let snapshot = jo.snapshot();
    let hello = jo.dev().near_hello("Jo's phone", b"p3").unwrap();
    let file = sim.dir().join("refill.copy");
    sam.dev().admit_near(&hello, b"p3", false, &file).unwrap();
    jo.dev().load_near(&file).unwrap();
    assert!(pos(jo) >= before, "{} -> {}", before, pos(jo));
    assert_eq!(
        title(jo, &elis).as_deref(),
        Some("Eli's, which Jo holds and Sam doesn't")
    );
    assert!(jo.snapshot() == snapshot, "an older copy changes nothing");
    assert_eq!(jo.dev().copy_state().unwrap(), CopyState::Filled);
}

/// P4: a recovered device loads a backup older than the queue; another device is alive and holds everything. The
/// gap is filled by it, and every later change of its arrives.
#[test]
fn p4_after_an_older_backup_the_gap_is_filled_and_later_changes_arrive() {
    let (mut sim, mut d, words) = queued(904, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let backup = sim.dir().join("old.backup");
    sam.dev().write_backup(&backup).unwrap();
    let between = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo's, after the backup"))])],
    )
    .ids[0]
        .clone();
    settle(&mut [sam, jo]);
    sim.queue.prune();
    sim.advance(4 * DAY_MS);
    sim.queue.prune();
    let mut new = sim.device("sam2");
    let r = new
        .dev()
        .recover(
            ADDRESS,
            &words,
            "Sam's new iPhone",
            Person::Existing(sam_p()),
        )
        .unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy));
    new.dev().load_backup(&backup, Some(&words)).unwrap();
    let after = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo's, a week later"))])],
    )
    .ids[0]
        .clone();
    for _ in 0..4 {
        jo.dev().sync().unwrap();
        new.dev().sync().unwrap();
    }
    assert_eq!(
        title(&mut new, &between).as_deref(),
        Some("Jo's, after the backup")
    );
    assert_eq!(
        title(&mut new, &after).as_deref(),
        Some("Jo's, a week later")
    );
    settle(&mut [jo, &mut new]);
    agree(&mut [jo, &mut new]);
    assert_eq!(new.dev().copy_state().unwrap(), CopyState::Filled);
}

/// P5: a device's own bundle reached the mailbox (answer lost), was dropped, and comes back in a copy.
#[test]
fn p5_own_entries_met_in_a_copy_and_the_pending_bundle() {
    let (sim, mut d, _) = queued(905, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    jo.wire.lose_answers(&[SendBundle::PATH]);
    let x = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo's, answer lost"))])],
    )
    .ids[0]
        .clone();
    let _ = jo.dev().sync();
    jo.wire.set_offline(true);
    jo.wire.lose_answers(&[]);
    settle(&mut [sam]);
    assert!(title(sam, &x).is_some());
    sim.advance(31 * DAY_MS);
    add_todo(sam, "A month on");
    settle(&mut [sam]);
    sim.queue.prune();
    jo.wire.set_offline(false);
    for _ in 0..6 {
        let _ = jo.dev().sync();
        let _ = sam.dev().sync();
    }
    agree(&mut [sam, jo]);
    assert!(jo.dev().store().unsent().unwrap().is_empty());
}

/// P6: an adult's phone that started the household is stolen and removed. Removing it replaced the recovery key:
/// it shows no words, and its kept key lets it back into nothing made after its removal.
#[test]
fn p6_a_removed_adults_device_cant_let_itself_back_in() {
    let mut sim = Sim::new(906, 4);
    let mut sam = sim.device("sam");
    sam.dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    settle(&mut [&mut sam]);
    let h = household(&mut sam);
    let text = sam.dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    jo.dev().join(&text, "Jo's phone", None.into()).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    // Jo's phone, an adult's, holds the recovery key too (from its welcome).
    let before = jo
        .dev()
        .recovery_words()
        .unwrap()
        .expect("every adult's device holds the words")
        .to_string();
    let s = sam.dev().device_id().unwrap();
    jo.dev().remove_device(s, Some(jo_p())).unwrap();
    settle(&mut [&mut jo]);
    let now_words = jo
        .dev()
        .recovery_words()
        .unwrap()
        .expect("Jo holds the new key")
        .to_string();
    assert_ne!(
        before, now_words,
        "removing an adult's device replaced the recovery key"
    );
    let after = save(
        &mut jo,
        jo_p(),
        Kind::Add,
        vec![Write::add(
            "todo",
            [("title", t("After the phone was removed"))],
        )],
    )
    .ids[0]
        .clone();
    settle(&mut [&mut jo]);
    let _ = sam.dev().sync();
    assert!(
        sam.dev().recovery_words().unwrap().is_none(),
        "a removed device shows no words"
    );
    sam.dev().forget_household(false).unwrap();
    let r = sam
        .dev()
        .recover_with_kept_key(ADDRESS, h, "the thief", Person::Nobody, true);
    let _ = sam.dev().sync();
    let _ = jo.dev().sync();
    let _ = sam.dev().sync();
    assert!(
        r.is_err() || !matches!(sam.status(), Status::Member { .. }),
        "{:?} {:?}",
        r.map(|r| r.stopped),
        sam.status()
    );
    assert!(
        title(&mut sam, &after).is_none(),
        "nothing made after its removal"
    );
    // The household recovers with the new words, on a new device.
    let mut found = sim.device("found");
    found
        .dev()
        .recover(ADDRESS, &now_words, "found", None.into())
        .unwrap();
    settle(&mut [&mut found, &mut jo]);
    assert_eq!(
        title(&mut found, &after).as_deref(),
        Some("After the phone was removed")
    );
}

/// P7: a recovery key belongs to one household: a phone holding an earlier household's key starts a new one at the
/// same mailbox cleanly, with its own new key; the old key still recovers only the first.
#[test]
fn p7_a_second_household_gets_its_own_recovery_key() {
    let mut sim = Sim::new(907, 4);
    let mut sam = sim.device("sam");
    sam.dev()
        .start_household(ADDRESS, "First", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    settle(&mut [&mut sam]);
    let h1 = household(&mut sam);
    let w1 = sam.dev().recovery_words().unwrap().unwrap().to_string();
    let k1 = sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    let mut phone2 = sim.device("sam-2");
    phone2.keys.put(KeyItem::RecoveryKey, &k1).unwrap();
    phone2
        .dev()
        .start_household(ADDRESS, "Second", "Sam's other phone", Some(sam_p()).into())
        .unwrap();
    for _ in 0..3 {
        let r = phone2.dev().sync().unwrap();
        assert!(r.stopped.is_none(), "{r:?}");
    }
    let h2 = household(&mut phone2);
    assert_ne!(h1, h2);
    assert!(phone2.dev().has_recovery_code().unwrap());
    let w2 = phone2.dev().recovery_words().unwrap().unwrap().to_string();
    assert_ne!(w1, w2, "a new key for the new household");
    assert_ne!(phone2.keys.get(KeyItem::RecoveryKey).unwrap().unwrap(), k1);
    let mut new = sim.device("new");
    new.dev()
        .recover(ADDRESS, &w1, "new", Person::Nobody)
        .unwrap();
    assert_eq!(new.dev().household().unwrap(), Some(h1));
    let mut other = sim.device("other");
    other
        .dev()
        .recover(ADDRESS, &w2, "other", Person::Nobody)
        .unwrap();
    assert_eq!(other.dev().household().unwrap(), Some(h2));
}

/// P9: a copy loaded by a device on older rules holds an entry needing newer ones as one from a bundle is held.
#[test]
fn p9_an_entry_needing_newer_rules_in_a_copy() {
    let mut sim = Sim::new(909, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    let todo = add_todo(sam, "Vet");
    settle(&mut [sam, jo, eli]);
    eli.wire.set_offline(true);
    jo.upgrade(homefellow_protocol::RULES_VERSION + 1);
    jo.dev()
        .store_mut()
        .save_needing(
            homefellow_core::Who::person(jo_p()),
            Kind::Edit,
            vec![Write::set(
                "todo",
                todo.clone(),
                [("title", t("Needs the next rules"))],
            )],
            homefellow_protocol::RULES_VERSION + 1,
        )
        .unwrap();
    settle(&mut [sam, jo]);
    sim.advance(31 * DAY_MS);
    add_todo(sam, "A month on");
    settle(&mut [sam, jo]);
    sim.queue.prune();
    eli.wire.set_offline(false);
    let _ = eli.dev().sync();
    jo.dev().sync().unwrap();
    eli.dev().sync().unwrap();
    assert!(
        eli.snapshot() == sam.snapshot(),
        "{:?}",
        eli.snapshot().differences(&sam.snapshot())
    );
    eli.upgrade(homefellow_protocol::RULES_VERSION + 1);
    sam.upgrade(homefellow_protocol::RULES_VERSION + 1);
    assert!(eli.snapshot() == sam.snapshot());
    assert_eq!(title(eli, &todo).as_deref(), Some("Needs the next rules"));
}

/// P10: any interleaving of edits, going offline, restarts, months passing, prunes, copies on request and side by
/// side ends, once everyone has synced (and a day passed, for anyone still waiting), with equal snapshots, nothing
/// unsent, and nobody waiting.
fn run(seed: u64, steps: usize) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::new(seed, 1 + rng.below(4));
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let people = [sam_p(), jo_p(), sam_p()];
    for step in 0..steps {
        let i = rng.below(d.len());
        let todos: Vec<RowId> = d[i]
            .dev()
            .store()
            .rows("todo", false)
            .unwrap()
            .into_iter()
            .map(|r| RowId::parse(&r.id).unwrap())
            .collect();
        let who = homefellow_core::Who::person(people[i].clone());
        match rng.below(12) {
            0 | 1 => {
                d[i].dev()
                    .store_mut()
                    .save(
                        who,
                        Kind::Add,
                        vec![Write::add("todo", [("title", t(&format!("New {step}")))])],
                    )
                    .unwrap();
            }
            2 | 3 if !todos.is_empty() => {
                let todo = todos[rng.below(todos.len())].clone();
                d[i].dev()
                    .store_mut()
                    .save(
                        who,
                        Kind::Edit,
                        vec![Write::set(
                            "todo",
                            todo,
                            [("title", t(&format!("Renamed {step}")))],
                        )],
                    )
                    .unwrap();
            }
            4 => d[i].wire.set_offline(rng.chance(60)),
            5 => d[i].restart(),
            6 => sim.advance(rng.below(3_600_000) as i64),
            7 if rng.chance(25) => {
                sim.advance(((4 + rng.below(30)) as i64) * DAY_MS);
                sim.queue.prune();
            }
            8 if rng.chance(30) => {
                // Side by side: device j refills device i, whatever either holds.
                let j = rng.below(d.len());
                if j != i {
                    let secret = format!("code {seed} {step}");
                    let hello = d[i]
                        .dev()
                        .near_hello("x", secret.as_bytes())
                        .map_err(|e| e.to_string())?;
                    let file = sim.dir().join(format!("refill-{step}.copy"));
                    if d[j]
                        .dev()
                        .admit_near(&hello, secret.as_bytes(), false, &file)
                        .is_ok()
                    {
                        let _ = d[i].dev().load_near(&file);
                    }
                    let _ = std::fs::remove_file(&file);
                }
            }
            _ => {
                let _ = d[i].dev().sync();
            }
        }
    }
    for dev in d.iter_mut() {
        dev.wire.set_offline(false);
    }
    let mut stopped = Vec::new();
    for spell in 0..4 {
        if spell > 0 {
            // Anyone still waiting carries on after a day.
            sim.advance(DAY_MS + 60_000);
        }
        for _round in 0..8 {
            stopped.clear();
            for dev in d.iter_mut() {
                for _ in 0..3 {
                    match dev.dev().sync() {
                        Ok(r) => {
                            if let Some(s) = r.stopped {
                                stopped.push(format!("{} {:?}", dev.name, s));
                            }
                        }
                        Err(e) => stopped.push(format!("{} ERR {e}", dev.name)),
                    }
                }
            }
        }
        if stopped.is_empty() {
            break;
        }
    }
    if !stopped.is_empty() {
        return Err(format!("still stopped: {stopped:?}"));
    }
    for dev in d.iter_mut() {
        if dev.dev().waiting_for_copy().unwrap() {
            return Err(format!("{} still waiting for a copy", dev.name));
        }
    }
    let a = d[0].snapshot();
    for dev in d.iter_mut().skip(1) {
        let b = dev.snapshot();
        if a != b {
            return Err(format!(
                "{} differs from sam in {:?}",
                dev.name,
                a.differences(&b)
            ));
        }
    }
    for dev in d.iter_mut() {
        if !dev.dev().store().unsent().unwrap().is_empty() {
            return Err(format!("{} has unsent", dev.name));
        }
    }
    Ok(())
}

#[test]
fn p10_any_interleaving_ends_equal_and_nobody_waits_for_ever() {
    crate::histories::check("review_q1::p10_", 5_000..5_200, 3..=3, |seed, steps, _| {
        run(seed, steps)
    });
}
