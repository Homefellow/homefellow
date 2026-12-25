//! Sets of numbers in the household's count, as `[first, last]` pairs in order, none touching the next: a
//! device's recorded gaps, what it is missing, a copy's gaps (formats sections 14 and 15).

use std::collections::BTreeSet;

use homefellow_protocol::mailbox::MAX_WANT_GAPS;

/// Numbers as ranges.
pub(crate) type Gaps = Vec<[u64; 2]>;

/// Puts ranges in order and joins those that touch or overlap; drops empty ones.
pub(crate) fn normal(mut g: Gaps) -> Gaps {
    g.retain(|[a, b]| *a >= 1 && a <= b);
    g.sort_unstable();
    let mut out: Gaps = Vec::with_capacity(g.len());
    for [a, b] in g {
        match out.last_mut() {
            Some(last) if a <= last[1].saturating_add(1) => last[1] = last[1].max(b),
            _ => out.push([a, b]),
        }
    }
    out
}

/// `first..=last`, as ranges (none if empty).
pub(crate) fn range(first: u64, last: u64) -> Gaps {
    if first >= 1 && first <= last {
        vec![[first, last]]
    } else {
        Vec::new()
    }
}

/// Every number in either.
pub(crate) fn union(a: &[[u64; 2]], b: &[[u64; 2]]) -> Gaps {
    normal(a.iter().chain(b).copied().collect())
}

/// Every number in both.
pub(crate) fn intersect(a: &[[u64; 2]], b: &[[u64; 2]]) -> Gaps {
    let (a, b) = (normal(a.to_vec()), normal(b.to_vec()));
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let lo = a[i][0].max(b[j][0]);
        let hi = a[i][1].min(b[j][1]);
        if lo <= hi {
            out.push([lo, hi]);
        }
        if a[i][1] < b[j][1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// The numbers in `g` that aren't in `remove`.
pub(crate) fn minus(g: &[[u64; 2]], remove: &BTreeSet<u64>) -> Gaps {
    let mut out = Vec::new();
    for [a, b] in normal(g.to_vec()) {
        let mut start = a;
        for n in remove.range(a..=b) {
            if *n > start {
                out.push([start, n - 1]);
            }
            start = n.saturating_add(1);
        }
        if start <= b {
            out.push([start, b]);
        }
    }
    out
}

/// Whether any number lies strictly between `after` and `before`.
pub(crate) fn any_between(g: &[[u64; 2]], after: u64, before: u64) -> bool {
    g.iter().any(|[a, b]| *b > after && *a < before)
}

/// How many numbers.
pub(crate) fn count(g: &[[u64; 2]]) -> u64 {
    g.iter().map(|[a, b]| b - a + 1).sum()
}

/// At most `MAX_WANT_GAPS` ranges, covering every number in `g`: where there are more, the two closest are
/// joined (taking in the numbers between) until few enough. For naming what's missing in a request, where more
/// is harmless (a device that answers holds something in it) and fewer is not.
pub(crate) fn bounded(g: &[[u64; 2]]) -> Gaps {
    let mut g = normal(g.to_vec());
    while g.len() > MAX_WANT_GAPS {
        let (i, _) = g
            .windows(2)
            .enumerate()
            .min_by_key(|(_, w)| w[1][0] - w[0][1])
            .unwrap_or((0, &g[0..2]));
        let joined = [g[i][0], g[i + 1][1]];
        g.splice(i..=i + 1, [joined]);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_join_meet_and_part() {
        assert_eq!(
            normal(vec![[5, 7], [1, 2], [3, 3], [9, 9], [0, 4], [8, 6]]),
            vec![[1, 3], [5, 7], [9, 9]]
        );
        assert_eq!(
            union(&[[1, 3]], &[[4, 6], [10, 10]]),
            vec![[1, 6], [10, 10]]
        );
        assert_eq!(
            intersect(&[[1, 10]], &[[3, 4], [8, 12]]),
            vec![[3, 4], [8, 10]]
        );
        assert_eq!(intersect(&[[1, 2]], &[[3, 4]]), Vec::<[u64; 2]>::new());
        assert_eq!(
            minus(&[[1, 10]], &[1, 4, 5, 10, 11].into_iter().collect()),
            vec![[2, 3], [6, 9]]
        );
        assert!(
            any_between(&[[5, 6]], 4, 7)
                && !any_between(&[[5, 6]], 6, 9)
                && !any_between(&[[5, 6]], 1, 5)
        );
        assert_eq!(count(&[[1, 3], [7, 7]]), 4);
        let many: Gaps = (0..300u64).map(|i| [i * 10 + 1, i * 10 + 2]).collect();
        let b = bounded(&many);
        assert!(b.len() <= MAX_WANT_GAPS);
        assert!(
            intersect(&b, &many) == normal(many.clone()),
            "every number still covered"
        );
        assert!(homefellow_protocol::mailbox::gaps_ok(&b));
    }
}
