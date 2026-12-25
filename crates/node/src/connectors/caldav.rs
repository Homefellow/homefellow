//! Calendar feeds (`[[calendars]]`): each read on its own interval and, when `[writes] calendars = true`, written
//! into the household as a calendar reading — the same `take_calendar_reading` a phone's own calendars go through,
//! so its events belong to the hub's calendar and are matched, moved and marked gone by the core's own rules.
//!
//! A subscribed `.ics` file (`kind = "ics"`) is fetched whole, asking only for what changed since (`If-None-Match`,
//! `If-Modified-Since`). A CalDAV calendar (`kind = "caldav"`) is asked for the events in the days read (a
//! `calendar-query` `REPORT` with a time range), and the calendar text inside each answer taken out. Either may
//! ask for a user name and password (HTTP Basic); the password lives in its own file, and credentials are never
//! sent on to another address a feed redirects to.
//!
//! The days read roll with the household's today: `past_days` back and `horizon_days` ahead. A repeating event is
//! passed on with its repeat rule (the core works out its occurrences, as it does for a phone's), with the
//! occurrences it skips and the ones that are different; the rule is worked out here only to leave out events
//! with nothing in the days read. A reading that means the same as the last one taken isn't written again, so an
//! unchanged feed makes no entries and doesn't knock on the household's door.
//!
//! Working out one reading is bounded as a whole, not only rule by rule: every event and repeat rule in it takes
//! from one budget ([`ics::Work`], [`ics::MAX_FEED_WORK`]), and a feed that needs more is refused with nothing
//! changed, so a hostile feed of tens of thousands of repeating events can't hold a core for minutes. The same
//! [`ics::Work`] carries the poller's stop flag, looked at as the text is read and its rules worked out, so stopping
//! the hub doesn't wait for a feed to be worked out (a fetch under way still finishes, within its timeout).
//!
//! A feed's address can itself be a secret (a private calendar's link), so it's never logged or shown: feeds are
//! known by their names.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use homefellow_core::calendar::{
    LINK_PREFIX, MAX_ID, MAX_OCCURRENCES_PER_EVENT, MAX_PATTERN, MAX_TEXT,
};
use homefellow_core::{CalendarReading, CoreError, Field, ReadCalendar, ReadEvent, ReadOccurrence};
use homefellow_protocol::{FullDate, Moment};
use jiff::tz::TimeZone;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::ics::{self, zone_named, Calendar, Day, Event, Rule, Stopped, Wall, When, Work};
use super::CalendarHealth;
use crate::config::{read_secret, CalendarFeedConfig, FeedKind, NodeConfig};
use crate::context::HubContext;
use crate::http::{basic_auth, client, fetch};
use crate::NodeResult;

/// How long one fetch may take.
const FETCH_TIMEOUT: Duration = Duration::from_secs(60);
/// How long the household's door may take to take one reading (the loop may be keeping in step first).
const COMMIT_TIMEOUT: Duration = Duration::from_secs(120);
/// How soon a feed is tried again after something that may pass quickly (the hub busy, not yet joined).
const RETRY_SOON: Duration = Duration::from_secs(60);
/// What every hub feed's calendar is said to come from.
pub const ACCOUNT: &str = "Home hub";
/// The most occurrences one rule is worked out to, here.
const MAX_INSTANCES: usize = 5_000;

// ----- the days read -----

/// The days one reading covers, in the household's zone.
#[derive(Debug, Clone)]
pub struct Window {
    /// The first day read.
    pub from: Day,
    /// The last day read, inclusive.
    pub to: Day,
    /// The first day's start, in milliseconds.
    pub from_ms: i64,
    /// The start of the day after the last, in milliseconds.
    pub to_ms: i64,
    /// The household's zone's name (`UTC` when it has none the database knows).
    pub zone_name: String,
    /// The household's zone.
    pub zone: TimeZone,
    /// Whether the household has a zone the database knows.
    pub zone_known: bool,
}

fn full_date(d: Day) -> Option<FullDate> {
    FullDate::parse(&d.to_text()).ok()
}

fn day_start(zone: &TimeZone, d: Day) -> Option<i64> {
    homefellow_core::repeats::day_start(zone, full_date(d)?)
}

impl Window {
    /// From `past_days` before `today` to `horizon_days` after it.
    pub fn new(
        today: Day,
        past_days: u32,
        horizon_days: u32,
        zone_name: String,
        zone: TimeZone,
        zone_known: bool,
    ) -> Option<Window> {
        let from = today.plus(-i64::from(past_days));
        let to = today.plus(i64::from(horizon_days));
        Some(Window {
            from_ms: day_start(&zone, from)?,
            to_ms: day_start(&zone, to.plus(1))?,
            from,
            to,
            zone_name,
            zone,
            zone_known,
        })
    }

    /// Whether something from `start` to `end` (milliseconds) is in the days read, any of it.
    fn overlaps(&self, start: i64, end: i64) -> bool {
        start < self.to_ms && (end > self.from_ms || (end == start && start >= self.from_ms))
    }
}

fn moment_text(ms: i64) -> Option<String> {
    Moment::from_millis(ms).ok().map(|m| m.to_text())
}

/// Text cut to `max` bytes at a character's edge; blank is none.
fn clip(s: Option<&String>, max: usize) -> Option<String> {
    let s = s?.trim();
    if s.is_empty() {
        return None;
    }
    let mut cut = s.len().min(max);
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    Some(s[..cut].to_owned())
}

fn short_hash(s: &str, len: usize) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))[..len].to_owned()
}

// ----- placing an event -----

/// How long an event lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Span {
    /// Whole days, for an all-day event.
    Days(i64),
    /// An exact length, in milliseconds.
    Ms(i64),
}

/// An event's time in the form a reading gives it.
#[derive(Debug, Clone)]
struct Placed {
    all_day: bool,
    /// Its start on the wall in `zone` (a day at midnight, all day).
    first: Wall,
    /// The zone its times on the wall are in: its own, else the household's.
    zone: TimeZone,
    /// The zone named in the reading; none for floating and all-day events.
    time_zone: Option<String>,
    starts_at: i64,
    ends_at: i64,
    span: Span,
}

impl Placed {
    fn text(&self, w: Wall) -> String {
        if self.all_day {
            w.day.to_text()
        } else {
            w.to_text()
        }
    }

    fn end_of(&self, start: Wall) -> Option<Wall> {
        match self.span {
            Span::Days(n) => Some(Wall {
                day: start.day.plus(n),
                minute: 0,
            }),
            Span::Ms(ms) => Wall::at(&self.zone, start.in_zone(&self.zone)? + ms),
        }
    }

    /// The exact moments of an occurrence starting at `w` (all-day ones by the household's midnights).
    fn moments(&self, w: Wall, household: &TimeZone) -> Option<(i64, i64)> {
        match self.span {
            Span::Days(n) => Some((
                day_start(household, w.day)?,
                day_start(household, w.day.plus(n))?,
            )),
            Span::Ms(ms) => {
                let s = w.in_zone(&self.zone)?;
                Some((s, s + ms))
            }
        }
    }

    /// Where something the calendar wrote (an `EXDATE`, a `RECURRENCE-ID`) falls, on the wall in this event's
    /// zone and form.
    fn original_of(&self, when: &When) -> Option<Wall> {
        if self.all_day {
            return Some(Wall {
                day: when.day(),
                minute: 0,
            });
        }
        Some(match when {
            When::Date(d) => Wall {
                day: *d,
                minute: self.first.minute,
            },
            When::Floating(w) => *w,
            other => Wall::at(&self.zone, other.moment(&self.zone)?)?,
        })
    }

    fn span_days(&self) -> i64 {
        match self.span {
            Span::Days(n) => n,
            Span::Ms(ms) => ms.div_euclid(86_400_000) + 1,
        }
    }
}

/// An event's time as a reading gives it. `repeats` keeps a repeating event's times in UTC in UTC, so its
/// occurrences follow UTC as the standard says; a one-off in UTC is given on the household's wall.
fn place(e: &Event, w: &Window, repeats: bool) -> Option<Placed> {
    let start = e.start.as_ref()?;
    if let When::Date(d) = start {
        let days = match (&e.end, e.duration_secs) {
            (Some(When::Date(end)), _) if *end > *d => end.0 - d.0,
            (None, Some(s)) if s >= 86_400 && s % 86_400 == 0 => s / 86_400,
            (None, None) => 1,
            _ => return None,
        };
        if days > 3_660 {
            return None;
        }
        return Some(Placed {
            all_day: true,
            first: Wall { day: *d, minute: 0 },
            zone: w.zone.clone(),
            time_zone: None,
            starts_at: day_start(&w.zone, *d)?,
            ends_at: day_start(&w.zone, d.plus(days))?,
            span: Span::Days(days),
        });
    }
    let (first, zone, time_zone) = match start {
        When::Floating(x) => (*x, w.zone.clone(), None),
        When::Zoned(x, tzid) => {
            let (name, zone) = zone_named(tzid)?;
            (*x, zone, Some(name))
        }
        When::Utc(x) if repeats => (*x, TimeZone::UTC, Some("UTC".to_owned())),
        When::Utc(x) => {
            let ms = x.in_zone(&TimeZone::UTC)?;
            if w.zone_known {
                (
                    Wall::at(&w.zone, ms)?,
                    w.zone.clone(),
                    Some(w.zone_name.clone()),
                )
            } else {
                (*x, TimeZone::UTC, None)
            }
        }
        When::Date(_) => return None,
    };
    let starts_at = first.in_zone(&zone)?;
    let length = match (&e.end, e.duration_secs) {
        (Some(When::Date(_)), _) => return None,
        (Some(end), _) => end.moment(&zone)? - starts_at,
        (None, Some(s)) => s * 1000,
        (None, None) => 0,
    };
    if !(0..=3_660 * 86_400_000).contains(&length) {
        return None;
    }
    Some(Placed {
        all_day: false,
        first,
        zone,
        time_zone,
        starts_at,
        ends_at: starts_at + length,
        span: Span::Ms(length),
    })
}

// ----- building a reading -----

/// A reading built from a feed, and what was counted on the way.
#[derive(Debug, Clone)]
pub struct Built {
    /// The reading.
    pub reading: CalendarReading,
    /// Events in it.
    pub events: usize,
    /// Events left out because their times don't read.
    pub unreadable: usize,
}

/// The calendar key a feed's readings are known by on the hub: its name, so a new address keeps the calendar.
pub fn calendar_key(name: &str) -> String {
    format!("homefellow-hub/{}", name.trim().to_lowercase())
}

/// An event's id in its calendar: its `UID`, or one made from what it says when it has none (or one too long).
fn source_id(e: &Event) -> String {
    match e.uid.as_deref() {
        Some(u) if u.len() <= MAX_ID => u.to_owned(),
        Some(u) => format!("hub-{}", short_hash(u, 32)),
        None => format!(
            "hub-{}",
            short_hash(
                &format!(
                    "{}\n{:?}",
                    e.summary.as_deref().unwrap_or_default(),
                    e.start
                ),
                24
            )
        ),
    }
}

fn when_text(w: &When) -> String {
    match w {
        When::Date(d) => d.to_text(),
        When::Floating(x) | When::Zoned(x, _) => x.to_text(),
        When::Utc(x) => format!("{}Z", x.to_text()),
    }
}

/// Whether `a` is a later version of an event than `b`: a higher `SEQUENCE`, then a later `LAST-MODIFIED`.
fn newer(a: &Event, b: &Event) -> bool {
    let lm = |e: &Event| {
        e.last_modified
            .as_ref()
            .and_then(|w| w.moment(&TimeZone::UTC))
    };
    (a.sequence, lm(a)) > (b.sequence, lm(b))
}

fn notes_of(e: &Event) -> Field<String> {
    match &e.description {
        Some(d) => Field::Set(d.clone()),
        None => Field::Clear,
    }
}

/// The reading of one feed's calendars over the days read, each event and each period of its repeat rule taken
/// from `work`: stopped (with nothing to take) once that's used up or the hub is stopping.
pub fn build_reading(
    name: &str,
    calendars: &[Calendar],
    w: &Window,
    work: &mut Work<'_>,
) -> Result<Built, Stopped> {
    let stopped = |work: &Work<'_>| work.stopped().unwrap_or(Stopped::OverBudget);
    // Each event once, by its id: the latest version of an event written twice. Occurrences that are different
    // (`RECURRENCE-ID`) go with their event.
    let mut masters: BTreeMap<String, &Event> = BTreeMap::new();
    let mut overrides: BTreeMap<String, Vec<&Event>> = BTreeMap::new();
    for e in calendars.iter().flat_map(|c| c.events.iter()) {
        if !work.take(1) {
            return Err(stopped(work));
        }
        let id = source_id(e);
        if e.recurrence_id.is_some() {
            overrides.entry(id).or_default().push(e);
        } else {
            match masters.get(&id) {
                Some(have) if !newer(e, have) => {}
                _ => {
                    masters.insert(id, e);
                }
            }
        }
    }
    let mut unreadable = calendars.iter().map(|c| c.skipped).sum::<usize>();
    let mut events = Vec::new();
    for (id, e) in &masters {
        let own = overrides.remove(id).unwrap_or_default();
        let read = read_event(id, e, &own, w, work);
        if work.stopped().is_some() {
            return Err(stopped(work));
        }
        match read {
            Some(Some(ev)) => events.push(ev),
            Some(None) => {}
            None => unreadable += 1,
        }
    }
    // A different occurrence whose event isn't there stands on its own.
    for (id, list) in overrides {
        for o in list {
            let sid = format!(
                "{id}/{}",
                o.recurrence_id.as_ref().map(when_text).unwrap_or_default()
            );
            let sid = if sid.len() > MAX_ID {
                format!("hub-{}", short_hash(&sid, 32))
            } else {
                sid
            };
            let mut alone = o.clone();
            alone.rrule = None;
            alone.exdates.clear();
            if !work.take(1) {
                return Err(stopped(work));
            }
            match read_event(&sid, &alone, &[], w, work) {
                Some(Some(ev)) => events.push(ev),
                Some(None) => {}
                None => unreadable += 1,
            }
        }
    }
    events.sort_by(|a, b| a.source_id.cmp(&b.source_id));
    let count = events.len();
    let reading = CalendarReading {
        calendar: ReadCalendar {
            key: calendar_key(name),
            id: None,
            name: name.trim().to_owned(),
            colour: None,
            account: Some(ACCOUNT.to_owned()),
            confirmed_new: false,
        },
        from: w.from.to_text(),
        to: w.to.to_text(),
        permission: true,
        finished: unreadable == 0,
        from_at: moment_text(w.from_ms).unwrap_or_default(),
        to_at: moment_text(w.to_ms).unwrap_or_default(),
        part: None,
        events,
    };
    Ok(Built {
        reading,
        events: count,
        unreadable,
    })
}

/// One event as a reading gives it: `Some(None)` when it has nothing in the days
/// read, `None` when its times don't read. Its rule is worked out within `work`; once that has stopped, what this
/// gives isn't to be taken.
fn read_event(
    id: &str,
    e: &Event,
    own: &[&Event],
    w: &Window,
    work: &mut Work<'_>,
) -> Option<Option<ReadEvent>> {
    let rule_text = e.rrule.as_deref().map(|r| {
        r.trim()
            .strip_prefix("RRULE:")
            .unwrap_or(r.trim())
            .to_owned()
    });
    if rule_text
        .as_ref()
        .is_some_and(|r| r.is_empty() || r.len() > MAX_PATTERN)
    {
        return None;
    }
    if rule_text.is_none() && (!own.is_empty() || !e.exdates.is_empty()) {
        return None;
    }
    let p = place(e, w, rule_text.is_some())?;
    let mut occurrences = Vec::new();
    match &rule_text {
        None => {
            if !w.overlaps(p.starts_at, p.ends_at) {
                return Some(None);
            }
        }
        Some(text) => {
            let skipped: BTreeSet<Wall> = e
                .exdates
                .iter()
                .map(|x| p.original_of(x))
                .collect::<Option<_>>()?;
            let changed: Vec<(Wall, &Event)> = own
                .iter()
                .map(|o| Some((p.original_of(o.recurrence_id.as_ref()?)?, *o)))
                .collect::<Option<_>>()?;
            let cancelled: BTreeSet<Wall> = changed
                .iter()
                .filter(|(_, o)| o.cancelled)
                .map(|(at, _)| *at)
                .collect();
            let in_days = |at: Wall| {
                p.moments(at, &w.zone)
                    .is_some_and(|(s, end)| w.overlaps(s, end))
            };
            let moved_in = changed.iter().any(|(_, o)| {
                !o.cancelled
                    && moved_time(&p, o, w).is_some_and(|(s, end)| {
                        p.moments(s, &w.zone)
                            .zip(p.moments(end, &w.zone))
                            .is_some_and(|((a, _), (b, _))| w.overlaps(a, b.max(a)))
                    })
            });
            let keep = match Rule::parse(text) {
                Ok(rule) => {
                    let from = w.from.plus(-(p.span_days() + 2));
                    let last = Wall {
                        day: w.to.plus(2),
                        minute: 1439,
                    };
                    let (starts, complete) =
                        rule.expand_within(p.first, &p.zone, from, last, MAX_INSTANCES, work);
                    let any = starts
                        .iter()
                        .any(|s| in_days(*s) && !skipped.contains(s) && !cancelled.contains(s));
                    if !complete {
                        return None;
                    }
                    any || moved_in
                }
                // A rule worked out only by the core: kept unless it starts after the days read.
                Err(_) => {
                    homefellow_core::repeats::Pattern::parse(text).ok()?;
                    p.starts_at < w.to_ms || moved_in
                }
            };
            if !keep {
                return Some(None);
            }
            let mut listed: BTreeMap<String, ReadOccurrence> = BTreeMap::new();
            for at in skipped.iter().filter(|at| in_days(**at)) {
                listed.insert(p.text(*at), skipped_occurrence(p.text(*at)));
            }
            for (at, o) in &changed {
                let moved = if o.cancelled {
                    None
                } else {
                    Some(moved_time(&p, o, w)?)
                };
                let new_in = moved.is_some_and(|(s, end)| {
                    p.moments(s, &w.zone)
                        .zip(p.moments(end, &w.zone))
                        .is_some_and(|((a, _), (b, _))| w.overlaps(a, b.max(a)))
                });
                if !in_days(*at) && !new_in {
                    continue;
                }
                let original = p.text(*at);
                if o.cancelled {
                    listed.insert(original.clone(), skipped_occurrence(original));
                    continue;
                }
                let (starts, ends) = match moved {
                    Some((s, end)) if Some((s, end)) != p.end_of(*at).map(|n| (*at, n)) => {
                        (Some(p.text(s)), Some(p.text(end.max(s))))
                    }
                    _ => (None, None),
                };
                let title = clip(o.summary.as_ref(), MAX_TEXT)
                    .filter(|t| Some(t) != clip(e.summary.as_ref(), MAX_TEXT).as_ref());
                let place_text = clip(o.location.as_ref(), MAX_TEXT)
                    .filter(|t| Some(t) != clip(e.location.as_ref(), MAX_TEXT).as_ref());
                let notes = if o.description == e.description {
                    Field::Keep
                } else {
                    notes_of(o)
                };
                if starts.is_none() && title.is_none() && place_text.is_none() && notes.is_keep() {
                    listed.remove(&original);
                    continue;
                }
                listed.insert(
                    original.clone(),
                    ReadOccurrence {
                        original_start: original,
                        skipped: false,
                        starts,
                        ends,
                        title,
                        place: place_text,
                        notes,
                    },
                );
            }
            if listed.len() > MAX_OCCURRENCES_PER_EVENT {
                return None;
            }
            occurrences = listed.into_values().collect();
        }
    }
    let changed_at = e
        .last_modified
        .as_ref()
        .and_then(|m| m.moment(&TimeZone::UTC))
        .and_then(moment_text);
    let link = e
        .url
        .as_deref()
        .filter(|u| u.starts_with(LINK_PREFIX) && u.len() <= MAX_ID)
        .map(str::to_owned);
    let ends = p.end_of(p.first)?;
    Some(Some(ReadEvent {
        source_id: id.to_owned(),
        link,
        title: clip(e.summary.as_ref(), MAX_TEXT),
        starts: p.text(p.first),
        ends: p.text(ends.max(p.first)),
        starts_at: moment_text(p.starts_at)?,
        ends_at: moment_text(p.ends_at.max(p.starts_at))?,
        all_day: p.all_day,
        time_zone: p.time_zone.clone(),
        repeats: rule_text,
        place: clip(e.location.as_ref(), MAX_TEXT),
        notes: notes_of(e),
        cancelled: e.cancelled,
        changed_at,
        occurrences,
        occurrence_starts: None,
    }))
}

fn skipped_occurrence(original_start: String) -> ReadOccurrence {
    ReadOccurrence {
        original_start,
        skipped: true,
        starts: None,
        ends: None,
        title: None,
        place: None,
        notes: Field::Keep,
    }
}

/// Where a different occurrence now is, on the wall in its event's zone and form: its start and end.
fn moved_time(p: &Placed, o: &Event, w: &Window) -> Option<(Wall, Wall)> {
    let start = o.start.as_ref()?;
    if p.all_day {
        let s = Wall {
            day: start.day(),
            minute: 0,
        };
        let end = match (&o.end, o.duration_secs) {
            (Some(When::Date(e)), _) if *e > s.day => Wall { day: *e, minute: 0 },
            (_, Some(secs)) if secs >= 86_400 => Wall {
                day: s.day.plus(secs / 86_400),
                minute: 0,
            },
            _ => p.end_of(s)?,
        };
        return Some((s, end));
    }
    let at = match start {
        When::Date(d) => Wall { day: *d, minute: 0 }.in_zone(&p.zone)?,
        When::Floating(x) => x.in_zone(&p.zone)?,
        other => other.moment(&w.zone)?,
    };
    let length = match (&o.end, o.duration_secs) {
        (Some(end), _) => end.moment(&p.zone)? - at,
        (None, Some(secs)) => secs * 1000,
        (None, None) => match p.span {
            Span::Ms(ms) => ms,
            Span::Days(n) => n * 86_400_000,
        },
    }
    .max(0);
    Some((Wall::at(&p.zone, at)?, Wall::at(&p.zone, at + length)?))
}

// ----- fetching -----

/// What a fetch found.
enum Got {
    /// The feed's text.
    Fresh(Vec<u8>),
    /// The same as last time (`304`).
    Unchanged,
}

fn status_error(status: u16, with_password: bool) -> String {
    match status {
        401 | 403 if with_password => format!(
            "the feed refused the user name and password (HTTP {status}); check username and password_file"
        ),
        401 | 403 => format!(
            "the feed needs a user name and password (HTTP {status}); set username and password_file"
        ),
        404 | 410 => format!("the feed isn't there (HTTP {status}); check its url in node.toml"),
        300..=399 => format!(
            "the feed moved (HTTP {status}); put its new address in node.toml (a feed with a password isn't \
             followed elsewhere)"
        ),
        500..=599 => format!("the feed's site had a problem (HTTP {status}); it's tried again later"),
        _ => format!("the feed answered HTTP {status}"),
    }
}

/// An error said without the feed's address, which may be a secret.
fn scrub(message: String, url: &str) -> String {
    let mut m = message.replace(url, "the feed's address");
    if let Some(i) = url.find("://").map(|i| i + 3) {
        if let Some(j) = url[i..].find('/') {
            let path = &url[i + j..];
            if path.len() > 1 {
                m = m.replace(path, "/…");
            }
        }
    }
    m
}

/// A CalDAV `calendar-query` for the events touching the days read.
pub fn calendar_query(from_ms: i64, to_ms: i64) -> String {
    let utc = |ms: i64| {
        Wall::at(&TimeZone::UTC, ms)
            .map(|w| {
                let (y, m, d) = w.day.ymd();
                format!(
                    "{y:04}{m:02}{d:02}T{:02}{:02}00Z",
                    w.minute / 60,
                    w.minute % 60
                )
            })
            .unwrap_or_default()
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <C:calendar-query xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\">\n\
         <D:prop><D:getetag/><C:calendar-data/></D:prop>\n\
         <C:filter><C:comp-filter name=\"VCALENDAR\"><C:comp-filter name=\"VEVENT\">\n\
         <C:time-range start=\"{}\" end=\"{}\"/>\n\
         </C:comp-filter></C:comp-filter></C:filter>\n\
         </C:calendar-query>\n",
        utc(from_ms),
        utc(to_ms)
    )
}

mod pass;
mod report;

// ----- the poller -----

#[derive(Default)]
struct Flags {
    stop: bool,
    /// Asks to read every feed: a number that goes up with each ask (1 is the read at start).
    asked: u64,
}

struct Shared {
    flags: Mutex<Flags>,
    wake: Condvar,
    /// The last ask every feed has been read for.
    done: AtomicU64,
    /// Set with `flags.stop`, for a feed being read and worked out now to see without the lock.
    stopping: Arc<AtomicBool>,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Flags> {
        self.flags.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// One feed and what the poller remembers of it.
struct Feed {
    cfg: CalendarFeedConfig,
    password: Option<Zeroizing<String>>,
    writes: bool,
    next: Instant,
    etag: Option<String>,
    last_modified: Option<String>,
    /// The last `.ics` text fetched, for a `304`.
    body: Option<Vec<u8>>,
    /// The last reading built.
    seen: Option<[u8; 32]>,
    /// The last reading the household took.
    taken: Option<[u8; 32]>,
    /// The last error said in the log.
    said: Option<String>,
}

/// Why a read didn't go, and so when it's tried again.
enum Failed {
    /// At the feed's next interval.
    Later(String),
    /// Soon.
    Soon(String),
}

fn incomplete() -> Failed {
    Failed::Later("The calendar did not read completely. Nothing was changed.".into())
}

impl Feed {
    fn auth(&self) -> Option<String> {
        let user = self.cfg.username.as_deref().filter(|u| !u.is_empty())?;
        Some(basic_auth(
            user,
            self.password.as_ref().map_or("", |p| p.as_str()),
        ))
    }

    fn fetch_ics(&mut self) -> Result<Got, Failed> {
        let auth = self.auth();
        let agent = client(FETCH_TIMEOUT, auth.is_none());
        let mut headers = vec![("Accept", "text/calendar, */*;q=0.5".to_owned())];
        if self.body.is_some() {
            if let Some(e) = &self.etag {
                headers.push(("If-None-Match", e.clone()));
            }
            if let Some(m) = &self.last_modified {
                headers.push(("If-Modified-Since", m.clone()));
            }
        }
        if let Some(a) = auth.clone() {
            headers.push(("Authorization", a));
        }
        let got = fetch(
            &agent,
            "GET",
            &self.cfg.url,
            &headers,
            None,
            ics::MAX_ICS_BYTES as u64,
        )
        .map_err(|e| Failed::Later(scrub(e, &self.cfg.url)))?;
        match got.status {
            _ if got.header("content-range").is_some() => Err(incomplete()),
            304 if self.body.is_some() => Ok(Got::Unchanged),
            200 => {
                self.etag = got.header("etag").map(str::to_owned);
                self.last_modified = got.header("last-modified").map(str::to_owned);
                Ok(Got::Fresh(got.body))
            }
            s => Err(Failed::Later(status_error(s, auth.is_some()))),
        }
    }

    fn fetch_caldav(&self, w: &Window) -> Result<Vec<u8>, Failed> {
        let auth = self.auth();
        let agent = client(FETCH_TIMEOUT, auth.is_none());
        let mut headers = vec![
            ("Depth", "1".to_owned()),
            ("Content-Type", "application/xml; charset=utf-8".to_owned()),
            ("Accept", "application/xml, text/xml".to_owned()),
        ];
        if let Some(a) = auth.clone() {
            headers.push(("Authorization", a));
        }
        let got = fetch(
            &agent,
            "REPORT",
            &self.cfg.url,
            &headers,
            Some(calendar_query(w.from_ms, w.to_ms).into_bytes()),
            ics::MAX_ICS_BYTES as u64,
        )
        .map_err(|e| Failed::Later(scrub(e, &self.cfg.url)))?;
        match got.status {
            _ if got.header("content-range").is_some() => Err(incomplete()),
            207 | 200 => Ok(got.body),
            s => Err(Failed::Later(status_error(s, auth.is_some()))),
        }
    }

    /// The feed's calendars as read now, their text read within `work`.
    fn read(&mut self, w: &Window, work: &mut Work<'_>) -> Result<Vec<Calendar>, Failed> {
        match self.cfg.kind {
            FeedKind::Ics => {
                let body = match self.fetch_ics()? {
                    Got::Fresh(b) => {
                        self.body = Some(b);
                        self.body.as_deref().unwrap_or_default()
                    }
                    Got::Unchanged => self.body.as_deref().unwrap_or_default(),
                };
                let text = std::str::from_utf8(body).map_err(|_| incomplete())?;
                match ics::parse_within(text, work) {
                    Ok(c) => Ok(vec![c]),
                    // Kept: the text was fine, only reading it was cut short.
                    Err(e @ ics::IcsError::Stopped(_)) => Err(Failed::Soon(e.to_string())),
                    Err(e) => {
                        // Not kept: the next fetch asks for it whole again.
                        self.body = None;
                        self.etag = None;
                        self.last_modified = None;
                        Err(Failed::Later(e.to_string()))
                    }
                }
            }
            FeedKind::Caldav => {
                let xml = self.fetch_caldav(w)?;
                let xml = std::str::from_utf8(&xml).map_err(|_| incomplete())?;
                let blobs = report::calendar_data(xml, work).ok_or_else(|| {
                    if work.stopped() == Some(Stopped::ShuttingDown) {
                        Failed::Soon(Stopped::ShuttingDown.to_string())
                    } else {
                        incomplete()
                    }
                })?;
                let mut out = Vec::with_capacity(blobs.len());
                let mut total = 0;
                for b in &blobs {
                    let c = ics::parse_within(b, work).map_err(|e| Failed::Later(e.to_string()))?;
                    // A calendar-query asks for VEVENT resources. A
                    // missing event is not a successful empty report.
                    total += c.events.len();
                    if c.events.is_empty() || c.skipped != 0 || total > ics::MAX_PARSED_EVENTS {
                        return Err(incomplete());
                    }
                    out.push(c);
                }
                Ok(out)
            }
        }
    }
}

fn update(ctx: &HubContext, name: &str, f: impl FnOnce(&mut CalendarHealth)) {
    ctx.health().update(|h| {
        if let Some(c) = h.connectors.calendars.iter_mut().find(|c| c.name == name) {
            f(c);
        }
    });
}

fn window_for(ctx: &HubContext, cfg: &CalendarFeedConfig) -> Result<Window, Failed> {
    let (name, zone, known) = ctx.zone().map_err(|e| Failed::Soon(e.to_string()))?;
    let today = crate::context::day_in(&zone, ctx.now());
    let today = Day::parse_text(&today.to_text())
        .ok_or_else(|| Failed::Soon("today isn't a day the hub reads".into()))?;
    Window::new(today, cfg.past_days, cfg.horizon_days, name, zone, known).ok_or_else(|| {
        Failed::Soon("the days to read don't work out in the household's zone".into())
    })
}

/// What the household's door said about a reading it didn't take.
fn refusal(name: &str, e: CoreError) -> String {
    match e {
        CoreError::LooksLikeCalendar { .. } => format!(
            "a calendar called {name:?} is already in the household from another device; give this feed \
             another name in node.toml"
        ),
        CoreError::BadReading(_) => "the household didn't take the complete calendar reading".into(),
        e => e.to_string(),
    }
}

/// Reads one feed and, if the hub writes calendars and the reading means something new, writes it. Reading and
/// working it out stop as soon as `stop` is set.
fn poll(ctx: &HubContext, feed: &mut Feed, stop: &Arc<AtomicBool>) -> Result<(), Failed> {
    let name = feed.cfg.name.trim().to_owned();
    let now = ctx.now().to_text();
    update(ctx, &name, |c| c.last_read_at = Some(now.clone()));
    match ctx.household_id() {
        Ok(Some(_)) => {}
        Ok(None) => return Err(Failed::Soon("waiting to join a household".into())),
        Err(e) => return Err(Failed::Soon(e.to_string())),
    }
    let w = window_for(ctx, &feed.cfg)?;
    let mut work = Work::new(ics::MAX_FEED_WORK, Some(stop));
    let calendars = feed.read(&w, &mut work)?;
    if calendars.iter().any(|c| c.skipped > 0) {
        return Err(incomplete());
    }
    let built = match build_reading(&name, &calendars, &w, &mut work) {
        Ok(b) => b,
        Err(Stopped::OverBudget) => return Err(Failed::Later(Stopped::OverBudget.to_string())),
        Err(Stopped::ShuttingDown) => return Err(Failed::Soon(Stopped::ShuttingDown.to_string())),
    };
    let pass = pass::Pass::prepare(built).ok_or_else(incomplete)?;
    let hash = pass.hash;
    let changed = feed.seen != Some(hash);
    feed.seen = Some(hash);
    update(ctx, &name, |c| {
        c.events = pass.events as u64;
        c.last_ok_at = Some(now.clone());
        c.last_error = None;
        if changed {
            c.last_changed_at = Some(now.clone());
        }
    });
    if !feed.writes {
        return Ok(());
    }
    // The hub writes calendars only once a grown-up has let it; a hub the household doesn't know as its home hub
    // (a grown-up said it isn't one) writes none, failing closed.
    let waiting = match ctx.household_writes() {
        Ok(w) => !w.is_some_and(|w| w.calendars),
        Err(e) => return Err(Failed::Soon(e.to_string())),
    };
    update(ctx, &name, |c| c.waiting_for_grown_up = waiting);
    if waiting {
        feed.taken = None;
        return Ok(());
    }
    if feed.taken == Some(hash) {
        return Ok(());
    }
    let stop = Arc::clone(stop);
    let outcome = ctx
        .on_device(COMMIT_TIMEOUT, move |d| {
            pass.commit(d.store_mut(), || stop.load(Ordering::Acquire))
        })
        .map_err(|e| Failed::Soon(e.to_string()))?;
    let taken = match outcome {
        Ok(entries) => entries,
        Err(pass::Refused::Disabled) => {
            feed.taken = None;
            update(ctx, &name, |c| c.waiting_for_grown_up = true);
            return Ok(());
        }
        Err(pass::Refused::Stopped) => return Err(Failed::Soon(Stopped::ShuttingDown.to_string())),
        Err(pass::Refused::Core(e)) => return Err(Failed::Later(refusal(&name, e))),
    };
    feed.taken = Some(hash);
    update(ctx, &name, |c| {
        c.entries += taken as u64;
        if taken > 0 {
            c.last_written_at = Some(now.clone());
        }
    });
    Ok(())
}

/// The calendar feeds, read on their own thread.
pub struct CalendarFeeds {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for CalendarFeeds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalendarFeeds").finish_non_exhaustive()
    }
}

impl CalendarFeeds {
    /// Starts reading every `[[calendars]]` feed: each at once, then on its own interval. A password file that
    /// can't be read stops the hub from starting, saying which.
    pub fn start(cfg: &NodeConfig, ctx: Arc<HubContext>) -> NodeResult<CalendarFeeds> {
        let mut feeds = Vec::with_capacity(cfg.calendars.len());
        for f in &cfg.calendars {
            let password = match &f.password_file {
                Some(p) => Some(read_secret(
                    p,
                    &format!("calendar {:?} password_file", f.name.trim()),
                )?),
                None => None,
            };
            feeds.push(Feed {
                cfg: f.clone(),
                password,
                writes: cfg.writes.calendars,
                next: Instant::now(),
                etag: None,
                last_modified: None,
                body: None,
                seen: None,
                taken: None,
                said: None,
            });
        }
        ctx.health().update(|h| {
            h.connectors.calendars = feeds
                .iter()
                .map(|f| CalendarHealth {
                    name: f.cfg.name.trim().to_owned(),
                    kind: match f.cfg.kind {
                        FeedKind::Ics => "ics",
                        FeedKind::Caldav => "caldav",
                    }
                    .to_owned(),
                    writes: f.writes,
                    ..CalendarHealth::default()
                })
                .collect();
        });
        let shared = Arc::new(Shared {
            flags: Mutex::new(Flags {
                stop: false,
                asked: 1,
            }),
            wake: Condvar::new(),
            done: AtomicU64::new(0),
            stopping: Arc::new(AtomicBool::new(false)),
        });
        let thread = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("calendar feeds".into())
                .spawn(move || run(&ctx, &shared, feeds))
                .map_err(|e| crate::NodeError::io("starting the calendar feeds", e))?
        };
        Ok(CalendarFeeds {
            shared,
            thread: Some(thread),
        })
    }

    /// Asks for every feed to be read at once. Returns the ask's number: [`CalendarFeeds::read_through`]
    /// reaches it once every feed has been read for it.
    pub fn refresh_now(&self) -> u64 {
        let mut f = self.shared.lock();
        f.asked += 1;
        let n = f.asked;
        drop(f);
        self.shared.wake.notify_all();
        n
    }

    /// The last ask every feed has been read for (1: the read at start).
    pub fn read_through(&self) -> u64 {
        self.shared.done.load(Ordering::SeqCst)
    }

    /// Stops reading: a feed being read now stops as soon as it's fetched.
    pub fn stop(mut self) {
        self.shut_down();
    }

    fn shut_down(&mut self) {
        let Some(t) = self.thread.take() else { return };
        self.shared.stopping.store(true, Ordering::SeqCst);
        self.shared.lock().stop = true;
        self.shared.wake.notify_all();
        let _ = t.join();
    }
}

impl Drop for CalendarFeeds {
    fn drop(&mut self) {
        self.shut_down();
    }
}

fn run(ctx: &HubContext, shared: &Shared, mut feeds: Vec<Feed>) {
    let mut served = 0;
    loop {
        let asked = {
            let f = shared.lock();
            if f.stop {
                return;
            }
            f.asked
        };
        let all = asked > served;
        for feed in &mut feeds {
            if shared.lock().stop {
                return;
            }
            if !all && Instant::now() < feed.next {
                continue;
            }
            let interval = Duration::from_secs(feed.cfg.interval_secs.max(60));
            let name = feed.cfg.name.trim().to_owned();
            let polled = poll(ctx, feed, &shared.stopping);
            if shared.stopping.load(Ordering::SeqCst) {
                return;
            }
            let (wait, error) = match polled {
                Ok(()) => (interval, None),
                Err(Failed::Later(e)) => (interval, Some(e)),
                Err(Failed::Soon(e)) => (interval.min(RETRY_SOON), Some(e)),
            };
            feed.next = Instant::now() + wait;
            match &error {
                Some(e) => {
                    update(ctx, &name, |c| c.last_error = Some(e.clone()));
                    if feed.said.as_ref() != Some(e) {
                        log_line!("warn", "calendar {name:?}: {e}");
                    }
                }
                None if feed.said.is_some() => {
                    log_line!("info", "calendar {name:?}: reading again");
                }
                None => {}
            }
            feed.said = error;
        }
        if all {
            served = asked;
            shared.done.store(asked, Ordering::SeqCst);
        }
        let next = feeds
            .iter()
            .map(|f| f.next)
            .min()
            .unwrap_or_else(|| Instant::now() + Duration::from_secs(3600));
        let mut f = shared.lock();
        while !f.stop && f.asked <= served {
            let now = Instant::now();
            if now >= next {
                break;
            }
            f = shared
                .wake
                .wait_timeout(f, next - now)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(today: &str, zone: &str) -> Window {
        let tz = homefellow_core::repeats::zone(zone).unwrap();
        Window::new(
            Day::parse_text(today).unwrap(),
            7,
            90,
            zone.to_owned(),
            tz,
            true,
        )
        .unwrap()
    }

    const FEED: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n\
BEGIN:VEVENT\r\nUID:soccer\r\nSUMMARY:Soccer practice\r\n\
DTSTART;TZID=America/Chicago:20261201T170000\r\nDTEND;TZID=America/Chicago:20261201T183000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=TU,TH\r\nEXDATE;TZID=America/Chicago:20261208T170000\r\n\
EXDATE;TZID=America/Chicago:20200107T170000\r\nLOCATION:Field 3\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:soccer\r\nRECURRENCE-ID;TZID=America/Chicago:20261203T170000\r\n\
SUMMARY:Soccer practice (indoor)\r\nDTSTART;TZID=America/Chicago:20261203T180000\r\n\
DTEND;TZID=America/Chicago:20261203T193000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:soccer\r\nRECURRENCE-ID;TZID=America/Chicago:20261215T170000\r\n\
STATUS:CANCELLED\r\nDTSTART;TZID=America/Chicago:20261215T170000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:break\r\nSUMMARY:Winter break\r\nDTSTART;VALUE=DATE:20261221\r\n\
DTEND;VALUE=DATE:20270104\r\nDESCRIPTION:No school\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:old\r\nSUMMARY:Last spring's fair\r\nDTSTART:20260401T150000Z\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:ended\r\nSUMMARY:Old club\r\nDTSTART:20250101T150000Z\r\n\
RRULE:FREQ=WEEKLY;COUNT=3\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:pta\r\nSUMMARY:PTA meeting\r\nDTSTART:20261202T013000Z\r\nDURATION:PT1H\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:bake\r\nSUMMARY:Bake sale\r\nDTSTART:20261205T100000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:odd\r\nSUMMARY:Odd rule\r\nDTSTART;TZID=America/Chicago:20261130T080000\r\n\
RRULE:FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO,TU,WE,TH,FR\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

    /// A feed of `n` events, each saying it repeats on every day of every year since the year 1000, with a count
    /// it never reaches: as much working out as one rule may take, `n` times over.
    fn hostile(n: usize) -> String {
        let mut text = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n");
        for i in 0..n {
            text.push_str(&format!(
                "BEGIN:VEVENT\r\nUID:spin-{i}@hostile.test\r\nSUMMARY:Spin {i}\r\n\
                 DTSTART:10000101T000000Z\r\nDTEND:10000101T010000Z\r\n\
                 RRULE:FREQ=YEARLY;BYMONTH=1,2,3,4,5,6,7,8,9,10,11,12;BYDAY=MO,TU,WE,TH,FR,SA,SU;\
                 COUNT=4000000000\r\nEND:VEVENT\r\n"
            ));
        }
        text.push_str("END:VCALENDAR\r\n");
        text
    }

    /// The work a reading took, with no budget to stop it.
    fn work_for(calendars: &[Calendar], w: &Window) -> u64 {
        let mut work = Work::unbounded();
        build_reading("Feed", calendars, w, &mut work).unwrap();
        u64::MAX - work.left()
    }

    #[test]
    fn a_hostile_feed_is_refused_within_one_feeds_work_and_changes_nothing() {
        let w = window("2026-11-28", "America/Chicago");
        let text = hostile(20_000);
        assert!(text.len() < ics::MAX_ICS_BYTES);
        let cal = ics::parse(&text).unwrap();
        assert_eq!(cal.events.len(), 20_000);
        // Rule by rule, each is within its own bound; all of them together would be far past a feed's.
        let one = work_for(&[ics::parse(&hostile(1)).unwrap()], &w);
        assert!(one > 100_000, "each rule looks as far as one may: {one}");
        assert!(
            one * 20_000 > 100 * ics::MAX_FEED_WORK,
            "a hundred times a feed's work, unbounded"
        );
        let started = Instant::now();
        let mut work = Work::new(ics::MAX_FEED_WORK, None);
        let got = build_reading("Hostile", &[cal], &w, &mut work);
        let took = started.elapsed();
        assert!(
            matches!(got, Err(Stopped::OverBudget)),
            "refused, nothing to take"
        );
        assert_eq!(work.stopped(), Some(Stopped::OverBudget));
        assert_eq!(
            work.left(),
            0,
            "it went as far as one feed may, and no further"
        );
        assert!(took < Duration::from_secs(60), "bounded: {took:?}");
        assert!(Stopped::OverBudget
            .to_string()
            .contains("nothing was changed"));
    }

    #[test]
    fn a_feed_being_worked_out_stops_as_soon_as_the_hub_does() {
        let w = window("2026-11-28", "America/Chicago");
        let cal = ics::parse(&hostile(2_000)).unwrap();
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            // No budget at all: only the stop flag ends it.
            let reading = s.spawn(|| {
                let mut work = Work::new(u64::MAX, Some(&stop));
                let got = build_reading("Hostile", std::slice::from_ref(&cal), &w, &mut work);
                (matches!(got, Err(Stopped::ShuttingDown)), work.stopped())
            });
            std::thread::sleep(Duration::from_millis(150));
            assert!(!reading.is_finished(), "still working it out");
            let asked = Instant::now();
            stop.store(true, Ordering::SeqCst);
            let (stopped, why) = reading.join().unwrap();
            assert!(stopped);
            assert_eq!(why, Some(Stopped::ShuttingDown));
            assert!(
                asked.elapsed() < Duration::from_secs(1),
                "{:?}",
                asked.elapsed()
            );
        });
        // Its text too: a stop already asked for reads nothing.
        let mut work = Work::new(u64::MAX, Some(&stop));
        assert_eq!(
            ics::parse_within(&hostile(10), &mut work).unwrap_err(),
            ics::IcsError::Stopped(Stopped::ShuttingDown)
        );
    }

    #[test]
    fn a_big_everyday_feed_takes_a_small_part_of_a_feeds_work() {
        let w = window("2026-11-28", "America/Chicago");
        let mut text = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n");
        for i in 0..3_000 {
            let rule = match i % 3 {
                0 => "FREQ=WEEKLY;BYDAY=MO,WE",
                1 => "FREQ=WEEKLY;COUNT=520",
                _ => "FREQ=MONTHLY;BYDAY=2TU",
            };
            text.push_str(&format!(
                "BEGIN:VEVENT\r\nUID:club-{i}@riveras.test\r\nSUMMARY:Club {i}\r\n\
                 DTSTART;TZID=America/Chicago:20200106T170000\r\nDURATION:PT1H\r\nRRULE:{rule}\r\n\
                 END:VEVENT\r\n"
            ));
        }
        text.push_str("END:VCALENDAR\r\n");
        let cal = ics::parse(&text).unwrap();
        let used = work_for(std::slice::from_ref(&cal), &w);
        assert!(used < ics::MAX_FEED_WORK / 4, "{used}");
        let mut work = Work::new(ics::MAX_FEED_WORK, None);
        let built = build_reading("Club", &[cal], &w, &mut work).unwrap();
        assert!(built.events > 0);
    }

    #[test]
    fn a_feed_becomes_a_reading_of_the_days_read() {
        let w = window("2026-11-28", "America/Chicago");
        let cal = ics::parse(FEED).unwrap();
        let built = build_reading(" School ", &[cal], &w, &mut Work::unbounded()).unwrap();
        let r = &built.reading;
        r.check().unwrap();
        assert_eq!(r.calendar.key, "homefellow-hub/school");
        assert_eq!(r.calendar.name, "School");
        assert_eq!(r.calendar.account.as_deref(), Some(ACCOUNT));
        assert_eq!(
            (r.from.as_str(), r.to.as_str()),
            ("2026-11-21", "2027-02-26")
        );
        assert_eq!(r.from_at, "2026-11-21T06:00:00.000Z", "midnight in Chicago");
        let ids: Vec<&str> = r.events.iter().map(|e| e.source_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["bake", "break", "odd", "pta", "soccer"],
            "out of the days read: left out"
        );
        assert_eq!(built.events, 5);

        let soccer = r.events.iter().find(|e| e.source_id == "soccer").unwrap();
        assert_eq!(soccer.starts, "2026-12-01T17:00");
        assert_eq!(soccer.ends, "2026-12-01T18:30");
        assert_eq!(soccer.time_zone.as_deref(), Some("America/Chicago"));
        assert_eq!(soccer.repeats.as_deref(), Some("FREQ=WEEKLY;BYDAY=TU,TH"));
        assert_eq!(soccer.starts_at, "2026-12-01T23:00:00.000Z");
        let occ: Vec<(&str, bool, Option<&str>)> = soccer
            .occurrences
            .iter()
            .map(|o| (o.original_start.as_str(), o.skipped, o.starts.as_deref()))
            .collect();
        assert_eq!(
            occ,
            vec![
                ("2026-12-03T17:00", false, Some("2026-12-03T18:00")),
                ("2026-12-08T17:00", true, None),
                ("2026-12-15T17:00", true, None),
            ],
            "the skipped one long ago isn't listed"
        );
        assert_eq!(
            soccer.occurrences[0].title.as_deref(),
            Some("Soccer practice (indoor)")
        );

        let brk = r.events.iter().find(|e| e.source_id == "break").unwrap();
        assert!(brk.all_day);
        assert_eq!(
            (brk.starts.as_str(), brk.ends.as_str()),
            ("2026-12-21", "2027-01-04")
        );
        assert_eq!(brk.time_zone, None);
        assert_eq!(brk.notes, Field::Set("No school".into()));

        // A one-off in UTC on the household's wall: 01:30 UTC is 19:30 the day before in Chicago.
        let pta = r.events.iter().find(|e| e.source_id == "pta").unwrap();
        assert_eq!(pta.starts, "2026-12-01T19:30");
        assert_eq!(pta.ends, "2026-12-01T20:30");
        assert_eq!(pta.time_zone.as_deref(), Some("America/Chicago"));
        assert_eq!(pta.notes, Field::Clear);

        // Floating: on the household's wall, with no zone of its own; no end is its start.
        let bake = r.events.iter().find(|e| e.source_id == "bake").unwrap();
        assert_eq!(bake.time_zone, None);
        assert_eq!(bake.starts, bake.ends);
        assert_eq!(bake.starts_at, "2026-12-05T16:00:00.000Z");

        // A rule worked out only by the core is passed on as it is.
        let odd = r.events.iter().find(|e| e.source_id == "odd").unwrap();
        assert_eq!(
            odd.repeats.as_deref(),
            Some("FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO,TU,WE,TH,FR")
        );
    }

    #[test]
    fn the_same_feed_makes_the_same_reading_and_ids_are_kept_short() {
        let w = window("2026-11-28", "America/Chicago");
        let a = build_reading(
            "School",
            &[ics::parse(FEED).unwrap()],
            &w,
            &mut Work::unbounded(),
        )
        .unwrap();
        let b = build_reading(
            "School",
            &[ics::parse(FEED).unwrap()],
            &w,
            &mut Work::unbounded(),
        )
        .unwrap();
        assert_eq!(
            serde_json::to_vec(&a.reading).unwrap(),
            serde_json::to_vec(&b.reading).unwrap()
        );
        let long = format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:{}\nDTSTART:20261201T100000Z\nEND:VEVENT\n\
             BEGIN:VEVENT\nSUMMARY:No id\nDTSTART:20261202T100000Z\nEND:VEVENT\nEND:VCALENDAR\n",
            "x".repeat(2000)
        );
        let built = build_reading(
            "School",
            &[ics::parse(&long).unwrap()],
            &w,
            &mut Work::unbounded(),
        )
        .unwrap();
        built.reading.check().unwrap();
        assert_eq!(built.events, 2);
        assert!(built
            .reading
            .events
            .iter()
            .all(|e| e.source_id.starts_with("hub-") && e.source_id.len() < 64));
    }

    #[test]
    fn caldav_answers_give_up_their_calendar_text() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav">
 <d:response><d:href>/cal/1.ics</d:href><d:propstat><d:prop>
  <d:getetag>"1"</d:getetag>
  <cal:calendar-data>BEGIN:VCALENDAR&#13;
BEGIN:VEVENT&#13;
UID:game-1&#13;
SUMMARY:Game vs. Tigers &amp; Lions&#13;
DTSTART:20261205T150000Z&#13;
END:VEVENT&#13;
END:VCALENDAR&#13;
</cal:calendar-data></d:prop></d:propstat></d:response>
 <d:response><d:href>/cal/2.ics</d:href><d:propstat><d:prop>
  <calendar-data xmlns="urn:ietf:params:xml:ns:caldav"><![CDATA[BEGIN:VCALENDAR
BEGIN:VEVENT
UID:game-2
SUMMARY:Away game <bus at 7>
DTSTART:20261212T150000Z
END:VEVENT
END:VCALENDAR
]]></calendar-data></d:prop></d:propstat></d:response>
 <d:response><d:href>/cal/3.ics</d:href><d:propstat><d:prop><cal:calendar-data/></d:prop>
 <d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response>
</d:multistatus>"#;
        assert!(report::calendar_data(xml, &mut Work::unbounded()).is_none());
        let good = format!(
            "{}</d:multistatus>",
            xml.split(" <d:response><d:href>/cal/3").next().unwrap()
        )
        .replace(
            "</d:prop></d:propstat>",
            "</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>",
        );
        let blobs = report::calendar_data(&good, &mut Work::unbounded()).unwrap();
        assert_eq!(blobs.len(), 2);
        let first = ics::parse(&blobs[0]).unwrap();
        assert_eq!(
            first.events[0].summary.as_deref(),
            Some("Game vs. Tigers & Lions")
        );
        let second = ics::parse(&blobs[1]).unwrap();
        assert_eq!(
            second.events[0].summary.as_deref(),
            Some("Away game <bus at 7>")
        );
        assert!(
            report::calendar_data(&good.replace("&amp;", "&bogus;"), &mut Work::unbounded())
                .is_none()
        );
        let encoded = good.replace("Tigers", "&#x41;&#66;");
        let body = report::calendar_data(&encoded, &mut Work::unbounded()).unwrap();
        assert!(body[0].contains("AB & Lions"));
        let q = calendar_query(
            Moment::parse("2026-11-21T06:00:00.000Z")
                .unwrap()
                .as_millis(),
            Moment::parse("2027-02-27T06:00:00.000Z")
                .unwrap()
                .as_millis(),
        );
        assert!(
            q.contains("start=\"20261121T060000Z\" end=\"20270227T060000Z\""),
            "{q}"
        );
        assert!(q.contains("calendar-query"));
    }

    #[test]
    fn errors_never_say_the_feeds_address() {
        let url = "https://calendar.example/private/abc123secret/basic.ics";
        let said = scrub(
            format!("bad uri {url} (and /private/abc123secret/basic.ics)"),
            url,
        );
        assert!(!said.contains("abc123secret"), "{said}");
        assert!(status_error(401, true).contains("password_file"));
        assert!(status_error(404, false).contains("url"));
        assert!(status_error(302, true).contains("moved"));
    }
}
