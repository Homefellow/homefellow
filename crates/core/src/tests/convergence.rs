//! Many random histories: several devices make saves and undos on overlapping rows, pass some entries along
//! as they go, then every device is given every entry in its own random order, with repeats. All must end
//! with the same tables, the same winners, and the same as a rebuild from the record.

use std::panic::{catch_unwind, AssertUnwindSafe};

use homefellow_protocol::{EntryId, Kind, RowId, Value};

use super::harness::*;
use crate::{group, CoreError, Write};

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

const WORDS: &[&str] = &[
    "Buy stamps",
    "Renew the registration",
    "Book the grooming",
    "Change the filter",
    "Call Dr. Lee",
];

fn timing(rng: &mut Rng, todos: &[RowId]) -> Value {
    let null = |k: &'static str| (k, Value::Null);
    let mut members = vec![
        null("due"),
        null("before_event"),
        null("before_occurrence"),
        null("before_todo"),
        null("days_before"),
        null("repeats_every"),
        null("first_due"),
        null("appointment"),
    ];
    let mut put = |k: &str, v: Value| {
        if let Some(m) = members.iter_mut().find(|(n, _)| *n == k) {
            m.1 = v;
        }
    };
    match rng.below(4) {
        0 => put(
            "due",
            t(&format!("2027-0{}-1{}", 1 + rng.below(9), rng.below(10))),
        ),
        1 => put("repeats_every", t(&format!("P{}W", 1 + rng.below(12)))),
        2 => {
            if let Some(other) = rng.pick(todos) {
                put("before_todo", t(&other.to_text()));
                put("days_before", Value::Number(rng.below(30) as i64));
            }
        }
        _ => {}
    }
    group(members)
}

/// One random history, from its seed.
fn run(seed: u64) {
    let mut rng = Rng::new(seed);
    let n = 2 + rng.below(3);
    let people = [sam(), jo(), sam(), eli()];
    let mut w = World::new(&people[..n]);
    for d in &w.devices {
        let mut offset = rng.below(4001) as i64 - 2000;
        // Now and then a device whose clock is a day ahead.
        if rng.chance(10) {
            offset += 86_400_000;
        }
        d.offset.store(offset, std::sync::atomic::Ordering::SeqCst);
    }
    let (mut todos, mut entities, mut entries): (Vec<RowId>, Vec<RowId>, Vec<EntryId>) =
        (vec![], vec![], vec![]);
    for _ in 0..(20 + rng.below(25)) {
        w.advance(if rng.chance(30) {
            0
        } else {
            rng.below(3000) as i64
        });
        let d = rng.below(n);
        let person = w.devices[d].person.clone();
        let save: Option<(Kind, Vec<Write>)> = match rng.below(14) {
            0 | 1 => {
                let id = RowId::random();
                todos.push(id.clone());
                Some((
                    Kind::Add,
                    vec![Write::add_with_id(
                        "todo",
                        id,
                        [("title", t(rng.pick(WORDS).unwrap()))],
                    )],
                ))
            }
            2 => rng.pick(&todos).map(|r| {
                (
                    Kind::Edit,
                    vec![Write::set(
                        "todo",
                        r.clone(),
                        [("title", t(rng.pick(WORDS).unwrap()))],
                    )],
                )
            }),
            3 => rng.pick(&todos).map(|r| {
                (
                    Kind::Edit,
                    vec![Write::set(
                        "todo",
                        r.clone(),
                        [("note", t(&format!("note {}", rng.below(5))))],
                    )],
                )
            }),
            4 => {
                let tm = timing(&mut rng, &todos);
                rng.pick(&todos).map(|r| {
                    (
                        Kind::Edit,
                        vec![Write::set("todo", r.clone(), [("timing", tm)])],
                    )
                })
            }
            5 => {
                let id = RowId::random();
                entities.push(id.clone());
                Some((
                    Kind::Add,
                    vec![
                        Write::add_with_id(
                            "entity",
                            id.clone(),
                            [("type", t("animal")), ("name", t("Biscuit"))],
                        ),
                        Write::add_with_id("animal", id, [("kind", t("dog"))]),
                    ],
                ))
            }
            6 => {
                let (key, v) = if rng.chance(50) {
                    ("details/microchip", t("985112004"))
                } else {
                    ("details/free:Toy", t("the green ball"))
                };
                let v = if rng.chance(20) { Value::Null } else { v };
                rng.pick(&entities).map(|e| {
                    (
                        Kind::Edit,
                        vec![Write::set("entity", e.clone(), [(key, v)])],
                    )
                })
            }
            7 => match (rng.pick(&todos).cloned(), rng.pick(&entities).cloned()) {
                (Some(td), Some(e)) => Some((
                    Kind::Add,
                    vec![Write::add(
                        "todo_about",
                        [("todo", t(&td.to_text())), ("entity", t(&e.to_text()))],
                    )],
                )),
                _ => None,
            },
            8 => rng.pick(&todos).map(|td| {
                (
                    Kind::Done,
                    vec![Write::add(
                        "todo_done",
                        [
                            ("todo", t(&td.to_text())),
                            ("on", t("2026-12-02")),
                            ("by", t(&person.to_text())),
                            ("skipped", Value::Bool(rng.chance(20))),
                        ],
                    )],
                )
            }),
            9 => match (rng.pick(&todos).cloned(), rng.pick(&entities).cloned()) {
                (Some(td), Some(e)) if rng.chance(50) => Some((
                    Kind::Edit,
                    vec![Write::gone("todo_about", RowId::todo_about(&td, &e))],
                )),
                (Some(td), _) => Some((Kind::Edit, vec![Write::gone("todo", td)])),
                _ => None,
            },
            10 | 11 => {
                if let Some(target) = rng.pick(&entries).copied() {
                    let u = w.store(d).undo(target, person.clone()).unwrap();
                    entries.push(u.id);
                }
                None
            }
            12 => {
                w.send(d);
                None
            }
            _ => {
                let mut some: Vec<_> = w
                    .mailbox
                    .iter()
                    .filter(|_| rng.chance(50))
                    .cloned()
                    .collect();
                rng.shuffle(&mut some);
                deliver(w.store(d), &some);
                None
            }
        };
        if let Some((kind, writes)) = save {
            match w.store(d).save(crate::Who::person(person), kind, writes) {
                Ok(saved) => {
                    if let Some(e) = saved.entry {
                        entries.push(e.id);
                    }
                }
                // Random timings can make a loop, and random rows may not have arrived here yet: the door refuses.
                Err(
                    CoreError::TimingLoop { .. }
                    | CoreError::RowNotThere { .. }
                    | CoreError::NoEntity { .. },
                ) => {}
                Err(e) => panic!("save refused: {e}"),
            }
        }
    }
    for d in 0..n {
        w.send(d);
    }
    let all = w.mailbox.clone();
    for d in 0..n {
        let mut mine: Vec<_> = all
            .iter()
            .flat_map(|i| {
                if rng.chance(20) {
                    vec![i.clone(), i.clone()]
                } else {
                    vec![i.clone()]
                }
            })
            .collect();
        rng.shuffle(&mut mine);
        deliver(w.store(d), &mine);
    }
    w.assert_converged();
}

#[test]
fn random_histories_converge_whatever_the_order() {
    let (base, cases) = (
        env("HOMEFELLOW_SEED", 1),
        env("HOMEFELLOW_CONVERGENCE_CASES", 24),
    );
    for seed in base..base + cases {
        if catch_unwind(AssertUnwindSafe(|| run(seed))).is_err() {
            panic!("history {seed} didn't converge; replay it with HOMEFELLOW_SEED={seed} HOMEFELLOW_CONVERGENCE_CASES=1");
        }
    }
}
