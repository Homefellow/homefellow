//! Repeating to-dos (formats section 13): pure functions over a to-do's timing and its standing ticks.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::params;

use homefellow_protocol::{
    Clock, EffectiveClock, EventStart, FullDate, Length, LengthUnit, Moment, RowId, TodoTiming,
};

use crate::error::Result;
use crate::store::Store;

/// One standing tick on a to-do (a `todo_done` row that's there and not gone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    /// The day it was done.
    pub on: FullDate,
    /// "Skip this time": moves a repeating to-do on without counting as done.
    pub skipped: bool,
}

/// The latest day among the ticks that aren't skips.
pub fn last_done(ticks: &[Tick]) -> Option<FullDate> {
    ticks.iter().filter(|t| !t.skipped).map(|t| t.on).max()
}

/// The latest day among all the ticks, skips included.
pub fn moved_on_from(ticks: &[Tick]) -> Option<FullDate> {
    ticks.iter().map(|t| t.on).max()
}

/// Whether an appointment still counts: only while it's after "moved on from". Nothing has to clear it.
pub fn appointment_counts(appointment: Option<FullDate>, moved_on_from: Option<FullDate>) -> bool {
    match (appointment, moved_on_from) {
        (Some(a), Some(m)) => a > m,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// When a to-do is next due: its appointment's day if that still counts, otherwise "moved on from" plus the
/// gap, otherwise `first_due`, otherwise no date. `appointment_day` is the day the timing's appointment starts.
pub fn next_due(
    timing: &TodoTiming,
    ticks: &[Tick],
    appointment_day: Option<FullDate>,
) -> Option<FullDate> {
    let moved = moved_on_from(ticks);
    if appointment_counts(appointment_day, moved) {
        return appointment_day;
    }
    if let (Some(m), Some(gap)) = (moved, timing.repeats_every) {
        // A date past year 9999 can't be written; it shows as no date.
        return add_length(m, gap);
    }
    timing.first_due
}

/// A to-do timed from a repeating one is due `days_before` days before that one's next due date.
pub fn due_before(other_next_due: Option<FullDate>, days_before: Option<i64>) -> Option<FullDate> {
    add_days(
        other_next_due?,
        -(days_before.unwrap_or(0).clamp(-MAX_DAYS, MAX_DAYS)),
    )
}

/// Whether a to-do timed from a repeating one is done for this round: it has a standing tick after the other's
/// "moved on from" (any tick, if the other has never moved on).
pub fn done_for_round(own: &[Tick], other_moved_on_from: Option<FullDate>) -> bool {
    own.iter()
        .any(|t| other_moved_on_from.is_none_or(|m| t.on > m))
}

/// A to-do that doesn't repeat is done when it has a standing tick.
pub fn is_done(ticks: &[Tick]) -> bool {
    !ticks.is_empty()
}

/// The day an event (an appointment) falls on.
pub fn event_day(start: &EventStart) -> FullDate {
    match start {
        EventStart::Day(d) => *d,
        EventStart::At(t) => t.date(),
    }
}

/// One to-do timed from another (`before_todo`), with the clock of the change that set its timing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingLink {
    /// The to-do whose timing it is.
    pub todo: RowId,
    /// The to-do it's timed from.
    pub before: RowId,
    /// The clock its timing change is compared by.
    pub clock: EffectiveClock,
}

/// The loop rule: a to-do can't be timed from itself, directly or through others. Links are taken from the
/// earliest clock; one that would close a loop is ignored, so of two made at once, the later one is. Returns
/// the to-dos whose links are ignored. The order links are given in doesn't matter.
pub fn ignored_links(links: &[TimingLink]) -> BTreeSet<RowId> {
    let mut sorted: Vec<&TimingLink> = links.iter().collect();
    sorted.sort_by(|a, b| (a.clock, &a.todo).cmp(&(b.clock, &b.todo)));
    let mut kept: BTreeMap<&RowId, &RowId> = BTreeMap::new();
    let mut ignored = BTreeSet::new();
    for l in sorted {
        // Following kept links from `before` visits each to-do at most once, since kept links have no loop.
        let mut at = Some(&l.before);
        let mut loops = false;
        let mut steps = 0;
        while let Some(t) = at {
            if t == &l.todo {
                loops = true;
                break;
            }
            steps += 1;
            if steps > kept.len() {
                break;
            }
            at = kept.get(t).copied();
        }
        if loops || kept.contains_key(&l.todo) {
            ignored.insert(l.todo.clone());
        } else {
            kept.insert(&l.todo, &l.before);
        }
    }
    ignored
}

impl Store {
    /// Every to-do that's there and timed from another, with the clock of the change that set its timing, for
    /// `ignored_links`.
    pub fn timing_links(&self) -> Result<Vec<TimingLink>> {
        let rows: Vec<(String, String, String, Option<i64>)> = self
            .conn
            .prepare(
                r#"SELECT t."id", t."before_todo", s."clock", s."stamp" FROM "todo" t
                   JOIN "winner" w ON w."table" = 'todo' AND w."row" = t."id" AND w."column" = 'timing'
                   JOIN "entry_state" s ON s."log" = w."log"
                   WHERE t."before_todo" IS NOT NULL"#,
            )?
            .query_map(params![], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut links = Vec::new();
        for (todo, before, clock, stamp) in rows {
            let (Ok(todo), Ok(before)) = (RowId::parse(&todo), RowId::parse(&before)) else {
                continue;
            };
            let stamp = stamp.map(Moment::from_millis).transpose()?;
            links.push(TimingLink {
                todo,
                before,
                clock: Clock::parse(&clock)?.effective(stamp),
            });
        }
        Ok(links)
    }
}

// Day arithmetic (Howard Hinnant's civil-from-days and days-from-civil), kept within years 0000 to 9999.
const MAX_DAYS: i64 = 4_000_000;

fn days_from_civil(d: FullDate) -> i64 {
    let (y, m, d) = (d.year() as i64, d.month() as i64, d.day() as i64);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> Option<FullDate> {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    if !(0..=9999).contains(&y) {
        return None;
    }
    FullDate::new(y as u32, m as u32, d as u32).ok()
}

/// A day plus some days (negative to go back). `None` outside years 0000 to 9999.
pub fn add_days(d: FullDate, days: i64) -> Option<FullDate> {
    if !(-MAX_DAYS..=MAX_DAYS).contains(&days) {
        return None;
    }
    civil_from_days(days_from_civil(d) + days)
}

/// A day plus a length of time. Months and years keep the day of the month, or the month's last day where it
/// has fewer (January 31 plus a month is February 28 or 29). Design question: formats doesn't say which.
pub fn add_length(d: FullDate, len: Length) -> Option<FullDate> {
    let n = i64::from(len.count());
    match len.unit() {
        LengthUnit::Days => add_days(d, n),
        LengthUnit::Weeks => add_days(d, n * 7),
        LengthUnit::Months | LengthUnit::Years => {
            let months = if len.unit() == LengthUnit::Months {
                n
            } else {
                n * 12
            };
            let total = i64::from(d.year()) * 12 + i64::from(d.month()) - 1 + months;
            let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
            if !(0..=9999).contains(&y) {
                return None;
            }
            let (y, m) = (y as u32, m as u32);
            let last = (28..=31).rev().find_map(|n| FullDate::new(y, m, n).ok())?;
            FullDate::new(y, m, d.day().min(last.day())).ok()
        }
    }
}

/// A day minus a length of time: months and years keep the day of the month, or take the month's last day.
/// `None` outside years 0000 to 9999.
pub fn sub_length(d: FullDate, len: Length) -> Option<FullDate> {
    let n = i64::from(len.count());
    match len.unit() {
        LengthUnit::Days => add_days(d, -n),
        LengthUnit::Weeks => add_days(d, -n * 7),
        LengthUnit::Months | LengthUnit::Years => {
            let months = if len.unit() == LengthUnit::Months {
                n
            } else {
                n * 12
            };
            let total = i64::from(d.year()) * 12 + i64::from(d.month()) - 1 - months;
            let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
            if !(0..=9999).contains(&y) {
                return None;
            }
            let (y, m) = (y as u32, m as u32);
            let last = (28..=31).rev().find_map(|n| FullDate::new(y, m, n).ok())?;
            FullDate::new(y, m, d.day().min(last.day())).ok()
        }
    }
}

/// The day of the week, 0 for Monday to 6 for Sunday.
pub fn weekday(d: FullDate) -> u32 {
    // 1970-01-01, day 0, was a Thursday.
    (days_from_civil(d) + 3).rem_euclid(7) as u32
}

/// The Monday of a day's week: a target date is shown as "the week of" it.
pub fn week_of(d: FullDate) -> Option<FullDate> {
    add_days(d, -i64::from(weekday(d)))
}

/// The number of days from `a` to `b` (negative if `b` is earlier).
pub fn days_between(a: FullDate, b: FullDate) -> i64 {
    days_from_civil(b) - days_from_civil(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use homefellow_protocol::{DeviceId, WallDateTime};

    fn day(s: &str) -> FullDate {
        FullDate::parse(s).unwrap()
    }
    fn tick(s: &str) -> Tick {
        Tick {
            on: day(s),
            skipped: false,
        }
    }
    fn skip(s: &str) -> Tick {
        Tick {
            on: day(s),
            skipped: true,
        }
    }
    fn every(s: &str) -> TodoTiming {
        TodoTiming {
            repeats_every: Some(Length::parse(s).unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn the_grooming_worked_example_from_data_model() {
        // "Take Biscuit to the groomer" every eight weeks; "Book Biscuit's grooming" 14 days before it.
        let grooming = every("P8W");
        let mut groomed = vec![tick("2026-10-03")];
        let mut booked: Vec<Tick> = vec![];

        // October 3: groomed. Next is November 28, shown as the week of November 23.
        let next = next_due(&grooming, &groomed, None);
        assert_eq!(next, Some(day("2026-11-28")));
        // Booking comes due on November 14, and isn't done for this round yet.
        assert_eq!(due_before(next, Some(14)), Some(day("2026-11-14")));
        assert!(!done_for_round(&booked, moved_on_from(&groomed)));

        // November 14: Jo books December 2 at 10, and ticks the booking. The grooming now shows on December 2.
        booked.push(tick("2026-11-14"));
        let appointment = event_day(&EventStart::At(
            WallDateTime::parse("2026-12-02T10:00").unwrap(),
        ));
        assert!(done_for_round(&booked, moved_on_from(&groomed)));
        assert!(appointment_counts(
            Some(appointment),
            moved_on_from(&groomed)
        ));
        assert_eq!(
            next_due(&grooming, &groomed, Some(appointment)),
            Some(day("2026-12-02"))
        );

        // December 2: Jo takes him and ticks it. The appointment no longer counts; next is January 27, the
        // week of January 25. Booking is due again, and its November tick is before this round.
        groomed.push(tick("2026-12-02"));
        assert!(!appointment_counts(
            Some(appointment),
            moved_on_from(&groomed)
        ));
        let next = next_due(&grooming, &groomed, Some(appointment));
        assert_eq!(next, Some(day("2027-01-27")));
        assert_eq!(last_done(&groomed), Some(day("2026-12-02")));
        assert!(!done_for_round(&booked, moved_on_from(&groomed)));
        assert_eq!(due_before(next, Some(14)), Some(day("2027-01-13")));
    }

    #[test]
    fn a_skip_moves_on_without_counting_as_done() {
        let ticks = vec![tick("2026-10-03"), skip("2026-11-28")];
        assert_eq!(last_done(&ticks), Some(day("2026-10-03")));
        assert_eq!(moved_on_from(&ticks), Some(day("2026-11-28")));
        assert_eq!(
            next_due(&every("P8W"), &ticks, None),
            Some(day("2027-01-23"))
        );
    }

    #[test]
    fn never_done_falls_back_to_first_due_then_to_no_date() {
        let mut t = every("P3M");
        assert_eq!(next_due(&t, &[], None), None);
        t.first_due = Some(day("2027-02-01"));
        assert_eq!(next_due(&t, &[], None), Some(day("2027-02-01")));
        // An appointment with no tick yet counts.
        assert_eq!(
            next_due(&t, &[], Some(day("2027-01-15"))),
            Some(day("2027-01-15"))
        );
        assert!(!is_done(&[]));
        assert!(is_done(&[tick("2027-01-01")]));
    }

    #[test]
    fn months_and_years_keep_the_day_or_the_months_last() {
        assert_eq!(
            add_length(day("2027-01-31"), Length::parse("P1M").unwrap()),
            Some(day("2027-02-28"))
        );
        assert_eq!(
            add_length(day("2028-01-31"), Length::parse("P1M").unwrap()),
            Some(day("2028-02-29"))
        );
        assert_eq!(
            add_length(day("2028-02-29"), Length::parse("P1Y").unwrap()),
            Some(day("2029-02-28"))
        );
        assert_eq!(
            add_length(day("2026-11-15"), Length::parse("P3M").unwrap()),
            Some(day("2027-02-15"))
        );
        assert_eq!(
            add_length(day("2026-10-03"), Length::parse("P2D").unwrap()),
            Some(day("2026-10-05"))
        );
        assert_eq!(
            add_length(day("9999-12-01"), Length::parse("P9999Y").unwrap()),
            None
        );
        assert_eq!(add_days(day("0000-01-01"), -1), None);
        assert_eq!(add_days(day("2026-01-01"), i64::MAX), None);
        assert_eq!(add_days(day("2026-01-01"), i64::MIN), None);
        assert_eq!(due_before(Some(day("2026-01-01")), Some(i64::MAX)), None);
        assert_eq!(due_before(Some(day("2026-01-10")), Some(i64::MIN)), None);
    }

    #[test]
    fn weeks_start_on_monday_and_lengths_go_back() {
        assert_eq!(weekday(day("2026-11-23")), 0);
        assert_eq!(weekday(day("2026-11-28")), 5);
        assert_eq!(week_of(day("2026-11-28")), Some(day("2026-11-23")));
        assert_eq!(week_of(day("2027-01-27")), Some(day("2027-01-25")));
        assert_eq!(
            sub_length(day("2027-03-31"), Length::parse("P1M").unwrap()),
            Some(day("2027-02-28"))
        );
        assert_eq!(
            sub_length(day("2026-12-02"), Length::parse("P2W").unwrap()),
            Some(day("2026-11-18"))
        );
        assert_eq!(
            sub_length(day("2026-12-02"), Length::parse("P1Y").unwrap()),
            Some(day("2025-12-02"))
        );
        assert_eq!(
            sub_length(day("0001-01-01"), Length::parse("P9999Y").unwrap()),
            None
        );
        assert_eq!(days_between(day("2026-11-14"), day("2026-12-02")), 18);
    }

    fn link(todo: u8, before: u8, time: u64) -> TimingLink {
        TimingLink {
            todo: RowId::from_bytes([todo; 16]),
            before: RowId::from_bytes([before; 16]),
            clock: Clock::new(time, 0, DeviceId::from_bytes([1; 16]))
                .unwrap()
                .effective(None),
        }
    }

    #[test]
    fn the_loop_rule_ignores_the_later_link_whatever_the_order() {
        let r = |n: u8| RowId::from_bytes([n; 16]);
        // Two devices at once: A before B at 10, B before A at 20. The later is ignored.
        let links = vec![link(2, 1, 20), link(1, 2, 10)];
        assert_eq!(ignored_links(&links), [r(2)].into());
        let reversed: Vec<_> = links.into_iter().rev().collect();
        assert_eq!(ignored_links(&reversed), [r(2)].into());
        // A longer loop: 1 <- 2 <- 3 <- 1; the one made last closes it.
        assert_eq!(
            ignored_links(&[link(2, 1, 1), link(3, 2, 2), link(1, 3, 3)]),
            [r(1)].into()
        );
        // Timed from itself.
        assert_eq!(ignored_links(&[link(4, 4, 1)]), [r(4)].into());
        // No loop: nothing ignored.
        assert!(ignored_links(&[link(2, 1, 1), link(3, 1, 2), link(4, 3, 3)]).is_empty());
    }
}
