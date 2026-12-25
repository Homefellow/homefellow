//! Random histories through the real mailbox: several devices adding, renaming, ticking and undoing, going
//! offline, restarting and syncing at random moments, with a join and a removal in the middle. At the end,
//! after everyone syncs, all members agree. Seeded and reproducible: `HOMEFELLOW_SEED=<n>` replays one, and
//! `HOMEFELLOW_SYNC_RANDOM_RUNS=<n>` runs more.

use homefellow_core::Write;
use homefellow_protocol::{EntryId, Kind, RowId};
use homefellow_sim::{retry, Interference, Rng, Sim, SimDevice};

use crate::common::*;

fn eli_p() -> RowId {
    RowId::from_bytes([0xe1; 16])
}

struct Who {
    device: SimDevice,
    person: RowId,
    own: Vec<EntryId>,
    gone: bool,
}

fn run(seed: u64, steps: usize) {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::new(seed, 1 + rng.below(4));
    let (devices, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let people = [sam_p(), jo_p(), eli_p()];
    let mut all: Vec<Who> = devices
        .into_iter()
        .zip(people)
        .map(|(device, person)| Who {
            device,
            person,
            own: Vec::new(),
            gone: false,
        })
        .collect();
    for i in 0..3 {
        add_todo(&mut all[0].device, &format!("To-do {i}"));
    }
    {
        let mut refs: Vec<&mut SimDevice> = all.iter_mut().map(|w| &mut w.device).collect();
        settle(&mut refs);
    }
    for step in 0..steps {
        if step == steps / 3 {
            // Nora's tablet joins, invited by Sam.
            all[0].device.wire.set_offline(false);
            let text = retry(50, || all[0].device.dev().invite(true))
                .unwrap()
                .to_text();
            let mut nora = sim.device("nora");
            nora.wire.set_interference(Interference {
                lose_answer: 20,
                ..Interference::NONE
            });
            retry(50, || {
                nora.dev()
                    .join(&text, "Nora's tablet", None.into())
                    .map(|_| ())
            })
            .unwrap();
            all.push(Who {
                device: nora,
                person: sam_p(),
                own: Vec::new(),
                gone: false,
            });
        }
        if step == 2 * steps / 3 {
            // Sam removes Eli's device, whatever Eli still had unsent.
            let eli = all[2].device.dev().device_id().unwrap();
            all[0].device.wire.set_offline(false);
            retry(50, || {
                all[0]
                    .device
                    .dev()
                    .remove_device(eli, Some(sam_p()))
                    .map(|_| ())
            })
            .unwrap();
            all[2].gone = true;
        }
        let i = rng.below(all.len());
        if all[i].gone {
            continue;
        }
        let w = &mut all[i];
        let todos: Vec<RowId> = w
            .device
            .dev()
            .store()
            .rows("todo", false)
            .unwrap()
            .into_iter()
            .map(|r| RowId::parse(&r.id).unwrap())
            .collect();
        let who = homefellow_core::Who::person(w.person.clone());
        match rng.below(10) {
            0 => {
                let s = w
                    .device
                    .dev()
                    .store_mut()
                    .save(
                        who,
                        Kind::Add,
                        vec![Write::add("todo", [("title", t(&format!("New {step}")))])],
                    )
                    .unwrap();
                w.own.extend(s.entry.map(|e| e.id));
            }
            1 | 2 if !todos.is_empty() => {
                let todo = todos[rng.below(todos.len())].clone();
                let s = w
                    .device
                    .dev()
                    .store_mut()
                    .save(
                        who,
                        Kind::Edit,
                        vec![Write::set(
                            "todo",
                            todo,
                            [("title", t(&format!("Renamed at {step}")))],
                        )],
                    )
                    .unwrap();
                w.own.extend(s.entry.map(|e| e.id));
            }
            3 if !todos.is_empty() => {
                let todo = todos[rng.below(todos.len())].clone();
                let tick = Write::add(
                    "todo_done",
                    [
                        ("todo", t(&todo.to_text())),
                        ("on", t("2026-12-03")),
                        ("by", t(&w.person.to_text())),
                    ],
                );
                let s = w
                    .device
                    .dev()
                    .store_mut()
                    .save(who, Kind::Done, vec![tick])
                    .unwrap();
                w.own.extend(s.entry.map(|e| e.id));
            }
            4 if !w.own.is_empty() => {
                let target = w.own[rng.below(w.own.len())];
                w.device
                    .dev()
                    .store_mut()
                    .undo(target, w.person.clone())
                    .unwrap();
            }
            5 => {
                let offline = rng.chance(50);
                w.device.wire.set_offline(offline);
            }
            6 => {
                let rough = if rng.chance(50) {
                    Interference::ROUGH
                } else {
                    Interference::NONE
                };
                w.device.wire.set_interference(rough);
            }
            7 => w.device.restart(),
            8 => sim.advance(rng.below(5_000) as i64),
            _ => {
                let _ = w.device.dev().sync();
            }
        }
    }
    let mut members: Vec<&mut SimDevice> = all
        .iter_mut()
        .filter(|w| !w.gone)
        .map(|w| {
            w.device.wire.set_offline(false);
            w.device.wire.set_interference(Interference::NONE);
            &mut w.device
        })
        .collect();
    settle(&mut members);
    agree(&mut members);
    for m in members.iter_mut() {
        assert!(
            m.dev().store().unsent().unwrap().is_empty(),
            "seed {seed}: {} still has unsent entries",
            m.name
        );
    }
}

#[test]
fn duplicate_invite_delivery_still_lets_the_tablet_join() {
    // The first copy succeeds, the duplicate gets StaleRequest, and the device re-signs.
    run(1006, 120);
}

#[test]
fn random_histories_through_the_mailbox_agree() {
    let env = |name: &str| std::env::var(name).ok().and_then(|s| s.parse::<u64>().ok());
    if let Some(seed) = env("HOMEFELLOW_SEED") {
        return run(seed, 120);
    }
    for seed in 0..env("HOMEFELLOW_SYNC_RANDOM_RUNS").unwrap_or(4) {
        run(1_000 + seed, 120);
    }
}
