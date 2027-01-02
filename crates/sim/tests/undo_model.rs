//! Replay a shortest witness for each distinct local transition of the model.
#[path = "../../../tools/verification/model/undo.rs"]
mod model;

use homefellow_core::{Incoming, NewTodo, Outcome, SaveOptions, Store, StoreOptions};
use homefellow_protocol::{Entry, FullDate, Received, RowId};
use model::{explore, Change, Change::*, Device::*, Replica, Rule, Step, CHANGES};
use std::collections::{HashMap, HashSet};

fn deliver(store: &mut Store, entry: &Entry, mailbox_number: u64) -> Outcome {
    let incoming = Incoming {
        entry: Received::Known(entry.clone()),
        mailbox_number,
        stamp: entry.at,
    };
    store.receive(&[incoming]).pop().unwrap().unwrap()
}

fn replay(trace: &[Step], expected: Replica) {
    let dir = homefellow_sim::temp_dir();
    let mut stores = ["phone", "tablet", "jo", "jo-tablet"]
        .map(|name| Store::open(dir.path().join(name), StoreOptions::default()).unwrap());
    let sam = RowId::from_bytes([0x5a; 16]);
    let jo = RowId::from_bytes([0x70; 16]);
    let day = FullDate::parse("2026-12-02").unwrap();
    let task = NewTodo {
        title: "Walk Biscuit".into(),
        ..Default::default()
    };
    let phone = &mut stores[SamPhone as usize];
    let todo = phone
        .add_todo(&sam, &task, &SaveOptions::default())
        .unwrap()
        .id;
    let add = phone.unsent().unwrap().pop().unwrap();
    for store in &mut stores {
        deliver(store, &add, 1);
    }

    // Use real saves and reuse the resulting entries for every delivery.
    let mut log = HashMap::<Change, (Entry, u64)>::new();
    let mut rows = HashMap::new();
    for &Step(device, change) in trace {
        let store = &mut stores[device as usize];
        if device != change.origin() {
            let (entry, number) = &log[&change];
            let known = store.entry(&entry.id).unwrap().is_some();
            let outcome = deliver(store, entry, *number);
            assert_eq!(
                outcome,
                if known {
                    Outcome::Duplicate
                } else {
                    Outcome::Applied
                },
                "{trace:?}"
            );
            continue;
        }
        let by = match change {
            SamTick | SamUndo => &sam,
            JoTick | JoUndoesSam => &jo,
        };
        let entry = if matches!(change, SamUndo | JoUndoesSam) {
            let target = log[&SamTick].0.id;
            let undo = store
                .undo_with(target, by.clone(), &SaveOptions::token("undo"))
                .unwrap();
            assert_eq!(undo.undoes, Some(target), "{trace:?}");
            undo
        } else {
            let done = store
                .tick(by, &todo, day, None, &SaveOptions::token("tick"))
                .unwrap();
            assert_eq!(done.repeated, log.contains_key(&change), "{trace:?}");
            if let Some(original) = rows.insert(change, done.id.clone()) {
                assert_eq!(done.id, original, "{trace:?}");
            }
            store.entry(&done.entry.unwrap()).unwrap().unwrap()
        };
        assert_eq!(entry.by.as_ref(), Some(by), "{trace:?}");
        if let Some((original, _)) = log.get(&change) {
            assert_eq!(&entry, original, "{trace:?}");
        } else {
            log.insert(change, (entry, log.len() as u64 + 2));
        }
    }

    let Step(device, _) = *trace.last().unwrap();
    let store = &stores[device as usize];
    for (&change, (entry, _)) in &log {
        assert_eq!(
            store.entry(&entry.id).unwrap().is_some(),
            expected.has(change),
            "{trace:?}"
        );
    }
    let check_visible = |store: &Store, sam_visible: bool, jo_visible: bool| {
        let ticks = store.todo_ticks(&todo).unwrap();
        assert_eq!(
            ticks.len(),
            usize::from(sam_visible) + usize::from(jo_visible),
            "{trace:?}"
        );
        for (change, by, visible) in [(SamTick, &sam, sam_visible), (JoTick, &jo, jo_visible)] {
            if visible {
                assert!(
                    ticks.iter().any(|t| t.by.as_ref() == Some(by)
                        && t.id == rows[&change]
                        && t.on == day
                        && !t.skipped),
                    "{trace:?}"
                );
            }
        }
    };
    check_visible(store, expected.sam, expected.jo);

    // Reconnect all devices. Echoes also supply the sender's original stamp.
    for store in &mut stores {
        for change in CHANGES {
            if let Some((entry, number)) = log.get(&change) {
                deliver(store, entry, *number);
            }
        }
    }
    // Identical snapshots can still share the same wrong result.
    check_visible(
        &stores[0],
        log.contains_key(&SamTick) && !log.contains_key(&SamUndo),
        log.contains_key(&JoTick),
    );
    let first = stores[0].snapshot().unwrap();
    for store in &stores[1..] {
        let differences = first.differences(&store.snapshot().unwrap());
        assert!(
            differences.is_empty(),
            "{trace:?} diverged in {differences:?}"
        );
    }
}

#[test]
fn store_matches_each_local_transition() {
    let mut covered = HashSet::new();
    explore(Rule::Normal, |trace, before, after| {
        // Differences in the untouched stores need no second replay.
        if covered.insert((before, *trace.last().unwrap())) {
            replay(trace, after);
        }
    })
    .unwrap();
    println!("{} distinct local transitions replayed", covered.len());
    assert_eq!(covered.len(), 188);
}
