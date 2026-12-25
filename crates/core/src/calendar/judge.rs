//! Judging gone events, skipped occurrences, and leftover orphans from a previous sender at the end of a pass.

use std::collections::{BTreeMap, BTreeSet};

use jiff::tz::TimeZone;
use rusqlite::{params, Connection, OptionalExtension};

use homefellow_protocol::{EntryId, EventStart, EventTime, Moment, RowId, Value};

use super::reading::{Checked, Pass};
use super::{is_there, save_chunks, text_value, value_of, wall, SkipsNotJudged, SkipsWhy};
use crate::agenda::{changes_of, household_zone};
use crate::error::Result;
use crate::repeats::{self, OccurrenceChange, RepeatProblem};
use crate::save::{Who, Write};

/// The most occurrences of one pass the core works out to find which were skipped, in all.
const MAX_SKIP_WORK: usize = 200_000;

/// An event's time as the record has it, the zone its times are in (its own, else the household's), and its
/// changed and skipped occurrences: what working out its occurrences needs. None when it has no time, or its
/// zone isn't one the database knows.
fn series(
    conn: &Connection,
    event: &RowId,
) -> Result<Option<(EventTime, TimeZone, Vec<OccurrenceChange>)>> {
    let Some(time) =
        value_of(conn, "event", event, "time")?.and_then(|v| EventTime::from_value(&v).ok())
    else {
        return Ok(None);
    };
    let zone = match &time.time_zone {
        Some(name) => match repeats::zone(name) {
            Some(z) => z,
            None => return Ok(None),
        },
        None => household_zone(conn)?.1,
    };
    let changes = if time.repeats.is_some() {
        changes_of(conn, &event.to_text())?
    } else {
        Vec::new()
    };
    Ok(Some((time, zone, changes)))
}

/// Whether a repeating event, as the record has it, has an occurrence lying wholly inside `from..to` (exact
/// moments in milliseconds). None when its pattern isn't worked out, so the caller falls back to its first
/// occurrence.
fn repeats_inside(
    conn: &Connection,
    event: &RowId,
    from: i64,
    to: i64,
    budget: &mut u64,
) -> Result<Option<bool>> {
    let Some((time, zone, changes)) = series(conn, event)? else {
        return Ok(None);
    };
    if time.repeats.is_none() {
        return Ok(None);
    }
    let worked = repeats::occurrences_within(&time, &zone, &changes, from, to, 4000, budget);
    if matches!(
        worked.problem,
        Some(RepeatProblem::PatternNotUnderstood { .. } | RepeatProblem::TooMuchWork)
    ) {
        return Ok(None);
    }
    Ok(Some(
        worked
            .occurrences
            .iter()
            .any(|o| o.starts_at >= from && o.ends_at <= to),
    ))
}

/// At the end of a pass: what this device read from this calendar before and the pass didn't see is marked
/// gone from it, if it's still on this calendar and the calendar would have returned it: an event that
/// doesn't repeat (or whose pattern isn't worked out) if it lies wholly inside the pass's range by the exact
/// moments last read; a repeating series if any of its occurrences does, wherever its first one is. Of a
/// repeating event the pass saw whose returned occurrences were listed in every part, an occurrence the
/// pattern makes wholly inside the range that the calendar didn't return is recorded as skipped. And an
/// occurrence this device knows of, of an event the pass saw, that's no longer reported is marked gone if its
/// original start, and its new start if it was moved, are inside the range with a day to spare each side
/// (nothing here knows their exact moments); a skipped one only when the pass listed what was returned.
#[allow(clippy::too_many_arguments)]
pub(super) fn judge_gone(
    conn: &Connection,
    calendar: &RowId,
    pass: &Pass,
    r: &Checked,
    who: &Who,
    now: Moment,
    entries: &mut Vec<EntryId>,
    unjudged: &mut Vec<SkipsNotJudged>,
) -> Result<Vec<RowId>> {
    let cal_text = calendar.to_text();
    let before: Vec<(String, Option<i64>, Option<i64>)> = conn
        .prepare(r#"SELECT "source_id", "starts_at", "ends_at" FROM "calendar_read" WHERE "calendar" = ?1 ORDER BY "source_id""#)?
        .query_map([&cal_text], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let (from_at, to_at) = (r.from_at.as_millis(), r.to_at.as_millis());
    let mut writes = Vec::new();
    let mut gone = Vec::new();
    let mut budget = repeats::MAX_DAYS_LOOKED_AT_IN_ALL;
    for (sid, starts_at, ends_at) in before
        .into_iter()
        .filter(|(s, _, _)| !pass.seen.contains(s))
    {
        let source_row = RowId::event_source(calendar, &sid);
        let event = text_value(value_of(conn, "event_source", &source_row, "event")?)
            .and_then(|s| RowId::parse(&s).ok());
        let forget = || {
            conn.execute(
                r#"DELETE FROM "calendar_read" WHERE "calendar" = ?1 AND "source_id" = ?2"#,
                params![cal_text, sid],
            )
        };
        let Some(event) = event.filter(|e| !pass.events.contains(&e.to_text())) else {
            forget()?;
            continue;
        };
        let inside = match repeats_inside(conn, &event, from_at, to_at, &mut budget)? {
            Some(inside) => inside,
            None => match (starts_at, ends_at) {
                (Some(s), Some(e)) => s >= from_at && e <= to_at,
                _ => false,
            },
        };
        if !inside {
            continue;
        }
        forget()?;
        let on_this = text_value(value_of(conn, "event", &event, "calendar")?).as_deref()
            == Some(cal_text.as_str());
        if on_this && is_there(conn, "event", &event)? {
            writes.push(Write::set(
                "event",
                event.clone(),
                [("status", Value::text("gone_from_its_calendar"))],
            ));
            gone.push(event);
        }
    }
    let skipped = judge_skipped(
        conn,
        pass,
        from_at,
        to_at,
        &mut writes,
        &mut budget,
        unjudged,
    )?;
    for event in &pass.events {
        let listed = pass.returned.get(event).is_some_and(Option::is_some);
        let rows: Vec<(String, String, Option<String>, Option<String>)> = conn
            .prepare_cached(r#"SELECT "id", "original_start", "what", "starts" FROM "event_change" WHERE "event" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#)?
            .query_map([event], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let inside =
            |t: &str| EventStart::parse(t).is_ok_and(|t| wall(t).0 > r.from && wall(t).0 < r.to);
        for (id, start, what, moved_to) in rows {
            if pass.changes.contains(&id)
                || skipped.contains(&id)
                || (what.as_deref() == Some("skipped") && !listed)
            {
                continue;
            }
            // Moved out of the range, the phone can't report it: only one moved within the range is judged.
            if inside(&start) && moved_to.as_deref().is_none_or(inside) {
                writes.push(Write::gone("event_change", RowId::parse(&id)?));
            }
        }
    }
    save_chunks(conn, who, writes, now, entries)?;
    Ok(gone)
}

/// For each repeating event the pass saw with its returned occurrences listed in every part: each occurrence
/// its pattern makes wholly inside the range, by its original exact moment, that the calendar didn't return
/// is recorded as skipped, unless a moved or changed row already stands for it (its new time may be outside the
/// range), or its original time is in an hour the clocks skip or repeat (where a phone and this core may
/// place it differently). Nothing is judged for a series whose list is empty, lists a start the pattern doesn't
/// make, or whose pattern isn't worked out or is past the bound: it's said in `unjudged` instead. Returns the
/// `event_change` rows that stand as skipped now, so they aren't marked gone.
fn judge_skipped(
    conn: &Connection,
    pass: &Pass,
    from: i64,
    to: i64,
    writes: &mut Vec<Write>,
    budget: &mut u64,
    unjudged: &mut Vec<SkipsNotJudged>,
) -> Result<BTreeSet<String>> {
    let mut kept = BTreeSet::new();
    let mut work = 0usize;
    for (event_text, listed) in &pass.returned {
        let (Some(listed), Ok(event)) = (listed, RowId::parse(event_text)) else {
            continue;
        };
        let Some((time, zone, _)) = series(conn, &event)? else {
            continue;
        };
        if time.repeats.is_none() {
            continue;
        }
        let mut not = |why: SkipsWhy| {
            unjudged.push(SkipsNotJudged {
                event: event.clone(),
                why,
            })
        };
        if listed.is_empty() {
            not(SkipsWhy::EmptyList);
            continue;
        }
        let worked = repeats::occurrences_within(
            &time,
            &zone,
            &[],
            from,
            to,
            MAX_SKIP_WORK.saturating_sub(work),
            budget,
        );
        work = work.saturating_add(worked.occurrences.len());
        match worked.problem {
            None => {}
            Some(RepeatProblem::PatternNotUnderstood { .. }) => {
                not(SkipsWhy::PatternNotUnderstood);
                continue;
            }
            Some(_) => {
                not(SkipsWhy::TooMuchWork);
                continue;
            }
        }
        let made: Vec<(i64, bool)> = worked
            .occurrences
            .iter()
            .map(|o| (o.starts_at, repeats::starts_clearly(o, &zone)))
            .collect();
        // A listed start the pattern doesn't make (within the hour, where the clocks change) means the list
        // or the pattern isn't what this core thinks: nothing is guessed.
        let known = |m: i64| {
            made.iter()
                .any(|(at, clear)| *at == m || (!clear && (at - m).abs() <= 3_600_000))
        };
        if listed.iter().any(|m| !known(*m)) {
            not(SkipsWhy::StartNotInPattern);
            continue;
        }
        for o in worked
            .occurrences
            .iter()
            .filter(|o| o.starts_at >= from && o.ends_at <= to)
        {
            if listed.contains(&o.starts_at) || !repeats::starts_clearly(o, &zone) {
                continue;
            }
            let original = o.original_start.to_text();
            let row = RowId::event_change(&event, &o.original_start);
            let there = is_there(conn, "event_change", &row)?
                && value_of(conn, "event_change", &row, "gone")? == Some(Value::Bool(false));
            let what = text_value(value_of(conn, "event_change", &row, "what")?);
            if there && what.as_deref() != Some("skipped") {
                continue;
            }
            kept.insert(row.to_text());
            if !there || what.as_deref() != Some("skipped") {
                writes.push(Write::add_with_id(
                    "event_change",
                    row,
                    [
                        ("event", Value::text(event_text)),
                        ("original_start", Value::text(&original)),
                        ("what", Value::text("skipped")),
                        ("time", Value::Null),
                        ("title", Value::Null),
                        ("place", Value::Null),
                        ("calendar_notes", Value::Null),
                        ("calendar_notes_cut", Value::Null),
                    ],
                ));
            }
        }
    }
    Ok(kept)
}

/// The event a device that sent this calendar before recorded for this calendar id in `event_source` (its
/// changes stop counting once another device sends the calendar), if that event is there. Only changes from a
/// device that once named itself as this calendar's sender are looked at.
pub(super) fn former_source(
    conn: &Connection,
    calendar: &RowId,
    source_id: &str,
) -> Result<Option<RowId>> {
    let row = RowId::event_source(calendar, source_id).to_text();
    let found: Option<String> = conn
        .query_row(
            r#"SELECT c."value" FROM "change" c JOIN "log" l ON l."id" = c."log" JOIN "entry_state" s ON s."log" = c."log"
               WHERE c."table" = 'event_source' AND c."row" = ?1 AND c."column" = 'event' AND s."state" = 'kept' AND s."held" = 0
                 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")
                 AND l."device" IN (SELECT l2."device" FROM "change" c2 JOIN "log" l2 ON l2."id" = c2."log"
                                    WHERE c2."table" = 'calendar' AND c2."row" = ?2 AND c2."column" = 'sent_by' AND c2."value" = json_quote(l2."device"))
               ORDER BY s."clock" DESC LIMIT 1"#,
            params![row, calendar.to_text()],
            |r| r.get(0),
        )
        .optional()?;
    let Some(event) = found
        .and_then(|v| text_value(Value::parse(&v).ok()))
        .and_then(|s| RowId::parse(&s).ok())
    else {
        return Ok(None);
    };
    Ok(is_there(conn, "event", &event)?.then_some(event))
}

/// The events left over from a device that sent this calendar before: read from it by some device (a standing
/// change in `event_source` names them, for this calendar) but mapped by no `event_source` row that's there,
/// and still there with this calendar or none as theirs. After another device takes over a calendar its
/// events are all like this until it reads them; otherwise there are none. An event added in Homefellow and
/// not yet read back is never one (no `event_source` change names it).
pub(super) fn orphans(conn: &Connection, calendar: &RowId) -> Result<Vec<RowId>> {
    let cal_text = calendar.to_text();
    // Only a calendar some other device once sent can have any: a quick look at its `sent_by` line.
    let sender = value_of(conn, "calendar", calendar, "sent_by")?
        .map(|v| v.to_json_text())
        .transpose()?;
    let others: bool = conn
        .prepare_cached(r#"SELECT EXISTS (SELECT 1 FROM "change" WHERE "table" = 'calendar' AND "row" = ?1 AND "column" = 'sent_by' AND "value" IS NOT ?2)"#)?
        .query_row(params![cal_text, sender], |r| r.get(0))?;
    if !others {
        return Ok(Vec::new());
    }
    let cal_json = Value::text(&cal_text).to_json_text()?;
    // The `event_source` rows for this calendar (by the index on their calendar part), and the events their
    // standing changes name.
    let named: BTreeSet<String> = conn
        .prepare_cached(
            r#"SELECT c."value" FROM "change" c JOIN "entry_state" s ON s."log" = c."log"
               WHERE c."table" = 'event_source' AND c."column" = 'event' AND s."state" = 'kept' AND s."held" = 0
                 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")
                 AND c."row" IN (SELECT "row" FROM "change" WHERE "table" = 'event_source' AND "column" = 'calendar' AND "value" = ?1)"#,
        )?
        .query_map([&cal_json], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for v in named {
        let Some(event) = text_value(Value::parse(&v).ok()).and_then(|s| RowId::parse(&s).ok())
        else {
            continue;
        };
        let mapped: bool = conn
            .prepare_cached(r#"SELECT EXISTS (SELECT 1 FROM "event_source" WHERE "event" = ?1 AND "calendar" = ?2 AND "gone" IS NOT 1)"#)?
            .query_row(params![event.to_text(), cal_text], |r| r.get(0))?;
        let on = text_value(value_of(conn, "event", &event, "calendar")?);
        if !mapped
            && on.as_deref().is_none_or(|c| c == cal_text)
            && is_there(conn, "event", &event)?
        {
            out.push(event);
        }
    }
    Ok(out)
}

/// The leftover events by their title and start (the start as text), each set in the order of the events' ids,
/// for the last way of matching on a calendar taken over.
pub(super) type ByTitleAndStart = BTreeMap<(Option<String>, Option<String>), BTreeSet<RowId>>;

pub(super) fn title_and_start(conn: &Connection, orphans: &[RowId]) -> Result<ByTitleAndStart> {
    let mut map: ByTitleAndStart = BTreeMap::new();
    for event in orphans {
        let title = text_value(value_of(conn, "event", event, "title")?);
        let starts = value_of(conn, "event", event, "time")?
            .and_then(|v| EventTime::from_value(&v).ok())
            .and_then(|t| t.starts)
            .map(|t| t.to_text());
        map.entry((title, starts))
            .or_default()
            .insert(event.clone());
    }
    Ok(map)
}

/// The writes that make this device, as the calendar's sender now, say what an event already shows: its
/// calendar first (saved before the rest, since only then do this device's other lines count), then its
/// calendar lines as they are, so nothing is lost in the change of sender. Busy only: no title or place.
fn reassert(
    conn: &Connection,
    calendar: &RowId,
    event: &RowId,
    status: Option<&str>,
    busy: bool,
    first: &mut Vec<Write>,
    then: &mut Vec<Write>,
) -> Result<()> {
    first.push(Write::set(
        "event",
        event.clone(),
        [("calendar", Value::text(&calendar.to_text()))],
    ));
    let mut values = Vec::new();
    let mut columns = vec!["time", "status"];
    if !busy {
        columns.extend(["title", "place", "calendar_notes", "calendar_notes_cut"]);
    }
    for c in columns {
        let v = value_of(conn, "event", event, c)?.unwrap_or(Value::Null);
        values.push((
            c,
            if c == "status" {
                status.map_or(v, Value::text)
            } else {
                v
            },
        ));
    }
    values.retain(|(_, v)| !v.is_null());
    if !values.is_empty() {
        then.push(Write::set("event", event.clone(), values));
    }
    Ok(())
}

/// At the end of a pass: a leftover event from the device that sent this calendar before that the pass didn't
/// match, and that the calendar would have returned (an occurrence wholly inside the range, by the record's
/// times), is marked gone from it by this device as its sender now. Nothing a pass hasn't finished reading is
/// judged, and nothing outside its range.
#[allow(clippy::too_many_arguments)]
pub(super) fn judge_orphans(
    conn: &Connection,
    calendar: &RowId,
    pass: &Pass,
    r: &Checked,
    busy: bool,
    who: &Who,
    now: Moment,
    entries: &mut Vec<EntryId>,
) -> Result<Vec<RowId>> {
    let (from, to) = (r.from_at.as_millis(), r.to_at.as_millis());
    let (mut first, mut then, mut gone) = (Vec::new(), Vec::new(), Vec::new());
    let mut budget = repeats::MAX_DAYS_LOOKED_AT_IN_ALL;
    for event in orphans(conn, calendar)? {
        if pass.events.contains(&event.to_text())
            || text_value(value_of(conn, "event", &event, "status")?).as_deref()
                == Some("gone_from_its_calendar")
        {
            continue;
        }
        let Some((time, zone, changes)) = series(conn, &event)? else {
            continue;
        };
        // A pattern not worked out gives its first occurrence alone, as everywhere.
        let worked =
            repeats::occurrences_within(&time, &zone, &changes, from, to, 4000, &mut budget);
        if worked
            .occurrences
            .iter()
            .any(|o| o.starts_at >= from && o.ends_at <= to)
        {
            reassert(
                conn,
                calendar,
                &event,
                Some("gone_from_its_calendar"),
                busy,
                &mut first,
                &mut then,
            )?;
            gone.push(event);
        }
    }
    save_chunks(conn, who, first, now, entries)?;
    save_chunks(conn, who, then, now, entries)?;
    Ok(gone)
}
