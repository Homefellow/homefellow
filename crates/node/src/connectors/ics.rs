//! Calendars in the calendar standard's text form (RFC 5545, `.ics`), read by the hub: content lines unfolded
//! and unescaped, each `VEVENT` taken apart (its id, title, place, notes, start and end — a day, a time on the
//! wall with or without a zone, or a moment in UTC — whether it's cancelled, when it last changed, its repeat
//! rule, the occurrences it skips and, for an occurrence that's different, which one it replaces), and repeat
//! rules worked out into occurrences over a rolling stretch of days.
//!
//! Repeat rules are worked out here for the parts calendars make: `FREQ` (daily, weekly, monthly, yearly),
//! `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY` (with a position for monthly and yearly ones), `BYMONTHDAY`, `BYMONTH`
//! and `WKST`. Anything else is [`Unsupported`], and the caller decides what to do with the event. Every way in
//! is bounded: the text's size, its lines, its events, a rule's lists, the days one rule may look at and the
//! occurrences it returns — and, across every rule of one feed, the days all of them may look at together
//! ([`Work`], at most [`MAX_FEED_WORK`]), so a feed of thousands of hostile rules is a quick, bounded refusal
//! rather than minutes of a core. [`Work`] also carries the hub's stop flag, looked at as the reading goes, so
//! stopping the hub never waits for a feed to be worked out.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use jiff::tz::TimeZone;

/// The largest calendar text read, in bytes.
pub const MAX_ICS_BYTES: usize = 8 * 1024 * 1024;
/// The most content lines read.
pub const MAX_LINES: usize = 500_000;
/// The most events read from one text.
pub const MAX_PARSED_EVENTS: usize = 50_000;
/// The most occurrences one event may skip (`EXDATE`), as read.
const MAX_EXDATES: usize = 2_000;
/// The most values one part of a rule may list.
const MAX_LIST: usize = 400;
/// The most days working out one rule may look at.
pub const MAX_DAYS_LOOKED_AT: i64 = 200_000;
/// The most work reading one feed may take, in days looked at across all its rules (and one for each event): a
/// feed of thousands of everyday repeating events takes a small part of it (well under a second of a core); a
/// hundred rules each looking as far as one may ([`MAX_DAYS_LOOKED_AT`]), all of it.
pub const MAX_FEED_WORK: u64 = 20_000_000;
/// How many lines are read between looks at the stop flag.
const LINES_BETWEEN_LOOKS: usize = 4096;

/// Why reading a feed stopped before it was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// It took more working out than one feed is given ([`MAX_FEED_WORK`]).
    OverBudget,
    /// The hub is stopping.
    ShuttingDown,
}

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stopped::OverBudget => {
                "the calendar's repeating events take more working out than the hub gives one feed; nothing \
                 was changed"
            }
            Stopped::ShuttingDown => "the hub is stopping",
        })
    }
}

/// What reading one feed may still do: the work left, shared by every event and rule in it, and the hub's stop
/// flag. Once either runs out, everything taking from it stops, and [`Work::stopped`] says why.
#[derive(Debug)]
pub struct Work<'a> {
    left: u64,
    stop: Option<&'a AtomicBool>,
    stopped: Option<Stopped>,
}

impl<'a> Work<'a> {
    /// `budget` units of work, stopping early once `stop` is set.
    pub fn new(budget: u64, stop: Option<&'a AtomicBool>) -> Work<'a> {
        Work {
            left: budget,
            stop,
            stopped: None,
        }
    }

    /// As much work as it takes, and no stop flag: for a reading that's known to be small.
    pub fn unbounded() -> Work<'static> {
        Work::new(u64::MAX, None)
    }

    /// Takes `n` units; false (from then on) once the work is used up or the hub is stopping.
    pub fn take(&mut self, n: u64) -> bool {
        if self.stopping() {
            return false;
        }
        match self.left.checked_sub(n) {
            Some(left) => {
                self.left = left;
                true
            }
            None => {
                self.left = 0;
                self.stopped = Some(Stopped::OverBudget);
                false
            }
        }
    }

    /// Whether it has stopped, looking at the stop flag now.
    pub fn stopping(&mut self) -> bool {
        if self.stopped.is_none() && self.stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
            self.stopped = Some(Stopped::ShuttingDown);
        }
        self.stopped.is_some()
    }

    /// Why it stopped, if it has.
    pub fn stopped(&self) -> Option<Stopped> {
        self.stopped
    }

    /// The work left.
    pub fn left(&self) -> u64 {
        self.left
    }
}

/// Why a text isn't read as a calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IcsError {
    /// Larger than [`MAX_ICS_BYTES`].
    TooLarge,
    /// More than [`MAX_LINES`] lines.
    TooManyLines,
    /// More than [`MAX_PARSED_EVENTS`] events.
    TooManyEvents,
    /// No `BEGIN:VCALENDAR` in it.
    NotACalendar,
    /// An incomplete component or an event whose timing was not fully readable.
    Incomplete,
    /// Reading stopped before the end ([`Work`]).
    Stopped(Stopped),
}

impl fmt::Display for IcsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            IcsError::TooLarge => "the calendar is larger than the hub reads (8 MiB)",
            IcsError::TooManyLines => "the calendar has more lines than the hub reads",
            IcsError::TooManyEvents => "the calendar has more events than the hub reads",
            IcsError::NotACalendar => "that isn't a calendar (no BEGIN:VCALENDAR)",
            IcsError::Incomplete => "the calendar did not read completely. Nothing was changed.",
            IcsError::Stopped(s) => return s.fmt(f),
        })
    }
}

impl std::error::Error for IcsError {}

// ----- days and times on the wall -----

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The year, month and day of a day number (`civil_from_days`).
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

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

/// A day, as days since 1970-01-01. Years 0 to 9999 only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(pub i64);

impl Day {
    /// The day, if it's one (years 0 to 9999).
    pub fn from_ymd(y: i64, m: i64, d: i64) -> Option<Day> {
        if !(0..=9999).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
            return None;
        }
        Some(Day(days_from_civil(y, m, d)))
    }
    /// Its year, month and day.
    pub fn ymd(self) -> (i64, i64, i64) {
        civil_from_days(self.0)
    }
    /// Its weekday, Monday 0 to Sunday 6.
    pub fn weekday(self) -> usize {
        // 1970-01-01 was a Thursday.
        (self.0 + 3).rem_euclid(7) as usize
    }
    /// The day `n` days on (or back).
    pub fn plus(self, n: i64) -> Day {
        Day(self.0 + n)
    }
    /// `YYYY-MM-DD`.
    pub fn to_text(self) -> String {
        let (y, m, d) = self.ymd();
        format!("{y:04}-{m:02}-{d:02}")
    }
    /// From `YYYY-MM-DD`.
    pub fn parse_text(s: &str) -> Option<Day> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        Day::from_ymd(
            s[0..4].parse().ok()?,
            s[5..7].parse().ok()?,
            s[8..10].parse().ok()?,
        )
    }
}

/// A time on the wall: a day and minutes into it (seconds are dropped: events are kept to the minute).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Wall {
    /// The day.
    pub day: Day,
    /// Minutes since midnight, 0 to 1439.
    pub minute: u32,
}

impl Wall {
    /// `YYYY-MM-DDTHH:MM`.
    pub fn to_text(self) -> String {
        format!(
            "{}T{:02}:{:02}",
            self.day.to_text(),
            self.minute / 60,
            self.minute % 60
        )
    }
    /// The exact moment, in milliseconds, this time on the wall is in `zone`: a time in a gap moves on by the
    /// gap, a time that happens twice is the first (RFC 5545's rule).
    pub fn in_zone(self, zone: &TimeZone) -> Option<i64> {
        let (y, m, d) = self.day.ymd();
        let date = jiff::civil::Date::new(
            i16::try_from(y).ok()?,
            i8::try_from(m).ok()?,
            i8::try_from(d).ok()?,
        )
        .ok()?;
        let time = jiff::civil::Time::new(
            i8::try_from(self.minute / 60).ok()?,
            i8::try_from(self.minute % 60).ok()?,
            0,
            0,
        )
        .ok()?;
        zone.to_timestamp(jiff::civil::DateTime::from_parts(date, time))
            .ok()
            .map(|t| t.as_millisecond())
    }
    /// The time on the wall in `zone` at a moment, in milliseconds.
    pub fn at(zone: &TimeZone, ms: i64) -> Option<Wall> {
        let dt = zone.to_datetime(jiff::Timestamp::from_millisecond(ms).ok()?);
        Some(Wall {
            day: Day::from_ymd(
                i64::from(dt.year()),
                i64::from(dt.month()),
                i64::from(dt.day()),
            )?,
            minute: u32::try_from(i32::from(dt.hour()) * 60 + i32::from(dt.minute())).ok()?,
        })
    }
}

/// When something is, as the calendar wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    /// A whole day (`VALUE=DATE`).
    Date(Day),
    /// A time on the wall with no zone: wherever you are.
    Floating(Wall),
    /// A time in UTC (`…Z`).
    Utc(Wall),
    /// A time on the wall in a named zone (`TZID=…`), the name as written.
    Zoned(Wall, String),
}

impl When {
    /// The day it falls on, as written.
    pub fn day(&self) -> Day {
        match self {
            When::Date(d) => *d,
            When::Floating(w) | When::Utc(w) | When::Zoned(w, _) => w.day,
        }
    }
    /// Whether it's a whole day.
    pub fn is_date(&self) -> bool {
        matches!(self, When::Date(_))
    }
    /// The exact moment, in milliseconds: a date at its midnight, and a floating time (or one in a zone the
    /// database doesn't know), in `local`.
    pub fn moment(&self, local: &TimeZone) -> Option<i64> {
        match self {
            When::Date(d) => Wall { day: *d, minute: 0 }.in_zone(local),
            When::Floating(w) => w.in_zone(local),
            When::Utc(w) => w.in_zone(&TimeZone::UTC),
            When::Zoned(w, tzid) => match zone_named(tzid) {
                Some((_, z)) => w.in_zone(&z),
                None => w.in_zone(local),
            },
        }
    }
}

/// Reads `YYYYMMDD` or `YYYYMMDDTHHMMSS[Z]`, with the property's `VALUE` and `TZID`.
fn parse_when(value: &str, value_type: Option<&str>, tzid: Option<&str>) -> Option<When> {
    let v = value.trim();
    let b = v.as_bytes();
    if b.len() < 8 || !b[..8].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let day = Day::from_ymd(
        v[0..4].parse().ok()?,
        v[4..6].parse().ok()?,
        v[6..8].parse().ok()?,
    )?;
    if b.len() == 8 || value_type.is_some_and(|t| t.eq_ignore_ascii_case("DATE")) {
        return (b.len() == 8).then_some(When::Date(day));
    }
    let rest = &v[8..];
    let (time, utc) = match rest.strip_suffix('Z').or_else(|| rest.strip_suffix('z')) {
        Some(t) => (t, true),
        None => (rest, false),
    };
    let t = time.strip_prefix('T').or_else(|| time.strip_prefix('t'))?;
    if t.len() != 6 || !t.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (h, m, s): (u32, u32, u32) = (
        t[0..2].parse().ok()?,
        t[2..4].parse().ok()?,
        t[4..6].parse().ok()?,
    );
    // 60 seconds is a leap second; it's dropped with the rest of the seconds.
    if h > 23 || m > 59 || s > 60 {
        return None;
    }
    let wall = Wall {
        day,
        minute: h * 60 + m,
    };
    Some(match (utc, tzid.map(str::trim).filter(|z| !z.is_empty())) {
        (true, _) => When::Utc(wall),
        (false, Some(z)) => When::Zoned(wall, z.to_owned()),
        (false, None) => When::Floating(wall),
    })
}

/// A duration (`P1D`, `PT1H30M`, `-P2W`), in seconds.
pub fn parse_duration(s: &str) -> Option<i64> {
    let s = s.trim();
    let (sign, rest) = match s.as_bytes().first()? {
        b'-' => (-1, &s[1..]),
        b'+' => (1, &s[1..]),
        _ => (1, s),
    };
    let rest = rest.strip_prefix('P').or_else(|| rest.strip_prefix('p'))?;
    let mut total: i64 = 0;
    let mut n: Option<i64> = None;
    let mut in_time = false;
    // Units must appear once, in descending order. Weeks are standalone.
    let mut previous = i64::MAX;
    for c in rest.chars() {
        match c.to_ascii_uppercase() {
            d @ '0'..='9' => {
                let digit = i64::from(d as u8 - b'0');
                n = Some(n.unwrap_or(0).checked_mul(10)?.checked_add(digit)?);
            }
            'T' if !in_time && n.is_none() => in_time = true,
            unit => {
                let v = n.take()?;
                let secs = match (unit, in_time) {
                    ('W', false) => 7 * 86_400,
                    ('D', false) => 86_400,
                    ('H', true) => 3_600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
                if secs >= previous || previous == 7 * 86_400 {
                    return None;
                }
                total = total.checked_add(v.checked_mul(secs)?)?;
                previous = secs;
            }
        }
    }
    (previous != i64::MAX
        && (!in_time || previous < 86_400)
        && n.is_none()
        && total <= 100 * 366 * 86_400)
        .then_some(sign * total)
}

// ----- zones -----

/// Common Windows zone names, as Outlook and Exchange write them, to the zone database's.
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("India Standard Time", "Asia/Kolkata"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("Mexico Standard Time", "America/Mexico_City"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("UTC", "UTC"),
    ("Coordinated Universal Time", "UTC"),
];

/// A zone named in a calendar, as the zone database names it, if the database knows it: the name itself, a
/// name inside a longer path (`/mozilla.org/20050126_1/America/New_York`), or a common Windows name.
pub fn zone_named(tzid: &str) -> Option<(String, TimeZone)> {
    let name = tzid.trim().trim_matches('"').trim();
    if name.is_empty() || name.len() > 128 {
        return None;
    }
    if let Some(z) = homefellow_core::repeats::zone(name) {
        return Some((name.to_owned(), z));
    }
    if let Some((_, iana)) = WINDOWS_ZONES
        .iter()
        .find(|(w, _)| w.eq_ignore_ascii_case(name))
    {
        return homefellow_core::repeats::zone(iana).map(|z| ((*iana).to_owned(), z));
    }
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty()).collect();
    for i in 1..parts.len() {
        let candidate = parts[i..].join("/");
        if candidate.contains('/') {
            if let Some(z) = homefellow_core::repeats::zone(&candidate) {
                return Some((candidate, z));
            }
        }
    }
    None
}

// ----- content lines -----

/// The text's content lines, unfolded: a line starting with a space or tab continues the one before (RFC 5545
/// section 3.1). Line ends are CRLF or a bare LF.
pub fn unfold(text: &str) -> Vec<String> {
    unfolded(text, usize::MAX)
}

fn unfolded(text: &str, limit: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match line.as_bytes().first() {
            Some(b' ' | b'\t') if !out.is_empty() => {
                if let Some(last) = out.last_mut() {
                    last.push_str(&line[1..]);
                }
            }
            _ => {
                if !line.is_empty() {
                    out.push(line.to_owned());
                    if out.len() > limit {
                        break;
                    }
                }
            }
        }
    }
    out
}

/// One content line: its name (upper case), its parameters (names upper case, values unquoted) and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// `DTSTART`.
    pub name: String,
    /// `TZID` → `America/Chicago`.
    pub params: Vec<(String, String)>,
    /// The value, as written (still escaped, for text).
    pub value: String,
}

impl Property {
    /// A parameter's value.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
    /// The value as text, unescaped.
    pub fn text(&self) -> String {
        unescape(&self.value)
    }
}

/// Reads one unfolded content line: `NAME;PARAM=VALUE;PARAM="QUOTED:VALUE":value`.
pub fn parse_line(line: &str) -> Option<Property> {
    let mut in_quotes = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = Vec::new();
    let mut start = 0;
    in_quotes = false;
    for (i, c) in head.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ';' if !in_quotes => {
                parts.push(&head[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&head[start..]);
    let name = parts.first()?.trim().to_ascii_uppercase();
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let params = parts[1..]
        .iter()
        .map(|p| {
            let (k, v) = p.split_once('=')?;
            if k.trim().is_empty() {
                return None;
            }
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(v);
            Some((k.trim().to_ascii_uppercase(), v.to_owned()))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Property {
        name,
        params,
        value: value.to_owned(),
    })
}

/// A text value unescaped: `\,` `\;` `\\` and `\n` (or `\N`) for a line break.
pub fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

// ----- events -----

/// One `VEVENT`, as written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Event {
    /// `UID`.
    pub uid: Option<String>,
    /// `SUMMARY`.
    pub summary: Option<String>,
    /// `DTSTART`.
    pub start: Option<When>,
    /// `DTEND`.
    pub end: Option<When>,
    /// `DURATION`, in seconds.
    pub duration_secs: Option<i64>,
    /// `LOCATION`.
    pub location: Option<String>,
    /// `DESCRIPTION`.
    pub description: Option<String>,
    /// `URL`.
    pub url: Option<String>,
    /// `STATUS:CANCELLED`.
    pub cancelled: bool,
    /// `LAST-MODIFIED`.
    pub last_modified: Option<When>,
    /// `SEQUENCE`.
    pub sequence: i64,
    /// `RRULE`, as written (the first, if there are several).
    pub rrule: Option<String>,
    /// Every `EXDATE`.
    pub exdates: Vec<When>,
    /// `RECURRENCE-ID`: the occurrence of another event (by `UID`) this one replaces.
    pub recurrence_id: Option<When>,
}

/// A calendar's text, read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Calendar {
    /// `X-WR-CALNAME`.
    pub name: Option<String>,
    /// `X-WR-TIMEZONE`: the zone the calendar's maker uses.
    pub zone: Option<String>,
    /// The events with a start.
    pub events: Vec<Event>,
    /// Events left out for having no start that reads.
    pub skipped: usize,
}

/// Reads a calendar's text. Components other than events (time zones, to-dos, alarms inside events) are passed
/// over; the zone names events use are looked up in the zone database instead.
pub fn parse(text: &str) -> Result<Calendar, IcsError> {
    parse_within(text, &mut Work::unbounded())
}

/// Reads a calendar's text as [`parse`] does, stopping (`IcsError::Stopped`) as soon as `work` has: the hub is
/// stopping, or the feed's work is already used up.
pub fn parse_within(text: &str, work: &mut Work<'_>) -> Result<Calendar, IcsError> {
    let stopped =
        |work: &Work<'_>| IcsError::Stopped(work.stopped().unwrap_or(Stopped::ShuttingDown));
    if work.stopping() {
        return Err(stopped(work));
    }
    if text.len() > MAX_ICS_BYTES {
        return Err(IcsError::TooLarge);
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines = unfolded(text, MAX_LINES);
    if lines.len() > MAX_LINES {
        return Err(IcsError::TooManyLines);
    }
    let mut cal = Calendar::default();
    let mut saw_calendar = false;
    let mut components = Vec::new();
    let mut event = None;
    for (n, line) in lines.iter().enumerate() {
        if n % LINES_BETWEEN_LOOKS == 0 && work.stopping() {
            return Err(stopped(work));
        }
        let p = parse_line(line).ok_or(if saw_calendar {
            IcsError::Incomplete
        } else {
            IcsError::NotACalendar
        })?;
        match p.name.as_str() {
            "BEGIN" => {
                let what = p.value.trim().to_ascii_uppercase();
                if components.is_empty() {
                    if what != "VCALENDAR" {
                        return Err(IcsError::NotACalendar);
                    }
                    saw_calendar = true;
                } else if what == "VEVENT" {
                    if components.len() != 1 {
                        return Err(IcsError::Incomplete);
                    }
                    event = Some(Event::default());
                } else if what.is_empty()
                    || what == "VCALENDAR"
                    || components.len() >= 32
                    || (components.len() == 1
                        && !what.starts_with("X-")
                        && !matches!(
                            what.as_str(),
                            "VTIMEZONE"
                                | "VTODO"
                                | "VJOURNAL"
                                | "VFREEBUSY"
                                | "VAVAILABILITY"
                                | "VPOLL"
                        ))
                {
                    return Err(IcsError::Incomplete);
                }
                components.push(what);
            }
            "END" => {
                let opened = components.pop().ok_or(IcsError::Incomplete)?;
                if !opened.eq_ignore_ascii_case(p.value.trim()) {
                    return Err(IcsError::Incomplete);
                }
                if opened == "VEVENT" {
                    let e = event.take().ok_or(IcsError::Incomplete)?;
                    if cal.events.len() + cal.skipped >= MAX_PARSED_EVENTS {
                        return Err(IcsError::TooManyEvents);
                    }
                    if e.start.is_some() {
                        cal.events.push(e);
                    } else {
                        cal.skipped += 1;
                    }
                }
            }
            _ if components.is_empty() => {
                return Err(if saw_calendar {
                    IcsError::Incomplete
                } else {
                    IcsError::NotACalendar
                })
            }
            "DTSTART" | "DTEND" | "RRULE" | "EXDATE" | "RECURRENCE-ID" if components.len() == 1 => {
                return Err(IcsError::Incomplete)
            }
            "X-WR-CALNAME" if components.len() == 1 => cal.name = non_empty(p.text()),
            "X-WR-TIMEZONE" if components.len() == 1 => cal.zone = non_empty(p.text()),
            _ if components.len() == 2 => {
                if let Some(e) = event.as_mut() {
                    take_property(e, &p)?;
                }
            }
            _ => {}
        }
    }
    if !saw_calendar {
        return Err(IcsError::NotACalendar);
    }
    if !components.is_empty() {
        return Err(IcsError::Incomplete);
    }
    Ok(cal)
}

fn non_empty(s: String) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

fn take_property(e: &mut Event, p: &Property) -> Result<(), IcsError> {
    let when = |value: &str| {
        for name in ["VALUE", "TZID"] {
            if p.params.iter().filter(|(k, _)| k == name).count() > 1 {
                return Err(IcsError::Incomplete);
            }
        }
        let w = parse_when(value, p.param("VALUE"), p.param("TZID")).ok_or(IcsError::Incomplete)?;
        let kind = if matches!(w, When::Date(_)) {
            "DATE"
        } else {
            "DATE-TIME"
        };
        if p.param("VALUE")
            .is_some_and(|v| !v.eq_ignore_ascii_case(kind))
            || p.param("TZID").is_some() && !matches!(w, When::Zoned(_, _))
            || matches!(&w, When::Zoned(_, id) if zone_named(id).is_none())
        {
            return Err(IcsError::Incomplete);
        }
        Ok(w)
    };
    match p.name.as_str() {
        "UID" if e.uid.is_none() => e.uid = Some(non_empty(p.text()).ok_or(IcsError::Incomplete)?),
        "SUMMARY" => e.summary = non_empty(p.text()),
        "LOCATION" => e.location = non_empty(p.text()),
        "DESCRIPTION" => e.description = non_empty(p.text()),
        "URL" => e.url = non_empty(p.value.clone()),
        "DTSTART" if e.start.is_none() => e.start = Some(when(&p.value)?),
        "DTEND" if e.end.is_none() && e.duration_secs.is_none() => e.end = Some(when(&p.value)?),
        "DURATION" if e.end.is_none() && e.duration_secs.is_none() => {
            e.duration_secs = Some(
                parse_duration(&p.value)
                    .filter(|d| *d >= 0)
                    .ok_or(IcsError::Incomplete)?,
            );
        }
        "STATUS" => e.cancelled = p.value.trim().eq_ignore_ascii_case("CANCELLED"),
        "LAST-MODIFIED" => e.last_modified = Some(when(&p.value)?),
        "SEQUENCE" => e.sequence = p.value.trim().parse().map_err(|_| IcsError::Incomplete)?,
        "RRULE" if e.rrule.is_none() => {
            e.rrule = Some(non_empty(p.value.clone()).ok_or(IcsError::Incomplete)?)
        }
        "RECURRENCE-ID" if e.recurrence_id.is_none() && p.param("RANGE").is_none() => {
            e.recurrence_id = Some(when(&p.value)?)
        }
        "EXDATE" => {
            for v in p.value.split(',') {
                if e.exdates.len() >= MAX_EXDATES {
                    return Err(IcsError::Incomplete);
                }
                e.exdates.push(when(v)?);
            }
        }
        // Ambiguous timing and unsupported extra dates cannot establish absence.
        "UID" | "DTSTART" | "DTEND" | "DURATION" | "RRULE" | "RECURRENCE-ID" | "RDATE"
        | "EXRULE" => return Err(IcsError::Incomplete),
        _ => {}
    }
    Ok(())
}

// ----- repeat rules -----

/// How often a rule repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    /// Every day, or every N days.
    Daily,
    /// Every week.
    Weekly,
    /// Every month.
    Monthly,
    /// Every year.
    Yearly,
}

/// Where a rule ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    /// On this day, inclusive.
    Day(Day),
    /// At this time on the wall in the event's zone, inclusive.
    Wall(Wall),
    /// At this time in UTC, inclusive.
    Utc(Wall),
}

/// A rule this module works out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// How often.
    pub freq: Freq,
    /// Every how many days, weeks, months or years.
    pub interval: u32,
    /// After this many occurrences, the first included.
    pub count: Option<u32>,
    /// Up to here.
    pub until: Option<Until>,
    /// `BYDAY`: a position (0 for every one) and a weekday (Monday 0).
    pub by_day: Vec<(i32, usize)>,
    /// `BYMONTHDAY`, negative from the month's end.
    pub by_month_day: Vec<i32>,
    /// `BYMONTH`, 1 to 12.
    pub by_month: Vec<i64>,
    /// `WKST`: the week's first day (Monday 0); Monday unless said.
    pub week_start: usize,
}

/// A rule, or a part of one, this module doesn't work out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported(pub String);

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a repeat rule the hub doesn't work out: {}", self.0)
    }
}

const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

fn weekday_named(s: &str) -> Option<usize> {
    WEEKDAYS.iter().position(|w| w.eq_ignore_ascii_case(s))
}

fn list<T>(
    part: &str,
    value: &str,
    one: impl Fn(&str) -> Option<T>,
) -> Result<Vec<T>, Unsupported> {
    let items: Vec<&str> = value.split(',').map(str::trim).collect();
    if items.len() > MAX_LIST || items.iter().any(|i| i.is_empty()) {
        return Err(Unsupported(format!("{part}={value}")));
    }
    items
        .iter()
        .map(|i| one(i).ok_or_else(|| Unsupported(format!("{part}={value}"))))
        .collect()
}

impl Rule {
    /// Reads a rule (`FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270601T000000Z`), with or without `RRULE:` before it.
    pub fn parse(text: &str) -> Result<Rule, Unsupported> {
        let text = text.trim();
        let text = text
            .strip_prefix("RRULE:")
            .or_else(|| text.strip_prefix("rrule:"))
            .unwrap_or(text);
        if text.is_empty() || text.len() > 1024 {
            return Err(Unsupported("unreadable".into()));
        }
        let mut freq = None;
        let mut rule = Rule {
            freq: Freq::Daily,
            interval: 1,
            count: None,
            until: None,
            by_day: Vec::new(),
            by_month_day: Vec::new(),
            by_month: Vec::new(),
            week_start: 0,
        };
        let mut seen = Vec::new();
        for part in text.split(';').filter(|p| !p.trim().is_empty()) {
            let (k, v) = part
                .split_once('=')
                .ok_or_else(|| Unsupported(format!("{part:?}")))?;
            let k = k.trim().to_ascii_uppercase();
            let v = v.trim();
            if seen.contains(&k) {
                return Err(Unsupported(format!("{k} twice")));
            }
            seen.push(k.clone());
            match k.as_str() {
                "FREQ" => {
                    freq = Some(match v.to_ascii_uppercase().as_str() {
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        other => return Err(Unsupported(format!("FREQ={other}"))),
                    })
                }
                "INTERVAL" => {
                    rule.interval = v
                        .parse()
                        .ok()
                        .filter(|n| (1..=10_000).contains(n))
                        .ok_or_else(|| Unsupported(format!("INTERVAL={v}")))?
                }
                "COUNT" => {
                    rule.count = Some(
                        v.parse()
                            .ok()
                            .filter(|n| *n >= 1)
                            .ok_or_else(|| Unsupported(format!("COUNT={v}")))?,
                    )
                }
                "UNTIL" => {
                    rule.until = Some(match parse_when(v, None, None) {
                        Some(When::Date(d)) => Until::Day(d),
                        Some(When::Utc(w)) => Until::Utc(w),
                        Some(When::Floating(w)) => Until::Wall(w),
                        _ => return Err(Unsupported(format!("UNTIL={v}"))),
                    })
                }
                "BYDAY" => {
                    rule.by_day = list("BYDAY", v, |item| {
                        let split = item.len().checked_sub(2)?;
                        let (pos, day) = item.split_at(split);
                        let day = weekday_named(day)?;
                        let pos: i32 = if pos.is_empty() || pos == "+" {
                            0
                        } else {
                            pos.parse()
                                .ok()
                                .filter(|p: &i32| *p != 0 && p.abs() <= 53)?
                        };
                        Some((pos, day))
                    })?
                }
                "BYMONTHDAY" => {
                    rule.by_month_day = list("BYMONTHDAY", v, |item| {
                        item.parse().ok().filter(|d: &i32| *d != 0 && d.abs() <= 31)
                    })?
                }
                "BYMONTH" => {
                    rule.by_month = list("BYMONTH", v, |item| {
                        item.parse().ok().filter(|m| (1..=12).contains(m))
                    })?
                }
                "WKST" => {
                    rule.week_start =
                        weekday_named(v).ok_or_else(|| Unsupported(format!("WKST={v}")))?
                }
                other => return Err(Unsupported(other.to_owned())),
            }
        }
        rule.freq = freq.ok_or_else(|| Unsupported("no FREQ".into()))?;
        if rule.count.is_some() && rule.until.is_some() {
            return Err(Unsupported("COUNT and UNTIL".into()));
        }
        let positioned = rule.by_day.iter().any(|(p, _)| *p != 0);
        match rule.freq {
            Freq::Daily | Freq::Weekly if positioned => {
                return Err(Unsupported("BYDAY with a position".into()))
            }
            Freq::Weekly if !rule.by_month_day.is_empty() => {
                return Err(Unsupported("BYMONTHDAY with FREQ=WEEKLY".into()))
            }
            Freq::Monthly if rule.by_day.iter().any(|(p, _)| p.abs() > 5) => {
                return Err(Unsupported("a BYDAY position past 5 in a month".into()))
            }
            Freq::Yearly if positioned && rule.by_month.is_empty() => {
                return Err(Unsupported("BYDAY with a position in a year".into()))
            }
            Freq::Yearly if rule.by_day.iter().any(|(p, _)| p.abs() > 5) => {
                return Err(Unsupported("a BYDAY position past 5 in a month".into()))
            }
            _ => {}
        }
        Ok(rule)
    }

    /// The days of one month (`y`, `m`) the rule picks, in order: by `BYMONTHDAY` and `BYDAY` (both, where both
    /// are given), else `default_day` (the first occurrence's day of the month, if the month has it).
    fn days_of_month(&self, y: i64, m: i64, default_day: i64) -> Vec<Day> {
        let len = days_in_month(y, m);
        let Some(first) = Day::from_ymd(y, m, 1) else {
            return Vec::new();
        };
        let mut by_month_day: Vec<i64> = self
            .by_month_day
            .iter()
            .filter_map(|&d| {
                let d = i64::from(d);
                let d = if d < 0 { len + d + 1 } else { d };
                (1..=len).contains(&d).then_some(d)
            })
            .collect();
        let mut by_day: Vec<i64> = Vec::new();
        for &(pos, wd) in &self.by_day {
            let offset = (wd as i64 - first.weekday() as i64).rem_euclid(7);
            let all: Vec<i64> = (0..)
                .map(|k| 1 + offset + 7 * k)
                .take_while(|d| *d <= len)
                .collect();
            match pos {
                0 => by_day.extend(all),
                p if p > 0 => by_day.extend(all.get(p as usize - 1)),
                p => {
                    let back = (-p) as usize;
                    if back <= all.len() {
                        by_day.push(all[all.len() - back]);
                    }
                }
            }
        }
        let mut days = match (by_month_day.is_empty(), by_day.is_empty()) {
            (true, true) => {
                if default_day <= len {
                    vec![default_day]
                } else {
                    Vec::new()
                }
            }
            (false, true) => std::mem::take(&mut by_month_day),
            (true, false) => by_day,
            (false, false) => by_day
                .into_iter()
                .filter(|d| by_month_day.contains(d))
                .collect(),
        };
        days.sort_unstable();
        days.dedup();
        days.into_iter().map(|d| first.plus(d - 1)).collect()
    }

    /// Whether a day passes the rule's filters for frequencies where they only narrow (daily, weekly).
    fn passes_filters(&self, d: Day) -> bool {
        let (_, m, dom) = d.ymd();
        if !self.by_month.is_empty() && !self.by_month.contains(&m) {
            return false;
        }
        if self.freq == Freq::Daily {
            if !self.by_month_day.is_empty() {
                let len = days_in_month(d.ymd().0, m);
                if !self
                    .by_month_day
                    .iter()
                    .any(|&x| i64::from(x) == dom || len + i64::from(x) + 1 == dom)
                {
                    return false;
                }
            }
            if !self.by_day.is_empty() && !self.by_day.iter().any(|(_, w)| *w == d.weekday()) {
                return false;
            }
        }
        true
    }

    /// The days one period (the `k`th day, week, month or year from the first occurrence's) offers, in order.
    fn period(&self, first: Day, k: i64) -> Vec<Day> {
        let n = k * i64::from(self.interval);
        match self.freq {
            Freq::Daily => {
                let d = first.plus(n);
                if self.passes_filters(d) {
                    vec![d]
                } else {
                    Vec::new()
                }
            }
            Freq::Weekly => {
                let back = (first.weekday() as i64 - self.week_start as i64).rem_euclid(7);
                let week = first.plus(-back + 7 * n);
                let wanted: Vec<usize> = if self.by_day.is_empty() {
                    vec![first.weekday()]
                } else {
                    self.by_day.iter().map(|(_, w)| *w).collect()
                };
                (0..7)
                    .map(|i| week.plus(i))
                    .filter(|d| wanted.contains(&d.weekday()) && self.passes_filters(*d))
                    .collect()
            }
            Freq::Monthly => {
                let (y0, m0, d0) = first.ymd();
                let months = (y0 * 12 + (m0 - 1)) + n;
                let (y, m) = (months.div_euclid(12), months.rem_euclid(12) + 1);
                if !(0..=9999).contains(&y)
                    || (!self.by_month.is_empty() && !self.by_month.contains(&m))
                {
                    return Vec::new();
                }
                self.days_of_month(y, m, d0)
            }
            Freq::Yearly => {
                let (y0, m0, d0) = first.ymd();
                let y = y0 + n;
                if !(0..=9999).contains(&y) {
                    return Vec::new();
                }
                let months: Vec<i64> = if !self.by_month.is_empty() {
                    let mut ms = self.by_month.clone();
                    ms.sort_unstable();
                    ms.dedup();
                    ms
                } else if !self.by_month_day.is_empty() || !self.by_day.is_empty() {
                    (1..=12).collect()
                } else {
                    vec![m0]
                };
                months
                    .into_iter()
                    .flat_map(|m| self.days_of_month(y, m, d0))
                    .collect()
            }
        }
    }

    /// The most days working out one period may look at, whatever its interval: what it costs.
    fn period_cost(&self) -> u64 {
        match self.freq {
            Freq::Daily => 1,
            Freq::Weekly => 7,
            Freq::Monthly => 31,
            Freq::Yearly => 366,
        }
    }

    fn period_days(&self) -> i64 {
        i64::from(self.interval)
            * match self.freq {
                Freq::Daily => 1,
                Freq::Weekly => 7,
                Freq::Monthly => 31,
                Freq::Yearly => 366,
            }
    }

    /// The occurrences' starts on the wall from day `from` through `last` (inclusive), in order, at most
    /// `limit`. The event's own start (`first`) is always the first occurrence and counts as the first of a
    /// `COUNT` (RFC 5545), whether or not the rule would pick it. `zone` is the event's zone, for an `UNTIL` in
    /// UTC. Returns them and whether that's all of them (false when the bound on work or `limit` stopped it).
    pub fn expand(
        &self,
        first: Wall,
        zone: &TimeZone,
        from: Day,
        last: Wall,
        limit: usize,
    ) -> (Vec<Wall>, bool) {
        self.expand_within(first, zone, from, last, limit, &mut Work::unbounded())
    }

    /// As [`Rule::expand`], each period taken from `work` (a feed's work, shared by all its rules): once that's
    /// used up or the hub is stopping, it stops there, not complete, and `work` says why.
    pub fn expand_within(
        &self,
        first: Wall,
        zone: &TimeZone,
        from: Day,
        last: Wall,
        limit: usize,
        work: &mut Work<'_>,
    ) -> (Vec<Wall>, bool) {
        let mut out = Vec::new();
        let until_ms = match self.until {
            Some(Until::Utc(w)) => w.in_zone(&TimeZone::UTC),
            _ => None,
        };
        let past_until = |w: Wall| match self.until {
            None => false,
            Some(Until::Day(u)) => w.day > u,
            Some(Until::Wall(u)) => w > u,
            Some(Until::Utc(_)) => match (w.in_zone(zone), until_ms) {
                (Some(at), Some(u)) => at > u,
                _ => true,
            },
        };
        if first > last {
            return (out, true);
        }
        if first.day >= from {
            out.push(first);
        }
        let mut made: u64 = 1;
        // Without a count, the periods before the one holding `from` can't matter.
        let mut k = if self.count.is_none() {
            self.period_index_near(first.day, from)
        } else {
            0
        };
        let mut looked: i64 = 0;
        loop {
            if self.count.is_some_and(|c| made >= u64::from(c)) {
                return (out, true);
            }
            match self.period_floor(first.day, k) {
                Some(d) if d <= last.day => {}
                _ => return (out, true),
            }
            if !work.take(self.period_cost()) {
                return (out, false);
            }
            for d in self.period(first.day, k) {
                let w = Wall {
                    day: d,
                    minute: first.minute,
                };
                if w <= first {
                    continue;
                }
                if past_until(w) || w > last {
                    return (out, true);
                }
                made += 1;
                if d >= from {
                    if out.len() >= limit {
                        return (out, false);
                    }
                    out.push(w);
                }
                if self.count.is_some_and(|c| made >= u64::from(c)) {
                    return (out, true);
                }
            }
            looked += self.period_days();
            if looked > MAX_DAYS_LOOKED_AT {
                return (out, false);
            }
            k += 1;
        }
    }

    /// A period index at or just before the one holding `day`.
    fn period_index_near(&self, first: Day, day: Day) -> i64 {
        if day <= first {
            return 0;
        }
        let interval = i64::from(self.interval);
        let (y0, m0, _) = first.ymd();
        let (y1, m1, _) = day.ymd();
        let k = match self.freq {
            Freq::Daily => (day.0 - first.0) / interval,
            Freq::Weekly => (day.0 - first.0) / (7 * interval),
            Freq::Monthly => ((y1 * 12 + m1) - (y0 * 12 + m0)) / interval,
            Freq::Yearly => (y1 - y0) / interval,
        };
        (k - 1).max(0)
    }

    /// The earliest day the `k`th period could offer, if it's within the years taken.
    fn period_floor(&self, first: Day, k: i64) -> Option<Day> {
        let n = k.checked_mul(i64::from(self.interval))?;
        let (y0, m0, _) = first.ymd();
        let d = match self.freq {
            Freq::Daily => first.plus(n),
            Freq::Weekly => {
                let back = (first.weekday() as i64 - self.week_start as i64).rem_euclid(7);
                first.plus(-back + 7 * n)
            }
            Freq::Monthly => {
                let months = (y0 * 12 + (m0 - 1)) + n;
                Day::from_ymd(months.div_euclid(12), months.rem_euclid(12) + 1, 1)?
            }
            Freq::Yearly => Day::from_ymd(y0 + n, 1, 1)?,
        };
        (d.ymd().0 <= 9999).then_some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use homefellow_protocol::{EventStart, EventTime};

    fn day(s: &str) -> Day {
        Day::parse_text(s).unwrap()
    }

    fn wall(s: &str) -> Wall {
        let (d, t) = s.split_once('T').unwrap();
        let (h, m) = t.split_once(':').unwrap();
        Wall {
            day: day(d),
            minute: h.parse::<u32>().unwrap() * 60 + m.parse::<u32>().unwrap(),
        }
    }

    #[test]
    fn days_count_and_name_their_weekdays() {
        assert_eq!(Day(0).to_text(), "1970-01-01");
        assert_eq!(Day(0).weekday(), 3, "a Thursday");
        let d = day("2026-11-28");
        assert_eq!(d.to_text(), "2026-11-28");
        assert_eq!(d.weekday(), 5, "a Saturday");
        assert_eq!(d.plus(4).to_text(), "2026-12-02");
        assert!(Day::from_ymd(2027, 2, 29).is_none());
        assert!(Day::from_ymd(2028, 2, 29).is_some());
        assert!(Day::parse_text("2026-13-01").is_none());
    }

    #[test]
    fn lines_unfold_and_split_into_name_parameters_and_value() {
        let text = "BEGIN:VEVENT\r\nSUMMARY:Back to school \r\n night\r\nDESCRIPTION:Bring\r\n\t snacks\nEND:VEVENT\r\n";
        let lines = unfold(text);
        assert_eq!(
            lines,
            vec![
                "BEGIN:VEVENT",
                "SUMMARY:Back to school night",
                "DESCRIPTION:Bring snacks",
                "END:VEVENT"
            ]
        );
        let p = parse_line("DTSTART;TZID=\"America/Chicago\";X-Y=a:b:20261201T170000").unwrap();
        assert_eq!(p.name, "DTSTART");
        assert_eq!(p.param("TZID"), Some("America/Chicago"));
        assert_eq!(p.param("X-Y"), Some("a"));
        assert_eq!(p.value, "b:20261201T170000");
        let q = parse_line("attendee;cn=\"Rivera; Sam\":mailto:sam@example.org").unwrap();
        assert_eq!(q.name, "ATTENDEE");
        assert_eq!(q.param("CN"), Some("Rivera; Sam"));
        assert_eq!(q.value, "mailto:sam@example.org");
        assert!(parse_line("no colon here").is_none());
        assert!(parse_line(":value").is_none());
    }

    #[test]
    fn text_unescapes() {
        assert_eq!(
            unescape(r"Gym\, room 4\; bring\nshoes \\ water\Nand a towel"),
            "Gym, room 4; bring\nshoes \\ water\nand a towel"
        );
        assert_eq!(unescape("trailing\\"), "trailing\\");
    }

    #[test]
    fn times_read_in_every_form() {
        assert_eq!(
            parse_when("20261201", None, None),
            Some(When::Date(day("2026-12-01")))
        );
        assert_eq!(
            parse_when("20261201", Some("DATE"), Some("America/Chicago")),
            Some(When::Date(day("2026-12-01")))
        );
        assert_eq!(
            parse_when("20261201T170000Z", None, None),
            Some(When::Utc(wall("2026-12-01T17:00")))
        );
        assert_eq!(
            parse_when("20261201T170030", None, Some("America/Chicago")),
            Some(When::Zoned(
                wall("2026-12-01T17:00"),
                "America/Chicago".into()
            ))
        );
        assert_eq!(
            parse_when("20261201T170000", None, None),
            Some(When::Floating(wall("2026-12-01T17:00")))
        );
        assert_eq!(parse_when("20261201T250000", None, None), None);
        assert_eq!(parse_when("2026-12-01", None, None), None);
        assert_eq!(parse_when("20261201T1700", None, None), None);
        assert_eq!(parse_duration("PT1H30M"), Some(5400));
        assert_eq!(parse_duration("P1D"), Some(86_400));
        assert_eq!(parse_duration("P2W"), Some(14 * 86_400));
        assert_eq!(parse_duration("-PT15M"), Some(-900));
        assert_eq!(parse_duration("P1DT2H"), Some(93_600));
        assert_eq!(parse_duration("PT"), None);
        assert_eq!(parse_duration("P1H"), None);
        for invalid in ["P1DT", "P2W1D", "P1D3D", "P1T2H", "PT5M2H", "PTT1H"] {
            assert_eq!(parse_duration(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn zones_are_found_by_their_names_paths_and_windows_names() {
        assert_eq!(zone_named("America/Chicago").unwrap().0, "America/Chicago");
        assert_eq!(
            zone_named("/mozilla.org/20050126_1/America/New_York")
                .unwrap()
                .0,
            "America/New_York"
        );
        assert_eq!(
            zone_named("Pacific Standard Time").unwrap().0,
            "America/Los_Angeles"
        );
        assert_eq!(zone_named("UTC").unwrap().0, "UTC");
        assert!(zone_named("Nowhere/Special").is_none());
        let chicago = zone_named("America/Chicago").unwrap().1;
        // 5:00 pm in Chicago in December is 23:00 UTC.
        let at = wall("2026-12-01T17:00").in_zone(&chicago).unwrap();
        assert_eq!(
            homefellow_protocol::Moment::from_millis(at)
                .unwrap()
                .to_text(),
            "2026-12-01T23:00:00.000Z"
        );
        assert_eq!(Wall::at(&chicago, at), Some(wall("2026-12-01T17:00")));
    }

    const SCHOOL: &str = "BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:-//Riveras Test//EN\r\n\
X-WR-CALNAME:Lincoln Elementary\r\n\
X-WR-TIMEZONE:America/Chicago\r\n\
BEGIN:VTIMEZONE\r\n\
TZID:America/Chicago\r\n\
BEGIN:STANDARD\r\n\
DTSTART:19701101T020000\r\n\
TZOFFSETFROM:-0500\r\n\
TZOFFSETTO:-0600\r\n\
END:STANDARD\r\n\
END:VTIMEZONE\r\n\
BEGIN:VEVENT\r\n\
UID:soccer@riveras.test\r\n\
SUMMARY:Soccer practice\r\n\
DTSTART;TZID=America/Chicago:20261201T170000\r\n\
DTEND;TZID=America/Chicago:20261201T183000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270301T000000Z\r\n\
EXDATE;TZID=America/Chicago:20261208T170000,20261210T170000\r\n\
LOCATION:Field 3\\, North Park\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
DESCRIPTION:Not the event's notes\r\n\
TRIGGER:-PT30M\r\n\
END:VALARM\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:soccer@riveras.test\r\n\
RECURRENCE-ID;TZID=America/Chicago:20261203T170000\r\n\
SUMMARY:Soccer practice (indoor)\r\n\
DTSTART;TZID=America/Chicago:20261203T180000\r\n\
DTEND;TZID=America/Chicago:20261203T193000\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:break@riveras.test\r\n\
SUMMARY:Winter break\r\n\
DTSTART;VALUE=DATE:20261221\r\n\
DTEND;VALUE=DATE:20270102\r\n\
DESCRIPTION:No school.\\nBack on the 4th.\r\n\
LAST-MODIFIED:20261101T120000Z\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:assembly@riveras.test\r\n\
SUMMARY:Assembly\r\n\
STATUS:CANCELLED\r\n\
DTSTART:20261204T150000Z\r\n\
DURATION:PT1H\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
SUMMARY:No start here\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    #[test]
    fn a_school_calendar_reads_whole() {
        let cal = parse(SCHOOL).unwrap();
        assert_eq!(cal.name.as_deref(), Some("Lincoln Elementary"));
        assert_eq!(cal.zone.as_deref(), Some("America/Chicago"));
        assert_eq!(cal.events.len(), 4);
        assert_eq!(cal.skipped, 1, "the event with no start");
        let soccer = &cal.events[0];
        assert_eq!(soccer.uid.as_deref(), Some("soccer@riveras.test"));
        assert_eq!(soccer.location.as_deref(), Some("Field 3, North Park"));
        assert_eq!(
            soccer.description, None,
            "the alarm's text isn't the event's"
        );
        assert_eq!(
            soccer.rrule.as_deref(),
            Some("FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270301T000000Z")
        );
        assert_eq!(soccer.exdates.len(), 2);
        assert_eq!(
            soccer.exdates[1],
            When::Zoned(wall("2026-12-10T17:00"), "America/Chicago".into())
        );
        let moved = &cal.events[1];
        assert_eq!(
            moved.recurrence_id,
            Some(When::Zoned(
                wall("2026-12-03T17:00"),
                "America/Chicago".into()
            ))
        );
        let brk = &cal.events[2];
        assert_eq!(brk.start, Some(When::Date(day("2026-12-21"))));
        assert_eq!(brk.end, Some(When::Date(day("2027-01-02"))));
        assert_eq!(
            brk.description.as_deref(),
            Some("No school.\nBack on the 4th.")
        );
        assert_eq!(brk.last_modified, Some(When::Utc(wall("2026-11-01T12:00"))));
        let assembly = &cal.events[3];
        assert!(assembly.cancelled);
        assert_eq!(assembly.duration_secs, Some(3600));
    }

    #[test]
    fn a_text_that_isnt_a_calendar_is_refused_and_sizes_are_bounded() {
        assert_eq!(parse("hello"), Err(IcsError::NotACalendar));
        assert_eq!(parse("<html></html>"), Err(IcsError::NotACalendar));
        let big = "X".repeat(MAX_ICS_BYTES + 1);
        assert_eq!(parse(&big), Err(IcsError::TooLarge));
        // A calendar with nothing in it is a calendar.
        assert_eq!(
            parse("BEGIN:VCALENDAR\nEND:VCALENDAR\n")
                .unwrap()
                .events
                .len(),
            0
        );
    }

    fn texts(walls: &[Wall]) -> Vec<String> {
        walls.iter().map(|w| w.to_text()).collect()
    }

    #[test]
    fn rules_read_and_refuse_what_isnt_worked_out() {
        let r = Rule::parse("RRULE:FREQ=MONTHLY;INTERVAL=2;BYDAY=2TU,-1FR;COUNT=10").unwrap();
        assert_eq!(r.freq, Freq::Monthly);
        assert_eq!(r.interval, 2);
        assert_eq!(r.by_day, vec![(2, 1), (-1, 4)]);
        assert_eq!(r.count, Some(10));
        for bad in [
            "",
            "INTERVAL=2",
            "FREQ=HOURLY",
            "FREQ=DAILY;BYSETPOS=1",
            "FREQ=YEARLY;BYWEEKNO=20",
            "FREQ=WEEKLY;BYDAY=2TU",
            "FREQ=DAILY;COUNT=2;UNTIL=20270101",
            "FREQ=DAILY;FREQ=WEEKLY",
            "FREQ=MONTHLY;BYMONTHDAY=32",
            "FREQ=YEARLY;BYDAY=20MO",
            "FREQ=WEEKLY;BYDAY=XX",
        ] {
            assert!(Rule::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rules_expand_into_occurrences() {
        let utc = TimeZone::UTC;
        let far = wall("2040-01-01T00:00");
        let cases: &[(&str, &str, &[&str])] = &[
            (
                "FREQ=DAILY;COUNT=3",
                "2026-12-30T09:00",
                &["2026-12-30T09:00", "2026-12-31T09:00", "2027-01-01T09:00"],
            ),
            (
                "FREQ=DAILY;INTERVAL=10;UNTIL=20270125",
                "2027-01-01T09:00",
                &["2027-01-01T09:00", "2027-01-11T09:00", "2027-01-21T09:00"],
            ),
            (
                "FREQ=WEEKLY;BYDAY=TU,TH;COUNT=5",
                "2026-12-01T17:00",
                &[
                    "2026-12-01T17:00",
                    "2026-12-03T17:00",
                    "2026-12-08T17:00",
                    "2026-12-10T17:00",
                    "2026-12-15T17:00",
                ],
            ),
            (
                "FREQ=WEEKLY;INTERVAL=2;BYDAY=SA;COUNT=3",
                "2026-11-28T10:00",
                &["2026-11-28T10:00", "2026-12-12T10:00", "2026-12-26T10:00"],
            ),
            (
                "FREQ=MONTHLY;COUNT=4",
                "2027-01-31T08:00",
                &[
                    "2027-01-31T08:00",
                    "2027-03-31T08:00",
                    "2027-05-31T08:00",
                    "2027-07-31T08:00",
                ],
            ),
            (
                "FREQ=MONTHLY;BYDAY=2TU;COUNT=3",
                "2026-12-08T19:00",
                &["2026-12-08T19:00", "2027-01-12T19:00", "2027-02-09T19:00"],
            ),
            (
                "FREQ=MONTHLY;BYDAY=-1FR;COUNT=3",
                "2026-12-25T12:00",
                &["2026-12-25T12:00", "2027-01-29T12:00", "2027-02-26T12:00"],
            ),
            (
                "FREQ=MONTHLY;BYMONTHDAY=1,-1;COUNT=4",
                "2027-01-01T00:00",
                &[
                    "2027-01-01T00:00",
                    "2027-01-31T00:00",
                    "2027-02-01T00:00",
                    "2027-02-28T00:00",
                ],
            ),
            (
                "FREQ=YEARLY;COUNT=3",
                "2028-02-29T00:00",
                &["2028-02-29T00:00", "2032-02-29T00:00", "2036-02-29T00:00"],
            ),
            (
                "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH;COUNT=2",
                "2026-11-26T00:00",
                &["2026-11-26T00:00", "2027-11-25T00:00"],
            ),
        ];
        for (rule, first, want) in cases {
            let r = Rule::parse(rule).unwrap();
            let (got, complete) = r.expand(wall(first), &utc, Day(0), far, 100);
            assert!(complete, "{rule}");
            assert_eq!(texts(&got), want.to_vec(), "{rule}");
        }
    }

    #[test]
    fn a_rolling_stretch_stops_at_its_last_day_and_work_is_bounded() {
        let r = Rule::parse("FREQ=WEEKLY;BYDAY=MO").unwrap();
        let (got, complete) = r.expand(
            wall("2020-01-06T08:00"),
            &TimeZone::UTC,
            Day(0),
            wall("2020-02-03T08:00"),
            100,
        );
        assert!(complete);
        assert_eq!(got.len(), 5, "{:?}", texts(&got));
        // A rule that never makes anything stops looking.
        let never = Rule::parse("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30").unwrap();
        let (got, complete) = never.expand(
            wall("2026-02-01T00:00"),
            &TimeZone::UTC,
            Day(0),
            wall("2027-01-01T00:00"),
            10,
        );
        assert_eq!(
            texts(&got),
            vec!["2026-02-01T00:00"],
            "only the event's own start"
        );
        assert!(complete, "nothing to make before the last day");
        // Only what's from a day on is given, the event's own start included when it's in.
        let (got, _) = r.expand(
            wall("2020-01-06T08:00"),
            &TimeZone::UTC,
            day("2020-01-20"),
            wall("2020-02-03T08:00"),
            100,
        );
        assert_eq!(
            texts(&got),
            vec!["2020-01-20T08:00", "2020-01-27T08:00", "2020-02-03T08:00"]
        );
        // A limit stops it short and says so.
        let daily = Rule::parse("FREQ=DAILY").unwrap();
        let (got, complete) = daily.expand(
            wall("2026-01-01T00:00"),
            &TimeZone::UTC,
            Day(0),
            wall("2030-01-01T00:00"),
            7,
        );
        assert_eq!(got.len(), 7);
        assert!(!complete);
    }

    #[test]
    fn until_in_utc_is_compared_as_a_moment() {
        let chicago = zone_named("America/Chicago").unwrap().1;
        // 17:00 in Chicago is 23:00 UTC: an UNTIL at 22:00 UTC on the 3rd leaves the 3rd out.
        let r = Rule::parse("FREQ=DAILY;UNTIL=20261203T220000Z").unwrap();
        let (got, _) = r.expand(
            wall("2026-12-01T17:00"),
            &chicago,
            Day(0),
            wall("2027-01-01T00:00"),
            100,
        );
        assert_eq!(texts(&got), vec!["2026-12-01T17:00", "2026-12-02T17:00"]);
    }

    /// The core's own reading of each rule (python-dateutil's), for the occurrences starting in a stretch.
    fn core_starts(rule: &str, first: &str, zone: &str, from: &str, to: &str) -> Vec<String> {
        let tz = homefellow_core::repeats::zone(zone).unwrap();
        let start = EventStart::parse(first).unwrap();
        let time = EventTime {
            starts: Some(start),
            ends: Some(start),
            all_day: Some(matches!(start, EventStart::Day(_))),
            time_zone: Some(zone.to_owned()),
            repeats: Some(rule.to_owned()),
        };
        let (f, t) = (
            wall(from).in_zone(&tz).unwrap(),
            wall(to).in_zone(&tz).unwrap(),
        );
        let worked = homefellow_core::repeats::occurrences(&time, &tz, &[], f, t, 10_000);
        assert!(worked.problem.is_none(), "{rule}: {:?}", worked.problem);
        worked
            .occurrences
            .iter()
            .map(|o| o.original_start.to_text())
            .collect()
    }

    #[test]
    fn expansion_agrees_with_the_cores_reading_of_the_standard() {
        let rules = [
            "FREQ=DAILY;INTERVAL=3",
            "FREQ=DAILY;BYMONTH=1,3",
            "FREQ=WEEKLY;BYDAY=MO,WE,FR",
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,SU;WKST=SU",
            "FREQ=WEEKLY;INTERVAL=3",
            "FREQ=MONTHLY",
            "FREQ=MONTHLY;BYMONTHDAY=15,-1",
            "FREQ=MONTHLY;INTERVAL=2;BYDAY=1MO,-1TH",
            "FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13",
            "FREQ=MONTHLY;BYDAY=SA",
            "FREQ=YEARLY",
            "FREQ=YEARLY;BYMONTH=3,9;BYDAY=-1SU",
            "FREQ=YEARLY;BYMONTHDAY=1",
            "FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270301T000000Z",
            "FREQ=DAILY;COUNT=40",
        ];
        let firsts = [
            ("2026-01-31T17:00", "America/Chicago"),
            ("2026-03-08T02:30", "America/New_York"),
            ("2025-12-29T09:15", "Europe/London"),
        ];
        for rule in rules {
            for (first, zone) in firsts {
                let tz = homefellow_core::repeats::zone(zone).unwrap();
                let r = Rule::parse(rule).unwrap();
                let (from, to) = ("2026-02-01T00:00", "2027-06-01T00:00");
                let (all, complete) =
                    r.expand(wall(first), &tz, day("2026-01-25"), wall(to), 10_000);
                assert!(complete, "{rule} from {first}");
                let (f, t) = (
                    wall(from).in_zone(&tz).unwrap(),
                    wall(to).in_zone(&tz).unwrap(),
                );
                let mine: Vec<String> = all
                    .iter()
                    .filter(|w| {
                        let at = w.in_zone(&tz).unwrap();
                        at >= f && at < t
                    })
                    .map(|w| w.to_text())
                    .collect();
                let core = core_starts(rule, first, zone, from, to);
                assert_eq!(mine, core, "{rule} from {first} in {zone}");
            }
        }
    }
}
