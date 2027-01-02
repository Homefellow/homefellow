//! Explicit-state check at the Store boundary. See README.md for the assumptions.
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Device {
    SamPhone,
    SamTablet,
    JoPhone,
    JoTablet,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Change {
    SamTick,
    SamUndo,
    JoTick,
    JoUndoesSam,
}

use Change::*;
use Device::*;

pub const CHANGES: [Change; 4] = [SamTick, SamUndo, JoTick, JoUndoesSam];
const DEVICES: [Device; 4] = [SamPhone, SamTablet, JoPhone, JoTablet];

impl Change {
    pub fn origin(self) -> Device {
        match self {
            SamTick => SamPhone,
            SamUndo => SamTablet,
            JoTick => JoPhone,
            JoUndoesSam => JoTablet,
        }
    }
}

// At the origin this is a save (or a retry with its original token).
// Anywhere else it is a delivery (or a duplicate with the same entry ID).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Step(pub Device, pub Change);

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Replica {
    seen: [bool; CHANGES.len()],
    pub sam: bool,
    pub jo: bool,
}

type State = [Replica; DEVICES.len()];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rule {
    Normal,
    ForgetEarlyUndo,
    RepeatUndoneSave,
    UndoBoth,
    IgnoreAuthor,
}

impl Replica {
    pub fn has(self, change: Change) -> bool {
        self.seen[change as usize]
    }

    // Incremental materialization. Each negative control alters just one rule.
    fn apply(&mut self, Step(device, change): Step, rule: Rule) {
        if self.has(change) {
            if rule == Rule::RepeatUndoneSave && device == SamPhone && change == SamTick {
                self.sam = true;
            }
            return;
        }
        self.seen[change as usize] = true;
        match change {
            SamTick => self.sam = rule == Rule::ForgetEarlyUndo || !self.has(SamUndo),
            SamUndo => {
                self.sam = false;
                if rule == Rule::UndoBoth {
                    self.jo = false;
                }
            }
            JoTick => self.jo = true,
            // Jo can record an Undo naming Sam's tick. Only Sam can take it back.
            JoUndoesSam => {
                if rule == Rule::IgnoreAuthor {
                    self.sam = false;
                }
            }
        }
    }
}

// Independent of arrival order, the visible rows must equal the two original
// ticks minus the one taken back by its own author. Check even on self-loops.
fn violation(before: Replica, after: Replica, change: Change) -> Option<&'static str> {
    if before.has(change) && before != after {
        return Some("retry changed the replica");
    }
    let mut expected = before.seen;
    expected[change as usize] = true;
    if after.seen != expected {
        return Some("the log lost or invented an entry");
    }
    if after.sam != (after.has(SamTick) && !after.has(SamUndo)) {
        return Some("Sam's tick disagrees with the log");
    }
    if after.jo != after.has(JoTick) {
        return Some("Jo's tick disagrees with the log");
    }
    None
}

#[derive(Debug, Default)]
pub struct Counts {
    pub states: usize,
    pub transitions: usize,
    pub retries: usize,
}

// Each edge costs one step. Check before deduplication so that both retries and
// the last edge of the shortest failing path are observable.
pub fn explore(
    rule: Rule,
    mut visit: impl FnMut(&[Step], Replica, Replica),
) -> Result<Counts, (&'static str, Vec<Step>)> {
    let initial = State::default();
    let mut seen = HashSet::from([initial]);
    let mut queue = VecDeque::from([(initial, vec![])]);
    let mut counts = Counts::default();
    while let Some((state, path)) = queue.pop_front() {
        counts.states += 1;
        for device in DEVICES {
            let before = state[device as usize];
            for change in CHANGES {
                if device == change.origin() {
                    // Both tablet owners must first see the tick to select it.
                    if matches!(change, SamUndo | JoUndoesSam) && !before.has(SamTick) {
                        continue;
                    }
                } else if !state[change.origin() as usize].has(change) {
                    continue;
                }
                let step = Step(device, change);
                let mut trace = path.clone();
                trace.push(step);
                let mut next = state;
                let after = &mut next[device as usize];
                after.apply(step, rule);
                if let Some(problem) = violation(before, *after, change) {
                    return Err((problem, trace));
                }
                counts.transitions += 1;
                counts.retries += usize::from(before.has(change));
                visit(&trace, before, *after);
                if seen.insert(next) {
                    queue.push_back((next, trace));
                }
            }
        }
    }
    Ok(counts)
}

#[test]
fn all_reachable_states() {
    let counts = explore(Rule::Normal, |_, _, _| {}).unwrap();
    println!("{counts:?}");
    // A mistakenly disabled action must not turn the check into a smaller pass.
    assert_eq!(
        (counts.states, counts.transitions, counts.retries),
        (1809, 25722, 17160)
    );
}

#[test]
fn shortest_counterexamples() {
    for (rule, expected_failure, steps) in [
        (
            Rule::ForgetEarlyUndo,
            "Sam's tick disagrees with the log",
            5,
        ),
        (Rule::RepeatUndoneSave, "retry changed the replica", 5),
        (Rule::UndoBoth, "Jo's tick disagrees with the log", 5),
        (Rule::IgnoreAuthor, "Sam's tick disagrees with the log", 3),
    ] {
        let (problem, trace) = explore(rule, |_, _, _| {}).unwrap_err();
        println!(
            "{rule:?} fails in {} steps ({problem}) {trace:?}",
            trace.len()
        );
        assert_eq!(problem, expected_failure);
        assert_eq!(trace.len(), steps);
    }
}
