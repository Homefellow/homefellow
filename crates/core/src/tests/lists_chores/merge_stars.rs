//! Replay fixtures for ADR 010. V1 has no evidence linking a new tick to an earning.
//! Exercise both old and current readers on independent stores.

use super::{
    chore, day, eli, jo, none, nora, phone, sam, Kind, NewReward, RowId, Value, World, Write, SAM,
};
use crate::chores::{earnings::MARKER, ChartChange};
use crate::{Done, Refusal, Store};
use homefellow_protocol::{EntryId, MERGE_EARNINGS_RULES};

const PEER: usize = 1;
const LATE: usize = 2;

fn duplicate() -> RowId {
    RowId::from_bytes([0x41; 16])
}

fn upgraded() -> World {
    let mut w = household();
    for d in [SAM, PEER, LATE] {
        w.restart(d, MERGE_EARNINGS_RULES);
    }
    w
}

fn household() -> World {
    let mut w = World::new(&[sam(), jo(), eli()]);
    for id in [duplicate(), nora()] {
        w.save(
            SAM,
            Kind::Add,
            vec![
                Write::add_with_id(
                    "entity",
                    id.clone(),
                    [
                        ("name", Value::text("Nora")),
                        ("type", Value::text("person")),
                    ],
                ),
                Write::set("person", id, [("role", Value::text("child"))]),
            ],
        );
    }
    w
}

fn tick(w: &mut World, device: usize, job: &RowId, child: &RowId) -> Done {
    let by = phone(w, device);
    w.store(device)
        .tick_chore(&by, job, child, day(), &none())
        .unwrap()
}

fn redeem(w: &mut World, child: Option<RowId>) -> RowId {
    let who = phone(w, SAM);
    let goal = NewReward {
        title: "Movie".into(),
        icon: None,
        stars: 3,
        child,
    };
    let reward = w.store(SAM).add_reward(&who, &goal, &none()).unwrap().id;
    let given = w
        .store(SAM)
        .give_reward(&who, &reward, day(), &none())
        .unwrap();
    assert!(given.entry.is_some());
    reward
}

fn stars(store: &Store, child: &RowId) -> (i64, i64) {
    let (own, family) = store.stars().unwrap();
    (own.get(child).copied().unwrap_or(0), family)
}

fn check_copies(w: &mut World, check: impl Fn(&Store)) {
    w.sync();
    for d in 0..w.devices.len() {
        let rules = w.store(d).rules_version().unwrap();
        w.restart(d, rules);
        let path = w
            .dir
            .path()
            .join(format!("replay-{}.sqlite", RowId::random().to_text()));
        let store = w.store(d);
        check(store);
        let rebuilt = store.rebuild(path).unwrap();
        assert_eq!(rebuilt.snapshot().unwrap(), store.snapshot().unwrap());
        check(&rebuilt);
    }
}

#[test]
fn v1_merge_replays_the_destination_add_and_undo_restores_the_original_reset() {
    for child_goal in [true, false] {
        let mut w = household();
        let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
        let earned = tick(&mut w, SAM, &job, &duplicate());
        redeem(&mut w, child_goal.then(duplicate));
        let before = if child_goal { (0, 3) } else { (3, 0) };
        assert_eq!(stars(w.store(SAM), &duplicate()), before);
        let merge = w
            .store(SAM)
            .merge_people(&sam(), &duplicate(), &nora(), &none())
            .unwrap()
            .entry
            .unwrap();
        w.send(SAM);
        w.mailbox.reverse();
        w.collect(LATE);
        w.mailbox.reverse();
        check_copies(&mut w, |s| {
            // Known V1 defect. The new row's winning add only identifies the merge.
            assert_eq!(stars(s, &nora()), (3, 3));
            let edit = s.entry(&merge).unwrap().unwrap();
            assert_eq!(edit.needs, 1);
            assert!(!edit
                .changes
                .iter()
                .any(|c| c.line.column().to_text() == MARKER));
            let chart = s.chores_on(day()).unwrap();
            let tick = chart.children[0].chores[0].done.as_ref().unwrap();
            assert_eq!(tick.entry, merge);
            assert_ne!(tick.entry, earned.entry.unwrap());
        });
        w.store(SAM).undo(merge, sam()).unwrap();
        check_copies(&mut w, |s| assert_eq!(stars(s, &duplicate()), before));
    }
}

#[test]
fn a_same_day_retick_is_a_new_earning_even_after_a_reset() {
    let mut w = household();
    let job = chore(&mut w, "Make bed", 3, vec![nora()]);
    let first = tick(&mut w, SAM, &job, &nora());
    redeem(&mut w, Some(nora()));
    let who = phone(&w, SAM);
    w.store(SAM)
        .take_back_star(&who, &first.id, &none())
        .unwrap();
    assert_eq!(stars(w.store(SAM), &nora()), (0, 0));
    let again = tick(&mut w, SAM, &job, &nora());
    assert_eq!(first.id, again.id);
    assert_ne!(first.entry, again.entry);
    check_copies(&mut w, |s| assert_eq!(stars(s, &nora()), (3, 3)));
}

#[test]
fn a_duplicate_keeps_the_existing_destination_tick_on_either_side_of_a_family_reset() {
    for (first, second, family) in [(nora(), duplicate(), 0), (duplicate(), nora(), 3)] {
        let mut w = upgraded();
        let job = chore(&mut w, "Make bed", 3, vec![first.clone(), second.clone()]);
        let a = tick(&mut w, SAM, &job, &first);
        redeem(&mut w, None);
        let b = tick(&mut w, SAM, &job, &second);
        let kept = if first == nora() { a } else { b };
        w.store(SAM)
            .merge_people(&sam(), &duplicate(), &nora(), &none())
            .unwrap();
        check_copies(&mut w, |s| {
            assert_eq!(stars(s, &nora()), (3, family));
            let chart = s.chores_on(day()).unwrap();
            assert_eq!(
                chart.children[0].chores[0].done.as_ref().unwrap().entry,
                kept.entry.unwrap()
            );
        });
    }
}

#[test]
fn an_offline_tick_for_the_merged_child_only_adds_to_the_family_chart() {
    let mut w = upgraded();
    let job = chore(&mut w, "Dishes", 1, vec![duplicate()]);
    w.sync();
    w.store(SAM)
        .merge_people(&sam(), &duplicate(), &nora(), &none())
        .unwrap();
    tick(&mut w, PEER, &job, &duplicate());
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &nora()), (0, 1));
        let chart = s.chores_on(day()).unwrap();
        assert_eq!(chart.children.len(), 1);
        assert_eq!(chart.children[0].child, nora());
        assert!(chart.children[0].chores[0].done.is_none());
    });
}

fn transfer(w: &mut World, from: &RowId, into: &RowId) -> EntryId {
    let options = crate::SaveOptions::token(&format!("merge-{}", from.to_text()));
    let first = w
        .store(SAM)
        .merge_people(&sam(), from, into, &options)
        .unwrap();
    let retry = w
        .store(SAM)
        .merge_people(&sam(), from, into, &options)
        .unwrap();
    assert!(retry.repeated);
    assert_eq!(retry.entry, first.entry);
    let edit = first.entry.unwrap();
    let saved = w.store(SAM).entry(&edit).unwrap().unwrap();
    assert_eq!(saved.needs, MERGE_EARNINGS_RULES);
    assert_eq!(saved.by, Some(sam()));
    edit
}

fn clock(s: &Store, entry: EntryId) -> homefellow_protocol::EffectiveClock {
    let rows = s
        .query_rows(
            r#"SELECT "clock", "stamp" FROM "entry_state" WHERE "log" = ?1"#,
            &[Value::text(&entry.to_text())],
        )
        .unwrap();
    crate::due::effective(rows[0].first(), rows[0].get(1)).unwrap()
}

#[test]
fn gated_merge_waits_for_upgrade_and_replays_only_proven_earnings() {
    use std::sync::atomic::Ordering;

    for child_goal in [true, false] {
        let mut w = household();
        w.restart(SAM, MERGE_EARNINGS_RULES);
        w.restart(LATE, MERGE_EARNINGS_RULES);
        let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
        w.sync();
        // Jo's fast clock is capped when the mailbox stamps the earning.
        w.devices[PEER].offset.store(3_600_000, Ordering::SeqCst);
        let earned = tick(&mut w, PEER, &job, &duplicate()).entry.unwrap();
        let original = clock(w.store(PEER), earned);
        w.send(PEER);
        w.collect(SAM);
        assert!(clock(w.store(SAM), earned) < original);
        w.advance(600_000);
        let reward = redeem(&mut w, child_goal.then(duplicate));
        let expected = if child_goal { (0, 3) } else { (3, 0) };
        let edit = transfer(&mut w, &duplicate(), &nora());
        w.send(SAM);
        w.collect(PEER);
        w.restart(PEER, 1);
        let old = w.store(PEER);
        assert_eq!(old.held_count().unwrap(), 1);
        assert_eq!(stars(old, &duplicate()), expected);
        assert_eq!(old.chores().unwrap()[0].for_whom, [duplicate()]);
        assert_eq!(old.chore_children().unwrap().len(), 2);

        // The other updated peer receives the merge before Jo's earning.
        let writer = w.store(SAM).device_id().unwrap();
        let merge_and_reset = w
            .mailbox
            .iter()
            .rev()
            .filter(|i| i.entry.device() == writer)
            .cloned()
            .collect::<Vec<_>>();
        super::super::harness::deliver(w.store(LATE), &merge_and_reset);
        assert_eq!(w.store(LATE).chore_children().unwrap().len(), 1);
        assert_eq!(stars(w.store(LATE), &nora()), (0, 0));
        assert!(w.store(LATE).entry(&earned).unwrap().is_none());
        w.restart(PEER, MERGE_EARNINGS_RULES);
        assert_eq!(w.store(PEER).held_count().unwrap(), 0);
        assert!(matches!(
            crate::check_existing_household(&w.devices[PEER].path, 1),
            Err(crate::CoreError::RulesVersionLower {
                stored: MERGE_EARNINGS_RULES,
                ..
            })
        ));
        check_copies(&mut w, |s| {
            assert_eq!(stars(s, &nora()), expected);

            let chart = s.chores_on(day()).unwrap();
            assert_eq!(
                chart.children[0].chores[0].done.as_ref().unwrap().entry,
                edit
            );
            let goal = if child_goal {
                chart.children[0].goal.as_ref()
            } else {
                chart.family.as_ref()
            }
            .unwrap();
            assert_eq!(goal.reward, reward);
            assert_eq!(goal.have, 0);
            assert!(!goal.reached);
        });
        w.assert_converged();
        let later = chore(&mut w, "Dishes", 1, vec![nora()]);
        tick(&mut w, SAM, &later, &nora());
        check_copies(&mut w, |s| {
            assert_eq!(stars(s, &nora()), (expected.0 + 1, expected.1 + 1))
        });
        w.store(SAM).undo(edit, sam()).unwrap();
        check_copies(&mut w, |s| {
            assert_eq!(stars(s, &duplicate()), (expected.0, expected.1 + 1))
        });
    }
}

#[test]
fn gated_chained_moves_respect_the_earning_author_and_a_fresh_retick() {
    let mut w = upgraded();
    let into = super::super::home::add(
        &mut w,
        SAM,
        "Nora",
        crate::KindFields::Person(crate::home::PersonFields {
            role: crate::Field::Set("child".into()),
            ..Default::default()
        }),
    );
    let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
    let earned = tick(&mut w, SAM, &job, &duplicate()).entry.unwrap();
    transfer(&mut w, &duplicate(), &nora());
    let second = transfer(&mut w, &nora(), &into);
    w.sync();
    w.store(PEER).undo(earned, jo()).unwrap();
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &into), (3, 3));
    });
    w.store(SAM).undo(earned, sam()).unwrap();
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &into), (0, 0));
    });
    let by = phone(&w, SAM);
    let chart = w.store(SAM).chores_on(day()).unwrap();
    let moved = chart.children[0].chores[0].done.as_ref().unwrap();
    assert_eq!(moved.entry, second);
    w.store(SAM)
        .change_chart(
            &by,
            ChartChange::TakeBack(&moved.id, Some(&second)),
            None,
            &none(),
        )
        .unwrap();
    let fresh = tick(&mut w, SAM, &job, &into);
    assert_eq!(fresh.id, moved.id);
    assert_eq!(
        super::refusal(w.store(SAM).change_chart(
            &by,
            ChartChange::TakeBack(&fresh.id, Some(&second)),
            None,
            &none()
        )),
        Refusal::RecordChanged
    );
    check_copies(&mut w, |s| {
        assert_eq!(
            s.who_set("chores_done", &fresh.id, "gone")
                .unwrap()
                .unwrap()
                .entry,
            fresh.entry.unwrap()
        );
        assert_eq!(stars(s, &into), (3, 3));
    });
}

#[test]
fn gated_late_take_back_supersedes_the_source_and_merge_undo_can_arrive_while_held() {
    let mut w = household();
    w.restart(SAM, MERGE_EARNINGS_RULES);
    w.restart(PEER, MERGE_EARNINGS_RULES);
    let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
    let earned = tick(&mut w, SAM, &job, &duplicate());
    w.sync();
    w.advance(1000);
    let by = phone(&w, PEER);
    let took = w
        .store(PEER)
        .take_back_star(&by, &earned.id, &none())
        .unwrap();
    w.advance(1000);
    let edit = transfer(&mut w, &duplicate(), &nora());
    assert_eq!(stars(w.store(SAM), &nora()), (3, 3));
    w.sync();
    for d in [SAM, PEER] {
        assert_eq!(stars(w.store(d), &nora()), (0, 0));
    }
    w.store(PEER).undo(took.entry.unwrap(), jo()).unwrap();
    w.sync();
    assert_eq!(stars(w.store(SAM), &nora()), (3, 3));
    w.store(SAM).undo(edit, sam()).unwrap();
    w.sync();
    assert_eq!(w.store(LATE).held_count().unwrap(), 1);
    assert_eq!(stars(w.store(LATE), &duplicate()), (3, 3));
    w.restart(LATE, MERGE_EARNINGS_RULES);
    w.assert_converged();
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &duplicate()), (3, 3));
        assert_eq!(stars(s, &nora()), (0, 3));
    });
}

#[test]
fn v1_the_last_add_before_a_merge_need_not_be_the_one_the_writer_saw() {
    use homefellow_protocol::Line;
    let mut w = household();
    let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
    w.sync();
    let seen = tick(&mut w, SAM, &job, &duplicate());
    w.advance(1000);
    redeem(&mut w, None);
    w.advance(1000);
    let unseen = tick(&mut w, PEER, &job, &duplicate());
    assert_eq!(seen.id, unseen.id);
    w.advance(1000);
    let merged = w
        .store(SAM)
        .merge_people(&sam(), &duplicate(), &nora(), &none())
        .unwrap();
    let line = Line::plain("chores_done", seen.id, "gone").unwrap();
    check_copies(&mut w, |s| {
        let history = s.history(&line).unwrap();
        assert_eq!(history.len(), 3);
        assert_eq!(Some(history[0].entry), seen.entry);
        assert_eq!(Some(history[1].entry), unseen.entry);
        assert_eq!(Some(history[2].entry), merged.entry);
        // The apparent predecessor came after the reset, on an offline device.
        // V1 has no source entry pointer. Preserve its result even on a newer reader.
        assert_eq!(stars(s, &nora()), (3, 3));
    });
}

#[test]
fn only_a_gated_edit_with_the_exact_source_can_replay_an_earning() {
    use super::super::raw::{ch, incoming};

    // Replay alternate wire versions of the same edit on a fresh independent peer.
    for case in [
        "valid",
        "ungated",
        "absent",
        "malformed",
        "wrong_add",
        "wrong_child",
        "wrong_row",
        "wrong_day",
        "wrong_chore",
        "wrong_amount",
        "untyped_amount",
        "missing_amount",
        "missing_removal",
        "retired_destination",
        "wrong_kind",
        "missing_departure",
        "two_destinations",
    ] {
        let mut w = household();
        let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
        if case == "retired_destination" {
            let who = phone(&w, SAM);
            w.store(SAM)
                .save(
                    who,
                    Kind::Done,
                    vec![Write::add(
                        "chores_done",
                        [
                            ("chore", Value::from(&job)),
                            ("child", Value::from(nora())),
                            ("on", Value::from(day())),
                            ("stars", Value::Number(3)),
                        ],
                    )],
                )
                .unwrap();
            let dest =
                RowId::parse(&w.store(SAM).rows("chores_done", false).unwrap()[0].id).unwrap();
            w.save(SAM, Kind::Edit, vec![Write::gone("chores_done", dest)]);
        }
        let earned = tick(&mut w, SAM, &job, &duplicate());
        redeem(&mut w, Some(duplicate()));
        w.sync();
        let edit = w
            .store(SAM)
            .merge_people(&sam(), &duplicate(), &nora(), &none())
            .unwrap()
            .entry
            .unwrap();
        let mut e = w.store(SAM).entry(&edit).unwrap().unwrap();
        let dest = RowId::parse(&w.store(SAM).rows("chores_done", false).unwrap()[0].id).unwrap();
        let mut proof = serde_json::json!({
            "source": earned.id, "source_add": earned.entry, "from":duplicate(), "into":nora(),
            "chore":job, "on":day(), "stars":3
        });
        match case {
            "wrong_add" => proof["source_add"] = serde_json::json!(edit),
            "wrong_child" => proof["from"] = serde_json::json!(eli()),
            "wrong_row" => proof["source"] = serde_json::json!(dest),
            "wrong_day" => proof["on"] = serde_json::json!("2026-12-03"),
            "wrong_chore" => proof["chore"] = serde_json::json!(eli()),
            "missing_amount" => e
                .changes
                .retain(|c| *c.line.row() != dest || c.line.column().to_text() != "stars"),
            "untyped_amount" => {
                for c in &mut e.changes {
                    if *c.line.row() == dest && c.line.column().to_text() == "stars" {
                        c.value = Value::text("3");
                    }
                }
            }
            "wrong_amount" => {
                proof["stars"] = serde_json::json!(2);
                for c in &mut e.changes {
                    if *c.line.row() == dest && c.line.column().to_text() == "stars" {
                        c.value = Value::Number(2);
                    }
                }
            }
            "two_destinations" => {
                let other = crate::schema::made_from(
                    "chores_done",
                    &[&job.to_text(), &eli().to_text(), &day().to_text()],
                );
                let mut second = proof.clone();
                second["into"] = serde_json::json!(eli());
                for (col, value) in [
                    ("child", Value::from(eli())),
                    ("chore", Value::from(&job)),
                    ("on", Value::from(day())),
                    ("stars", Value::Number(3)),
                    ("gone", Value::Bool(false)),
                    (MARKER, Value::text(&second.to_string())),
                ] {
                    e.changes.push(ch("chores_done", &other, col, value));
                }
            }
            "missing_removal" => e.changes.retain(|c| *c.line.row() != earned.id),
            "missing_departure" => e.changes.retain(|c| c.line.table() != "entity"),
            "wrong_kind" => e.kind = Kind::Done,
            _ => {}
        }
        if case != "ungated" {
            e.needs = MERGE_EARNINGS_RULES;
            w.restart(PEER, MERGE_EARNINGS_RULES);
        }
        if case != "absent" {
            let data = if case == "malformed" {
                "{".into()
            } else {
                proof.to_string()
            };
            e.changes
                .push(ch("chores_done", &dest, MARKER, Value::text(&data)));
        }
        let delivery = incoming(&e, 2, w.now().as_millis());
        super::super::harness::deliver(w.store(PEER), &[delivery]);
        assert_eq!(w.store(PEER).held_count().unwrap(), 0);
        assert_eq!(
            stars(w.store(PEER), &nora()),
            // Without a removal the original still earns for the family.
            if matches!(case, "valid" | "missing_removal") {
                (0, 3)
            } else {
                (0, 0)
            },
            "{case}"
        );
    }
}

#[test]
fn spent_stars_do_not_return_when_the_tick_moves() {
    let mut w = household();
    w.restart(SAM, MERGE_EARNINGS_RULES);
    let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
    tick(&mut w, SAM, &job, &duplicate());
    redeem(&mut w, Some(duplicate()));
    assert_eq!(stars(w.store(SAM), &duplicate()), (0, 3));
    w.store(SAM)
        .merge_people(&sam(), &duplicate(), &nora(), &none())
        .unwrap();
    assert_eq!(stars(w.store(SAM), &nora()), (0, 3));
}

#[test]
fn sparse_retick_and_second_job_each_move_once_with_their_own_reset_order() {
    let mut w = upgraded();
    let by = phone(&w, SAM);
    let job = chore(&mut w, "Dishes", 3, vec![duplicate()]);
    let first = tick(&mut w, SAM, &job, &duplicate());
    redeem(&mut w, None);
    w.store(SAM)
        .take_back_star(&by, &first.id, &none())
        .unwrap();
    let again = tick(&mut w, SAM, &job, &duplicate()).entry.unwrap();
    let sparse = w.store(SAM).entry(&again).unwrap().unwrap();
    assert_eq!(sparse.changes.len(), 1);
    assert_eq!(sparse.changes[0].line.column().to_text(), "gone");
    let reward = redeem(&mut w, Some(duplicate()));
    let other = chore(&mut w, "Make bed", 1, vec![duplicate()]);
    tick(&mut w, SAM, &other, &duplicate());
    let edit = transfer(&mut w, &duplicate(), &nora());
    let saved = w.store(SAM).entry(&edit).unwrap().unwrap();
    assert_eq!(
        saved
            .changes
            .iter()
            .filter(|c| c.line.column().to_text() == MARKER)
            .count(),
        2
    );
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &nora()), (1, 4));
        let chart = s.chores_on(day()).unwrap();
        let kid = &chart.children[0];
        assert_eq!(kid.stars, 1);
        assert_eq!(kid.goal.as_ref().unwrap().have, 1);
        assert_eq!(kid.chores.len(), 2);
        assert!(kid
            .chores
            .iter()
            .all(|c| c.done.as_ref().unwrap().entry == edit));
    });
    let chart = w.store(SAM).chores_on(day()).unwrap();
    let key = &chart.children[0].goal.as_ref().unwrap().edit_revision;
    w.store(SAM).undo(again, sam()).unwrap();
    check_copies(&mut w, |s| assert_eq!(stars(s, &nora()), (1, 1)));
    // Taking back an earning before the child reset does not refund it.
    // A new earning after the reset invalidates that child's old confirmation.
    let later = chore(&mut w, "Feed Biscuit", 2, vec![nora()]);
    tick(&mut w, SAM, &later, &nora());
    assert_eq!(
        super::refusal(w.store(SAM).change_chart(
            &by,
            ChartChange::Give(&reward, Some(key), day()),
            None,
            &none()
        )),
        Refusal::RecordChanged
    );
    let chart = w.store(SAM).chores_on(day()).unwrap();
    let goal = chart.children[0].goal.as_ref().unwrap();
    assert!(goal.reached);
    let give = ChartChange::Give(&reward, Some(&goal.edit_revision), day());
    let receipt = crate::SaveOptions::token("give-after-merge");
    let saved = w
        .store(SAM)
        .change_chart(&by, give, None, &receipt)
        .unwrap();
    let replay = w
        .store(SAM)
        .change_chart(&by, give, None, &receipt)
        .unwrap();
    assert!(saved.entry.is_some() && replay.repeated);
    assert_eq!(saved.entry, replay.entry);
    check_copies(&mut w, |s| assert_eq!(stars(s, &nora()), (0, 3)));
}

#[test]
fn a_legacy_copy_cannot_be_promoted_to_an_earning_or_partially_merged() {
    let mut w = household();
    let job = chore(&mut w, "Dishes", 3, vec![duplicate()]);
    tick(&mut w, SAM, &job, &duplicate());
    redeem(&mut w, None);
    w.store(SAM)
        .merge_people(&sam(), &duplicate(), &nora(), &none())
        .unwrap();
    let into = super::super::home::add(
        &mut w,
        SAM,
        "Nora",
        crate::KindFields::Person(crate::home::PersonFields {
            role: crate::Field::Set("child".into()),
            ..Default::default()
        }),
    );
    w.restart(SAM, MERGE_EARNINGS_RULES);
    let s = w.store(SAM);
    let before = s.snapshot().unwrap();
    let opts = crate::SaveOptions::token("review");
    assert_eq!(
        super::refusal(s.merge_people(&sam(), &nora(), &into, &opts)),
        Refusal::ChoreOriginUnknown
    );
    assert_eq!(s.snapshot().unwrap(), before);
    assert!(s.repeated(&opts).unwrap().is_none());
    assert_eq!(stars(s, &nora()), (3, 3));
}

#[test]
fn an_unproven_legacy_tick_does_not_block_a_collision_that_needs_no_copy() {
    let mut w = household();
    let into = super::super::home::add(
        &mut w,
        SAM,
        "Nora",
        crate::KindFields::Person(crate::home::PersonFields {
            role: crate::Field::Set("child".into()),
            ..Default::default()
        }),
    );
    let job = chore(&mut w, "Dishes", 3, vec![duplicate(), into.clone()]);
    tick(&mut w, SAM, &job, &duplicate());
    w.store(SAM)
        .merge_people(&sam(), &duplicate(), &nora(), &none())
        .unwrap();
    for d in [SAM, PEER, LATE] {
        w.restart(d, MERGE_EARNINGS_RULES);
    }
    let own = tick(&mut w, SAM, &job, &into);
    let edit = transfer(&mut w, &nora(), &into);
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &into), (3, 3));
        let saved = s.entry(&edit).unwrap().unwrap();
        assert!(!saved
            .changes
            .iter()
            .any(|c| c.line.column().to_text() == MARKER));
        assert_eq!(
            s.who_set("chores_done", &own.id, "gone")
                .unwrap()
                .unwrap()
                .entry,
            own.entry.unwrap()
        );
    });
}

#[test]
fn an_unseen_tick_between_earning_and_move_invalidates_the_link_until_undo() {
    let mut w = upgraded();
    let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
    w.sync();
    tick(&mut w, SAM, &job, &duplicate());
    w.advance(1000);
    redeem(&mut w, None);
    w.advance(1000);
    let late = tick(&mut w, PEER, &job, &duplicate()).entry.unwrap();
    w.advance(1000);
    transfer(&mut w, &duplicate(), &nora());
    assert_eq!(stars(w.store(SAM), &nora()), (3, 0));
    check_copies(&mut w, |s| assert_eq!(stars(s, &nora()), (0, 0)));
    w.store(PEER).undo(late, jo()).unwrap();
    check_copies(&mut w, |s| assert_eq!(stars(s, &nora()), (3, 0)));
}

#[test]
fn only_a_grown_up_can_move_the_tick() {
    let mut w = super::riveras();
    for d in 0..w.devices.len() {
        w.restart(d, MERGE_EARNINGS_RULES);
    }
    let job = chore(&mut w, "Make bed", 3, vec![eli()]);
    tick(&mut w, SAM, &job, &eli());
    w.sync();
    for (d, reason) in [
        (super::NORA_IPAD, Refusal::ChildsDevice),
        (super::SCREEN, Refusal::NotOnAScreen),
    ] {
        let s = w.store(d);
        let before = s.snapshot().unwrap();
        assert_eq!(
            super::refusal(s.merge_people(&sam(), &eli(), &nora(), &none())),
            reason
        );
        assert_eq!(s.snapshot().unwrap(), before);
    }
}

#[test]
fn an_origin_waiting_behind_a_gap_earns_only_if_its_clock_stands() {
    use super::super::harness::deliver;
    use super::super::raw::incoming;
    use homefellow_protocol::Line;

    for ignored in [false, true] {
        let mut w = upgraded();
        let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
        w.sync();
        let mut prior = w
            .save(
                PEER,
                Kind::Add,
                vec![Write::add(
                    "entity",
                    [
                        ("name", Value::text("Biscuit")),
                        ("type", Value::text("animal")),
                    ],
                )],
            )
            .entry
            .unwrap();
        let earned = tick(&mut w, PEER, &job, &duplicate());
        let origin = w
            .store(PEER)
            .entry(&earned.entry.unwrap())
            .unwrap()
            .unwrap();
        w.send(PEER);
        w.collect(SAM);
        let moved = transfer(&mut w, &duplicate(), &nora());
        let merge = w.store(SAM).entry(&moved).unwrap().unwrap();
        let now = w.now().as_millis();
        let s = w.store(LATE);
        assert_eq!(
            deliver(s, &[incoming(&merge, 3, now), incoming(&origin, 2, now)]),
            [crate::Outcome::Applied, crate::Outcome::Waiting]
        );
        assert_eq!(stars(s, &nora()), (0, 0));
        if ignored {
            // A non-rising device clock makes the second entry ineligible.
            prior.clock = origin.clock;
        }
        deliver(s, &[incoming(&prior, 2, now)]);
        let line = Line::plain("chores_done", earned.id, "gone").unwrap();
        let history = s.history(&line).unwrap();
        let add = history.iter().find(|h| h.entry == origin.id).unwrap();
        if ignored {
            assert_eq!(add.standing, crate::Standing::Ignored);
            assert_eq!(stars(s, &nora()), (0, 0));
        } else {
            assert_eq!(add.standing, crate::Standing::Lost);
            assert_eq!(stars(s, &nora()), (3, 3));
        }
    }
}

#[test]
fn competing_moves_cannot_fork_one_earning() {
    let mut w = upgraded();
    let other = super::super::home::add(
        &mut w,
        SAM,
        "Nora",
        crate::KindFields::Person(crate::home::PersonFields {
            role: crate::Field::Set("child".into()),
            ..Default::default()
        }),
    );
    let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
    tick(&mut w, SAM, &job, &duplicate());
    w.sync();
    transfer(&mut w, &duplicate(), &nora());
    w.advance(1000);
    let second = w
        .store(PEER)
        .merge_people(&jo(), &duplicate(), &other, &none())
        .unwrap()
        .entry
        .unwrap();
    // Only the later removal wins, but its predecessor is another removal.
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &nora()), (0, 0));
        assert_eq!(stars(s, &other), (0, 0));
    });
    w.store(PEER).undo(second, jo()).unwrap();
    check_copies(&mut w, |s| {
        assert_eq!(stars(s, &nora()), (3, 3));
        assert_eq!(stars(s, &other), (0, 3));
    });
}

#[test]
fn a_normal_save_cannot_attach_an_ungated_marker() {
    for rules in [1, MERGE_EARNINGS_RULES] {
        let mut w = household();
        w.restart(SAM, rules);
        let job = chore(&mut w, "Make bed", 3, vec![duplicate()]);
        let by = phone(&w, SAM);
        let s = w.store(SAM);
        let before = s.snapshot().unwrap();
        let write = Write::add(
            "chores_done",
            [
                ("child", Value::from(duplicate())),
                ("chore", Value::from(job)),
                ("on", Value::from(day())),
                ("stars", Value::Number(3)),
                (MARKER, Value::text("{}")),
            ],
        );
        assert!(matches!(
            s.save(by, Kind::Edit, vec![write]),
            Err(crate::CoreError::UnknownColumn {column,..}) if column == MARKER
        ));
        assert_eq!(s.snapshot().unwrap(), before);
    }
}
