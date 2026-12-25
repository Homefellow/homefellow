//! Who may set what for calendars (formats section 12, "Who may set what"), worked out the same way on every
//! device:
//!
//! - a calendar's `sent_by` counts only when a device sets it to itself;
//! - an event's `calendar` and its calendar lines (`title`, `time`, `place`, `status`) count from `calendar`
//!   entries made by the device that sends the calendar named; if none of those stands for a line, the latest
//!   `add` that made the event wins it; an event on no calendar is the family's, and its lines go by the
//!   ordinary rule;
//! - an `event_source` row counts only from the device that sends its calendar;
//! - a calendar's `shown_as` counts only from the device that sends it;
//! - a `device` row is the device's own: membership entries make it (a `join` its own row, a `remove` another's
//!   `removed_at`), and an ordinary entry counts only for its own device's `name` and `person`; its `adult` and
//!   every other device's lines are never taken from one (who belongs goes by the signed member list);
//! - an `event_change` row (one occurrence skipped or different) on an event on a calendar counts only from
//!   `calendar` entries by the device that sends that calendar, every line of it, so after a take-over the
//!   earlier sender's late reading loses; on an event of Homefellow's own it goes by the ordinary rule.
//!
//! Each winner is a pure function of the changes that stand (applied, kept and not taken back) and the winners
//! of the lines it depends on, which are worked out first: `sent_by`, then an event's `calendar`, then its
//! other lines and its `event_source` rows. Whenever any change to one of those lines is applied or stops
//! standing, everything that depends on it is worked out again, whether or not its own winner moved.

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};

use homefellow_protocol::{winner, Candidate, Change, Clock, EntryId, Kind, Line, RowId, Value};

use crate::apply::{line_key, recompute_line, winner_value, LineKey};
use crate::error::{CoreError, Result};
use crate::store::load_state;

/// An event's calendar lines.
pub const CALENDAR_LINES: [&str; 6] = [
    "title",
    "time",
    "place",
    "status",
    "calendar_notes",
    "calendar_notes_cut",
];
const SOURCE_COLUMNS: [&str; 4] = ["event", "calendar", "source_id", "gone"];
/// A `device` row's lines.
const DEVICE_COLUMNS: [&str; 11] = [
    "name",
    "person",
    "adult",
    "signing_key",
    "sealing_key",
    "added_by",
    "added_at",
    "removed_at",
    "rules_version",
    "app_version",
    "type",
];

/// Whether a change to a `device` row's line counts: from an entry of `kind` made on device `by`.
pub(crate) fn device_line_counts(row: &str, column: &str, kind: &str, by: &str) -> bool {
    match kind {
        "join" => row == by,
        "remove" => column == "removed_at",
        _ => {
            row == by
                && matches!(
                    column,
                    "name" | "person" | "rules_version" | "app_version" | "type"
                )
        }
    }
}

/// An `event_change` row's lines.
pub const CHANGE_COLUMNS: [&str; 9] = [
    "event",
    "original_start",
    "what",
    "time",
    "title",
    "place",
    "calendar_notes",
    "calendar_notes_cut",
    "gone",
];

/// A line this rule governs, and the row it belongs to.
pub(crate) enum Governed {
    SentBy,
    EventCalendar(String),
    EventLine(String),
    Source(String),
    ShownAs(String),
    Occurrence(String),
    Device(String, String),
}

pub(crate) fn governed(key: &LineKey) -> Option<Governed> {
    match (key.0.as_str(), key.2.as_str()) {
        ("calendar", "sent_by") => Some(Governed::SentBy),
        ("event", "calendar") => Some(Governed::EventCalendar(key.1.clone())),
        ("event", c) if CALENDAR_LINES.contains(&c) => Some(Governed::EventLine(key.1.clone())),
        ("event_source", _) => Some(Governed::Source(key.1.clone())),
        ("calendar", "shown_as") => Some(Governed::ShownAs(key.1.clone())),
        ("device", c) if DEVICE_COLUMNS.contains(&c) => {
            Some(Governed::Device(key.1.clone(), c.to_owned()))
        }
        ("event_change", c) if CHANGE_COLUMNS.contains(&c) => {
            Some(Governed::Occurrence(key.1.clone()))
        }
        _ => None,
    }
}

/// One standing change to a line, with what the rule needs to judge it.
struct Standing {
    candidate: Candidate<String>,
    value: Value,
    kind: String,
    device: String,
}

/// A standing change as read: log, rank, clock, stamp, value, kind, device.
type StandingRow = (String, i64, String, Option<i64>, String, String, String);

fn standing(conn: &Connection, key: &LineKey) -> Result<Vec<Standing>> {
    let rows: Vec<StandingRow> = conn
        .prepare_cached(
            r#"SELECT c."log", l."rank", s."clock", s."stamp", c."value", l."kind", l."device" FROM "change" c
               JOIN "log" l ON l."id" = c."log" JOIN "entry_state" s ON s."log" = c."log"
               WHERE c."table" = ?1 AND c."row" = ?2 AND c."column" = ?3 AND s."state" = 'kept' AND s."held" = 0
                 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")"#,
        )?
        .query_map(params![key.0, key.1, key.2], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(log, rank, clock, stamp, value, kind, device)| {
            let stamp = stamp
                .map(homefellow_protocol::Moment::from_millis)
                .transpose()?;
            Ok(Standing {
                candidate: Candidate {
                    entry: EntryId::parse(&log)?,
                    key: log,
                    rank,
                    clock: Clock::parse(&clock)?.effective(stamp),
                    applied: true,
                    taken_back: false,
                },
                value: Value::parse(&value)?,
                kind,
                device,
            })
        })
        .collect()
}

fn text(v: Option<Value>) -> Option<String> {
    match v {
        Some(Value::Text(s)) => Some(s),
        _ => None,
    }
}

fn line(table: &str, row: &str, column: &str) -> LineKey {
    (table.to_owned(), row.to_owned(), column.to_owned())
}

/// The device that sends a calendar now: its `sent_by` line's winner (worked out before anything that asks).
pub(crate) fn sender(conn: &Connection, calendar: &str) -> Result<Option<String>> {
    Ok(text(winner_value(
        conn,
        &line("calendar", calendar, "sent_by"),
    )?))
}

/// Whether entry `log` made event `event`: it set the event's `gone` to false.
fn made(conn: &Connection, log: &str, event: &str) -> Result<bool> {
    Ok(conn
        .prepare_cached(
            r#"SELECT EXISTS (SELECT 1 FROM "change" WHERE "log" = ?1 AND "table" = 'event' AND "row" = ?2 AND "column" = 'gone' AND "value" = 'false')"#,
        )?
        .query_row(params![log, event], |r| r.get(0))?)
}

/// The calendar an `event_source` row belongs to: the one its id is made from, among the values its standing
/// changes give for its parts.
pub(crate) fn source_calendar(conn: &Connection, row: &str) -> Result<Option<String>> {
    let calendars: BTreeSet<String> = standing(conn, &line("event_source", row, "calendar"))?
        .into_iter()
        .filter_map(|s| text(Some(s.value)))
        .collect();
    let ids: BTreeSet<String> = standing(conn, &line("event_source", row, "source_id"))?
        .into_iter()
        .filter_map(|s| text(Some(s.value)))
        .collect();
    for c in &calendars {
        let Ok(cal) = RowId::parse(c) else { continue };
        if ids
            .iter()
            .any(|s| RowId::event_source(&cal, s).to_text() == row)
        {
            return Ok(Some(c.clone()));
        }
    }
    Ok(None)
}

/// The event an `event_change` row belongs to: the one its id is made from, among the values its standing
/// changes give for its parts.
pub(crate) fn change_event(conn: &Connection, row: &str) -> Result<Option<String>> {
    let events: BTreeSet<String> = standing(conn, &line("event_change", row, "event"))?
        .into_iter()
        .filter_map(|s| text(Some(s.value)))
        .collect();
    let starts: BTreeSet<String> = standing(conn, &line("event_change", row, "original_start"))?
        .into_iter()
        .filter_map(|s| text(Some(s.value)))
        .collect();
    for e in &events {
        let Ok(event) = RowId::parse(e) else { continue };
        let made = starts
            .iter()
            .filter_map(|s| homefellow_protocol::EventStart::parse(s).ok())
            .any(|s| RowId::event_change(&event, &s).to_text() == row);
        if made {
            return Ok(Some(e.clone()));
        }
    }
    Ok(None)
}

/// For an `event_change` row: `Some(device)` when its event is on a calendar (only that calendar's sender's
/// `calendar` entries count; `None` inside when nobody sends it), or `None` for an event of Homefellow's own.
pub(crate) fn change_sender(conn: &Connection, row: &str) -> Result<Option<Option<String>>> {
    let Some(event) = change_event(conn, row)? else {
        return Ok(None);
    };
    match text(winner_value(conn, &line("event", &event, "calendar"))?) {
        Some(calendar) => Ok(Some(sender(conn, &calendar)?)),
        None => Ok(None),
    }
}

/// The device whose changes to an `event_source` row count, if any.
pub(crate) fn source_sender(conn: &Connection, row: &str) -> Result<Option<String>> {
    match source_calendar(conn, row)? {
        Some(c) => sender(conn, &c),
        None => Ok(None),
    }
}

fn win(cands: Vec<Standing>) -> Option<String> {
    let c: Vec<Candidate<String>> = cands.into_iter().map(|s| s.candidate).collect();
    winner(&c).map(|w| w.key.clone())
}

/// The winning change of a governed line.
pub(crate) fn winner_of(conn: &Connection, key: &LineKey, g: &Governed) -> Result<Option<String>> {
    let cands = standing(conn, key)?;
    match g {
        Governed::SentBy => Ok(win(cands
            .into_iter()
            .filter(|s| text(Some(s.value.clone())).as_deref() == Some(s.device.as_str()))
            .collect())),
        Governed::EventCalendar(e) => {
            let mut from_calendar = Vec::new();
            let mut adds = Vec::new();
            for s in cands {
                if s.kind == "calendar" {
                    if let Some(c) = text(Some(s.value.clone())) {
                        if sender(conn, &c)?.as_deref() == Some(s.device.as_str()) {
                            from_calendar.push(s);
                        }
                    }
                } else if s.kind == "add" && made(conn, &s.candidate.key, e)? {
                    adds.push(s);
                }
            }
            Ok(if from_calendar.is_empty() {
                win(adds)
            } else {
                win(from_calendar)
            })
        }
        Governed::EventLine(e) => {
            let Some(calendar) = text(winner_value(conn, &line("event", e, "calendar"))?) else {
                return Ok(win(cands));
            };
            let sending = sender(conn, &calendar)?;
            let mut from_calendar = Vec::new();
            let mut adds = Vec::new();
            for s in cands {
                if s.kind == "calendar" && sending.as_deref() == Some(s.device.as_str()) {
                    from_calendar.push(s);
                } else if s.kind == "add" && made(conn, &s.candidate.key, e)? {
                    adds.push(s);
                }
            }
            Ok(if from_calendar.is_empty() {
                win(adds)
            } else {
                win(from_calendar)
            })
        }
        Governed::Source(r) => {
            let sending = source_sender(conn, r)?;
            Ok(win(cands
                .into_iter()
                .filter(|s| sending.as_deref() == Some(s.device.as_str()))
                .collect()))
        }
        Governed::ShownAs(c) => {
            let sending = sender(conn, c)?;
            Ok(win(cands
                .into_iter()
                .filter(|s| sending.as_deref() == Some(s.device.as_str()))
                .collect()))
        }
        Governed::Device(row, column) => Ok(win(cands
            .into_iter()
            .filter(|s| device_line_counts(row, column, &s.kind, &s.device))
            .collect())),
        Governed::Occurrence(r) => match change_sender(conn, r)? {
            None => Ok(win(cands)),
            Some(sending) => Ok(win(cands
                .into_iter()
                .filter(|s| s.kind == "calendar" && sending.as_deref() == Some(s.device.as_str()))
                .collect())),
        },
    }
}

/// What a change to a line may change the winners of.
#[derive(Default)]
pub(crate) struct Deps {
    calendars: BTreeSet<String>,
    events: BTreeSet<String>,
    sources: BTreeSet<String>,
    shown: BTreeSet<String>,
    changes: BTreeSet<String>,
    devices: BTreeSet<String>,
}

impl Deps {
    /// Notes a line some change touched.
    pub(crate) fn note(&mut self, key: &LineKey) {
        match (key.0.as_str(), key.2.as_str()) {
            ("calendar", "sent_by") => {
                self.calendars.insert(key.1.clone());
            }
            ("event", c) if c == "calendar" || c == "gone" || CALENDAR_LINES.contains(&c) => {
                self.events.insert(key.1.clone());
            }
            ("event_source", _) => {
                self.sources.insert(key.1.clone());
            }
            ("calendar", "shown_as") => {
                self.shown.insert(key.1.clone());
            }
            ("event_change", _) => {
                self.changes.insert(key.1.clone());
            }
            ("device", _) => {
                self.devices.insert(key.1.clone());
            }
            _ => {}
        }
    }
}

/// Every row with any change (standing or not) naming this calendar in the column.
pub(crate) fn naming(conn: &Connection, table: &str, calendar: &str) -> Result<Vec<String>> {
    let value = Value::text(calendar).to_json_text()?;
    Ok(conn
        .prepare_cached(r#"SELECT DISTINCT "row" FROM "change" WHERE "table" = ?1 AND "column" = 'calendar' AND "value" = ?2"#)?
        .query_map(params![table, value], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Every `event_change` row with any change naming this event.
fn changes_of_event(conn: &Connection, event: &str) -> Result<Vec<String>> {
    let value = Value::text(event).to_json_text()?;
    Ok(conn
        .prepare_cached(r#"SELECT DISTINCT "row" FROM "change" WHERE "table" = 'event_change' AND "column" = 'event' AND "value" = ?1"#)?
        .query_map([value], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Works out again, in order, everything the noted lines may have changed, and adds the rows to bring up to date.
pub(crate) fn rework(
    conn: &Connection,
    mut deps: Deps,
    rows: &mut BTreeSet<(String, String)>,
) -> Result<()> {
    for c in std::mem::take(&mut deps.calendars) {
        recompute_line(conn, &line("calendar", &c, "sent_by"))?;
        rows.insert(("calendar".into(), c.clone()));
        deps.shown.insert(c.clone());
        deps.events.extend(naming(conn, "event", &c)?);
        deps.sources.extend(naming(conn, "event_source", &c)?);
    }
    for c in &deps.shown {
        recompute_line(conn, &line("calendar", c, "shown_as"))?;
        rows.insert(("calendar".into(), c.clone()));
    }
    for e in &deps.events {
        recompute_line(conn, &line("event", e, "calendar"))?;
        for c in CALENDAR_LINES {
            recompute_line(conn, &line("event", e, c))?;
        }
        rows.insert(("event".into(), e.clone()));
        deps.changes.extend(changes_of_event(conn, e)?);
    }
    for d in &deps.devices {
        for c in DEVICE_COLUMNS {
            recompute_line(conn, &line("device", d, c))?;
        }
        rows.insert(("device".into(), d.clone()));
    }
    for r in &deps.changes {
        for c in CHANGE_COLUMNS {
            recompute_line(conn, &line("event_change", r, c))?;
        }
        rows.insert(("event_change".into(), r.clone()));
    }
    for r in &deps.sources {
        for c in SOURCE_COLUMNS {
            recompute_line(conn, &line("event_source", r, c))?;
        }
        rows.insert(("event_source".into(), r.clone()));
    }
    Ok(())
}

/// The order a rebuild works lines out in: everything else, then `sent_by`, then events' `calendar`, then their
/// calendar lines, then `event_source` rows.
pub(crate) fn rebuild_rank(key: &LineKey) -> u8 {
    match governed(key) {
        None => 0,
        Some(Governed::SentBy) => 1,
        Some(Governed::EventCalendar(_)) => 2,
        Some(Governed::ShownAs(_)) => 2,
        Some(Governed::EventLine(_)) => 3,
        Some(Governed::Source(_)) => 4,
        Some(Governed::Occurrence(_)) => 5,
        Some(Governed::Device(..)) => 0,
    }
}

/// The door's side of the rule, for a save made on this device: a change the rule wouldn't count is refused.
pub(crate) fn check_door(
    conn: &Connection,
    kind: &Kind,
    changes: &[Change],
    forced: &[Line],
) -> Result<()> {
    let me = load_state(conn)?.device.to_text();
    let after = |table: &str, row: &str, column: &str| -> Result<Option<String>> {
        let Ok(r) = RowId::parse(row) else {
            return Ok(None);
        };
        let l = Line::plain(table, r, column)?;
        match changes.iter().find(|c| c.line == l) {
            Some(c) => Ok(text(Some(c.value.clone()))),
            None => Ok(text(winner_value(conn, &line_key(&l))?)),
        }
    };
    let sends = |calendar: &Option<String>| -> Result<bool> {
        Ok(match calendar {
            Some(c) => after("calendar", c, "sent_by")?.as_deref() == Some(me.as_str()),
            None => false,
        })
    };
    let first_add = |event: &str| -> Result<bool> {
        let makes = forced
            .iter()
            .any(|l| l.table() == "event" && l.row().to_text() == event);
        let there: bool = conn.query_row(
            r#"SELECT EXISTS (SELECT 1 FROM "event" WHERE "id" = ?1)"#,
            [event],
            |r| r.get(0),
        )?;
        Ok(*kind == Kind::Add && makes && !there)
    };
    for c in changes {
        let key = line_key(&c.line);
        let allowed = match governed(&key) {
            None => true,
            Some(Governed::SentBy) => text(Some(c.value.clone())).as_deref() == Some(me.as_str()),
            Some(Governed::EventCalendar(e)) => {
                first_add(&e)? || (*kind == Kind::Calendar && sends(&text(Some(c.value.clone())))?)
            }
            Some(Governed::EventLine(e)) => {
                let calendar = after("event", &e, "calendar")?;
                calendar.is_none()
                    || first_add(&e)?
                    || (*kind == Kind::Calendar && sends(&calendar)?)
            }
            Some(Governed::Source(r)) => sends(&after("event_source", &r, "calendar")?)?,
            Some(Governed::ShownAs(cal)) => sends(&Some(cal))?,
            Some(Governed::Device(row, column)) => {
                device_line_counts(&row, &column, kind.as_str(), &me)
            }
            Some(Governed::Occurrence(r)) => {
                // The event it's of, from this save if it adds the row, else as the row has it.
                let event = match changes.iter().find(|x| {
                    x.line.table() == "event_change"
                        && x.line.row().to_text() == r
                        && x.line.column().to_text() == "event"
                }) {
                    Some(x) => text(Some(x.value.clone())),
                    None => after("event_change", &r, "event")?,
                };
                let calendar = match &event {
                    Some(e) => after("event", e, "calendar")?,
                    None => None,
                };
                calendar.is_none() || (*kind == Kind::Calendar && sends(&calendar)?)
            }
        };
        if !allowed {
            return Err(CoreError::NotYoursToSet {
                table: key.0,
                row: key.1,
                column: key.2,
            });
        }
    }
    Ok(())
}

/// The kind of an entry, for `stands`.
pub(crate) fn kind_of(conn: &Connection, log: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(r#"SELECT "kind" FROM "log" WHERE "id" = ?1"#, [log], |r| {
            r.get(0)
        })
        .optional()?)
}

/// The device that made an entry, for `stands`.
pub(crate) fn device_of(conn: &Connection, log: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            r#"SELECT "device" FROM "log" WHERE "id" = ?1"#,
            [log],
            |r| r.get(0),
        )
        .optional()?)
}
