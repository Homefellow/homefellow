//! Repeating events worked out into dates: an event's `time` group (its first occurrence, all-day or not, its
//! zone and its pattern in the calendar standard's form, RFC 5545) and its `event_change` rows, turned into the
//! occurrences between two moments.
//!
//! The pattern is worked out here, by the rules of RFC 5545 as python-dateutil reads them, for the parts phone
//! calendars make: `FREQ` (daily, weekly, monthly, yearly), `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY` (with or
//! without a position), `BYMONTHDAY`, `BYMONTH`, `BYYEARDAY`, `BYSETPOS` and `WKST`. Anything else is "not
//! understood", a typed value, and the event is still shown at its first occurrence. Times on the wall become
//! exact moments through the zone database bundled with jiff, so an event at 5:00 pm stays at 5:00 pm across a
//! change of clocks: a time that falls in the hour that's skipped moves on by the gap, and one in the hour
//! that's repeated takes the first (RFC 5545's rule, jiff's "compatible").
//!
//! Every way in is bounded: a pattern is at most `MAX_PATTERN` bytes with at most `MAX_LIST` values a part, and
//! working one out looks at no more than `MAX_DAYS_LOOKED_AT` days (and no more than a budget its caller shares
//! across many events) and returns no more than its caller's limit, whatever the pattern, the count or the
//! range.

use std::sync::OnceLock;

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::{TimeZone, TimeZoneDatabase};
use jiff::Timestamp;
use serde::Serialize;

use homefellow_protocol::{EventStart, EventTime, FullDate, WallDateTime};

/// The longest pattern taken, in bytes.
pub const MAX_PATTERN: usize = 1024;
/// The most values one part of a pattern may list.
pub const MAX_LIST: usize = 400;
/// The most days working out one event's occurrences may look at, so no pattern can take long.
pub const MAX_DAYS_LOOKED_AT: u64 = 200_000;
/// The most days an agenda, or the judging at the end of a reading, may look at across all its events.
pub const MAX_DAYS_LOOKED_AT_IN_ALL: u64 = 2_000_000;

const MS_PER_DAY: i64 = 86_400_000;
const MS_PER_MINUTE: i64 = 60_000;

// ----- days -----

/// Days since 1970-01-01 (Howard Hinnant's days_from_civil). Years 0 to 9999 only, so nothing overflows.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The year, month and day of a day number (civil_from_days).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if m <= 2 {
            yoe + era * 400 + 1
        } else {
            yoe + era * 400
        },
        m,
        d,
    )
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_in_year(y: i64) -> i64 {
    if is_leap(y) {
        366
    } else {
        365
    }
}

/// Monday is 0, Sunday 6. 1970-01-01 was a Thursday.
fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// A day's weekday: Monday is 0, Sunday 6.
pub(crate) fn weekday_of(d: FullDate) -> usize {
    weekday(day_of(d))
}

/// The last day a date may be: years 0 to 9999, as everywhere else in the formats.
fn max_day() -> i64 {
    days_from_civil(9999, 12, 31)
}

fn day_of(d: FullDate) -> i64 {
    days_from_civil(
        i64::from(d.year()),
        i64::from(d.month()),
        i64::from(d.day()),
    )
}

fn full_date(day: i64) -> Option<FullDate> {
    let (y, m, d) = civil_from_days(day);
    FullDate::new(
        u32::try_from(y).ok()?,
        u32::try_from(m).ok()?,
        u32::try_from(d).ok()?,
    )
    .ok()
}

/// A start or end as a day and minutes into it.
fn wall_parts(t: EventStart) -> (i64, i64) {
    match t {
        EventStart::Day(d) => (day_of(d), 0),
        EventStart::At(w) => (
            day_of(w.date()),
            i64::from(w.hour()) * 60 + i64::from(w.minute()),
        ),
    }
}

fn event_start(day: i64, minute: i64, all_day: bool) -> Option<EventStart> {
    let date = full_date(day)?;
    if all_day {
        return Some(EventStart::Day(date));
    }
    let (h, m) = (
        u32::try_from(minute / 60).ok()?,
        u32::try_from(minute % 60).ok()?,
    );
    WallDateTime::new(date, h, m).ok().map(EventStart::At)
}

// ----- zones -----

/// The zone database, bundled into the build so every device works out the same moments.
fn db() -> &'static TimeZoneDatabase {
    static DB: OnceLock<TimeZoneDatabase> = OnceLock::new();
    DB.get_or_init(TimeZoneDatabase::bundled)
}

/// A zone by its name (`America/Chicago`), if the database has it. `UTC` always.
pub fn zone(name: &str) -> Option<TimeZone> {
    if name == "UTC" {
        return Some(TimeZone::UTC);
    }
    db().get(name).ok()
}

/// The exact moment, in milliseconds, of a time on the wall in a zone: a time in a gap moves on by the gap; a
/// time that happens twice is the first.
fn moment(zone: &TimeZone, day: i64, minute: i64) -> Option<i64> {
    let (y, m, d) = civil_from_days(day);
    let date = Date::new(
        i16::try_from(y).ok()?,
        i8::try_from(m).ok()?,
        i8::try_from(d).ok()?,
    )
    .ok()?;
    let time = Time::new(
        i8::try_from(minute / 60).ok()?,
        i8::try_from(minute % 60).ok()?,
        0,
        0,
    )
    .ok()?;
    zone.to_timestamp(DateTime::from_parts(date, time))
        .ok()
        .map(|t| t.as_millisecond())
}

/// Whether a time on the wall happens once in a zone, not at all (the clocks skip it), or twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WallKind {
    /// Once.
    Clear,
    /// In an hour the clocks skip, or one they repeat.
    Unclear,
}

pub(crate) fn clock_kind(zone: &TimeZone, day: i64, minute: i64) -> Option<WallKind> {
    let (y, m, d) = civil_from_days(day);
    let date = Date::new(
        i16::try_from(y).ok()?,
        i8::try_from(m).ok()?,
        i8::try_from(d).ok()?,
    )
    .ok()?;
    let time = Time::new(
        i8::try_from(minute / 60).ok()?,
        i8::try_from(minute % 60).ok()?,
        0,
        0,
    )
    .ok()?;
    Some(
        if zone
            .to_ambiguous_timestamp(DateTime::from_parts(date, time))
            .is_ambiguous()
        {
            WallKind::Unclear
        } else {
            WallKind::Clear
        },
    )
}

/// Whether an occurrence's original start is a time on the wall that happens exactly once in its zone (all-day
/// ones by their midnight).
pub fn starts_clearly(o: &Occurrence, zone: &TimeZone) -> bool {
    let (d, m) = wall_parts(o.original_start);
    clock_kind(zone, d, m) == Some(WallKind::Clear)
}

/// The exact moment, in milliseconds, an occurrence would originally have started.
pub fn original_moment(o: &Occurrence, zone: &TimeZone) -> Option<i64> {
    let (d, m) = wall_parts(o.original_start);
    moment(zone, d, m)
}

/// The time on the wall, as a day and minutes into it, of a moment in a zone.
pub(crate) fn wall_at(zone: &TimeZone, ms: i64) -> Option<(i64, i64)> {
    let dt = Timestamp::from_millisecond(ms)
        .ok()?
        .to_zoned_datetime(zone.clone())
        .datetime();
    let day = days_from_civil(
        i64::from(dt.year()),
        i64::from(dt.month()),
        i64::from(dt.day()),
    );
    Some((day, i64::from(dt.hour()) * 60 + i64::from(dt.minute())))
}

/// A moment as the time on the wall in a zone: `YYYY-MM-DDTHH:MM`.
pub fn wall_text(zone: &TimeZone, ms: i64) -> Option<String> {
    let (day, minute) = wall_at(zone, ms)?;
    event_start(day, minute, false).map(|t| t.to_text())
}

/// The moment a day starts in a zone (its first minute on the wall), in milliseconds.
pub fn day_start(zone: &TimeZone, day: FullDate) -> Option<i64> {
    moment(zone, day_of(day), 0)
}

// ----- the pattern -----

/// How often a pattern repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    /// Every day, or every N days.
    Daily,
    /// Every week.
    Weekly,
    /// Every month.
    Monthly,
    /// Every year.
    Yearly,
}

/// Where a pattern ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// It doesn't.
    Never,
    /// After this many occurrences, the first included.
    Count(u32),
    /// At this time on the wall, in the event's zone, inclusive: `UNTIL=20270601T170000`.
    UntilWall { day: i64, minute: i64 },
    /// At this day, inclusive: `UNTIL=20270601`.
    UntilDay(i64),
    /// At this exact moment, inclusive, in milliseconds: `UNTIL=20270601T220000Z`.
    UntilMoment(i64),
}

/// A repeat pattern this core works out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// How often.
    pub frequency: Frequency,
    /// Every how many days, weeks, months or years: 1 or more.
    pub interval: u32,
    /// Where it ends.
    pub end: End,
    /// `BYDAY`: a position (0 for every one) and a weekday (Monday 0).
    by_day: Vec<(i32, usize)>,
    by_month_day: Vec<i32>,
    by_month: Vec<i64>,
    by_year_day: Vec<i32>,
    by_set_pos: Vec<i32>,
    week_start: usize,
}

/// Why a pattern isn't worked out. The event is still shown, at its first occurrence, with this beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "problem")]
pub enum PatternProblem {
    /// Not in the form `PART=VALUE;…`, empty, or longer than `MAX_PATTERN`.
    Unreadable,
    /// No `FREQ`.
    NoFrequency,
    /// A part this core doesn't work out (`BYWEEKNO`, `BYHOUR`, a frequency finer than a day, …), or a part
    /// the standard doesn't allow with this frequency.
    NotSupported { part: String },
    /// A part given twice, a value that isn't one, out of its range, or a list longer than `MAX_LIST`.
    BadValue { part: String },
    /// Both `COUNT` and `UNTIL`, which the standard forbids.
    CountAndUntil,
}

const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

fn weekday_named(s: &str) -> Option<usize> {
    WEEKDAYS.iter().position(|w| *w == s)
}

/// A whole number of at most 9 digits with an optional sign, so nothing overflows.
fn small_int(s: &str) -> Option<i32> {
    let (neg, digits) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() || digits.len() > 9 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i32 = digits.parse().ok()?;
    Some(if neg { -n } else { n })
}

/// A list of whole numbers each within `lo..=hi` and not 0 (when `nonzero`), at most `MAX_LIST` of them.
fn int_list(s: &str, lo: i32, hi: i32, nonzero: bool) -> Option<Vec<i32>> {
    let items: Vec<&str> = s.split(',').collect();
    if items.len() > MAX_LIST {
        return None;
    }
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        let n = small_int(i)?;
        if n < lo || n > hi || (nonzero && n == 0) {
            return None;
        }
        out.push(n);
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

/// `UNTIL`: `YYYYMMDD`, `YYYYMMDDTHHMMSS` or `YYYYMMDDTHHMMSSZ`.
fn until(s: &str) -> Option<End> {
    let b = s.as_bytes();
    if !(b.len() == 8 || b.len() == 15 || b.len() == 16) || !b[..8].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|t| t.parse::<u32>().ok());
    let date = FullDate::new(num(0..4)?, num(4..6)?, num(6..8)?).ok()?;
    let day = day_of(date);
    if b.len() == 8 {
        return Some(End::UntilDay(day));
    }
    if b[8] != b'T' || !b[9..15].iter().all(u8::is_ascii_digit) || (b.len() == 16 && b[15] != b'Z')
    {
        return None;
    }
    let (h, m, sec) = (num(9..11)?, num(11..13)?, num(13..15)?);
    if h > 23 || m > 59 || sec > 60 {
        return None;
    }
    let minute = i64::from(h) * 60 + i64::from(m);
    if b.len() == 16 {
        Some(End::UntilMoment(
            day * MS_PER_DAY + minute * MS_PER_MINUTE + i64::from(sec.min(59)) * 1000,
        ))
    } else {
        Some(End::UntilWall { day, minute })
    }
}

impl Pattern {
    /// Reads a pattern in the calendar standard's form (`FREQ=WEEKLY;BYDAY=TU,TH`), with or without `RRULE:`
    /// before it, upper or lower case.
    pub fn parse(text: &str) -> Result<Pattern, PatternProblem> {
        if text.is_empty() || text.len() > MAX_PATTERN || !text.is_ascii() {
            return Err(PatternProblem::Unreadable);
        }
        let upper = text.trim().to_ascii_uppercase();
        let body = upper.strip_prefix("RRULE:").unwrap_or(&upper);
        let body = body.strip_suffix(';').unwrap_or(body);
        let mut seen: Vec<&str> = Vec::new();
        let mut frequency = None;
        let (mut interval, mut count, mut end_until) = (1u32, None, None);
        let mut p = Pattern {
            frequency: Frequency::Daily,
            interval: 1,
            end: End::Never,
            by_day: Vec::new(),
            by_month_day: Vec::new(),
            by_month: Vec::new(),
            by_year_day: Vec::new(),
            by_set_pos: Vec::new(),
            week_start: 0,
        };
        for item in body.split(';') {
            let (name, value) = item.split_once('=').ok_or(PatternProblem::Unreadable)?;
            if name.is_empty() || value.is_empty() {
                return Err(PatternProblem::Unreadable);
            }
            let bad = || PatternProblem::BadValue {
                part: name.to_owned(),
            };
            if seen.contains(&name) {
                return Err(bad());
            }
            seen.push(name);
            match name {
                "FREQ" => {
                    frequency = Some(match value {
                        "DAILY" => Frequency::Daily,
                        "WEEKLY" => Frequency::Weekly,
                        "MONTHLY" => Frequency::Monthly,
                        "YEARLY" => Frequency::Yearly,
                        "SECONDLY" | "MINUTELY" | "HOURLY" => {
                            return Err(PatternProblem::NotSupported {
                                part: format!("FREQ={value}"),
                            })
                        }
                        _ => return Err(bad()),
                    })
                }
                "INTERVAL" => {
                    interval = small_int(value)
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|n| (1..=10_000).contains(n))
                        .ok_or_else(bad)?
                }
                "COUNT" => {
                    let ok = value.len() <= 10 && value.bytes().all(|b| b.is_ascii_digit());
                    count = Some(
                        value
                            .parse::<u32>()
                            .ok()
                            .filter(|n| ok && *n >= 1)
                            .ok_or_else(bad)?,
                    );
                }
                "UNTIL" => end_until = Some(until(value).ok_or_else(bad)?),
                "BYDAY" => {
                    let items: Vec<&str> = value.split(',').collect();
                    if items.len() > MAX_LIST {
                        return Err(bad());
                    }
                    for i in items {
                        if i.len() < 2 || !i.is_char_boundary(i.len() - 2) {
                            return Err(bad());
                        }
                        let (pos, day) = i.split_at(i.len() - 2);
                        let day = weekday_named(day).ok_or_else(bad)?;
                        let n = if pos.is_empty() {
                            0
                        } else {
                            small_int(pos)
                                .filter(|n| *n != 0 && (-53..=53).contains(n))
                                .ok_or_else(bad)?
                        };
                        p.by_day.push((n, day));
                    }
                    p.by_day.sort_unstable();
                    p.by_day.dedup();
                }
                "BYMONTHDAY" => p.by_month_day = int_list(value, -31, 31, true).ok_or_else(bad)?,
                "BYMONTH" => {
                    p.by_month = int_list(value, 1, 12, true)
                        .ok_or_else(bad)?
                        .into_iter()
                        .map(i64::from)
                        .collect()
                }
                "BYYEARDAY" => p.by_year_day = int_list(value, -366, 366, true).ok_or_else(bad)?,
                "BYSETPOS" => p.by_set_pos = int_list(value, -366, 366, true).ok_or_else(bad)?,
                "WKST" => p.week_start = weekday_named(value).ok_or_else(bad)?,
                _ => {
                    return Err(PatternProblem::NotSupported {
                        part: name.to_owned(),
                    })
                }
            }
        }
        p.frequency = frequency.ok_or(PatternProblem::NoFrequency)?;
        p.interval = interval;
        p.end = match (count, end_until) {
            (Some(_), Some(_)) => return Err(PatternProblem::CountAndUntil),
            (Some(n), None) => End::Count(n),
            (None, Some(u)) => u,
            (None, None) => End::Never,
        };
        let not_with = |part: &str| {
            Err(PatternProblem::NotSupported {
                part: part.to_owned(),
            })
        };
        let positioned = p.by_day.iter().any(|(n, _)| *n != 0);
        match p.frequency {
            Frequency::Daily | Frequency::Weekly if positioned => return not_with("BYDAY"),
            Frequency::Weekly if !p.by_month_day.is_empty() => return not_with("BYMONTHDAY"),
            Frequency::Daily | Frequency::Weekly | Frequency::Monthly
                if !p.by_year_day.is_empty() =>
            {
                return not_with("BYYEARDAY")
            }
            // A position counted in a year with days of the year or month also given: the standard leaves it open.
            Frequency::Yearly
                if positioned && (!p.by_year_day.is_empty() || !p.by_month_day.is_empty()) =>
            {
                return not_with("BYDAY")
            }
            Frequency::Monthly if positioned && !p.by_month_day.is_empty() => {
                return not_with("BYDAY")
            }
            _ => {}
        }
        if !p.by_set_pos.is_empty()
            && p.by_day.is_empty()
            && p.by_month_day.is_empty()
            && p.by_month.is_empty()
            && p.by_year_day.is_empty()
        {
            return Err(PatternProblem::BadValue {
                part: "BYSETPOS".into(),
            });
        }
        Ok(p)
    }
}

// ----- an event's occurrences -----

/// One occurrence of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    /// When it would have started: what an `event_change` row knows it by. The event's own start, for an event
    /// that doesn't repeat.
    pub original_start: EventStart,
    /// When it starts now, on the wall in the event's zone (a day, if all day).
    pub starts: EventStart,
    /// When it ends now, in the same form; for an all-day event the day after its last day.
    pub ends: EventStart,
    /// When it starts, as an exact moment in milliseconds.
    pub starts_at: i64,
    /// When it ends, as an exact moment in milliseconds.
    pub ends_at: i64,
    /// Whether an `event_change` row moved it from its original time.
    pub moved: bool,
    /// Its own title, from an `event_change` row.
    pub title: Option<String>,
    /// Its own place, from an `event_change` row.
    pub place: Option<String>,
    /// Its own notes from the calendar, and whether they were cut, from an `event_change` row.
    pub notes: Option<(String, bool)>,
}

/// One occurrence that's skipped or different (an `event_change` row that's there and not gone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OccurrenceChange {
    /// When it would have started.
    pub original_start: EventStart,
    /// Skipped, rather than moved or changed.
    pub skipped: bool,
    /// When it starts and ends now, if moved.
    pub time: Option<(EventStart, EventStart)>,
    /// Its own title.
    pub title: Option<String>,
    /// Its own place.
    pub place: Option<String>,
    /// Its own notes from the calendar, and whether they were cut.
    pub notes: Option<(String, bool)>,
}

/// Why an event's occurrences couldn't all be worked out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "why")]
pub enum RepeatProblem {
    /// The pattern isn't one this core works out. Only the first occurrence is given.
    PatternNotUnderstood { problem: PatternProblem },
    /// Working it out would look at more than `MAX_DAYS_LOOKED_AT` days (a count that runs for centuries, a
    /// pattern that almost never matches). Only the first occurrence is given.
    TooMuchWork,
    /// More occurrences in the range than the caller asked for at most; the first ones are given.
    TooMany,
}

/// An event's occurrences in a range, and anything that stopped them all being worked out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Worked {
    /// The occurrences that overlap the range, in order of their original start.
    pub occurrences: Vec<Occurrence>,
    /// Whether the event repeats (has a pattern, understood or not).
    pub repeats: bool,
    /// What stopped them all being worked out, if anything.
    pub problem: Option<RepeatProblem>,
}

/// How long each occurrence lasts: an exact length for an event at a time (RFC 5545: the same exact duration
/// for every occurrence), whole days for an all-day one.
#[derive(Debug, Clone, Copy)]
enum Length {
    Exact(i64),
    Days(i64),
}

/// An event's first occurrence, as the pieces working out needs.
struct First {
    day: i64,
    minute: i64,
    all_day: bool,
    length: Length,
    zone: TimeZone,
}

/// Moving an event without specifying an end keeps its duration by the same rules as a repeat.
pub(crate) fn end_after_move(
    time: &EventTime,
    start: EventStart,
    zone: &TimeZone,
) -> Option<EventStart> {
    let first = First::new(time, zone)?;
    if first.all_day != matches!(start, EventStart::Day(_)) {
        return None;
    }
    let (day, minute) = wall_parts(start);
    Some(first.at(day, minute)?.ends)
}

impl First {
    /// The first occurrence, from the event's time: the form of `starts` decides all-day; an end that's
    /// missing, of the other form or before the start makes it last no time (all day: one day).
    fn new(time: &EventTime, zone: &TimeZone) -> Option<First> {
        let starts = time.starts?;
        let all_day = matches!(starts, EventStart::Day(_));
        let (day, minute) = wall_parts(starts);
        let end = time
            .ends
            .filter(|e| matches!(e, EventStart::Day(_)) == all_day)
            .map(wall_parts);
        let length = if all_day {
            Length::Days(end.map_or(1, |(d, _)| (d - day).max(1)))
        } else {
            let start = moment(zone, day, minute)?;
            let exact = end
                .and_then(|(d, m)| moment(zone, d, m))
                .map_or(0, |e| (e - start).max(0));
            // A start or end that falls in an hour the clocks skip or repeat has no single exact length: the
            // length on the wall is taken instead, so the series still lasts as long as it says.
            let clear = |d: i64, m: i64| clock_kind(zone, d, m) == Some(WallKind::Clear);
            let length = match end {
                Some((d, m)) if !(clear(day, minute) && clear(d, m)) => {
                    ((d - day) * MS_PER_DAY + (m - minute) * MS_PER_MINUTE).max(0)
                }
                _ => exact,
            };
            Length::Exact(length)
        };
        Some(First {
            day,
            minute,
            all_day,
            length,
            zone: zone.clone(),
        })
    }

    /// The occurrence starting at this time on the wall, with its moments.
    fn at(&self, day: i64, minute: i64) -> Option<Occurrence> {
        let start = event_start(day, minute, self.all_day)?;
        let (starts_at, ends_at, ends) = match self.length {
            Length::Days(n) => {
                let end_day = day.checked_add(n)?;
                (
                    moment(&self.zone, day, 0)?,
                    moment(&self.zone, end_day, 0)?,
                    event_start(end_day, 0, true)?,
                )
            }
            Length::Exact(ms) => {
                let s = moment(&self.zone, day, minute)?;
                let e = s.checked_add(ms)?;
                let (ed, em) = wall_at(&self.zone, e)?;
                (s, e, event_start(ed, em, false)?)
            }
        };
        Some(Occurrence {
            original_start: start,
            starts: start,
            ends,
            starts_at,
            ends_at,
            moved: false,
            title: None,
            place: None,
            notes: None,
        })
    }

    /// The same occurrence, moved to the times an `event_change` row gives.
    fn moved(&self, mut o: Occurrence, starts: EventStart, ends: EventStart) -> Option<Occurrence> {
        if matches!(starts, EventStart::Day(_)) != self.all_day
            || matches!(ends, EventStart::Day(_)) != self.all_day
        {
            return None;
        }
        let ((sd, sm), (ed, em)) = (wall_parts(starts), wall_parts(ends));
        let s = moment(&self.zone, sd, sm)?;
        let e = moment(&self.zone, ed, em)?.max(s);
        o.starts = starts;
        o.ends = ends;
        o.starts_at = s;
        o.ends_at = e;
        o.moved = true;
        Some(o)
    }

    /// The most days an occurrence can reach back before its start's day, or a window's edge be off by zone.
    fn reach_days(&self) -> i64 {
        match self.length {
            Length::Days(n) => n + 2,
            Length::Exact(ms) => ms / MS_PER_DAY + 3,
        }
    }
}

fn overlaps(o: &Occurrence, from: i64, to: i64) -> bool {
    if o.starts_at == o.ends_at {
        o.starts_at >= from && o.starts_at < to
    } else {
        o.ends_at > from && o.starts_at < to
    }
}

/// The rules of a pattern with the defaults the first occurrence gives (python-dateutil's way): a pattern with
/// no day rules repeats on the first occurrence's weekday (weekly), day of the month (monthly), or month and
/// day (yearly).
struct Rules<'a> {
    p: &'a Pattern,
    by_month: Vec<i64>,
    by_month_day: Vec<i32>,
    every: [bool; 7],
    positioned: Vec<(i32, usize)>,
}

impl<'a> Rules<'a> {
    fn new(p: &'a Pattern, first_day: i64) -> Rules<'a> {
        let (_, m, d) = civil_from_days(first_day);
        let mut r = Rules {
            p,
            by_month: p.by_month.clone(),
            by_month_day: p.by_month_day.clone(),
            every: [false; 7],
            positioned: Vec::new(),
        };
        for (n, w) in &p.by_day {
            if *n == 0 {
                r.every[*w] = true;
            } else {
                r.positioned.push((*n, *w));
            }
        }
        if p.by_day.is_empty() && p.by_month_day.is_empty() && p.by_year_day.is_empty() {
            match p.frequency {
                Frequency::Yearly => {
                    if r.by_month.is_empty() {
                        r.by_month = vec![m];
                    }
                    r.by_month_day = vec![d as i32];
                }
                Frequency::Monthly => r.by_month_day = vec![d as i32],
                Frequency::Weekly => r.every[weekday(first_day)] = true,
                Frequency::Daily => {}
            }
        }
        r
    }

    /// Whether a day is one the pattern's day rules keep.
    fn keeps(&self, day: i64) -> bool {
        let (y, m, d) = civil_from_days(day);
        if !self.by_month.is_empty() && !self.by_month.contains(&m) {
            return false;
        }
        if !self.by_month_day.is_empty() {
            let ml = days_in_month(y, m);
            if !self
                .by_month_day
                .iter()
                .any(|n| i64::from(*n) == d || i64::from(*n) == d - ml - 1)
            {
                return false;
            }
        }
        let doy = day - days_from_civil(y, 1, 1) + 1;
        let yl = days_in_year(y);
        if !self.p.by_year_day.is_empty()
            && !self
                .p
                .by_year_day
                .iter()
                .any(|n| i64::from(*n) == doy || i64::from(*n) == doy - yl - 1)
        {
            return false;
        }
        if self.every.iter().any(|e| *e) || !self.positioned.is_empty() {
            let wd = weekday(day);
            if self.every[wd] {
                return true;
            }
            // A position counts within the month (monthly, or yearly in given months), else within the year.
            let in_month = self.p.frequency == Frequency::Monthly || !self.p.by_month.is_empty();
            let (index, len) = if in_month {
                (d, days_in_month(y, m))
            } else {
                (doy, yl)
            };
            return self.positioned.iter().any(|(n, w)| {
                *w == wd
                    && if *n > 0 {
                        (index - 1) / 7 + 1 == i64::from(*n)
                    } else {
                        (len - index) / 7 + 1 == -i64::from(*n)
                    }
            });
        }
        true
    }
}

/// The first day of period `k` and how many days it has, or none past the year 9999.
fn period(p: &Pattern, first_day: i64, k: i64) -> Option<(i64, i64)> {
    let step = k.checked_mul(i64::from(p.interval))?;
    let (y, m, _) = civil_from_days(first_day);
    let out = match p.frequency {
        Frequency::Daily => (first_day.checked_add(step)?, 1),
        Frequency::Weekly => {
            let back = (weekday(first_day) as i64 - p.week_start as i64).rem_euclid(7);
            (first_day - back + step.checked_mul(7)?, 7)
        }
        Frequency::Monthly => {
            let index = (y * 12 + m - 1).checked_add(step)?;
            let (py, pm) = (index.div_euclid(12), index.rem_euclid(12) + 1);
            if py > 9999 {
                return None;
            }
            (days_from_civil(py, pm, 1), days_in_month(py, pm))
        }
        Frequency::Yearly => {
            let py = y.checked_add(step)?;
            if py > 9999 {
                return None;
            }
            (days_from_civil(py, 1, 1), days_in_year(py))
        }
    };
    (out.0 <= max_day()).then_some(out)
}

/// The period that holds `day`, counted from the first occurrence's, rounded down to a whole step; never
/// before the first.
fn period_index_at(p: &Pattern, first_day: i64, day: i64) -> i64 {
    if day <= first_day {
        return 0;
    }
    let (fy, fm, _) = civil_from_days(first_day);
    let (y, m, _) = civil_from_days(day);
    let units = match p.frequency {
        Frequency::Daily => day - first_day,
        Frequency::Weekly => {
            let back = (weekday(first_day) as i64 - p.week_start as i64).rem_euclid(7);
            (day - (first_day - back)) / 7
        }
        Frequency::Monthly => (y * 12 + m) - (fy * 12 + fm),
        Frequency::Yearly => y - fy,
    };
    units / i64::from(p.interval)
}

/// Whether an occurrence starting at this time on the wall is past the pattern's `UNTIL`.
fn past_until(end: End, first: &First, day: i64, minute: i64) -> bool {
    match end {
        End::UntilDay(u) => day > u,
        End::UntilWall {
            day: ud,
            minute: um,
        } => (day, minute) > (ud, um),
        End::UntilMoment(u) => moment(&first.zone, day, minute).is_none_or(|m| m > u),
        End::Never | End::Count(_) => false,
    }
}

/// The original starts of a pattern's occurrences that may overlap `from..to` (moments in milliseconds), in
/// order, the first occurrence always included. `Err` when it would look at too many days.
fn starts(
    first: &First,
    p: &Pattern,
    from: i64,
    to: i64,
    limit: usize,
    budget: &mut u64,
) -> Result<(Vec<(i64, i64)>, bool), RepeatProblem> {
    let cap = (*budget).min(MAX_DAYS_LOOKED_AT);
    let mut looked: u64 = 0;
    let found = starts_looking(first, p, from, to, limit, cap, &mut looked);
    *budget = budget.saturating_sub(looked);
    found
}

/// `starts`, counting the days it looks at in `looked` and giving up past `cap`.
fn starts_looking(
    first: &First,
    p: &Pattern,
    from: i64,
    to: i64,
    limit: usize,
    cap: u64,
    looked: &mut u64,
) -> Result<(Vec<(i64, i64)>, bool), RepeatProblem> {
    let rules = Rules::new(p, first.day);
    let reach = first.reach_days();
    let from_day = from.div_euclid(MS_PER_DAY).saturating_sub(reach);
    let to_day = to.div_euclid(MS_PER_DAY).saturating_add(2);
    let mut out = Vec::new();
    let mut made: u64 = 1;
    let count = match p.end {
        End::Count(n) => Some(u64::from(n)),
        _ => None,
    };
    // The first occurrence is always one, and counts as the first of a count.
    if first.day >= from_day && first.day <= to_day {
        out.push((first.day, first.minute));
    }
    // Without a count, start at the period that holds the range; with one, every occurrence must be counted.
    let k0 = if count.is_none() {
        period_index_at(p, first.day, from_day)
    } else {
        0
    };
    let mut k = k0;
    let mut candidates = Vec::with_capacity(32);
    loop {
        if count.is_some_and(|c| made >= c) {
            break;
        }
        let Some((start, len)) = period(p, first.day, k) else {
            break;
        };
        if start > to_day {
            break;
        }
        // Without a count or set positions, a day outside the range can't matter: only the period's days that
        // are in it are looked at.
        let (lo, hi) = if count.is_none() && p.by_set_pos.is_empty() {
            (start.max(from_day), (start + len).min(to_day + 1))
        } else {
            (start, start + len)
        };
        *looked = looked.saturating_add(hi.saturating_sub(lo).max(1) as u64);
        if *looked > cap {
            return Err(RepeatProblem::TooMuchWork);
        }
        candidates.clear();
        candidates.extend((lo..hi).filter(|d| rules.keeps(*d)));
        if !p.by_set_pos.is_empty() {
            let all = std::mem::take(&mut candidates);
            let n = all.len() as i64;
            for pos in &p.by_set_pos {
                let i = if *pos > 0 {
                    i64::from(*pos) - 1
                } else {
                    n + i64::from(*pos)
                };
                if let Some(d) = usize::try_from(i).ok().and_then(|i| all.get(i)) {
                    candidates.push(*d);
                }
            }
            candidates.sort_unstable();
            candidates.dedup();
        }
        for &day in &candidates {
            // Before the first occurrence isn't part of the series; the first itself is already in.
            if (day, first.minute) <= (first.day, first.minute) {
                continue;
            }
            if day > to_day || past_until(p.end, first, day, first.minute) {
                return Ok((out, false));
            }
            made += 1;
            if day >= from_day {
                if out.len() >= limit {
                    return Ok((out, true));
                }
                out.push((day, first.minute));
            }
            if count.is_some_and(|c| made >= c) {
                break;
            }
        }
        k = match k.checked_add(1) {
            Some(k) => k,
            None => break,
        };
    }
    Ok((out, false))
}

/// The occurrences of an event that overlap `from..to` (exact moments, in milliseconds, `to` not included),
/// with its `event_change` rows applied: a skipped one left out, a moved one at its new time (found even when
/// its original time is outside the range), a changed one with its own title and place. At most `limit`.
///
/// `zone` is the zone its times on the wall are in. An event with no start has none.
pub fn occurrences(
    time: &EventTime,
    zone: &TimeZone,
    changes: &[OccurrenceChange],
    from: i64,
    to: i64,
    limit: usize,
) -> Worked {
    occurrences_within(
        time,
        zone,
        changes,
        from,
        to,
        limit,
        &mut MAX_DAYS_LOOKED_AT.clone(),
    )
}

/// `occurrences`, drawing the days it looks at from `budget`, shared by a caller working out many events
/// (an agenda, a reading), so many costly patterns together are bounded too: once it runs out, each event
/// left is given at its first occurrence with `TooMuchWork`.
pub fn occurrences_within(
    time: &EventTime,
    zone: &TimeZone,
    changes: &[OccurrenceChange],
    from: i64,
    to: i64,
    limit: usize,
    budget: &mut u64,
) -> Worked {
    let mut worked = Worked {
        repeats: time.repeats.is_some(),
        ..Worked::default()
    };
    let Some(first) = First::new(time, zone) else {
        return worked;
    };
    let pattern = match time.repeats.as_deref().map(Pattern::parse) {
        None => None,
        Some(Ok(p)) => Some(p),
        Some(Err(problem)) => {
            worked.problem = Some(RepeatProblem::PatternNotUnderstood { problem });
            None
        }
    };
    let only_first = |worked: &mut Worked| {
        if let Some(o) = first
            .at(first.day, first.minute)
            .filter(|o| overlaps(o, from, to))
        {
            worked.occurrences.push(o);
        }
    };
    let Some(p) = pattern else {
        only_first(&mut worked);
        return worked;
    };
    let change_of = |start: &EventStart| changes.iter().find(|c| c.original_start == *start);
    let apply = |o: Occurrence| -> Option<Occurrence> {
        let Some(c) = change_of(&o.original_start) else {
            return Some(o);
        };
        if c.skipped {
            return None;
        }
        let mut o = match c.time {
            Some((s, e)) => first.moved(o, s, e)?,
            None => o,
        };
        o.title.clone_from(&c.title);
        o.place.clone_from(&c.place);
        o.notes.clone_from(&c.notes);
        Some(o)
    };
    let found = match starts(&first, &p, from, to, limit, budget) {
        Ok(found) => found,
        Err(problem) => {
            worked.problem = Some(problem);
            only_first(&mut worked);
            return worked;
        }
    };
    let (list, too_many) = found;
    for (day, minute) in list {
        if let Some(o) = first
            .at(day, minute)
            .and_then(apply)
            .filter(|o| overlaps(o, from, to))
        {
            worked.occurrences.push(o);
        }
    }
    // Moved into the range from an original time outside it: kept if that original time is one of the series'.
    for c in changes.iter().filter(|c| !c.skipped && c.time.is_some()) {
        if worked
            .occurrences
            .iter()
            .any(|o| o.original_start == c.original_start)
            || worked.occurrences.len() >= limit
        {
            continue;
        }
        let (d, m) = wall_parts(c.original_start);
        let Some(original) = first.at(d, m) else {
            continue;
        };
        let Some(moved) = apply(original.clone()).filter(|o| overlaps(o, from, to)) else {
            continue;
        };
        let around = (
            original.starts_at.saturating_sub(MS_PER_DAY),
            original.starts_at.saturating_add(MS_PER_DAY),
        );
        let real = match starts(&first, &p, around.0, around.1, 64, budget) {
            Ok((list, _)) => list.contains(&(d, m)),
            Err(_) => false,
        };
        if real {
            worked.occurrences.push(moved);
        }
    }
    worked
        .occurrences
        .sort_by_key(|o| (o.starts_at, o.original_start.to_text()));
    if too_many || worked.occurrences.len() > limit {
        worked.occurrences.truncate(limit);
        worked.problem = Some(RepeatProblem::TooMany);
    }
    worked
}

/// Whether a time on the wall is one of a pattern's original starts: the first occurrence, or one the pattern
/// makes. `None` when the pattern isn't worked out.
pub fn is_original_start(time: &EventTime, zone: &TimeZone, start: EventStart) -> Option<bool> {
    let first = First::new(time, zone)?;
    let p = Pattern::parse(time.repeats.as_deref()?).ok()?;
    let (d, m) = wall_parts(start);
    if matches!(start, EventStart::Day(_)) != first.all_day {
        return Some(false);
    }
    let at = moment(zone, d, m)?;
    let (list, _) = starts(
        &first,
        &p,
        at.saturating_sub(MS_PER_DAY),
        at.saturating_add(MS_PER_DAY),
        64,
        &mut MAX_DAYS_LOOKED_AT.clone(),
    )
    .ok()?;
    Some(list.contains(&(d, m)))
}

mod rule;
pub use rule::{describe, one_occurrence, OneOccurrence, RepeatRule, Weekday};

#[cfg(test)]
mod describe_oracle;
#[cfg(test)]
mod tests;
