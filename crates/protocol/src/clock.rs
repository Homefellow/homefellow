//! The hybrid logical clock (formats section 5).

use crate::ids::DeviceId;
use crate::value::{text_form, Moment};
use crate::Error;

/// How far past the mailbox's stamp an entry's time may count: five minutes.
pub const CLOCK_AHEAD_LIMIT_MS: u64 = 5 * 60 * 1000;

const MAX_TIME: u64 = (1 << 48) - 1;

fn millis(now: Moment) -> u64 {
    // Moments are limited to years 0000-9999, so after 1970 they always fit the 12 hex characters.
    (now.as_millis().max(0) as u64).min(MAX_TIME)
}

/// One entry's clock: time, counter and the device that made it. Ordered as its text sorts, and never equal
/// for two different entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Clock {
    time: u64,
    counter: u16,
    device: DeviceId,
}

impl Clock {
    /// A clock with these parts. The time must fit 48 bits.
    pub fn new(time: u64, counter: u16, device: DeviceId) -> Result<Self, Error> {
        if time > MAX_TIME {
            return Err(Error::format("clock time beyond 48 bits"));
        }
        Ok(Clock {
            time,
            counter,
            device,
        })
    }
    /// Milliseconds since 1970 in UTC.
    pub fn time(&self) -> u64 {
        self.time
    }
    /// The counter for entries within the same millisecond.
    pub fn counter(&self) -> u16 {
        self.counter
    }
    /// The device that made the entry.
    pub fn device(&self) -> DeviceId {
        self.device
    }

    /// What this entry is compared by: its effective time (its own, or the mailbox's stamp plus five minutes,
    /// whichever is earlier), then its own clock. Before the bundle is stamped (`None`), its own time.
    pub fn effective(&self, stamp: Option<Moment>) -> EffectiveClock {
        let time = match stamp {
            Some(s) => self
                .time
                .min(millis(s).saturating_add(CLOCK_AHEAD_LIMIT_MS)),
            None => self.time,
        };
        EffectiveClock { time, clock: *self }
    }

    /// Parses `019ab3f2c1d0-0003-<device id>`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let bad = || Error::format(format!("not a clock: {s:?}"));
        let lower_hex = |p: &str, n: usize| {
            p.len() == n && p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        };
        let mut parts = s.splitn(3, '-');
        let (t, c, d) = (
            parts.next().ok_or_else(bad)?,
            parts.next().ok_or_else(bad)?,
            parts.next().ok_or_else(bad)?,
        );
        if !lower_hex(t, 12) || !lower_hex(c, 4) {
            return Err(bad());
        }
        let time = u64::from_str_radix(t, 16).map_err(|_| bad())?;
        let counter = u16::from_str_radix(c, 16).map_err(|_| bad())?;
        Clock::new(time, counter, DeviceId::parse(d)?)
    }
    /// Writes 12 hex characters of time, 4 of counter, a hyphen, and the device's id.
    pub fn to_text(&self) -> String {
        format!(
            "{:012x}-{:04x}-{}",
            self.time,
            self.counter,
            self.device.to_text()
        )
    }
}
text_form!(Clock);

/// An entry's clock as compared (formats section 5): by effective time first, then, where that's equal, by
/// its own clock as written. So one device's capped entries keep their true order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectiveClock {
    // Field order is the comparison order.
    time: u64,
    clock: Clock,
}

impl EffectiveClock {
    /// The effective time, in milliseconds since 1970.
    pub fn time(&self) -> u64 {
        self.time
    }
    /// The entry's own clock.
    pub fn clock(&self) -> Clock {
        self.clock
    }
}

/// Which of one device's entries, taken in the order of their numbers, are ignored because their clock isn't
/// later than the last one before them that wasn't ignored (formats section 5: a device's clocks only go up).
/// `previous` is the clock of that device's last kept entry already held, if any. Returns the positions, in
/// `clocks`, of the entries to ignore. Every device sees the same numbers, so every device ignores the same.
pub fn clocks_not_rising(
    previous: Option<Clock>,
    clocks: impl IntoIterator<Item = Clock>,
) -> Vec<usize> {
    // Comparing with the last kept entry, not merely the one before, keeps every kept clock strictly above
    // every earlier kept one, so no two of a device's kept entries can ever tie.
    let mut last = previous;
    let mut ignored = Vec::new();
    for (i, c) in clocks.into_iter().enumerate() {
        if last.is_some_and(|l| c <= l) {
            ignored.push(i);
        } else {
            last = Some(c);
        }
    }
    ignored
}

/// A device's own clock state: the two numbers it keeps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hlc {
    time: u64,
    counter: u16,
}

impl Hlc {
    /// The clock from its two stored numbers. The time must fit 48 bits.
    pub fn from_parts(time: u64, counter: u16) -> Result<Self, Error> {
        if time > MAX_TIME {
            return Err(Error::format("clock time beyond 48 bits"));
        }
        Ok(Hlc { time, counter })
    }
    /// Milliseconds since 1970 in UTC.
    pub fn time(&self) -> u64 {
        self.time
    }
    /// The counter.
    pub fn counter(&self) -> u16 {
        self.counter
    }

    /// Moves the clock for a new entry made at `now`, and returns that entry's clock.
    pub fn make(&mut self, now: Moment, device: DeviceId) -> Result<Clock, Error> {
        let now = millis(now);
        if now > self.time {
            self.time = now;
            self.counter = 0;
        } else {
            self.bump()?;
        }
        Ok(Clock {
            time: self.time,
            counter: self.counter,
            device,
        })
    }

    /// Moves the clock on receiving an entry, whether it is applied or held. When the entry's time is beyond
    /// its bundle's stamp plus five minutes, it counts as that capped time with a counter of 0. And receiving
    /// never moves this clock's time beyond the latest of its own time, `now`, and the stamp plus five minutes:
    /// where a full counter would push past that, the clock stops at that time with its counter full (or stays
    /// as it is, if it is there already).
    pub fn receive(
        &mut self,
        entry: &Clock,
        stamp: Option<Moment>,
        now: Moment,
    ) -> Result<(), Error> {
        let capped = entry.effective(stamp).time();
        let (t, c) = if capped < entry.time {
            (capped, 0)
        } else {
            (entry.time, entry.counter)
        };
        let now = millis(now);
        let limit = match stamp {
            Some(s) => self
                .time
                .max(now)
                .max(millis(s).saturating_add(CLOCK_AHEAD_LIMIT_MS)),
            None => MAX_TIME,
        };
        let mut next = *self;
        let new = next.time.max(t).max(now);
        let bumped = if new == next.time && new == t {
            next.counter = next.counter.max(c);
            next.bump()
        } else if new == next.time {
            next.bump()
        } else if new == t {
            next.time = t;
            next.counter = c;
            next.bump()
        } else {
            next.time = new;
            next.counter = 0;
            Ok(())
        };
        // Out of room at the largest time can only happen with no cap below it.
        bumped?;
        if next.time <= limit {
            *self = next;
        } else if (limit, u16::MAX) > (self.time, self.counter) {
            // A full counter pushed past the cap: stop at the cap with the counter full.
            *self = Hlc {
                time: limit,
                counter: u16::MAX,
            };
        }
        Ok(())
    }

    // A full counter moves time on one millisecond and starts again at 0; at the largest time there is nowhere
    // left to go, and that is an error rather than a clock its own parser would refuse.
    fn bump(&mut self) -> Result<(), Error> {
        if self.counter < u16::MAX {
            self.counter += 1;
        } else if self.time < MAX_TIME {
            self.time += 1;
            self.counter = 0;
        } else {
            return Err(Error::ClockExhausted);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_core::{OsRng, RngCore};

    fn dev(n: u8) -> DeviceId {
        DeviceId::from_bytes([n; 16])
    }
    fn at(ms: i64) -> Moment {
        Moment::from_millis(ms).unwrap()
    }
    fn clock(t: u64, c: u16) -> Clock {
        Clock::new(t, c, dev(9)).unwrap()
    }

    #[test]
    fn text_form_known_answer() {
        let c = Clock::new(
            0x019ab3f2c1d0,
            3,
            DeviceId::parse("7f3a0000000000000000000000000001").unwrap(),
        )
        .unwrap();
        assert_eq!(
            c.to_text(),
            "019ab3f2c1d0-0003-7f3a0000000000000000000000000001"
        );
        assert_eq!(Clock::parse(&c.to_text()).unwrap(), c);
        for s in [
            "019AB3F2C1D0-0003-7f3a0000000000000000000000000001",
            "19ab3f2c1d0-0003-7f3a0000000000000000000000000001",
            "019ab3f2c1d0-3-7f3a0000000000000000000000000001",
            "019ab3f2c1d0-0003",
        ] {
            assert!(Clock::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn making_an_entry() {
        let mut h = Hlc::default();
        assert_eq!(
            h.make(at(100), dev(1)).unwrap(),
            Clock::new(100, 0, dev(1)).unwrap()
        ); // now later: take now
        assert_eq!(h.make(at(100), dev(1)).unwrap().counter(), 1); // same now: count
        assert_eq!(
            h.make(at(50), dev(1)).unwrap(),
            Clock::new(100, 2, dev(1)).unwrap()
        ); // clock went back: count
        assert_eq!(
            h.make(at(101), dev(1)).unwrap(),
            Clock::new(101, 0, dev(1)).unwrap()
        );
    }

    #[test]
    fn counter_overflow_moves_time_on() {
        let mut h = Hlc {
            time: 100,
            counter: u16::MAX,
        };
        assert_eq!(
            h.make(at(100), dev(1)).unwrap(),
            Clock::new(101, 0, dev(1)).unwrap()
        );
    }

    #[test]
    fn receiving_every_branch() {
        // now alone is greatest: counter 0.
        let mut h = Hlc {
            time: 10,
            counter: 5,
        };
        h.receive(&clock(20, 7), None, at(30)).unwrap();
        assert_eq!(
            h,
            Hlc {
                time: 30,
                counter: 0
            }
        );
        // time and t together: the greater counter plus 1.
        let mut h = Hlc {
            time: 40,
            counter: 5,
        };
        h.receive(&clock(40, 7), None, at(30)).unwrap();
        assert_eq!(
            h,
            Hlc {
                time: 40,
                counter: 8
            }
        );
        let mut h = Hlc {
            time: 40,
            counter: 9,
        };
        h.receive(&clock(40, 7), None, at(30)).unwrap();
        assert_eq!(
            h,
            Hlc {
                time: 40,
                counter: 10
            }
        );
        // time alone: counter plus 1.
        let mut h = Hlc {
            time: 40,
            counter: 5,
        };
        h.receive(&clock(20, 7), None, at(30)).unwrap();
        assert_eq!(
            h,
            Hlc {
                time: 40,
                counter: 6
            }
        );
        // t alone: c plus 1.
        let mut h = Hlc {
            time: 10,
            counter: 5,
        };
        h.receive(&clock(40, 7), None, at(30)).unwrap();
        assert_eq!(
            h,
            Hlc {
                time: 40,
                counter: 8
            }
        );
        // now ties with t: t's branch, so the received entry still counts as earlier.
        let mut h = Hlc {
            time: 10,
            counter: 5,
        };
        h.receive(&clock(30, 7), None, at(30)).unwrap();
        assert_eq!(
            h,
            Hlc {
                time: 30,
                counter: 8
            }
        );
    }

    #[test]
    fn an_entry_made_after_receiving_sorts_after_it() {
        let mut h = Hlc::default();
        let remote = Clock::new(1_000_000, 4, dev(2)).unwrap();
        h.receive(&remote, None, at(10)).unwrap(); // this device's clock is slow
        let mine = h.make(at(11), dev(1)).unwrap();
        assert!(mine > remote);
        assert!(mine.to_text() > remote.to_text());
    }

    #[test]
    fn a_clock_set_ahead_is_capped_at_stamp_plus_five_minutes() {
        let stamp = at(1_000_000);
        let ahead = Clock::new(1_000_000 + 86_400_000, 0, dev(2)).unwrap();
        let eff = ahead.effective(Some(stamp));
        assert_eq!(eff.time(), 1_000_000 + CLOCK_AHEAD_LIMIT_MS);
        assert_eq!(eff.clock(), ahead);
        assert_eq!(ahead.effective(None).time(), ahead.time());
        let honest = Clock::new(999_000, 3, dev(2)).unwrap();
        assert_eq!(honest.effective(Some(stamp)).time(), 999_000);
        // Receiving doesn't move this device's clock past the bound either.
        let mut h = Hlc::default();
        h.receive(&ahead, Some(stamp), at(1_000_000)).unwrap();
        assert_eq!(h.time(), 1_000_000 + CLOCK_AHEAD_LIMIT_MS);
        // And an entry made a minute later than the bound by an honest device wins.
        let later = h
            .make(at(1_000_000 + CLOCK_AHEAD_LIMIT_MS as i64 + 60_000), dev(1))
            .unwrap();
        assert!(later.effective(None) > eff);
    }

    #[test]
    fn a_full_counter_beyond_the_cap_never_carries_the_clock_past_it() {
        // The review's probe: a far-ahead clock with counter ffff, stamped at 1,000,000.
        let stamp = at(1_000_000);
        let cap = 1_000_000 + CLOCK_AHEAD_LIMIT_MS;
        let remote = Clock::new(9_000_000, u16::MAX, dev(2)).unwrap();
        let mut h = Hlc::default();
        h.receive(&remote, Some(stamp), stamp).unwrap();
        assert_eq!((h.time(), h.counter()), (cap, 1));
        for _ in 0..1000 {
            h.receive(&remote, Some(stamp), stamp).unwrap();
        }
        assert_eq!(h.time(), cap);
    }

    #[test]
    fn the_clock_at_its_largest_is_exhausted_not_unreadable() {
        let mut h = Hlc::from_parts(MAX_TIME, u16::MAX).unwrap();
        assert_eq!(h.make(at(0), dev(1)), Err(Error::ClockExhausted));
        let mut h = Hlc::from_parts(MAX_TIME, u16::MAX - 1).unwrap();
        let last = h.make(at(0), dev(1)).unwrap();
        assert_eq!(Clock::parse(&last.to_text()).unwrap(), last);
        assert_eq!(
            h.receive(&Clock::new(MAX_TIME, 3, dev(2)).unwrap(), None, at(0)),
            Err(Error::ClockExhausted)
        );
        assert!(Hlc::from_parts(MAX_TIME + 1, 0).is_err());
    }

    #[test]
    fn capped_entries_from_one_device_keep_their_true_order() {
        // Times 100 and 200 with counters 5 and 0, both capped to the same effective time.
        let stamp = Some(at(0));
        let first = Clock::new(CLOCK_AHEAD_LIMIT_MS + 100, 5, dev(2))
            .unwrap()
            .effective(stamp);
        let second = Clock::new(CLOCK_AHEAD_LIMIT_MS + 200, 0, dev(2))
            .unwrap()
            .effective(stamp);
        assert_eq!(first.time(), second.time());
        assert!(first < second);
        // An honest entry in a bundle stamped a minute later, with a later effective time, beats both.
        let honest = Clock::new(CLOCK_AHEAD_LIMIT_MS + 1, 0, dev(1))
            .unwrap()
            .effective(Some(at(60_000)));
        assert!(honest > second);
    }

    #[test]
    fn text_order_equals_clock_order_and_devices_never_tie() {
        let mut clocks = Vec::new();
        for _ in 0..2000 {
            let t = OsRng.next_u64() % 4; // few distinct times, so counters and devices decide often
            let c = (OsRng.next_u32() % 3) as u16;
            let d = dev((OsRng.next_u32() % 4) as u8);
            clocks.push(Clock::new(t * 0x10_0000_0000 + 0x0fff, c, d).unwrap());
        }
        for a in &clocks {
            for b in clocks.iter().take(200) {
                assert_eq!(a.cmp(b), a.to_text().cmp(&b.to_text()));
                if a.device() != b.device() {
                    assert_ne!(a, b);
                    assert_ne!(a.to_text(), b.to_text());
                }
            }
        }
    }

    #[test]
    fn random_full_range_clocks_sort_as_text() {
        for _ in 0..5000 {
            let mut pair = [(); 2].map(|_| {
                let mut b = [0u8; 16];
                OsRng.fill_bytes(&mut b);
                Clock::new(
                    OsRng.next_u64() & MAX_TIME,
                    OsRng.next_u32() as u16,
                    DeviceId::from_bytes(b),
                )
                .unwrap()
            });
            pair.sort();
            assert!(pair[0].to_text() <= pair[1].to_text());
        }
    }

    #[test]
    fn clocks_that_dont_rise_are_ignored_against_the_last_kept() {
        let c = |t| Clock::new(t, 0, dev(1)).unwrap();
        assert!(clocks_not_rising(None, [c(1), c(2), c(3)]).is_empty());
        assert_eq!(
            clocks_not_rising(None, [c(10), c(5), c(10), c(11)]),
            vec![1, 2]
        );
        assert_eq!(
            clocks_not_rising(Some(c(10)), [c(10), c(9), c(12)]),
            vec![0, 1]
        );
        assert_eq!(clocks_not_rising(None, [c(10), c(10)]), vec![1]);
    }
}
