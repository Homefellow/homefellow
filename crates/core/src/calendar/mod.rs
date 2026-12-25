//! Events from a phone's own calendars (formats section 12, sync.md section 7): what a device read from one
//! calendar, taken into the record as entries of kind `calendar`; events added in Homefellow and the intent to
//! write them to the phone's calendar; and the rule that a calendar's lines belong to the device that sends it.

mod crud;
mod judge;
mod reading;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use homefellow_protocol::{EntryId, EventStart, FullDate, Kind, Line, Moment, RowId, Value};

use crate::apply::{line_key, winner_value};
use crate::edits::Field;
use crate::error::Result;
use crate::save::{save_in, Who, Write};

pub use crate::events::EventFamily;
pub use crate::rights::CALENDAR_LINES;
pub use crud::{EventAdded, EventToWrite, NewEvent};

/// The most events one reading may carry.
pub const MAX_EVENTS: usize = 5000;
/// The most changed or skipped occurrences one event may carry, and one reading in all.
pub const MAX_OCCURRENCES_PER_EVENT: usize = 200;
/// The most changed or skipped occurrences one reading may carry in all.
pub const MAX_OCCURRENCES: usize = 20_000;
/// The most occurrence starts one reading may list, in all: ten years of a daily event, and more.
pub const MAX_OCCURRENCE_STARTS: usize = 100_000;
/// The longest title, place or name taken, in bytes.
pub const MAX_TEXT: usize = 4096;
/// The longest identifier taken (a calendar's key, an event's id in its calendar, a link), in bytes.
pub const MAX_ID: usize = 1024;
/// The longest repeat pattern or time zone taken, in bytes.
pub const MAX_PATTERN: usize = 1024;
/// The longest range of dates one reading may cover, in whole years between its first and last day.
pub const MAX_RANGE_YEARS: u32 = 10;
/// What an event Homefellow adds carries in its calendar's URL field, before the event's id.
pub const LINK_PREFIX: &str = "homefellow://event/";
/// Roughly the most change text put in one entry, so every entry fits a bundle (256 KB) with room to spare.
const ENTRY_BUDGET: usize = 64 * 1024;
/// The most of a calendar event's own notes kept, in characters; longer notes are cut there, at a character
/// boundary, and marked as cut.
pub const MAX_NOTES: usize = 4000;

/// The local setting holding an unfinished pass over a calendar, by the calendar's id.
pub(crate) const PASS: &str = "calendar.pass.";

// ----- what a device read -----

/// What a device read from one of its calendars: the calendar as the device knows it, the range of dates
/// read, whether it could and did read it all, and the events found.
///
/// The reader must return every event of the calendar that lies wholly inside the range; one it leaves out
/// that lies inside is taken to be gone from the calendar (when the read finished, with permission).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarReading {
    /// The calendar.
    pub calendar: ReadCalendar,
    /// The first day read, `YYYY-MM-DD`.
    pub from: String,
    /// The last day read, `YYYY-MM-DD`, inclusive.
    pub to: String,
    /// Whether the device had permission to read the calendar.
    pub permission: bool,
    /// Whether the read finished.
    pub finished: bool,
    /// The exact moment the range starts (the first day's midnight where the phone is), UTC.
    pub from_at: String,
    /// The exact moment the range ends (midnight after the last day), UTC, exclusive.
    pub to_at: String,
    /// When a long range is read in parts: which pass, and whether this is its last part. Every part of a pass
    /// gives the pass's whole range. None: the whole range in one reading.
    #[serde(default)]
    pub part: Option<ReadPart>,
    /// The events found.
    #[serde(default)]
    pub events: Vec<ReadEvent>,
}

/// One part of a pass over a long range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadPart {
    /// The pass this part belongs to: any text of 1 to 64 bytes the app picks, the same for every part.
    pub pass: String,
    /// Whether this is the pass's last part. What's gone is judged then, over everything the pass saw.
    pub last: bool,
}

/// A calendar as the device knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadCalendar {
    /// The device's own stable key for it (EventKit's calendar identifier). Kept on this device only.
    pub key: String,
    /// The household's calendar this is, if the app already knows it; otherwise the key decides, and the
    /// first reading of a key makes a new calendar.
    #[serde(default)]
    pub id: Option<String>,
    /// Its name: Family.
    pub name: String,
    /// Its colour, as the device gives it (`#3A7BD5`).
    #[serde(default)]
    pub colour: Option<String>,
    /// Where it's from: iCloud, Google.
    #[serde(default)]
    pub account: Option<String>,
    /// The person confirmed this is a new calendar, different from one the household already has with the same
    /// name and account. Without it, a first reading of such a calendar is refused (`LooksLikeCalendar`).
    #[serde(default)]
    pub confirmed_new: bool,
}

/// One event as read from the calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadEvent {
    /// The calendar's own id for it.
    pub source_id: String,
    /// What its URL field holds, if anything.
    #[serde(default)]
    pub link: Option<String>,
    /// Its title.
    #[serde(default)]
    pub title: Option<String>,
    /// When it starts: `YYYY-MM-DDTHH:MM` on the wall, or `YYYY-MM-DD` if all day. For a repeating event, its
    /// first occurrence.
    pub starts: String,
    /// When it ends, in the same form; for an all-day event the day after the last day.
    pub ends: String,
    /// The exact moment it starts, UTC (for an all-day event, its first day's midnight where the phone is).
    pub starts_at: String,
    /// The exact moment it ends, UTC.
    pub ends_at: String,
    /// Whether it's all day.
    pub all_day: bool,
    /// The zone its wall-clock times are in; none for a floating or all-day event.
    #[serde(default)]
    pub time_zone: Option<String>,
    /// Its repeat pattern, in the calendar standard's form (`FREQ=WEEKLY;BYDAY=TU`), if it repeats.
    #[serde(default)]
    pub repeats: Option<String>,
    /// Its place.
    #[serde(default)]
    pub place: Option<String>,
    /// The calendar event's own notes ("Bring insurance card."): text, or null or blank for none. Left out (an
    /// app from before notes were read) says nothing about them, and what was read before is kept.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub notes: Field<String>,
    /// Whether the calendar has it as cancelled.
    #[serde(default)]
    pub cancelled: bool,
    /// The calendar's own "last changed" for it, `YYYY-MM-DDTHH:MM:SS.mmmZ`, if it gives one.
    #[serde(default)]
    pub changed_at: Option<String>,
    /// For a repeating event, its occurrences that are skipped or different.
    #[serde(default)]
    pub occurrences: Vec<ReadOccurrence>,
    /// For a repeating event, the exact moment (UTC, `YYYY-MM-DDTHH:MM:SS.mmmZ`) every occurrence the calendar
    /// returned in the range would originally have started: EventKit's `occurrenceDate`, a moved one by its
    /// original start. With it, an occurrence the pattern makes wholly inside the range that the calendar
    /// didn't return is recorded as skipped. None: not listed, and nothing is judged skipped.
    #[serde(default)]
    pub occurrence_starts: Option<Vec<String>>,
}

/// One occurrence of a repeating event that's skipped or different, known by when it would have started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadOccurrence {
    /// When it would originally have started, in the event's form.
    pub original_start: String,
    /// Whether it's skipped.
    #[serde(default)]
    pub skipped: bool,
    /// When it starts now, if moved.
    #[serde(default)]
    pub starts: Option<String>,
    /// When it ends now, if moved.
    #[serde(default)]
    pub ends: Option<String>,
    /// Its own title, if it has one.
    #[serde(default)]
    pub title: Option<String>,
    /// Its own place, if it has one.
    #[serde(default)]
    pub place: Option<String>,
    /// Its own notes, where they differ from the event's: text, or null or blank for none of its own (the
    /// event's show). Left out, what was read before is kept.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub notes: Field<String>,
}

/// What's wrong with a reading. A reading with any of these is refused whole, before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingProblem {
    /// The calendar's key is empty or too long.
    BadKey,
    /// The calendar's id isn't a row id.
    BadCalendarId,
    /// A name, title, place, colour, account, pattern or zone that's blank where it must not be, or too long.
    BadText { field: &'static str },
    /// A first or last day that isn't a date.
    BadRange,
    /// The last day is before the first.
    RangeBackwards,
    /// More than `MAX_RANGE_YEARS` between the first and last day.
    RangeTooLong,
    /// More than `MAX_EVENTS` events.
    TooManyEvents,
    /// More changed occurrences than allowed, for one event or in all, or more occurrence starts listed.
    TooManyOccurrences,
    /// An event's id in its calendar is empty or too long.
    BadSourceId,
    /// Two events with the same id in their calendar.
    EventListedTwice { source_id: String },
    /// A start or end that isn't one, or isn't in the form `all_day` says.
    BadTime { source_id: String },
    /// An event or occurrence that ends before it starts.
    EndsBeforeStarts { source_id: String },
    /// A "last changed" that isn't a moment.
    BadChangedAt { source_id: String },
    /// A range or an event whose exact moments aren't moments, or end before they start.
    BadMoment,
    /// A part whose pass is empty or longer than 64 bytes.
    BadPart,
    /// A pass with more events across its parts than this core keeps track of.
    PassTooLong,
    /// An occurrence (or listed occurrence start) of an event that doesn't repeat, one whose original start
    /// isn't in the event's form, or a changed occurrence listed twice.
    BadOccurrence { source_id: String },
}

// ----- what taking a reading did -----

/// How a calendar event was matched to an event in the household (formats section 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchedBy {
    /// The link in its URL field.
    Link,
    /// A row in `event_source` for this calendar and its id there (on a calendar just taken over, as the
    /// device that sent it before recorded it).
    Source,
    /// On a calendar just taken over: the one event of it with exactly this title and start.
    TitleAndStart,
    /// None of these: a new event.
    New,
}

/// One event of a reading, and which event in the household it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventMatch {
    /// The calendar's own id for it.
    pub source_id: String,
    /// The household's event.
    pub event: RowId,
    /// How it was found.
    pub by: MatchedBy,
    /// Its link named an event the household doesn't have, so it was taken as new.
    pub unknown_link: bool,
    /// Its URL field held something that isn't a Homefellow link, which was ignored.
    pub foreign_link: bool,
}

/// A repeating event whose skipped occurrences a pass didn't judge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkipsNotJudged {
    /// The event.
    pub event: RowId,
    /// Why.
    pub why: SkipsWhy,
}

/// Why a pass didn't judge a repeating event's skipped occurrences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipsWhy {
    /// It listed no occurrences at all for an event it returned.
    EmptyList,
    /// It listed a start the pattern doesn't make.
    StartNotInPattern,
    /// The pattern isn't one this core works out.
    PatternNotUnderstood,
    /// Working out its occurrences went past the pass's bound.
    TooMuchWork,
}

/// What taking a reading did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadingTaken {
    /// Repeating events whose skipped occurrences weren't judged this pass, and why.
    pub skips_not_judged: Vec<SkipsNotJudged>,
    /// The household's calendar it was for; none for a reading that changed nothing of a calendar not yet made.
    pub calendar: Option<RowId>,
    /// Whether this reading made the calendar.
    pub new_calendar: bool,
    /// Whether it was taken at all: false for a reading that didn't finish or had no permission, which
    /// changes nothing.
    pub taken: bool,
    /// Whether what's gone was judged: a whole reading, or the last part of a pass.
    pub judged: bool,
    /// The entries it made, in order; none if nothing changed.
    pub entries: Vec<EntryId>,
    /// Each event read, in the reading's order.
    pub events: Vec<EventMatch>,
    /// The events marked gone from this calendar.
    pub gone: Vec<RowId>,
    /// True when this was a reading with a token already used: nothing was taken again, and only `calendar`
    /// and `entries` are filled (with the first reading's).
    pub repeated: bool,
}

// ----- shared helpers -----

/// A start or end as a day and minutes into it, all-day dates at midnight, so the two forms compare.
pub(super) fn wall(t: EventStart) -> (FullDate, u32) {
    match t {
        EventStart::At(w) => (w.date(), w.hour() * 60 + w.minute()),
        EventStart::Day(d) => (d, 0),
    }
}

/// Dates for an all-day event, wall times otherwise. Previews and writes
/// must agree even when only one end of an existing event changes.
pub(crate) fn valid_event_range(start: EventStart, end: EventStart, all_day: bool) -> bool {
    matches!(
        (start, end, all_day),
        (EventStart::Day(_), EventStart::Day(_), true)
            | (EventStart::At(_), EventStart::At(_), false)
    ) && wall(start) <= wall(end)
}

/// The event id a link names, if the link is ours.
pub fn link_event(link: &str) -> Option<RowId> {
    RowId::parse(link.strip_prefix(LINK_PREFIX)?)
        .ok()
        .filter(|r| r.to_text() == link[LINK_PREFIX.len()..])
}

/// The link an event Homefellow adds carries in its calendar's URL field.
pub fn link_for(event: &RowId) -> String {
    format!("{LINK_PREFIX}{}", event.to_text())
}

pub(crate) fn setting(conn: &Connection, name: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            r#"SELECT "value" FROM "setting" WHERE "name" = ?1"#,
            [name],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn set_setting(conn: &Connection, name: &str, value: &str) -> Result<()> {
    conn.execute(
        r#"INSERT INTO "setting" ("name", "value") VALUES (?1, ?2) ON CONFLICT ("name") DO UPDATE SET "value" = excluded."value""#,
        [name, value],
    )?;
    Ok(())
}

pub(crate) fn value_of(
    conn: &Connection,
    table: &str,
    row: &RowId,
    column: &str,
) -> Result<Option<Value>> {
    let line = Line::plain(table, row.clone(), column)?;
    winner_value(conn, &line_key(&line))
}

pub(crate) fn text_value(v: Option<Value>) -> Option<String> {
    match v {
        Some(Value::Text(s)) => Some(s),
        _ => None,
    }
}

pub(crate) fn is_there(conn: &Connection, table: &str, row: &RowId) -> Result<bool> {
    Ok(conn.query_row(
        &format!(r#"SELECT EXISTS (SELECT 1 FROM "{table}" WHERE "id" = ?1)"#),
        [row.to_text()],
        |r| r.get(0),
    )?)
}

pub(super) fn opt_value(s: &Option<String>) -> Value {
    s.as_deref().map_or(Value::Null, Value::text)
}

/// Roughly how much change text a write makes, to keep entries small enough for a bundle.
fn write_size(w: &Write) -> usize {
    let values = match w {
        Write::Add { values, .. } | Write::Set { values, .. } => values.as_slice(),
        Write::Gone { .. } => &[],
    };
    values
        .iter()
        .map(|(c, v)| c.len() + v.to_json_text().map_or(0, |t| t.len()) + 120)
        .fold(200, usize::saturating_add)
}

/// Saves `writes` as entries of kind `calendar`, as few as fit the budget, all inside the caller's transaction.
pub(crate) fn save_chunks(
    conn: &Connection,
    who: &Who,
    writes: Vec<Write>,
    now: Moment,
    entries: &mut Vec<EntryId>,
) -> Result<()> {
    let mut chunk = Vec::new();
    let mut size = 0usize;
    let mut flush = |chunk: &mut Vec<Write>| -> Result<()> {
        if !chunk.is_empty() {
            let (entry, _) = save_in(conn, who, Kind::Calendar, std::mem::take(chunk), None, now)?;
            entries.extend(entry.map(|e| e.id));
        }
        Ok(())
    };
    for w in writes {
        let s = write_size(&w);
        if !chunk.is_empty() && size.saturating_add(s) > ENTRY_BUDGET {
            flush(&mut chunk)?;
            size = 0;
        }
        size = size.saturating_add(s);
        chunk.push(w);
    }
    flush(&mut chunk)
}

/// An event's calendar lines as they show now, for saying them again as a new sender.
pub(crate) type Lines = Vec<(&'static str, Value)>;

/// Every event on a calendar now, with its calendar lines as they show: taken just before another device takes
/// over sending it, while the earlier sender's entries still count.
pub(crate) fn lines_on(conn: &Connection, calendar: &RowId) -> Result<Vec<(RowId, Lines)>> {
    let ids: Vec<String> = conn
        .prepare(r#"SELECT "id" FROM "event" WHERE "calendar" = ?1 ORDER BY "id""#)?
        .query_map([calendar.to_text()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for id in ids {
        let Ok(event) = RowId::parse(&id) else {
            continue;
        };
        let mut lines = Vec::new();
        for c in [
            "time",
            "status",
            "title",
            "place",
            "calendar_notes",
            "calendar_notes_cut",
        ] {
            if let Some(v) = value_of(conn, "event", &event, c)?.filter(|v| !v.is_null()) {
                lines.push((c, v));
            }
        }
        out.push((event, lines));
    }
    Ok(out)
}

/// Every occurrence row (`event_change`) of the events on a calendar that's there and not gone, with its lines as
/// they show: taken with `lines_on`, since an occurrence's row counts only from its calendar's sender too.
pub(crate) fn occurrences_on(conn: &Connection, calendar: &RowId) -> Result<Vec<(RowId, Lines)>> {
    let ids: Vec<String> = conn
        .prepare(r#"SELECT c."id" FROM "event_change" c JOIN "event" e ON e."id" = c."event" WHERE e."calendar" = ?1 AND c."gone" IS NOT 1 ORDER BY c."id""#)?
        .query_map([calendar.to_text()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for id in ids {
        let Ok(row) = RowId::parse(&id) else { continue };
        let mut lines = Vec::new();
        for c in [
            "event",
            "original_start",
            "what",
            "time",
            "title",
            "place",
            "calendar_notes",
            "calendar_notes_cut",
        ] {
            if let Some(v) = value_of(conn, "event_change", &row, c)?.filter(|v| !v.is_null()) {
                lines.push((c, v));
            }
        }
        out.push((row, lines));
    }
    Ok(out)
}

/// Says again, as the calendar's sender now, each occurrence row `occurrences_on` took (busy only: times only).
pub(crate) fn restate_occurrences(
    conn: &Connection,
    calendar: &RowId,
    before: Vec<(RowId, Lines)>,
    busy: bool,
    now: Moment,
) -> Result<Vec<EntryId>> {
    let who = Who::actor(&format!("calendar:{}", calendar.to_text()));
    let mut writes = Vec::new();
    for (row, mut lines) in before {
        if busy {
            lines.retain(|(c, _)| {
                !matches!(
                    *c,
                    "title" | "place" | "calendar_notes" | "calendar_notes_cut"
                )
            });
        }
        if lines.iter().any(|(c, _)| *c == "event")
            && lines.iter().any(|(c, _)| *c == "original_start")
        {
            writes.push(Write::add_with_id("event_change", row, lines));
        }
    }
    let mut entries = Vec::new();
    save_chunks(conn, &who, writes, now, &mut entries)?;
    Ok(entries)
}

/// Says again, as this device and the calendar's sender now, what each event showed before the change of
/// sender (`lines_on`): its calendar first, in entries of their own, then its lines. So every device keeps
/// showing the calendar's latest version until this device's reading arrives, whether or not that reading
/// covers the event. Busy only: no title or place.
pub(crate) fn restate(
    conn: &Connection,
    calendar: &RowId,
    before: Vec<(RowId, Lines)>,
    busy: bool,
    now: Moment,
) -> Result<Vec<EntryId>> {
    let who = Who::actor(&format!("calendar:{}", calendar.to_text()));
    let (mut first, mut then) = (Vec::new(), Vec::new());
    for (event, mut lines) in before {
        if !is_there(conn, "event", &event)? {
            continue;
        }
        first.push(Write::set(
            "event",
            event.clone(),
            [("calendar", Value::text(&calendar.to_text()))],
        ));
        if busy {
            lines.retain(|(c, _)| {
                !matches!(
                    *c,
                    "title" | "place" | "calendar_notes" | "calendar_notes_cut"
                )
            });
        }
        if !lines.is_empty() {
            then.push(Write::set("event", event, lines));
        }
    }
    let mut entries = Vec::new();
    save_chunks(conn, &who, first, now, &mut entries)?;
    save_chunks(conn, &who, then, now, &mut entries)?;
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_ours_only_when_exact() {
        let e = RowId::random();
        assert_eq!(link_event(&link_for(&e)), Some(e.clone()));
        assert_eq!(link_event(&link_for(&e).to_uppercase()), None);
        assert_eq!(link_event("https://example.org/event/1"), None);
        assert_eq!(link_event(&format!("{}x", link_for(&e))), None);
        assert_eq!(link_event(LINK_PREFIX), None);
        assert_eq!(
            link_event(&format!("{LINK_PREFIX}{}", e.to_text().to_uppercase())),
            None
        );
    }
}
