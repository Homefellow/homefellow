//! Taking a calendar reading: validation (`Checked`), matching events against links, sources and orphans,
//! multi-part passes, and writing changes in chunks.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use homefellow_protocol::value::nfc;
use homefellow_protocol::{EventChangeTime, EventStart, EventTime, FullDate, Moment, RowId, Value};

use super::judge::{former_source, judge_gone, judge_orphans, orphans, title_and_start};
use super::{
    is_there, link_event, link_for, opt_value, save_chunks, set_setting, setting, text_value,
    value_of, wall, CalendarReading, EventMatch, MatchedBy, ReadPart, ReadingProblem, ReadingTaken,
    MAX_EVENTS, MAX_ID, MAX_NOTES, MAX_OCCURRENCES, MAX_OCCURRENCES_PER_EVENT,
    MAX_OCCURRENCE_STARTS, MAX_PATTERN, MAX_RANGE_YEARS, MAX_TEXT, PASS,
};
use crate::edits::Field;
use crate::error::{CoreError, Result};
use crate::save::{record_extras, used_token, SaveOptions, Who, Write};
use crate::sending::{map_key, shown_for_reading, ShownAs, KEY_TO_ID};
use crate::store::{load_state, Store};

/// The most events a pass keeps track of across its parts.
const MAX_PASS: usize = 50_000;
/// The most occurrence starts a pass keeps track of across its parts.
const MAX_PASS_STARTS: usize = 400_000;
/// How old `read_at` may get before a reading that changes nothing refreshes it: a day.
const READ_AT_REFRESH_MS: i64 = 24 * 60 * 60 * 1000;

/// A reading after its checks: every text in composed form, every time parsed.
pub(super) struct Checked {
    pub(super) key: String,
    pub(super) id: Option<RowId>,
    pub(super) name: String,
    pub(super) colour: Option<String>,
    pub(super) account: Option<String>,
    pub(super) from: FullDate,
    pub(super) to: FullDate,
    pub(super) from_at: Moment,
    pub(super) to_at: Moment,
    pub(super) part: Option<ReadPart>,
    pub(super) complete: bool,
    pub(super) events: Vec<CheckedEvent>,
}

pub(super) struct CheckedEvent {
    pub(super) source_id: String,
    pub(super) link: Option<RowId>,
    /// A link that isn't ours, kept only to report it.
    pub(super) foreign_link: bool,
    pub(super) starts_at: Moment,
    pub(super) ends_at: Moment,
    pub(super) title: Option<String>,
    pub(super) time: EventTime,
    pub(super) place: Option<String>,
    pub(super) notes: ReadNotes,
    pub(super) cancelled: bool,
    pub(super) changed_at: Option<Moment>,
    pub(super) occurrences: Vec<CheckedOccurrence>,
    /// The exact moments, in milliseconds, the occurrences the calendar returned would have started, if listed.
    pub(super) returned: Option<BTreeSet<i64>>,
}

pub(super) struct CheckedOccurrence {
    pub(super) original_start: EventStart,
    pub(super) skipped: bool,
    pub(super) time: Option<EventChangeTime>,
    pub(super) title: Option<String>,
    pub(super) place: Option<String>,
    pub(super) notes: ReadNotes,
}

/// Notes as a reading gives them: `None` when it says nothing (kept as they are), else the text cut to
/// `MAX_NOTES` with whether it was cut, or none.
pub(super) type ReadNotes = Option<Option<(String, bool)>>;

/// Notes from a reading: composed, blank as none, cut at `MAX_NOTES` characters.
fn read_notes(f: &Field<String>) -> ReadNotes {
    match f {
        Field::Keep => None,
        Field::Clear => Some(None),
        Field::Set(s) => {
            let s = nfc(s);
            let cut = s.chars().nth(MAX_NOTES).is_some();
            let s: String = if cut {
                s.chars().take(MAX_NOTES).collect()
            } else {
                s
            };
            // Blank after cutting: 4,000 spaces and then text keeps only the spaces, which are none.
            if s.trim().is_empty() {
                return Some(None);
            }
            Some(Some((s, cut)))
        }
    }
}

/// The two lines notes are written to, when a reading says something about them.
fn notes_values(n: &ReadNotes) -> Vec<(&'static str, Value)> {
    match n {
        None => Vec::new(),
        Some(None) => vec![
            ("calendar_notes", Value::Null),
            ("calendar_notes_cut", Value::Null),
        ],
        Some(Some((text, cut))) => vec![
            ("calendar_notes", Value::text(text)),
            (
                "calendar_notes_cut",
                if *cut { Value::Bool(true) } else { Value::Null },
            ),
        ],
    }
}

/// Text in composed form, if it's within `max` bytes (and, if `required`, not blank).
fn text(s: &str, max: usize, field: &'static str) -> std::result::Result<String, ReadingProblem> {
    let s = nfc(s);
    if s.trim().is_empty() || s.len() > max {
        return Err(ReadingProblem::BadText { field });
    }
    Ok(s)
}

/// Optional text: none, or blank, is none.
fn opt_text(
    s: &Option<String>,
    max: usize,
    field: &'static str,
) -> std::result::Result<Option<String>, ReadingProblem> {
    match s {
        None => Ok(None),
        Some(s) if s.trim().is_empty() => Ok(None),
        Some(s) => text(s, max, field).map(Some),
    }
}

/// An event's start or end in the form `all_day` asks for, read back exactly as given.
fn event_start(s: &str, all_day: bool) -> Option<EventStart> {
    let t = EventStart::parse(s).ok().filter(|t| t.to_text() == s)?;
    match (t, all_day) {
        (EventStart::Day(_), true) | (EventStart::At(_), false) => Some(t),
        _ => None,
    }
}

impl CalendarReading {
    /// Checks the reading whole, before anything is written.
    pub fn check(&self) -> std::result::Result<(), ReadingProblem> {
        self.checked().map(|_| ())
    }

    fn checked(&self) -> std::result::Result<Checked, ReadingProblem> {
        let c = &self.calendar;
        let key = nfc(&c.key);
        if key.is_empty() || key.len() > MAX_ID {
            return Err(ReadingProblem::BadKey);
        }
        let id = match &c.id {
            None => None,
            Some(s) => Some(
                RowId::parse(s)
                    .ok()
                    .filter(|r| r.to_text() == *s && *r != RowId::HOUSEHOLD)
                    .ok_or(ReadingProblem::BadCalendarId)?,
            ),
        };
        let name = text(&c.name, MAX_TEXT, "name")?;
        let colour = opt_text(&c.colour, MAX_PATTERN, "colour")?;
        let account = opt_text(&c.account, MAX_TEXT, "account")?;
        let day = |s: &str| {
            FullDate::parse(s)
                .ok()
                .filter(|d| d.to_text() == s)
                .ok_or(ReadingProblem::BadRange)
        };
        let (from, to) = (day(&self.from)?, day(&self.to)?);
        if to < from {
            return Err(ReadingProblem::RangeBackwards);
        }
        if to.year() - from.year() > MAX_RANGE_YEARS {
            return Err(ReadingProblem::RangeTooLong);
        }
        let moment = |s: &str| {
            Moment::parse(s)
                .ok()
                .filter(|m| m.to_text() == s)
                .ok_or(ReadingProblem::BadMoment)
        };
        let (from_at, to_at) = (moment(&self.from_at)?, moment(&self.to_at)?);
        if to_at <= from_at {
            return Err(ReadingProblem::BadMoment);
        }
        if let Some(p) = &self.part {
            if p.pass.is_empty() || p.pass.len() > 64 {
                return Err(ReadingProblem::BadPart);
            }
        }
        if self.events.len() > MAX_EVENTS {
            return Err(ReadingProblem::TooManyEvents);
        }
        let total: usize = self
            .events
            .iter()
            .map(|e| e.occurrences.len())
            .fold(0, usize::saturating_add);
        if total > MAX_OCCURRENCES
            || self
                .events
                .iter()
                .any(|e| e.occurrences.len() > MAX_OCCURRENCES_PER_EVENT)
        {
            return Err(ReadingProblem::TooManyOccurrences);
        }
        let starts_total: usize = self
            .events
            .iter()
            .map(|e| e.occurrence_starts.as_ref().map_or(0, Vec::len))
            .fold(0, usize::saturating_add);
        if starts_total > MAX_OCCURRENCE_STARTS {
            return Err(ReadingProblem::TooManyOccurrences);
        }
        let mut seen = BTreeSet::new();
        let mut events = Vec::with_capacity(self.events.len());
        for e in &self.events {
            let source_id = nfc(&e.source_id);
            if source_id.is_empty() || source_id.len() > MAX_ID {
                return Err(ReadingProblem::BadSourceId);
            }
            if !seen.insert(source_id.clone()) {
                return Err(ReadingProblem::EventListedTwice { source_id });
            }
            let sid = || source_id.clone();
            let bad_time = || ReadingProblem::BadTime { source_id: sid() };
            let starts = event_start(&e.starts, e.all_day).ok_or_else(bad_time)?;
            let ends = event_start(&e.ends, e.all_day).ok_or_else(bad_time)?;
            if wall(ends) < wall(starts) {
                return Err(ReadingProblem::EndsBeforeStarts { source_id: sid() });
            }
            let (starts_at, ends_at) = (moment(&e.starts_at)?, moment(&e.ends_at)?);
            if ends_at < starts_at {
                return Err(ReadingProblem::BadMoment);
            }
            let time_zone = opt_text(&e.time_zone, MAX_PATTERN, "time_zone")?;
            let repeats = opt_text(&e.repeats, MAX_PATTERN, "repeats")?;
            let changed_at = match &e.changed_at {
                None => None,
                Some(s) => Some(
                    Moment::parse(s)
                        .ok()
                        .filter(|m| m.to_text() == *s)
                        .ok_or_else(|| ReadingProblem::BadChangedAt { source_id: sid() })?,
                ),
            };
            let link_text = e.link.as_deref().map(str::trim).filter(|l| !l.is_empty());
            if link_text.is_some_and(|l| l.len() > MAX_ID) {
                return Err(ReadingProblem::BadText { field: "link" });
            }
            let link = link_text.and_then(link_event);
            let foreign_link = link_text.is_some() && link.is_none();
            let bad_occurrence = || ReadingProblem::BadOccurrence { source_id: sid() };
            if !e.occurrences.is_empty() && repeats.is_none() {
                return Err(bad_occurrence());
            }
            let mut starts_seen = BTreeSet::new();
            let mut occurrences = Vec::with_capacity(e.occurrences.len());
            for o in &e.occurrences {
                let original_start =
                    event_start(&o.original_start, e.all_day).ok_or_else(bad_occurrence)?;
                if !starts_seen.insert(original_start.to_text()) {
                    return Err(bad_occurrence());
                }
                let time = match (&o.starts, &o.ends) {
                    (None, None) => None,
                    (Some(s), Some(n)) => {
                        let (s, n) = (
                            event_start(s, e.all_day).ok_or_else(bad_time)?,
                            event_start(n, e.all_day).ok_or_else(bad_time)?,
                        );
                        if wall(n) < wall(s) {
                            return Err(ReadingProblem::EndsBeforeStarts { source_id: sid() });
                        }
                        Some(EventChangeTime {
                            starts: Some(s),
                            ends: Some(n),
                        })
                    }
                    _ => return Err(bad_time()),
                };
                let notes = read_notes(&o.notes);
                if o.skipped
                    && (time.is_some()
                        || o.title.is_some()
                        || o.place.is_some()
                        || matches!(notes, Some(Some(_))))
                {
                    return Err(bad_occurrence());
                }
                occurrences.push(CheckedOccurrence {
                    original_start,
                    skipped: o.skipped,
                    time,
                    title: opt_text(&o.title, MAX_TEXT, "title")?,
                    place: opt_text(&o.place, MAX_TEXT, "place")?,
                    notes,
                });
            }
            let returned = match &e.occurrence_starts {
                None => None,
                Some(_) if repeats.is_none() => return Err(bad_occurrence()),
                Some(list) => {
                    let mut set = BTreeSet::new();
                    for s in list {
                        set.insert(
                            Moment::parse(s)
                                .ok()
                                .filter(|m| m.to_text() == *s)
                                .ok_or_else(bad_occurrence)?
                                .as_millis(),
                        );
                    }
                    Some(set)
                }
            };
            events.push(CheckedEvent {
                returned,
                title: opt_text(&e.title, MAX_TEXT, "title")?,
                place: opt_text(&e.place, MAX_TEXT, "place")?,
                notes: read_notes(&e.notes),
                time: EventTime {
                    starts: Some(starts),
                    ends: Some(ends),
                    all_day: Some(e.all_day),
                    time_zone,
                    repeats,
                },
                cancelled: e.cancelled,
                changed_at,
                link,
                foreign_link,
                starts_at,
                ends_at,
                source_id,
                occurrences,
            });
        }
        Ok(Checked {
            key,
            id,
            name,
            colour,
            account,
            from,
            to,
            from_at,
            to_at,
            part: self.part.clone(),
            complete: self.permission && self.finished,
            events,
        })
    }
}

/// What a pass over a calendar has seen so far, kept on this device between its parts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Pass {
    pub(super) pass: Option<String>,
    pub(super) from: String,
    pub(super) to: String,
    pub(super) from_at: String,
    pub(super) to_at: String,
    /// The calendar's own ids of the events seen.
    pub(super) seen: BTreeSet<String>,
    /// The household events they were.
    pub(super) events: BTreeSet<String>,
    /// The `event_change` rows reported.
    pub(super) changes: BTreeSet<String>,
    /// Whether any part made an entry.
    pub(super) changed: bool,
    /// For each repeating event seen, the original starts of the occurrences the calendar returned, over every
    /// part; none if any part didn't list them.
    #[serde(default)]
    pub(super) returned: BTreeMap<String, Option<BTreeSet<i64>>>,
}

impl Pass {
    /// Adds what one part listed of an event's occurrences.
    fn note_returned(&mut self, event: &RowId, listed: Option<&BTreeSet<i64>>) {
        let entry = self
            .returned
            .entry(event.to_text())
            .or_insert_with(|| Some(BTreeSet::new()));
        match (entry.as_mut(), listed) {
            (Some(have), Some(more)) => have.extend(more.iter().copied()),
            _ => *entry = None,
        }
    }

    /// How many occurrence starts the pass holds.
    fn returned_count(&self) -> usize {
        self.returned
            .values()
            .map(|v| v.as_ref().map_or(0, BTreeSet::len))
            .fold(0, usize::saturating_add)
    }
}

/// Who owns each link of ours met in this reading (formats section 12, "One link, one event"): of the events,
/// in this reading and in what this device last read of its other calendars, carrying one link, the one already
/// mapped to that event in `event_source`, else the one whose calendar id sorts first. Returns the source ids
/// in this reading that keep their link.
fn link_owners(
    conn: &Connection,
    calendar: &RowId,
    mine: &[String],
    r: &Checked,
) -> Result<BTreeSet<String>> {
    let cal = calendar.to_text();
    let mut by_link: BTreeMap<RowId, Vec<(String, String)>> = BTreeMap::new();
    for e in &r.events {
        if let Some(l) = &e.link {
            by_link
                .entry(l.clone())
                .or_default()
                .push((e.source_id.clone(), cal.clone()));
        }
    }
    let mut keep = BTreeSet::new();
    for (link, mut claims) in by_link {
        // The same link in this device's last reading of its other calendars.
        let mut stmt = conn.prepare_cached(r#"SELECT "source_id", "calendar" FROM "calendar_read" WHERE "link" = ?1 AND "calendar" != ?2"#)?;
        let others: Vec<(String, String)> = stmt
            .query_map(params![link_for(&link), cal], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        claims.extend(others.into_iter().filter(|(_, c)| mine.contains(c)));
        let mut mapped = Vec::new();
        for (sid, c) in &claims {
            let Ok(c_id) = RowId::parse(c) else { continue };
            let row = RowId::event_source(&c_id, sid);
            if is_there(conn, "event_source", &row)?
                && text_value(value_of(conn, "event_source", &row, "event")?).as_deref()
                    == Some(link.to_text().as_str())
            {
                mapped.push((sid.clone(), c.clone()));
            }
        }
        let pool = if mapped.is_empty() { claims } else { mapped };
        if let Some((sid, c)) = pool.into_iter().min() {
            if c == cal {
                keep.insert(sid);
            }
        }
    }
    Ok(keep)
}

/// The household event an `event_source` row on any calendar this device sends maps this calendar id to:
/// this calendar's row first, then the others in the order of their ids.
fn source_lookup(
    conn: &Connection,
    calendar: &RowId,
    mine: &[String],
    sid: &str,
) -> Result<Option<RowId>> {
    let mut cals: Vec<&String> = mine.iter().collect();
    let this = calendar.to_text();
    cals.sort_by_key(|c| (**c != this, (*c).clone()));
    for c in cals {
        let Ok(c) = RowId::parse(c) else { continue };
        let row = RowId::event_source(&c, sid);
        if !is_there(conn, "event_source", &row)? {
            continue;
        }
        if let Some(id) = text_value(value_of(conn, "event_source", &row, "event")?)
            .and_then(|s| RowId::parse(&s).ok())
        {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// The calendars this device sends.
fn sent_here(conn: &Connection, me: &str) -> Result<Vec<String>> {
    Ok(conn
        .prepare_cached(r#"SELECT "id" FROM "calendar" WHERE "sent_by" = ?1 ORDER BY "id""#)?
        .query_map([me], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// The writes for a repeating event's changed and skipped occurrences: each as an `event_change` row keyed by
/// its original start. Busy only: times, and no titles or places.
fn occurrence_writes(
    conn: &Connection,
    event: &RowId,
    e: &CheckedEvent,
    busy: bool,
) -> Result<Vec<Write>> {
    let mut writes = Vec::new();
    for o in &e.occurrences {
        let row = RowId::event_change(event, &o.original_start);
        let what = if o.skipped {
            "skipped"
        } else if o.time.is_some() {
            "moved"
        } else {
            "changed"
        };
        let mut values = vec![
            ("what", Value::text(what)),
            (
                "time",
                o.time
                    .as_ref()
                    .map_or(Value::Null, EventChangeTime::to_value),
            ),
        ];
        if !busy {
            values.extend([
                ("title", opt_value(&o.title)),
                ("place", opt_value(&o.place)),
            ]);
            values.extend(notes_values(&o.notes));
        }
        let there = is_there(conn, "event_change", &row)?;
        if there && value_of(conn, "event_change", &row, "gone")? == Some(Value::Bool(false)) {
            writes.push(Write::set("event_change", row, values));
        } else {
            // Empty values stay: on a row added before and marked gone, they clear what it held; on a new row
            // the door drops them, since those lines were never set.
            let mut values = values;
            values.push(("event", Value::text(&event.to_text())));
            values.push(("original_start", Value::text(&o.original_start.to_text())));
            writes.push(Write::add_with_id("event_change", row, values));
        }
    }
    Ok(writes)
}

impl Store {
    /// Takes what this device read from one of its calendars into the record, in one transaction (formats
    /// section 12). A reading that didn't finish or had no permission changes nothing. The first reading of a
    /// calendar makes its row, sent by this device; a reading for a calendar another device sends is refused.
    /// Each event is matched by its link, then by `event_source` on any calendar this device sends, else made
    /// new; only what changed is written, as entries of kind `calendar` with the calendar as actor. What's gone
    /// is judged once per pass, at its last part, inside its range only (see `judge_gone`). Shown as off, it
    /// changes nothing; busy only, it sends times and nothing else.
    pub fn take_calendar_reading(
        &mut self,
        reading: &CalendarReading,
        opts: &SaveOptions,
    ) -> Result<ReadingTaken> {
        opts.check()?;
        let r = reading.checked().map_err(CoreError::BadReading)?;
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        let mapped = setting(&tx, &format!("{KEY_TO_ID}{}", r.key))?
            .map(|s| RowId::parse(&s))
            .transpose()?;
        let known = r.id.clone().or(mapped);
        let nothing =
            |calendar: Option<RowId>,
             repeated: bool,
             entries: Vec<homefellow_protocol::EntryId>| ReadingTaken {
                skips_not_judged: Vec::new(),
                calendar,
                new_calendar: false,
                taken: false,
                judged: false,
                entries,
                events: Vec::new(),
                gone: Vec::new(),
                repeated,
            };
        if let Some((log, _)) = used_token(&tx, opts)? {
            return Ok(nothing(known, true, log.into_iter().collect()));
        }
        let shown = shown_for_reading(&tx, &r.key, known.as_ref())?;
        if !r.complete || shown == ShownAs::Off {
            // Changes nothing; a pass it was part of never finishes, so judges nothing. Off sends nothing too.
            if let Some(c) = &known {
                // Only this device's note of which of its calendars this is follows a new key, with its setting.
                let me = load_state(&tx)?.device.to_text();
                if is_there(&tx, "calendar", c)?
                    && text_value(value_of(&tx, "calendar", c, "sent_by")?).as_deref()
                        == Some(me.as_str())
                {
                    map_key(&tx, c, &r.key)?;
                }
                tx.execute(
                    r#"DELETE FROM "setting" WHERE "name" = ?1"#,
                    [format!("{PASS}{}", c.to_text())],
                )?;
            }
            record_extras(&tx, opts, None, &[])?;
            tx.commit()?;
            return Ok(nothing(known, false, Vec::new()));
        }
        let me = load_state(&tx)?.device.to_text();
        let (calendar, new_calendar) = match known {
            Some(c) => {
                if !is_there(&tx, "calendar", &c)? {
                    return Err(CoreError::UnknownCalendar {
                        calendar: c.to_text(),
                    });
                }
                if text_value(value_of(&tx, "calendar", &c, "sent_by")?).as_deref()
                    != Some(me.as_str())
                {
                    return Err(CoreError::CalendarSentByAnother {
                        calendar: c.to_text(),
                    });
                }
                (c, false)
            }
            None => {
                // A second phone reading its own copy of a shared calendar would double it: asked first.
                if !reading.calendar.confirmed_new {
                    if let Some(c) = crate::sending::look_alike_sent_elsewhere(
                        &tx,
                        &r.name,
                        r.account.as_deref(),
                        &me,
                    )? {
                        return Err(CoreError::LooksLikeCalendar {
                            calendar: c.to_text(),
                        });
                    }
                }
                (RowId::random(), true)
            }
        };
        let cal_text = calendar.to_text();
        let who = Who::actor(&format!("calendar:{cal_text}"));
        let last = r.part.as_ref().is_none_or(|p| p.last);
        let mut entries = Vec::new();
        let busy = shown == ShownAs::BusyOnly;
        let header = vec![
            ("name", Value::text(&r.name)),
            ("colour", opt_value(&r.colour)),
            ("account", opt_value(&r.account)),
            ("read_from", Value::text(&r.from.to_text())),
            ("read_to", Value::text(&r.to.to_text())),
            // The sending device's own setting, reported again if another device changed the shared column.
            ("shown_as", Value::text(shown.word())),
        ];
        if new_calendar {
            let mut values = vec![
                ("name", Value::text(&r.name)),
                ("colour", opt_value(&r.colour)),
                ("account", opt_value(&r.account)),
            ];
            values.extend([
                ("sent_by", Value::text(&me)),
                ("shown_as", Value::text(shown.word())),
            ]);
            if last {
                values.extend(header[3..5].iter().cloned());
                values.push(("read_at", Value::text(&now.to_text())));
            }
            values.retain(|(_, v)| !v.is_null());
            save_chunks(
                &tx,
                &who,
                vec![Write::add_with_id("calendar", calendar.clone(), values)],
                now,
                &mut entries,
            )?;
        }
        map_key(&tx, &calendar, &r.key)?;

        // The pass: carried on from earlier parts with the same pass and range, else a new one.
        let mut pass = Pass {
            pass: r.part.as_ref().map(|p| p.pass.clone()),
            from: r.from.to_text(),
            to: r.to.to_text(),
            from_at: r.from_at.to_text(),
            to_at: r.to_at.to_text(),
            ..Pass::default()
        };
        if r.part.is_some() {
            let stored: Option<Pass> = setting(&tx, &format!("{PASS}{cal_text}"))?
                .and_then(|s| serde_json::from_str(&s).ok());
            if let Some(p) = stored.filter(|p| {
                (&p.pass, &p.from, &p.to, &p.from_at, &p.to_at)
                    == (&pass.pass, &pass.from, &pass.to, &pass.from_at, &pass.to_at)
            }) {
                pass = p;
            }
        }

        let mine = sent_here(&tx, &me)?;
        let mut mine_with_this = mine.clone();
        if !mine_with_this.contains(&cal_text) {
            mine_with_this.push(cal_text.clone());
        }
        let owners = link_owners(&tx, &calendar, &mine_with_this, &r)?;
        let leftover = orphans(&tx, &calendar)?;
        let mut by_title_and_start = title_and_start(&tx, &leftover)?;
        let leftover: BTreeSet<RowId> = leftover.into_iter().collect();
        // Matched in the order of the calendar's ids, so the answer doesn't depend on the order events are listed.
        let mut order: Vec<usize> = (0..r.events.len()).collect();
        order.sort_by(|a, b| r.events[*a].source_id.cmp(&r.events[*b].source_id));
        let mut matches: Vec<Option<EventMatch>> = vec![None; r.events.len()];
        // Within this reading only: an event that spans two parts is listed in both, as the same event.
        let mut matched: BTreeSet<RowId> = BTreeSet::new();
        let mut writes = Vec::new();
        let mut first_writes = Vec::new();
        let mut repointed = Vec::new();
        for i in order {
            let e = &r.events[i];
            let link = e.link.clone().filter(|_| owners.contains(&e.source_id));
            let link_known = match &link {
                Some(id) => is_there(&tx, "event", id)?,
                None => false,
            };
            let (event, by) = match link {
                // The event the link names, even if this device hasn't yet received the entry that added it.
                Some(id) if !matched.contains(&id) => (id, MatchedBy::Link),
                _ => match source_lookup(&tx, &calendar, &mine_with_this, &e.source_id)? {
                    Some(id) if !matched.contains(&id) => (id, MatchedBy::Source),
                    _ => {
                        let free = |id: &RowId| {
                            leftover.contains(id)
                                && !matched.contains(id)
                                && !pass.events.contains(&id.to_text())
                        };
                        match former_source(&tx, &calendar, &e.source_id)?.filter(free) {
                            Some(id) => (id, MatchedBy::Source),
                            None => {
                                let key = (e.title.clone(), e.time.starts.map(|t| t.to_text()));
                                let found = by_title_and_start.get_mut(&key).and_then(|ids| {
                                    let id = ids.iter().find(|id| free(id)).cloned();
                                    if let Some(id) = &id {
                                        ids.remove(id);
                                    }
                                    id
                                });
                                match found {
                                    Some(id) => (id, MatchedBy::TitleAndStart),
                                    None => (RowId::random(), MatchedBy::New),
                                }
                            }
                        }
                    }
                },
            };
            matched.insert(event.clone());
            let status = if e.cancelled {
                "cancelled"
            } else {
                "confirmed"
            };
            let mut values = vec![
                ("time", e.time.to_value()),
                ("status", Value::text(status)),
                ("calendar", Value::text(&cal_text)),
            ];
            if !busy {
                // Busy only sends times and nothing else; what was sent before stays.
                values.extend([
                    ("title", opt_value(&e.title)),
                    ("place", opt_value(&e.place)),
                ]);
                values.extend(notes_values(&e.notes));
            }
            if is_there(&tx, "event", &event)? {
                if text_value(value_of(&tx, "event", &event, "calendar")?).as_deref()
                    != Some(cal_text.as_str())
                {
                    // Its calendar first, in an entry of its own: only then do this device's other lines count,
                    // so none is dropped as unchanged while another device's still shows.
                    values.retain(|(c, _)| *c != "calendar");
                    first_writes.push(Write::set(
                        "event",
                        event.clone(),
                        [("calendar", Value::text(&cal_text))],
                    ));
                }
                writes.push(Write::set("event", event.clone(), values));
            } else {
                values.retain(|(_, v)| !v.is_null());
                writes.push(Write::add_with_id("event", event.clone(), values));
            }
            let source_row = RowId::event_source(&calendar, &e.source_id);
            let source_ok = is_there(&tx, "event_source", &source_row)?
                && text_value(value_of(&tx, "event_source", &source_row, "event")?).as_deref()
                    == Some(event.to_text().as_str());
            if !source_ok {
                // Re-pointed: the event it named, unless something else of this pass is it, is gone from here.
                if let Some(old) = text_value(value_of(&tx, "event_source", &source_row, "event")?)
                    .and_then(|s| RowId::parse(&s).ok())
                {
                    if old != event && is_there(&tx, "event_source", &source_row)? {
                        repointed.push(old);
                    }
                }
                writes.push(Write::add(
                    "event_source",
                    [
                        ("event", Value::text(&event.to_text())),
                        ("calendar", Value::text(&cal_text)),
                        ("source_id", Value::text(&e.source_id)),
                    ],
                ));
            }
            for o in &e.occurrences {
                pass.changes
                    .insert(RowId::event_change(&event, &o.original_start).to_text());
            }
            if e.time.repeats.is_some() {
                pass.note_returned(&event, e.returned.as_ref());
            }
            writes.extend(occurrence_writes(&tx, &event, e, busy)?);
            if by == MatchedBy::Link {
                // A reading that meets the link settles the intent to write it.
                tx.execute(
                    r#"UPDATE "calendar_write" SET "state" = 'written', "source_id" = ?2 WHERE "event" = ?1 AND "state" = 'to_write'"#,
                    params![event.to_text(), e.source_id],
                )?;
            }
            pass.seen.insert(e.source_id.clone());
            pass.events.insert(event.to_text());
            matches[i] = Some(EventMatch {
                source_id: e.source_id.clone(),
                event,
                by,
                unknown_link: e.link.is_some() && owners.contains(&e.source_id) && !link_known,
                foreign_link: e.foreign_link,
            });
        }
        for old in repointed {
            let on_this = text_value(value_of(&tx, "event", &old, "calendar")?).as_deref()
                == Some(cal_text.as_str());
            let still = text_value(value_of(&tx, "event", &old, "status")?).as_deref()
                != Some("gone_from_its_calendar");
            if !matched.contains(&old) && on_this && still && is_there(&tx, "event", &old)? {
                writes.push(Write::set(
                    "event",
                    old,
                    [("status", Value::text("gone_from_its_calendar"))],
                ));
            }
        }
        if pass.seen.len() > MAX_PASS || pass.returned_count() > MAX_PASS_STARTS {
            return Err(CoreError::BadReading(ReadingProblem::PassTooLong));
        }
        save_chunks(&tx, &who, first_writes, now, &mut entries)?;
        save_chunks(&tx, &who, writes, now, &mut entries)?;
        for e in &r.events {
            tx.execute(
                r#"INSERT INTO "calendar_read" ("calendar", "source_id", "changed_at", "link", "starts_at", "ends_at") VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                   ON CONFLICT ("calendar", "source_id") DO UPDATE SET "changed_at" = excluded."changed_at", "link" = excluded."link",
                     "starts_at" = excluded."starts_at", "ends_at" = excluded."ends_at""#,
                params![cal_text, e.source_id, e.changed_at.map(|m| m.to_text()), e.link.as_ref().map(link_for), e.starts_at.as_millis(), e.ends_at.as_millis()],
            )?;
        }
        pass.changed |= !entries.is_empty();

        let mut gone = Vec::new();
        let mut skips_not_judged = Vec::new();
        if last {
            gone = judge_gone(
                &tx,
                &calendar,
                &pass,
                &r,
                &who,
                now,
                &mut entries,
                &mut skips_not_judged,
            )?;
            gone.extend(judge_orphans(
                &tx,
                &calendar,
                &pass,
                &r,
                busy,
                &who,
                now,
                &mut entries,
            )?);
            pass.changed |= !entries.is_empty();
            if !new_calendar {
                let mut values = header;
                let header_changes = !crate::save::changes_nothing(
                    &tx,
                    vec![Write::set("calendar", calendar.clone(), values.clone())],
                )?;
                let read_at = text_value(value_of(&tx, "calendar", &calendar, "read_at")?)
                    .and_then(|s| Moment::parse(&s).ok());
                let stale = read_at.is_none_or(|m| {
                    now.as_millis().saturating_sub(m.as_millis()) > READ_AT_REFRESH_MS
                });
                if pass.changed || header_changes || stale {
                    values.push(("read_at", Value::text(&now.to_text())));
                    save_chunks(
                        &tx,
                        &who,
                        vec![Write::set("calendar", calendar.clone(), values)],
                        now,
                        &mut entries,
                    )?;
                }
            }
            tx.execute(
                r#"DELETE FROM "setting" WHERE "name" = ?1"#,
                [format!("{PASS}{cal_text}")],
            )?;
        } else {
            let json = serde_json::to_string(&pass).map_err(homefellow_protocol::Error::from)?;
            set_setting(&tx, &format!("{PASS}{cal_text}"), &json)?;
        }
        record_extras(&tx, opts, entries.first(), &[])?;
        tx.commit()?;
        Ok(ReadingTaken {
            skips_not_judged,
            calendar: Some(calendar),
            new_calendar,
            taken: true,
            judged: last,
            entries,
            events: matches.into_iter().flatten().collect(),
            gone,
            repeated: false,
        })
    }
}
