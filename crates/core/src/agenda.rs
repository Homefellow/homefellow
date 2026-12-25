//! The agenda: everything on the family calendar between two moments, ready for a screen. Every calendar the
//! household is sent and Homefellow's own events, each occurrence of a repeating event worked out, in the
//! household's zone, ordered for display (flows.md section 4).

use std::collections::HashMap;

use jiff::tz::TimeZone;
use rusqlite::{params, Connection};
use serde::Serialize;

use homefellow_protocol::{EventStart, EventTime, FullDate, Moment, RowId};

use crate::device::Device;
use crate::due::WeekStarts;
use crate::error::{CoreError, Result};
use crate::repeats::{self, Occurrence, OccurrenceChange, RepeatProblem, RepeatRule};
use crate::store::Store;
use crate::SyncResult;

/// The longest range one agenda may cover, in days: a year and a little, for a year's view.
pub const MAX_AGENDA_DAYS: i64 = 400;
/// The most items one agenda returns; past it the agenda says it was cut short.
pub const MAX_AGENDA_ITEMS: usize = 20_000;
/// How far either side of the range an event's times on the wall may lie and still be in it: the widest gap
/// between two zones, with room to spare.
const ZONE_MARGIN_DAYS: i64 = 2;
const MS_PER_DAY: i64 = 86_400_000;

/// What an agenda leaves in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AgendaOptions {
    /// Include events the calendar has as cancelled.
    pub include_cancelled: bool,
    /// Include events gone from their calendar, and Homefellow's own events the family removed.
    pub include_gone: bool,
}

/// The agenda for a range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Agenda {
    /// The zone the times on the wall are in: the household's.
    pub zone: String,
    /// False when the household has no zone, or one the zone database doesn't know, so UTC is used.
    pub zone_known: bool,
    /// What's on, ordered for display: by day, all-day items first, then by when they start and end, then
    /// title.
    pub items: Vec<AgendaItem>,
    /// True when the agenda stopped short of everything in the range, for any reason in `cut_short_because`:
    /// some of what's on may be missing.
    pub cut_short: bool,
    /// Why it stopped short, each reason once.
    pub cut_short_because: Vec<CutShort>,
    /// The repeating events whose occurrences weren't worked out in full (each shown at most at its first
    /// occurrence), in the order of their ids.
    pub not_worked_out: Vec<RowId>,
    /// The household's first day of the week, for laying out weeks.
    pub week_starts: WeekStarts,
}

/// Why an agenda stopped short.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CutShort {
    /// More than `MAX_AGENDA_ITEMS` items.
    TooManyItems,
    /// Working out repeats went past the bound on work, for one event or the agenda as a whole.
    TooMuchWork,
}

/// A person, animal or thing an event is for, or a calendar belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Whom {
    /// Its entity.
    pub entity: RowId,
    /// What the family calls it, if it's there.
    pub name: Option<String>,
    /// Its colour, for a person or an animal that's there: the line beside its events.
    pub colour: Option<&'static str>,
}

/// The calendar an item is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgendaCalendar {
    /// The household's calendar.
    pub id: RowId,
    /// Its name, if this device has its row yet.
    pub name: Option<String>,
    /// Its colour, as the sending device gave it.
    pub colour: Option<String>,
    /// Whose it is; none: shared.
    pub whose: Option<Whom>,
    /// Whose busy times these are: its owner, or for a shared calendar the person of the phone that sends it. None
    /// when neither is known: "Someone is busy".
    pub busy_owner: Option<Whom>,
    /// Its events show times only, with no title, place or notes: it isn't shown as everything (busy only, or
    /// off on the event's own sheet).
    pub busy_only: bool,
}

/// One occurrence on the agenda.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgendaItem {
    /// The event.
    pub event: RowId,
    /// For one occurrence of a repeating event, when it would originally have started (in the event's own
    /// form and zone): what an `event_change` row or a to-do's `before_occurrence` knows it by. None for an
    /// event that doesn't repeat.
    pub occurrence: Option<String>,
    /// When it starts, as an exact moment.
    pub starts_at: Moment,
    /// When it ends, as an exact moment.
    pub ends_at: Moment,
    /// When it starts on the wall in the household's zone, `YYYY-MM-DDTHH:MM`; for an all-day event its first
    /// day, `YYYY-MM-DD`.
    pub starts: String,
    /// When it ends, in the same form; for an all-day event the day after its last day.
    pub ends: String,
    /// Whether it's all day.
    pub all_day: bool,
    /// Its title (this occurrence's own, if it has one). None for a busy-only calendar.
    pub title: Option<String>,
    /// Its place. None for a busy-only calendar.
    pub place: Option<String>,
    /// The calendar it's on; none for Homefellow's own.
    pub calendar: Option<AgendaCalendar>,
    /// Who it's for, in the order of their ids: the people said on the event itself. With nobody said, the
    /// person its calendar belongs to stands in (`calendar.whose`), and on a busy-only calendar that's nobody's
    /// own, the person whose device sends it (`calendar.busy_owner`). Empty: the whole family's.
    pub for_whom: Vec<Whom>,
    /// Whether `for_whom` is the calendar's person standing in, with nobody said on the event itself.
    pub for_whom_from_calendar: bool,
    /// The family's note.
    pub note: Option<String>,
    /// Its kind, picked by the family: `appointment`, `birthday`, …
    pub kind: Option<String>,
    /// `confirmed`, `cancelled` or `gone_from_its_calendar`, if said.
    pub status: Option<String>,
    /// An event of Homefellow's own the family removed (shown only when asked for).
    pub gone: bool,
    /// The rule that made it, if one did: `person.birthday_event`.
    pub made_by: Option<String>,
    /// Whether it's one occurrence of a repeating event.
    pub repeats: bool,
    /// Whether this occurrence was moved from its original time.
    pub moved: bool,
    /// What stopped its occurrences all being worked out: a pattern not understood (then this is its first
    /// occurrence only), or too much work.
    pub repeat_problem: Option<RepeatProblem>,
    /// Its zone, when the zone database doesn't know it; its times are then read in the household's zone.
    pub zone_not_known: Option<String>,
    /// How it repeats, described for a screen to word; none for an event that doesn't repeat.
    pub repeat_rule: Option<RepeatRule>,
    /// The calendar event's own notes (this occurrence's own, where it has them), kept apart from the family's
    /// `note`. None for a busy-only calendar.
    pub calendar_notes: Option<String>,
    /// The notes were longer than `calendar::MAX_NOTES` characters and were cut there.
    pub calendar_notes_cut: bool,
}

impl Agenda {
    /// Hide only a rule-made birthday which a visible calendar shows as that person's birthday that day: a
    /// visible, uncancelled, single-day, all-day import starting then, with birthday evidence (its kind, or a
    /// title saying birthday or "turns 9"), naming that person by its own tags, or else by a whole name in its
    /// title that no other birthday that day shares. A calendar's owner standing in is no evidence. On any doubt,
    /// or tags that conflict, the generated birthday stays. Keep the occurrence in the store for reminders,
    /// linked tasks and other readers.
    pub fn for_display(mut self) -> Self {
        use crate::birthdays::BIRTHDAY_RULE;

        let generated = |item: &AgendaItem| {
            item.all_day
                && item.calendar.is_none()
                && item.made_by.as_deref() == Some(BIRTHDAY_RULE)
        };
        // Most ranges contain no birthday. Index only dates that need a comparison: each generated birthday's
        // people, with their names as titles are compared.
        let mut birthdays: HashMap<String, Vec<(RowId, String)>> = HashMap::new();
        for item in self.items.iter().filter(|item| generated(item)) {
            let day = birthdays.entry(item.starts.clone()).or_default();
            for p in &item.for_whom {
                let name = p.name.as_deref().map(birthday_text).unwrap_or_default();
                day.push((p.entity.clone(), name));
            }
        }
        if birthdays.is_empty() {
            return self;
        }
        let mut shown_elsewhere: std::collections::HashSet<(String, RowId)> = Default::default();
        for item in &self.items {
            let Some(day) = birthdays.get(&item.starts) else {
                continue;
            };
            if !item.all_day
                || item.gone
                || item.status.as_deref() == Some("cancelled")
                || item.calendar.as_ref().is_none_or(|c| c.busy_only)
                || !one_day(&item.starts, &item.ends)
            {
                continue;
            }
            let title = item.title.as_deref().map(birthday_text);
            if item.kind.as_deref() != Some("birthday")
                && !title.as_deref().is_some_and(birthday_title)
            {
                continue;
            }
            // Whose birthday its title names, by whole names: each name's people.
            let named: Vec<&RowId> = match &title {
                Some(title) => day
                    .iter()
                    .filter(|(_, name)| !name.is_empty() && names_person(title, name))
                    .map(|(id, _)| id)
                    .collect(),
                None => Vec::new(),
            };
            let whose = if !item.for_whom_from_calendar && !item.for_whom.is_empty() {
                // Its own tags say whose: one person, whom no other name in the title contradicts.
                match item.for_whom.as_slice() {
                    [one] if named.iter().all(|id| **id == one.entity) => Some(one.entity.clone()),
                    _ => None,
                }
            } else {
                match named.as_slice() {
                    [one] => Some((*one).clone()),
                    _ => None,
                }
            };
            if let Some(id) = whose.filter(|id| day.iter().any(|(p, _)| p == id)) {
                shown_elsewhere.insert((item.starts.clone(), id));
            }
        }
        self.items.retain(|item| {
            !generated(item)
                || item.for_whom.is_empty()
                || !item
                    .for_whom
                    .iter()
                    .all(|p| shown_elsewhere.contains(&(item.starts.clone(), p.entity.clone())))
        });
        self
    }
}

/// A single all-day date: the next day's exclusive end, or the equal bounds older calendars sent.
fn one_day(starts: &str, ends: &str) -> bool {
    starts == ends
        || FullDate::parse(starts)
            .ok()
            .and_then(|d| crate::rounds::add_days(d, 1))
            .is_some_and(|next| next.to_text() == ends)
}

/// A title that says it's a birthday: "birthday", "bday", "b-day", or "turns" and an age. Words only, so
/// a party or a trip is not one.
fn birthday_title(title: &str) -> bool {
    let words: Vec<&str> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    words.iter().enumerate().any(|(i, w)| {
        let next = words.get(i + 1).copied();
        matches!(*w, "birthday" | "birthdays" | "bday" | "bdays")
            || (*w == "b" && next == Some("day"))
            || (*w == "turns" && next.is_some_and(|n| n.chars().all(|c| c.is_ascii_digit())))
    })
}

fn birthday_text(value: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    value.trim().to_lowercase().nfc().collect()
}

// A whole name, including spaces or punctuation. Keep the V1 calendar spelling
// "Noras birthday" as well as "Nora's birthday". Never match Jo in "Banjo's".
fn names_person(title: &str, name: &str) -> bool {
    title.match_indices(name).any(|(start, name)| {
        let before = &title[..start];
        let after = &title[start + name.len()..];
        !before.ends_with(char::is_alphanumeric)
            && !after
                .strip_prefix('s')
                .unwrap_or(after)
                .starts_with(char::is_alphanumeric)
    })
}

/// One event as the table holds it, with what the agenda needs.
pub(crate) struct EventRow {
    pub(crate) id: String,
    title: Option<String>,
    kind: Option<String>,
    pub(crate) time: EventTime,
    place: Option<String>,
    note: Option<String>,
    status: Option<String>,
    pub(crate) calendar: Option<String>,
    made_by: Option<String>,
    gone: bool,
    /// The calendar event's own notes, and whether they were cut.
    calendar_notes: Option<(String, bool)>,
}

/// A calendar as the table holds it.
pub(crate) struct CalendarRow {
    name: Option<String>,
    colour: Option<String>,
    whose: Option<String>,
    pub(crate) shown_as: Option<String>,
    pub(crate) gone: bool,
    /// The person of the device that sends it, for a shared calendar's busy times.
    sender_person: Option<String>,
}

fn text(v: rusqlite::types::ValueRef<'_>) -> Option<String> {
    match v {
        rusqlite::types::ValueRef::Text(t) => Some(String::from_utf8_lossy(t).into_owned()),
        _ => None,
    }
}

fn start(v: Option<String>) -> Option<EventStart> {
    EventStart::parse(&v?).ok()
}

pub(crate) const EVENT_COLUMNS: &str = r#""id", "title", "kind", "starts", "ends", "all_day", "time_zone", "repeats", "place", "note", "status", "calendar", "made_by", "gone", "calendar_notes", "calendar_notes_cut""#;

pub(crate) fn event_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EventRow> {
    let t = |i: usize| r.get_ref(i).map(text);
    Ok(EventRow {
        id: t(0)?.unwrap_or_default(),
        title: t(1)?,
        kind: t(2)?,
        time: EventTime {
            starts: start(t(3)?),
            ends: start(t(4)?),
            all_day: r.get::<_, Option<i64>>(5).ok().flatten().map(|b| b == 1),
            time_zone: t(6)?,
            repeats: t(7)?,
        },
        place: t(8)?,
        note: t(9)?,
        status: t(10)?,
        calendar: t(11)?,
        made_by: t(12)?,
        gone: r.get::<_, Option<i64>>(13).ok().flatten() == Some(1),
        calendar_notes: t(14)?.map(|n| (n, r.get::<_, Option<i64>>(15).ok().flatten() == Some(1))),
    })
}

/// The day, `YYYY-MM-DD`, a moment falls on in UTC, moved by some days.
fn utc_day(ms: i64, days: i64) -> String {
    let ms = ms
        .saturating_add(days.saturating_mul(MS_PER_DAY))
        .clamp(0, 253_402_300_799_999);
    Moment::from_millis(ms)
        .map(|m| m.to_text()[..10].to_owned())
        .unwrap_or_default()
}

/// The events that may have an occurrence in the range: every repeating one, and those whose times on the
/// wall come near it.
fn candidates(conn: &Connection, from: i64, to: i64) -> Result<Vec<EventRow>> {
    let (low, high) = (
        utc_day(from, -ZONE_MARGIN_DAYS),
        utc_day(to, ZONE_MARGIN_DAYS + 1),
    );
    let mut out: Vec<EventRow> = conn
        .prepare_cached(&format!(
            r#"SELECT {EVENT_COLUMNS} FROM "event" WHERE "repeats" IS NOT NULL"#
        ))?
        .query_map([], event_row)?
        .collect::<rusqlite::Result<_>>()?;
    let near = conn
        .prepare_cached(&format!(
            r#"SELECT {EVENT_COLUMNS} FROM "event" WHERE "repeats" IS NULL AND "starts" < ?2 AND ("ends" >= ?1 OR ("ends" IS NULL AND "starts" >= ?1))"#
        ))?
        .query_map(params![low, high], event_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    out.extend(near);
    Ok(out)
}

/// An event's `event_change` rows that are there and not gone, as working out its occurrences takes them.
pub(crate) fn changes_of(conn: &Connection, event: &str) -> Result<Vec<OccurrenceChange>> {
    type Cells = ([Option<String>; 7], bool);
    let rows: Vec<Cells> = conn
        .prepare_cached(
            r#"SELECT "original_start", "what", "starts", "ends", "title", "place", "calendar_notes", "calendar_notes_cut" FROM "event_change" WHERE "event" = ?1 AND "gone" IS NOT 1"#,
        )?
        .query_map([event], |r| {
            let t = |i: usize| r.get_ref(i).map(text);
            Ok(([t(0)?, t(1)?, t(2)?, t(3)?, t(4)?, t(5)?, t(6)?], r.get::<_, Option<i64>>(7).ok().flatten() == Some(1)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter_map(
            |([original, what, starts, ends, title, place, notes], cut)| {
                let original_start = start(original)?;
                let time = match (start(starts), start(ends)) {
                    (Some(s), Some(e)) => Some((s, e)),
                    _ => None,
                };
                Some(OccurrenceChange {
                    original_start,
                    skipped: what.as_deref() == Some("skipped"),
                    time,
                    title,
                    place,
                    notes: notes.map(|n| (n, cut)),
                })
            },
        )
        .collect())
}

/// Who each event is for: entity ids, in order, of the `event_for` rows that are there and not gone.
pub(crate) fn for_whom(conn: &Connection, event: &str) -> Result<Vec<String>> {
    Ok(conn
        .prepare_cached(r#"SELECT "entity" FROM "event_for" WHERE "event" = ?1 AND "gone" IS NOT 1 AND "entity" IS NOT NULL ORDER BY "entity""#)?
        .query_map([event], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// The household's zone: its name, the zone, and whether it's known.
pub(crate) fn household_zone(conn: &Connection) -> Result<(String, TimeZone, bool)> {
    let name: Option<String> = conn
        .query_row(
            r#"SELECT "time_zone" FROM "household" WHERE "id" = 'household'"#,
            [],
            |r| r.get_ref(0).map(text),
        )
        .or_else(|e| {
            if e == rusqlite::Error::QueryReturnedNoRows {
                Ok(None)
            } else {
                Err(e)
            }
        })?;
    match name.as_deref().and_then(repeats::zone) {
        Some(z) => Ok((name.unwrap_or_default(), z, true)),
        None => Ok(("UTC".to_owned(), TimeZone::UTC, false)),
    }
}

impl Store {
    /// Everything on the family calendar that overlaps `from..to` (`to` not included), across every calendar
    /// the household is sent and Homefellow's own events: each occurrence of a repeating event apart, with its
    /// exact moments and its times on the wall in the household's zone, the calendar it's on, who it's for, the
    /// family's note and kind. An event from a busy-only calendar comes with no title or place; one from a
    /// calendar shown as off, or a calendar that's gone, not at all. Cancelled and gone events are left out
    /// unless asked for. Refused with `BadAgendaRange` for a range that's empty, backwards or longer than
    /// `MAX_AGENDA_DAYS`.
    pub fn agenda(&self, from: Moment, to: Moment, opts: &AgendaOptions) -> Result<Agenda> {
        let (from, to) = (from.as_millis(), to.as_millis());
        if to <= from || to - from > MAX_AGENDA_DAYS * MS_PER_DAY {
            return Err(CoreError::BadAgendaRange);
        }
        let conn = &self.conn;
        let (zone_name, hz, zone_known) = household_zone(conn)?;
        let calendars = calendar_rows(conn)?;
        let names = entity_names(conn)?;
        let mut zones: HashMap<String, Option<TimeZone>> = HashMap::new();
        let mut items = Vec::new();
        let mut because: Vec<CutShort> = Vec::new();
        let mut not_worked_out: Vec<RowId> = Vec::new();
        let mut budget = repeats::MAX_DAYS_LOOKED_AT_IN_ALL;
        for e in candidates(conn, from, to)? {
            let Ok(event) = RowId::parse(&e.id) else {
                continue;
            };
            if e.gone && !opts.include_gone {
                continue;
            }
            match e.status.as_deref() {
                Some("cancelled") if !opts.include_cancelled => continue,
                Some("gone_from_its_calendar") if !opts.include_gone => continue,
                _ => {}
            }
            let cal = e.calendar.as_deref().map(|c| (c, calendars.get(c)));
            if let Some((_, Some(c))) = cal {
                if c.gone || c.shown_as.as_deref() == Some("off") {
                    continue;
                }
            }
            let calendar = cal.and_then(|(id, row)| agenda_calendar(id, row, &names));
            let (zone, zone_not_known) = event_zone(&e.time, &hz, &mut zones);
            let changes = if e.time.repeats.is_some() {
                changes_of(conn, &e.id)?
            } else {
                Vec::new()
            };
            let room = MAX_AGENDA_ITEMS.saturating_sub(items.len());
            if room == 0 {
                because.push(CutShort::TooManyItems);
                break;
            }
            let worked =
                repeats::occurrences_within(&e.time, &zone, &changes, from, to, room, &mut budget);
            if worked.occurrences.is_empty()
                && !matches!(
                    worked.problem,
                    Some(RepeatProblem::TooMuchWork | RepeatProblem::TooMany)
                )
            {
                continue;
            }
            match worked.problem {
                Some(RepeatProblem::TooMany) => because.push(CutShort::TooManyItems),
                Some(RepeatProblem::TooMuchWork) => {
                    because.push(CutShort::TooMuchWork);
                    not_worked_out.push(event.clone());
                }
                _ => {}
            }
            let (for_whom, for_whom_from_calendar) =
                whom_for(conn, &e.id, calendar.as_ref(), &names)?;
            let series = Series {
                event: event.clone(),
                for_whom,
                for_whom_from_calendar,
                repeat_rule: repeats::describe(&e.time, &zone),
                calendar,
                zone_not_known,
                repeats: worked.repeats,
                problem: worked
                    .problem
                    .clone()
                    .filter(|p| *p != RepeatProblem::TooMany),
            };
            items.extend(
                worked
                    .occurrences
                    .into_iter()
                    .filter_map(|o| series.item(&e, &hz, o)),
            );
        }
        items.sort_by(|a, b| display_key(a).cmp(&display_key(b)));
        if items.len() > MAX_AGENDA_ITEMS {
            items.truncate(MAX_AGENDA_ITEMS);
            because.push(CutShort::TooManyItems);
        }
        because.sort_unstable();
        because.dedup();
        not_worked_out.sort();
        not_worked_out.dedup();
        Ok(Agenda {
            zone: zone_name,
            zone_known,
            items,
            cut_short: !because.is_empty(),
            cut_short_because: because,
            not_worked_out,
            week_starts: self.week_starts()?,
        })
    }
}

/// Every calendar's row, by id: what an item shows of its calendar.
/// On a family screen, each calendar is shown as the screen's own setting says, never more than the calendar's
/// sender shares: off over busy only over everything.
pub(crate) fn calendar_rows(conn: &Connection) -> Result<HashMap<String, CalendarRow>> {
    let mut rows: HashMap<String, CalendarRow> = conn
        .prepare_cached(
            r#"SELECT c."id", c."name", c."colour", c."whose", c."shown_as", c."gone", d."person" FROM "calendar" c
               LEFT JOIN "device" d ON d."id" = c."sent_by""#,
        )?
        .query_map([], |r| {
            let t = |i: usize| r.get_ref(i).map(text);
            Ok((
                t(0)?.unwrap_or_default(),
                CalendarRow { name: t(1)?, colour: t(2)?, whose: t(3)?, shown_as: t(4)?, gone: r.get::<_, Option<i64>>(5)? == Some(1), sender_person: t(6)? },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    if crate::family_screen::on_family_screen(conn)? {
        let me = crate::limits::me(conn)?.to_text();
        let chosen: Vec<(String, String)> = conn
            .prepare_cached(r#"SELECT "calendar", "shown_as" FROM "screen_calendar" WHERE "device" = ?1 AND "gone" IS NOT 1 AND "shown_as" IS NOT NULL"#)?
            .query_map([&me], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let rank = |s: Option<&str>| match s {
            Some("everything") => 0,
            Some("busy_only") => 1,
            _ => 2,
        };
        for (calendar, shown) in chosen {
            if let Some(c) = rows.get_mut(&calendar) {
                if rank(Some(&shown)) > rank(c.shown_as.as_deref()) {
                    c.shown_as = Some(shown);
                }
            }
        }
    }
    Ok(rows)
}

/// Every entity's name, by id, gone ones included, and each person's and animal's colour: who an item is for,
/// whose calendar it's on.
pub(crate) struct Names {
    names: HashMap<String, Option<String>>,
    colours: std::collections::BTreeMap<RowId, crate::colours::Colour>,
}

pub(crate) fn entity_names(conn: &Connection) -> Result<Names> {
    let names = conn
        .prepare_cached(r#"SELECT "id", "name" FROM "entity""#)?
        .query_map([], |r| {
            Ok((
                r.get_ref(0).map(text)?.unwrap_or_default(),
                r.get_ref(1).map(text)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Names {
        names,
        colours: crate::colours::colours_of(conn)?,
    })
}

/// An entity as an item names it.
pub(crate) fn whom_of(names: &Names, id: &str) -> Option<Whom> {
    RowId::parse(id).ok().map(|entity| Whom {
        name: names.names.get(id).cloned().flatten(),
        colour: names.colours.get(&entity).map(|c| c.colour),
        entity,
    })
}

/// Who an event is for, and whether its calendar's person is standing in. The people said on the event itself
/// come first (its `event_for` rows, whoever they name). With nobody said, an event belongs to the person its
/// calendar belongs to; on a busy-only calendar that's nobody's own, to the person whose device sends it, the
/// one "Jo is busy" names. One rule, here, so every screen files and colours an event the same way.
pub(crate) fn whom_for(
    conn: &Connection,
    event: &str,
    calendar: Option<&AgendaCalendar>,
    names: &Names,
) -> Result<(Vec<Whom>, bool)> {
    let said = for_whom(conn, event)?;
    if !said.is_empty() {
        return Ok((
            said.iter().filter_map(|id| whom_of(names, id)).collect(),
            false,
        ));
    }
    let stands_in = calendar.and_then(|c| {
        c.whose
            .clone()
            .or_else(|| c.busy_owner.clone().filter(|_| c.busy_only))
    });
    Ok(match stands_in {
        Some(person) => (vec![person], true),
        None => (Vec::new(), false),
    })
}

/// The calendar an item is on, from its row if this device has it.
pub(crate) fn agenda_calendar(
    id: &str,
    row: Option<&CalendarRow>,
    names: &Names,
) -> Option<AgendaCalendar> {
    Some(AgendaCalendar {
        id: RowId::parse(id).ok()?,
        name: row.and_then(|c| c.name.clone()),
        colour: row.and_then(|c| c.colour.clone()),
        whose: row
            .and_then(|c| c.whose.as_deref())
            .and_then(|w| whom_of(names, w)),
        busy_owner: row
            .and_then(|c| c.whose.as_deref().or(c.sender_person.as_deref()))
            .and_then(|w| whom_of(names, w)),
        // Title, place and notes show only while the calendar is shown as everything: busy only and off both hide
        // them, whatever was sent before (formats section 12).
        busy_only: row.is_some_and(|c| c.shown_as.as_deref() != Some("everything")),
    })
}

/// The zone an event's times are worked out in, and its own zone's name when the database doesn't know it. An
/// all-day event covers the household's days; one at a time is in its own zone.
pub(crate) fn event_zone(
    time: &EventTime,
    hz: &TimeZone,
    zones: &mut HashMap<String, Option<TimeZone>>,
) -> (TimeZone, Option<String>) {
    let all_day = matches!(time.starts, Some(EventStart::Day(_)));
    match (&time.time_zone, all_day) {
        (Some(name), false) => match zones
            .entry(name.clone())
            .or_insert_with(|| repeats::zone(name))
        {
            Some(z) => (z.clone(), None),
            None => (hz.clone(), Some(name.clone())),
        },
        _ => (hz.clone(), None),
    }
}

/// What every item of one event shares.
pub(crate) struct Series {
    pub(crate) event: RowId,
    pub(crate) calendar: Option<AgendaCalendar>,
    pub(crate) for_whom: Vec<Whom>,
    pub(crate) for_whom_from_calendar: bool,
    pub(crate) zone_not_known: Option<String>,
    pub(crate) repeats: bool,
    pub(crate) problem: Option<RepeatProblem>,
    pub(crate) repeat_rule: Option<RepeatRule>,
}

impl Series {
    /// One occurrence as an item, its times on the wall in the household's zone `hz`. None for an occurrence
    /// whose moments aren't ones.
    pub(crate) fn item(&self, e: &EventRow, hz: &TimeZone, o: Occurrence) -> Option<AgendaItem> {
        let all_day = matches!(e.time.starts, Some(EventStart::Day(_)));
        let busy_only = self.calendar.as_ref().is_some_and(|c| c.busy_only);
        let (Ok(starts_at), Ok(ends_at)) = (
            Moment::from_millis(o.starts_at),
            Moment::from_millis(o.ends_at),
        ) else {
            return None;
        };
        let (starts, ends) = if all_day {
            (o.starts.to_text(), o.ends.to_text())
        } else {
            (
                repeats::wall_text(hz, o.starts_at).unwrap_or_default(),
                repeats::wall_text(hz, o.ends_at).unwrap_or_default(),
            )
        };
        let (title, place) = if busy_only {
            (None, None)
        } else {
            (
                o.title.or_else(|| e.title.clone()),
                o.place.or_else(|| e.place.clone()),
            )
        };
        // Busy only shows times: never notes, even ones read before it was.
        let notes = if busy_only {
            None
        } else {
            o.notes.or_else(|| e.calendar_notes.clone())
        };
        Some(AgendaItem {
            event: self.event.clone(),
            occurrence: self.repeats.then(|| o.original_start.to_text()),
            starts_at,
            ends_at,
            starts,
            ends,
            all_day,
            title,
            place,
            calendar: self.calendar.clone(),
            for_whom: self.for_whom.clone(),
            for_whom_from_calendar: self.for_whom_from_calendar,
            note: if busy_only { None } else { e.note.clone() },
            kind: e.kind.clone(),
            status: e.status.clone(),
            gone: e.gone,
            made_by: e.made_by.clone(),
            repeats: self.repeats,
            moved: o.moved,
            repeat_problem: self.problem.clone(),
            zone_not_known: self.zone_not_known.clone(),
            repeat_rule: self.repeat_rule.clone(),
            calendar_notes_cut: notes.as_ref().is_some_and(|(_, cut)| *cut),
            calendar_notes: notes.map(|(n, _)| n),
        })
    }
}

/// The order for display: the day it starts on in the household's zone, all-day items first, then when it
/// starts and ends, its title, and its event and occurrence so the order is the same every time.
fn display_key(i: &AgendaItem) -> (&str, bool, i64, i64, Option<&str>, String, Option<&str>) {
    (
        i.starts.get(..10).unwrap_or(&i.starts),
        !i.all_day,
        i.starts_at.as_millis(),
        i.ends_at.as_millis(),
        i.title.as_deref(),
        i.event.to_text(),
        i.occurrence.as_deref(),
    )
}

impl Store {
    /// The household's week holding `day`, from the midnight it starts on (Sunday or Monday, as the household
    /// says) to the midnight a week later, in the household's zone: the range for a week's agenda.
    pub fn week_around(&self, day: FullDate) -> Result<(Moment, Moment)> {
        let start = self
            .week_starts()?
            .week_of(day)
            .ok_or(CoreError::BadAgendaRange)?;
        let end = crate::rounds::add_days(start, 7).ok_or(CoreError::BadAgendaRange)?;
        let (_, hz, _) = household_zone(&self.conn)?;
        let at = |d: FullDate| {
            repeats::day_start(&hz, d)
                .and_then(|ms| Moment::from_millis(ms).ok())
                .ok_or(CoreError::BadAgendaRange)
        };
        Ok((at(start)?, at(end)?))
    }
}

impl Device {
    /// The household's week holding a day (`Store::week_around`).
    pub fn week_around(&self, day: FullDate) -> SyncResult<(Moment, Moment)> {
        Ok(self.store().week_around(day)?)
    }

    /// The agenda for a range (`Store::agenda`).
    pub fn agenda(&self, from: Moment, to: Moment, opts: &AgendaOptions) -> SyncResult<Agenda> {
        Ok(self.store().agenda(from, to, opts)?)
    }
}
