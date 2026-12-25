//! A repeat pattern described for a screen to word ("Every Tuesday", "Every 2 weeks on Monday and Thursday",
//! "Every month on the 9th", "Every year", until a date or a count), and one occurrence of an event found by its
//! original start. Both read the pattern exactly as working out its occurrences does.

use jiff::tz::TimeZone;
use serde::Serialize;

use homefellow_protocol::{EventStart, EventTime, FullDate};

use super::{
    civil_from_days, full_date, wall_at, wall_parts, weekday, End, First, Frequency, Occurrence,
    OccurrenceChange, Pattern, MAX_DAYS_LOOKED_AT, MS_PER_DAY,
};

/// A day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday.
    Sunday,
}

impl Weekday {
    const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    /// Monday is 0, as the pattern counts them.
    fn from_index(i: usize) -> Weekday {
        Weekday::ALL[i % 7]
    }
}

/// How an event repeats, in parts a screen words itself. Days the pattern leaves to the first occurrence are
/// filled in from it, as working out does: `FREQ=WEEKLY` from a Tuesday is every Tuesday, `FREQ=MONTHLY` from the
/// 9th is the 9th, `FREQ=YEARLY` from March 3 is March 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepeatRule {
    /// Daily, weekly, monthly or yearly; none when the pattern isn't one this core reads (then `complicated`).
    pub frequency: Option<Frequency>,
    /// Every how many days, weeks, months or years: 1 or more.
    pub interval: u32,
    /// The days of the week it falls on, Monday first: every Tuesday; Monday and Thursday; with `position`, the
    /// second Tuesday.
    pub weekdays: Vec<Weekday>,
    /// With `weekdays`, which one of them in the month (monthly, or yearly in given months) or in the year: 1 the
    /// first, 2 the second, -1 the last, -2 the one before last. "The last weekday" is `weekdays` Monday to
    /// Friday and -1.
    pub position: Option<i32>,
    /// The days of the month it falls on, 1 to 31, or counted from the end: -1 the last day.
    pub days_of_month: Vec<i32>,
    /// The months it falls in, 1 for January to 12.
    pub months: Vec<u32>,
    /// The last day it can fall on, in the event's zone.
    pub until: Option<FullDate>,
    /// How many times it happens in all, the first included.
    pub count: Option<u32>,
    /// The pattern has more than these parts say (days of the year, several positions, a part this core
    /// doesn't read): word it as "Repeats", nothing more.
    pub complicated: bool,
}

impl RepeatRule {
    /// A pattern this core doesn't read.
    fn not_understood() -> RepeatRule {
        RepeatRule {
            frequency: None,
            interval: 1,
            weekdays: Vec::new(),
            position: None,
            days_of_month: Vec::new(),
            months: Vec::new(),
            until: None,
            count: None,
            complicated: true,
        }
    }
}

/// How an event repeats, described; `None` for an event that doesn't. `zone` is the zone its times are in, for
/// an `UNTIL` given as an exact moment.
pub fn describe(time: &EventTime, zone: &TimeZone) -> Option<RepeatRule> {
    let text = time.repeats.as_deref()?;
    let Ok(p) = Pattern::parse(text) else {
        return Some(RepeatRule::not_understood());
    };
    let first_day = time.starts.map(|s| wall_parts(s).0);
    let mut complicated = !p.by_year_day.is_empty();
    let mut weekdays: Vec<Weekday> = Vec::new();
    let mut position = None;
    let positioned: Vec<(i32, usize)> = p.by_day.iter().copied().filter(|(n, _)| *n != 0).collect();
    match (positioned.as_slice(), p.by_set_pos.as_slice()) {
        ([], []) => weekdays.extend(p.by_day.iter().map(|(_, w)| Weekday::from_index(*w))),
        // "The second Tuesday": one weekday with its position.
        ([(n, w)], []) if p.by_day.len() == 1 => {
            weekdays.push(Weekday::from_index(*w));
            position = Some(*n);
        }
        // "The last weekday": days of the week, and which of them in the month or year.
        ([], [n])
            if !p.by_day.is_empty()
                && p.by_month_day.is_empty()
                && matches!(p.frequency, Frequency::Monthly | Frequency::Yearly) =>
        {
            weekdays.extend(p.by_day.iter().map(|(_, w)| Weekday::from_index(*w)));
            position = Some(*n);
        }
        _ => complicated = true,
    }
    // Shapes the parts would misstate, or that no wording covers: "the first Tuesday of March or September"
    // (once a year, not in each month), "Friday the 13th", "the 5th of every month" said yearly.
    if p.frequency == Frequency::Yearly && !p.by_set_pos.is_empty() && p.by_month.len() > 1 {
        complicated = true;
    }
    if !p.by_day.is_empty() && !p.by_month_day.is_empty() {
        complicated = true;
    }
    if p.frequency == Frequency::Yearly && !p.by_month_day.is_empty() && p.by_month.is_empty() {
        complicated = true;
    }
    weekdays.sort_unstable();
    weekdays.dedup();
    let mut days_of_month = p.by_month_day.clone();
    let mut months: Vec<u32> = p
        .by_month
        .iter()
        .filter_map(|m| u32::try_from(*m).ok())
        .collect();
    // The days the first occurrence gives, when the pattern names none (as `Rules::new` works them out).
    if p.by_day.is_empty() && p.by_month_day.is_empty() && p.by_year_day.is_empty() {
        if let Some(day) = first_day {
            let (_, m, d) = civil_from_days(day);
            match p.frequency {
                Frequency::Yearly => {
                    if months.is_empty() {
                        months.extend(u32::try_from(m).ok());
                    }
                    days_of_month.extend(i32::try_from(d).ok());
                }
                Frequency::Monthly => days_of_month.extend(i32::try_from(d).ok()),
                Frequency::Weekly => weekdays.push(Weekday::from_index(weekday(day))),
                Frequency::Daily => {}
            }
        }
    }
    // The last day it can fall on: an end earlier in the day than the event starts leaves that day out.
    let start_minute = time.starts.map_or(0, |s| wall_parts(s).1);
    let last_day = |d: i64, minute: i64| full_date(if minute < start_minute { d - 1 } else { d });
    let (until, count) = match p.end {
        End::Never => (None, None),
        End::Count(n) => (None, Some(n)),
        End::UntilDay(d) => (full_date(d), None),
        End::UntilWall { day, minute } => (last_day(day, minute), None),
        End::UntilMoment(ms) => (wall_at(zone, ms).and_then(|(d, m)| last_day(d, m)), None),
    };
    Some(RepeatRule {
        frequency: Some(p.frequency),
        interval: p.interval,
        weekdays,
        position,
        days_of_month,
        months,
        until,
        count,
        complicated,
    })
}

/// One occurrence of an event, found by its original start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OneOccurrence {
    /// There, at its own time (moved, if an `event_change` row moves it).
    Found(Occurrence),
    /// One of the series, but skipped: here at the time it would have had.
    Skipped(Occurrence),
    /// Not one of the event's occurrences: a start the pattern doesn't make, a pattern not worked out (only the
    /// first is known), an event with no start, or an occurrence named on an event that doesn't repeat.
    NotOne,
}

/// One occurrence of an event by its original start, with its `event_change` row applied; with none named, the
/// first. For an event that doesn't repeat, its one occurrence is its start.
pub fn one_occurrence(
    time: &EventTime,
    zone: &TimeZone,
    changes: &[OccurrenceChange],
    original: Option<EventStart>,
) -> OneOccurrence {
    let Some(first) = First::new(time, zone) else {
        return OneOccurrence::NotOne;
    };
    let Some(first_start) = time.starts else {
        return OneOccurrence::NotOne;
    };
    let start = original.unwrap_or(first_start);
    if matches!(start, EventStart::Day(_)) != first.all_day {
        return OneOccurrence::NotOne;
    }
    let (d, m) = wall_parts(start);
    if start != first_start {
        let Some(p) = time.repeats.as_deref().and_then(|t| Pattern::parse(t).ok()) else {
            return OneOccurrence::NotOne;
        };
        let Some(at) = first.at(d, m) else {
            return OneOccurrence::NotOne;
        };
        let around = (
            at.starts_at.saturating_sub(MS_PER_DAY),
            at.starts_at.saturating_add(MS_PER_DAY),
        );
        let made = match super::starts(
            &first,
            &p,
            around.0,
            around.1,
            64,
            &mut MAX_DAYS_LOOKED_AT.clone(),
        ) {
            Ok((list, _)) => list.contains(&(d, m)),
            Err(_) => false,
        };
        if !made {
            return OneOccurrence::NotOne;
        }
    }
    let Some(o) = first.at(d, m) else {
        return OneOccurrence::NotOne;
    };
    if time.repeats.is_none() {
        return OneOccurrence::Found(o);
    }
    let Some(c) = changes.iter().find(|c| c.original_start == start) else {
        return OneOccurrence::Found(o);
    };
    if c.skipped {
        return OneOccurrence::Skipped(o);
    }
    let mut o = match c.time {
        Some((s, e)) => match first.moved(o.clone(), s, e) {
            Some(moved) => moved,
            None => o,
        },
        None => o,
    };
    o.title.clone_from(&c.title);
    o.place.clone_from(&c.place);
    o.notes.clone_from(&c.notes);
    OneOccurrence::Found(o)
}
