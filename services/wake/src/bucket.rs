//! A rate limit kept in one number: the generic cell rate algorithm. `tat` (the theoretical arrival time) is
//! when the bucket would be full again; a take is allowed while that is no more than `burst - 1` intervals
//! ahead of now. It needs one integer column, and it refills smoothly: one more take per interval.

/// Takes one from the bucket at `now` (ms): the new `tat` if allowed, or when the next take will be allowed.
pub fn take(tat: i64, now: i64, interval: i64, burst: u32) -> Result<i64, i64> {
    let base = tat.max(now);
    let tolerance = interval.saturating_mul(i64::from(burst.saturating_sub(1)));
    let ahead = base.saturating_sub(now);
    if ahead > tolerance {
        Err(base.saturating_sub(tolerance))
    } else {
        Ok(base.saturating_add(interval))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_then_one_per_interval() {
        let (i, now) = (20_000, 1_000_000);
        let mut tat = 0;
        for _ in 0..3 {
            tat = take(tat, now, i, 3).unwrap();
        }
        assert_eq!(take(tat, now, i, 3), Err(now + i));
        assert_eq!(take(tat, now + i - 1, i, 3), Err(now + i));
        tat = take(tat, now + i, i, 3).unwrap();
        assert_eq!(take(tat, now + i, i, 3), Err(now + 2 * i));
        // Long quiet: the whole burst again, no more.
        let later = now + 100 * i;
        for _ in 0..3 {
            tat = take(tat, later, i, 3).unwrap();
        }
        assert!(take(tat, later, i, 3).is_err());
    }

    #[test]
    fn a_burst_of_one_is_one_per_interval() {
        let tat = take(0, 500, 100, 1).unwrap();
        assert_eq!(take(tat, 599, 100, 1), Err(600));
        assert!(take(tat, 600, 100, 1).is_ok());
    }

    #[test]
    fn extremes_never_overflow() {
        // Only that these return, in debug and release alike.
        for (tat, now, interval, burst) in [
            (i64::MAX, 0, i64::MAX, u32::MAX),
            (i64::MIN, i64::MAX, 1, 1),
            (0, i64::MIN, 1, 0),
            (i64::MAX, i64::MIN, i64::MAX, 0),
        ] {
            let _ = take(tat, now, interval, burst);
        }
        assert_eq!(take(i64::MIN, i64::MAX, 1, 1), Ok(i64::MAX));
    }
}
