//! Which change wins a line, and whether an undo counts (formats section 7). Pure functions: the core stores
//! the candidates and calls these.

use crate::clock::EffectiveClock;
use crate::entry::{EntryRef, Kind};
use crate::ids::EntryId;

/// One change to a line, as the winner rule sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate<K> {
    /// Whatever the caller uses to find the change again, such as (entry id, seq).
    pub key: K,
    /// Its entry's id: the last step of the rule, should two clocks ever be equal.
    pub entry: EntryId,
    /// Its entry's rank.
    pub rank: i64,
    /// Its entry's clock as compared: `Clock::effective` with the bundle's stamp, or `None` before it has one.
    pub clock: EffectiveClock,
    /// Whether its entry is applied (its `needs` is known). A held entry's change never wins.
    pub applied: bool,
    /// Whether an undo that counts has taken its entry back.
    pub taken_back: bool,
}

/// The winning change among one line's candidates: of those applied and not taken back, the highest rank, then
/// the latest effective clock, then the greater entry id. `None` if none qualifies, which shows as never set.
///
/// The order candidates are given in never matters. An entry sets a line at most once (`Entry::check`), so two
/// candidates share an entry id only if the caller passed the same change twice.
pub fn winner<K>(candidates: &[Candidate<K>]) -> Option<&Candidate<K>> {
    candidates
        .iter()
        .filter(|c| c.applied && !c.taken_back)
        .max_by(|a, b| (a.rank, a.clock, a.entry).cmp(&(b.rank, b.clock, b.entry)))
}

/// Whether `undo` takes back `target`: `undo` is an undo naming `target`, both have the same `by`, and `target`
/// is an add, edit or done. So an undo of an undo never counts.
pub fn undo_counts(undo: EntryRef<'_>, target: EntryRef<'_>) -> bool {
    *undo.kind == Kind::Undo
        && undo.undoes == Some(target.id)
        && undo.by.is_some()
        && undo.by == target.by
        && matches!(target.kind, Kind::Add | Kind::Edit | Kind::Done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{DeviceId, RowId};

    fn cand(key: u8, rank: i64, time: u64, counter: u16, device: u8) -> Candidate<u8> {
        Candidate {
            key,
            entry: EntryId::from_bytes([key; 16]),
            rank,
            clock: crate::Clock::new(time, counter, DeviceId::from_bytes([device; 16]))
                .unwrap()
                .effective(None),
            applied: true,
            taken_back: false,
        }
    }

    fn permutations(v: &[Candidate<u8>]) -> Vec<Vec<Candidate<u8>>> {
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

    fn win(v: &[Candidate<u8>]) -> Option<u8> {
        let all: Vec<Option<u8>> = permutations(v)
            .iter()
            .map(|p| winner(p).map(|c| c.key))
            .collect();
        assert!(
            all.windows(2).all(|w| w[0] == w[1]),
            "order changed the winner"
        );
        all[0]
    }

    #[test]
    fn later_clock_wins_and_device_breaks_a_time_tie() {
        assert_eq!(
            win(&[
                cand(1, 0, 10, 0, 1),
                cand(2, 0, 20, 0, 1),
                cand(3, 0, 15, 9, 2)
            ]),
            Some(2)
        );
        assert_eq!(win(&[cand(1, 0, 10, 1, 1), cand(2, 0, 10, 0, 2)]), Some(1));
        assert_eq!(win(&[cand(1, 0, 10, 0, 1), cand(2, 0, 10, 0, 2)]), Some(2));
    }

    #[test]
    fn equal_clocks_are_decided_by_the_greater_entry_id_in_either_order() {
        // The review's probe: two entries with the same clock.
        let (a, b) = (cand(1, 0, 10, 0, 1), cand(2, 0, 10, 0, 1));
        assert_eq!(winner(&[a.clone(), b.clone()]).unwrap().key, 2);
        assert_eq!(winner(&[b, a]).unwrap().key, 2);
    }

    #[test]
    fn rank_beats_clock() {
        assert_eq!(
            win(&[
                cand(1, 1, 10, 0, 1),
                cand(2, 0, 99, 0, 2),
                cand(3, 0, 50, 0, 3)
            ]),
            Some(1)
        );
    }

    #[test]
    fn taken_back_and_held_changes_never_win() {
        let mut back = cand(1, 5, 99, 0, 1);
        back.taken_back = true;
        let mut held = cand(2, 5, 98, 0, 2);
        held.applied = false;
        assert_eq!(
            win(&[
                back.clone(),
                held.clone(),
                cand(3, 0, 10, 0, 3),
                cand(4, 0, 5, 0, 4)
            ]),
            Some(3)
        );
        assert_eq!(win(&[back, held]), None);
        assert_eq!(win(&[]), None);
    }

    #[test]
    fn undo_eligibility() {
        fn r<'a>(
            id: &'a EntryId,
            kind: &'a Kind,
            by: Option<&'a RowId>,
            undoes: Option<&'a EntryId>,
        ) -> EntryRef<'a> {
            EntryRef {
                id,
                kind,
                by,
                undoes,
            }
        }
        let (sam, jo) = (&RowId::random(), &RowId::random());
        let (tick, undo, redo) = (&EntryId::random(), &EntryId::random(), &EntryId::random());

        let sams_undo = r(undo, &Kind::Undo, Some(sam), Some(tick));
        for kind in [&Kind::Add, &Kind::Edit, &Kind::Done] {
            assert!(undo_counts(sams_undo, r(tick, kind, Some(sam), None)));
        }
        // Same person only.
        assert!(!undo_counts(
            sams_undo,
            r(tick, &Kind::Done, Some(jo), None)
        ));
        // Only add, edit and done.
        for kind in [&Kind::Calendar, &Kind::Join, &Kind::Remove] {
            assert!(!undo_counts(sams_undo, r(tick, kind, Some(sam), None)));
        }
        let other = Kind::Other("reading".into());
        assert!(!undo_counts(sams_undo, r(tick, &other, Some(sam), None)));
        // An undo of an undo never counts.
        let undo_of_undo = r(redo, &Kind::Undo, Some(sam), Some(undo));
        assert!(!undo_counts(undo_of_undo, sams_undo));
        // It must name the target, and be an undo.
        assert!(!undo_counts(
            r(undo, &Kind::Undo, Some(sam), Some(redo)),
            r(tick, &Kind::Done, Some(sam), None)
        ));
        assert!(!undo_counts(
            r(undo, &Kind::Edit, Some(sam), Some(tick)),
            r(tick, &Kind::Done, Some(sam), None)
        ));
    }
}
