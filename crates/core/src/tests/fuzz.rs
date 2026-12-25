//! Adopted from the review of this package. Raw entries (not made by the door): gaps, clocks that don't rise, clocks far ahead, held entries, undos of
//! anything in any order. Several receivers, different orders, duplicates, restarts, upgrades at different
//! times. All must end identical, identical to their rebuild, and identical to an independent oracle.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicI64;
use std::sync::Arc;

use homefellow_protocol::*;

use super::harness::{Rng, START};
use super::raw::*;
use crate::{group, Incoming, Store};

fn gen_changes(rng: &mut Rng) -> Vec<Change> {
    let todos = [rid(0x11), rid(0x12)];
    let ents = [rid(0x21), rid(0x22)];
    let ticks = [rid(0x31), rid(0x32)];
    let t = |s: &str| Value::text(s);
    let mut out: Vec<Change> = Vec::new();
    let n = 1 + rng.below(3);
    for _ in 0..n {
        let td = todos[rng.below(2)].clone();
        let en = ents[rng.below(2)].clone();
        let tk = ticks[rng.below(2)].clone();
        let ta = RowId::todo_about(&td, &en);
        let c = match rng.below(18) {
            0 | 1 => ch("todo", &td, "title", t(["a", "b", "c"][rng.below(3)])),
            2 => ch(
                "todo",
                &td,
                "note",
                if rng.chance(20) { Value::Null } else { t("n") },
            ),
            3 => {
                let mut m = vec![
                    ("due", Value::Null),
                    ("before_event", Value::Null),
                    ("before_occurrence", Value::Null),
                    ("before_todo", Value::Null),
                    ("days_before", Value::Null),
                    ("repeats_every", Value::Null),
                    ("first_due", Value::Null),
                    ("appointment", Value::Null),
                ];
                if rng.chance(50) {
                    m[0].1 = t("2027-01-11");
                } else {
                    m[5].1 = t("P8W");
                }
                ch("todo", &td, "timing", group(m))
            }
            4 => ch("todo", &td, "gone", Value::Bool(rng.chance(50))),
            5 | 6 => ch("entity", &en, "type", t(["animal", "person"][rng.below(2)])),
            7 => ch("entity", &en, "name", t("Biscuit")),
            8 => ch(
                "entity",
                &en,
                "left",
                group([
                    ("gone", Value::Bool(rng.chance(50))),
                    ("gone_on", Value::Null),
                    ("gone_why", Value::Null),
                ]),
            ),
            9 => ch(
                "entity",
                &en,
                "details/microchip",
                if rng.chance(30) {
                    Value::Null
                } else {
                    t("985")
                },
            ),
            10 => ch(
                "entity",
                &en,
                "details/free:Toy",
                if rng.chance(30) {
                    Value::Null
                } else {
                    t("ball")
                },
            ),
            11 => ch(
                "animal",
                &en,
                "kind",
                if rng.chance(20) {
                    Value::Null
                } else {
                    t(["dog", "cat"][rng.below(2)])
                },
            ),
            12 | 13 => ch("todo_about", &ta, "todo", t(&td.to_text())),
            14 => ch("todo_about", &ta, "gone", Value::Bool(rng.chance(50))),
            15 | 16 => ch("todo_done", &tk, "todo", t(&td.to_text())),
            _ => ch("todo_done", &tk, "gone", Value::Bool(rng.chance(50))),
        };
        if !out.iter().any(|o| o.line == c.line) {
            out.push(c);
        }
    }
    out
}

struct Sent {
    e: Entry,
    mailbox: u64,
    stamp: i64,
}

fn history(rng: &mut Rng) -> Vec<Sent> {
    let authors = [dev(0xa1), dev(0xb2), dev(0xc3)];
    let people = [rid(0x5a), rid(0x70)];
    let total = 12 + rng.below(20);
    let ids: Vec<EntryId> = (0..total)
        .map(|i| {
            EntryId::from_bytes(
                [(i as u8)
                    .wrapping_mul(37)
                    .wrapping_add(rng.below(200) as u8); 16],
            )
        })
        .collect();
    let ids: Vec<EntryId> = ids
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let total = ids.len();
    let mut next_number = [1u64; 3];
    let mut last_time = [START as u64; 3];
    let mut out = Vec::new();
    let mut truth = START;
    let mut bundle = 1u64;
    let mut order: Vec<usize> = (0..total).collect();
    rng.shuffle(&mut order);
    for (k, &i) in order.iter().enumerate() {
        let a = rng.below(3);
        truth += rng.below(2000) as i64;
        // Clock: mostly rising, sometimes not, sometimes a day ahead.
        let time = match rng.below(20) {
            0..=2 => last_time[a].saturating_sub(rng.below(3) as u64 * 500),
            3 => truth as u64 + 86_400_000,
            _ => (truth as u64 + a as u64 * 137).max(1),
        };
        last_time[a] = time;
        let by = people[rng.below(2)].clone();
        let needs = if rng.chance(12) { 2 } else { 1 };
        let e = match rng.below(10) {
            0..=2 => raw(
                ids[i],
                Kind::Undo,
                Some(by),
                authors[a],
                next_number[a],
                time,
                rng.below(3) as u16,
                Some(ids[order[rng.below(total)]]),
                needs,
                vec![],
            ),
            3 => raw(
                ids[i],
                Kind::Calendar,
                None,
                authors[a],
                next_number[a],
                time,
                0,
                None,
                needs,
                gen_changes(rng),
            ),
            4..=6 => raw(
                ids[i],
                Kind::Add,
                Some(by),
                authors[a],
                next_number[a],
                time,
                rng.below(3) as u16,
                None,
                needs,
                gen_changes(rng),
            ),
            7 => raw(
                ids[i],
                Kind::Done,
                Some(by),
                authors[a],
                next_number[a],
                time,
                0,
                None,
                needs,
                gen_changes(rng),
            ),
            _ => raw(
                ids[i],
                Kind::Edit,
                Some(by),
                authors[a],
                next_number[a],
                time,
                rng.below(3) as u16,
                None,
                needs,
                gen_changes(rng),
            ),
        };
        e.check().unwrap();
        next_number[a] += 1;
        if rng.chance(60) || k == 0 {
            bundle += 1;
        }
        // One bundle holds one device's entries; a new device means a new bundle.
        out.push(Sent {
            e,
            mailbox: bundle * 3 + a as u64,
            stamp: truth + 50,
        });
    }
    // Entries in one bundle share one stamp: use the bundle's first.
    let mut first: BTreeMap<u64, i64> = BTreeMap::new();
    for s in &out {
        first.entry(s.mailbox).or_insert(s.stamp);
    }
    for s in &mut out {
        s.stamp = first[&s.mailbox];
    }
    out
}

/// Section 5 and 7, written again from the text, to check the winner and taken-back tables against.
type Winners = BTreeMap<(String, String, String), String>;

fn oracle(sent: &[Sent]) -> (Winners, BTreeSet<String>) {
    let mut applied: BTreeMap<EntryId, &Sent> = BTreeMap::new();
    let devices: BTreeSet<DeviceId> = sent.iter().map(|s| s.e.device).collect();
    for d in devices {
        let mut mine: Vec<&Sent> = sent.iter().filter(|s| s.e.device == d).collect();
        mine.sort_by_key(|s| s.e.number);
        let mut last: Option<Clock> = None;
        for s in mine {
            if last.is_some_and(|l| s.e.clock <= l) {
                continue;
            }
            last = Some(s.e.clock);
            applied.insert(s.e.id, s);
        }
    }
    let mut taken = BTreeSet::new();
    for s in applied.values() {
        if s.e.kind != Kind::Undo {
            continue;
        }
        let Some(t) = applied.get(&s.e.undoes.unwrap()) else {
            continue;
        };
        if t.e.by == s.e.by && matches!(t.e.kind, Kind::Add | Kind::Edit | Kind::Done) {
            taken.insert(t.e.id);
        }
    }
    let mut best: BTreeMap<(String, String, String), (u64, Clock, EntryId)> = BTreeMap::new();
    for s in applied.values() {
        if taken.contains(&s.e.id) {
            continue;
        }
        let eff = s.e.clock.time().min(s.stamp as u64 + 300_000);
        for c in &s.e.changes {
            let key = (
                c.line.table().to_owned(),
                c.line.row().to_text(),
                c.line.column().to_text(),
            );
            let cand = (eff, s.e.clock, s.e.id);
            match best.get(&key) {
                Some(b) if *b >= cand => {}
                _ => {
                    best.insert(key, cand);
                }
            }
        }
    }
    (
        best.into_iter().map(|(k, v)| (k, v.2.to_text())).collect(),
        taken.into_iter().map(|t| t.to_text()).collect(),
    )
}

fn run(seed: u64) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    let sent = history(&mut rng);
    let dir = super::harness::test_dir();
    let time = Arc::new(AtomicI64::new(START + 10_000_000));
    let all: Vec<Incoming> = sent
        .iter()
        .map(|s| incoming(&s.e, s.mailbox, s.stamp))
        .collect();

    // The reference: knows version 2 from the start, takes everything in a tidy order.
    let mut reference = Store::open(dir.path().join("ref.sqlite"), opts(&time, 2)).unwrap();
    let mut tidy: Vec<&Sent> = sent.iter().collect();
    tidy.sort_by_key(|s| (s.e.device, s.e.number));
    for s in tidy {
        for r in reference.receive(&[incoming(&s.e, s.mailbox, s.stamp)]) {
            r.map_err(|e| format!("reference refused: {e}"))?;
        }
    }

    let mut stores = Vec::new();
    for r in 0..3 {
        let path = dir.path().join(format!("r{r}.sqlite"));
        let mut version = if r == 0 { 2 } else { 1 };
        let mut store = Store::open(&path, opts(&time, version)).unwrap();
        let mut mine: Vec<Incoming> = all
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
        let upgrade_at = rng.below(mine.len() + 1);
        for (k, i) in mine.iter().enumerate() {
            if r == 1 && k == upgrade_at {
                store.upgrade(2).unwrap();
                version = 2;
            }
            if r == 2 && rng.chance(15) {
                drop(store);
                store = Store::open(&path, opts(&time, version)).unwrap();
            }
            for res in store.receive(std::slice::from_ref(i)) {
                res.map_err(|e| format!("receiver {r} refused: {e}"))?;
            }
        }
        if version < 2 {
            if r == 2 {
                drop(store);
                store = Store::open(&path, opts(&time, 2)).unwrap();
            } else {
                store.upgrade(2).unwrap();
            }
        }
        stores.push(store);
    }
    for (r, s) in stores.iter().enumerate() {
        let d = diff(s, &reference);
        if !d.is_empty() {
            return Err(format!("receiver {r} differs from the reference in {d:?}"));
        }
        let rebuilt = s
            .rebuild(dir.path().join(format!("rebuild{r}.sqlite")))
            .unwrap();
        let d = diff(s, &rebuilt);
        if !d.is_empty() {
            return Err(format!("receiver {r} differs from its rebuild in {d:?}"));
        }
    }
    // The oracle.
    let (winners, taken) = oracle(&sent);
    let snap = reference.snapshot().unwrap();
    let got_w: BTreeMap<(String, String, String), String> = snap.tables["winner"]
        .iter()
        .map(|r| {
            let v: Vec<String> = serde_json::from_str(r).unwrap();
            ((v[0].clone(), v[1].clone(), v[2].clone()), v[3].clone())
        })
        .collect();
    let got_t: BTreeSet<String> = snap.tables["taken_back"]
        .iter()
        .map(|r| serde_json::from_str::<Vec<String>>(r).unwrap()[0].clone())
        .collect();
    if got_t != taken {
        return Err(format!("taken back: store {got_t:?}, oracle {taken:?}"));
    }
    if got_w != winners {
        let bad: Vec<_> = winners
            .iter()
            .filter(|(k, v)| got_w.get(*k) != Some(v))
            .collect();
        let extra: Vec<_> = got_w
            .iter()
            .filter(|(k, _)| !winners.contains_key(*k))
            .collect();
        return Err(format!(
            "winners differ from the oracle: {bad:?} extra {extra:?}"
        ));
    }
    Ok(())
}

#[test]
fn raw_histories_converge() {
    // About 30 by default; the convergence test's variables run more or replay one.
    let cases: u64 = std::env::var("HOMEFELLOW_CONVERGENCE_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);
    let base: u64 = std::env::var("HOMEFELLOW_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let mut failures = Vec::new();
    for seed in base..base + cases {
        if let Err(e) = run(seed) {
            failures.push(format!("seed {seed}: {e}"));
            if failures.len() >= 5 {
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
