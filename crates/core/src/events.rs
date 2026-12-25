//! Typed changes to events: what the family says when adding one (who it's for, its kind, a note), changes to
//! an event that's Homefellow's own (its title, its whole time, its place, its repeat; removing it), and the
//! family's own lines on any event (who it's for, its kind, its note). An event on a calendar has its title,
//! time, place and repeat set only by that calendar (the app opens the phone's own editor for those): changing
//! them here is refused with `NotYoursToSet`, as the door says for those lines.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use homefellow_protocol::{EventStart, EventTime, RowId, Value};

use crate::calendar::{is_there, text_value, value_of, MAX_TEXT};
use crate::device::Device;
use crate::edits::{
    field_value, refuse, short_text, text_within, Done, Field, Refusal, MAX_LONG_TEXT,
};
use crate::error::{CoreError, Result};
use crate::limits::Through;
use crate::repeats::Pattern;
use crate::save::{SaveOptions, Who, Write};
use crate::store::Store;
use crate::SyncResult;

/// The most entities one event may be said to be for in one save.
pub const MAX_FOR: usize = 50;

/// What the family says about an event as they add it: who it's for, its kind, their note.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventFamily {
    /// The people, animals or things it's for.
    #[serde(default)]
    pub for_whom: Vec<RowId>,
    /// Its kind: `appointment`, `practice`, …
    #[serde(default)]
    pub kind: Option<String>,
    /// The family's note.
    #[serde(default)]
    pub note: Option<String>,
}

/// One decision about an existing event. A personal note change is distinct from a calendar edit.
/// The family can add annotations even when the calendar owns the event's time and title.
#[derive(Debug, Clone, Copy)]
pub enum EventEdit<'a> {
    /// Edit Homefellow's own event, optionally replacing the people or things it is for.
    Change {
        change: &'a OwnEventChange,
        whom: Option<&'a [RowId]>,
    },
    /// Remove a Homefellow event.
    Remove,
    /// Replace the explicit assignments.
    For(&'a [RowId]),
    /// Set or clear the family's kind.
    Kind(Option<&'a str>),
    /// Set or clear the family's note.
    Note(Option<&'a str>),
}

/// An `EventFamily` checked: the lines it sets and who it's for, each once, in order.
pub(crate) struct FamilyWrites {
    pub(crate) lines: Vec<(&'static str, Value)>,
    pub(crate) for_whom: Vec<RowId>,
}

/// Each entity there and not gone, at most `MAX_FOR`, each once in the order of their ids.
fn entities(conn: &Connection, ids: &[RowId]) -> Result<Vec<RowId>> {
    if ids.len() > MAX_FOR {
        return refuse(Refusal::TooMany {
            what: "entities an event is for",
            max: MAX_FOR,
        });
    }
    let mut out: Vec<RowId> = ids.to_vec();
    out.sort();
    out.dedup();
    for e in &out {
        let there: bool = conn.query_row(
            r#"SELECT EXISTS (SELECT 1 FROM "entity" WHERE "id" = ?1 AND "gone" IS NOT 1)"#,
            [e.to_text()],
            |r| r.get(0),
        )?;
        if !there {
            return refuse(Refusal::NotThere {
                table: "entity",
                id: e.to_text(),
            });
        }
    }
    Ok(out)
}

impl EventFamily {
    pub(crate) fn writes_for_new(&self, conn: &Connection) -> Result<FamilyWrites> {
        let mut lines = Vec::new();
        if let Some(k) = &self.kind {
            lines.push(("kind", Value::text(k)));
        }
        if let Some(n) = &self.note {
            lines.push(("note", text_within("note", n, MAX_LONG_TEXT)?));
        }
        Ok(FamilyWrites {
            lines,
            for_whom: entities(conn, &self.for_whom)?,
        })
    }
}

/// A change to an event that's Homefellow's own. `time` replaces the whole time group; `repeats` changes only
/// the pattern within it (after `time`, if both are given).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnEventChange {
    /// Its title; can't be emptied.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub title: Field<String>,
    /// Its whole time: both ends, all-day or not, zone, repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<EventTime>,
    /// Its place.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub place: Field<String>,
    /// Its repeat, in the calendar standard's form; emptied: it no longer repeats.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub repeats: Field<String>,
    /// A family's note changed by a person in the same edit, including explicit clearing.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub note: Field<String>,
}

/// A whole time an event may be given: both ends in the form `all_day` says, the end no earlier than the start,
/// text within its limits, and a repeat this core works out.
fn check_time(t: &EventTime) -> Result<()> {
    let (Some(starts), Some(ends)) = (t.starts, t.ends) else {
        return refuse(Refusal::BadEventTime);
    };
    let all_day = t.all_day.unwrap_or(matches!(starts, EventStart::Day(_)));
    if !crate::calendar::valid_event_range(starts, ends, all_day)
        || t.time_zone
            .as_ref()
            .is_some_and(|z| z.trim().is_empty() || z.len() > MAX_TEXT)
    {
        return refuse(Refusal::BadEventTime);
    }
    if let Some(p) = &t.repeats {
        if Pattern::parse(p).is_err() {
            return refuse(Refusal::BadRepeat);
        }
    }
    Ok(())
}

impl Store {
    /// The event, if it's there; `Refused(NotThere)` otherwise.
    fn event_there(&self, event: &RowId) -> Result<()> {
        if is_there(&self.conn, "event", event)? {
            Ok(())
        } else {
            refuse(Refusal::NotThere {
                table: "event",
                id: event.to_text(),
            })
        }
    }

    /// Refuses a change to an event that's on a calendar: its lines are that calendar's.
    fn own_event(&self, event: &RowId, column: &str) -> Result<()> {
        self.event_there(event)?;
        if text_value(value_of(&self.conn, "event", event, "calendar")?).is_some() {
            return Err(CoreError::NotYoursToSet {
                table: "event".into(),
                row: event.to_text(),
                column: column.into(),
            });
        }
        Ok(())
    }

    /// Changes an event that's Homefellow's own: its title, its whole time, its place, its repeat. One entry by
    /// `by`; `Done.entry` undoes it. Refused for an event on a calendar (`NotYoursToSet`), a blank title, a time
    /// that isn't one (`BadEventTime`), a zone the zone database doesn't know (`BadTimeZone`) or a repeat this core doesn't work out (`BadRepeat`).
    pub fn change_own_event(
        &mut self,
        by: &RowId,
        event: &RowId,
        change: &OwnEventChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event(
            by,
            event,
            EventEdit::Change { change, whom: None },
            None,
            opts,
        )
    }

    /// Save the reviewed event once. A change to the event or its assignments invalidates the
    /// sheet on this device. Older clients can still submit a patch without a revision.
    pub fn edit_event(
        &mut self,
        by: &RowId,
        event: &RowId,
        edit: EventEdit<'_>,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event_through(
            Who::person(by.clone()),
            event,
            edit,
            revision,
            opts,
            Through::Door,
        )
    }

    pub(crate) fn edit_event_through(
        &mut self,
        who: Who,
        event: &RowId,
        edit: EventEdit<'_>,
        revision: Option<&str>,
        opts: &SaveOptions,
        through: Through,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(event.clone(), &saved));
        }
        let writes = match edit {
            EventEdit::Change { change, whom } => self.own_event_writes(event, change, whom)?,
            EventEdit::Remove => {
                self.own_event(event, "gone")?;
                vec![Write::gone("event", event.clone())]
            }
            EventEdit::For(whom) => {
                self.event_there(event)?;
                self.event_for_writes(event, whom)?
            }
            EventEdit::Kind(kind) => {
                self.event_there(event)?;
                vec![Write::set(
                    "event",
                    event.clone(),
                    [("kind", kind.map_or(Value::Null, Value::text))],
                )]
            }
            EventEdit::Note(note) => {
                self.event_there(event)?;
                let value = match note {
                    Some(n) => text_within("note", n, MAX_LONG_TEXT)?,
                    None => Value::Null,
                };
                vec![Write::set("event", event.clone(), [("note", value)])]
            }
        };
        let check = |conn: &Connection| {
            if let Some(expected) = revision {
                if crate::home::row_revision(conn, "event", event)? != expected {
                    return refuse(Refusal::RecordChanged);
                }
            }
            Ok(())
        };
        if writes.is_empty() {
            check(&self.conn)?;
            return Ok(Done::nothing(event.clone()));
        }
        let saved = self.save_edit_through_if(who, writes, opts, through, check)?;
        Ok(Done::from_saved(event.clone(), &saved))
    }

    fn own_event_writes(
        &self,
        event: &RowId,
        change: &OwnEventChange,
        whom: Option<&[RowId]>,
    ) -> Result<Vec<Write>> {
        crate::home::known_zone(change.time.as_ref().and_then(|t| t.time_zone.as_deref()))?;
        let column = if change.time.is_some() || !change.repeats.is_keep() {
            "time"
        } else if !change.title.is_keep() {
            "title"
        } else {
            "place"
        };
        self.own_event(event, column)?;
        let mut values: Vec<(&str, Value)> = Vec::new();
        match &change.title {
            Field::Keep => {}
            Field::Clear => return refuse(Refusal::Blank { field: "title" }),
            Field::Set(t) => values.push(("title", short_text("title", t)?)),
        }
        if let Some(v) = field_value(&change.place, |p| short_text("place", p))? {
            values.push(("place", v));
        }
        if let Some(note) = field_value(&change.note, |n| text_within("note", n, MAX_LONG_TEXT))? {
            values.push(("note", note));
        }
        if change.time.is_some() || !change.repeats.is_keep() {
            let mut time = match &change.time {
                Some(t) => t.clone(),
                None => value_of(&self.conn, "event", event, "time")?
                    .and_then(|v| EventTime::from_value(&v).ok())
                    .ok_or(CoreError::Refused(Refusal::BadEventTime))?,
            };
            match &change.repeats {
                Field::Keep => {}
                Field::Clear => time.repeats = None,
                Field::Set(p) => time.repeats = Some(p.trim().to_owned()),
            }
            check_time(&time)?;
            values.push(("time", time.to_value()));
        }
        let mut writes: Vec<Write> = Vec::new();
        if !values.is_empty() {
            writes.push(Write::set("event", event.clone(), values));
        }
        if let Some(whom) = whom {
            writes.extend(self.event_for_writes(event, whom)?);
        }
        Ok(writes)
    }

    /// Removes an event that's Homefellow's own (marks it gone). Refused for an event on a calendar
    /// (`NotYoursToSet`): deleting it is the calendar's.
    pub fn remove_own_event(
        &mut self,
        by: &RowId,
        event: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event(by, event, EventEdit::Remove, None, opts)
    }

    /// Computes the `event_for` row additions and removals to make `event` be for exactly `whom`.
    fn event_for_writes(&self, event: &RowId, whom: &[RowId]) -> Result<Vec<Write>> {
        let want = entities(&self.conn, whom)?;
        let have: Vec<(String, String)> = self
            .conn
            .prepare(r#"SELECT "id", "entity" FROM "event_for" WHERE "event" = ?1 AND "gone" IS NOT 1 ORDER BY "entity""#)?
            .query_map([event.to_text()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut writes = Vec::new();
        for e in &want {
            if !have.iter().any(|(_, h)| *h == e.to_text()) {
                writes.push(Write::add(
                    "event_for",
                    [
                        ("event", Value::text(&event.to_text())),
                        ("entity", Value::text(&e.to_text())),
                    ],
                ));
            }
        }
        for (id, h) in &have {
            if !want.iter().any(|e| e.to_text() == *h) {
                writes.push(Write::gone("event_for", RowId::parse(id)?));
            }
        }
        Ok(writes)
    }

    /// Says who any event is for: exactly these entities, adding the missing and removing the rest, in one
    /// entry by `by`. Each must be there and not gone, at most `MAX_FOR`.
    pub fn set_event_for(
        &mut self,
        by: &RowId,
        event: &RowId,
        whom: &[RowId],
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event(by, event, EventEdit::For(whom), None, opts)
    }

    /// Sets any event's kind (`appointment`, `practice`, …), or empties it. A word not on the list is
    /// `UnknownWord`.
    pub fn set_event_kind(
        &mut self,
        by: &RowId,
        event: &RowId,
        kind: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event(by, event, EventEdit::Kind(kind), None, opts)
    }

    /// Sets any event's note from the family, or empties it.
    pub fn set_event_note(
        &mut self,
        by: &RowId,
        event: &RowId,
        note: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event(by, event, EventEdit::Note(note), None, opts)
    }
}

impl Device {
    /// Adds an event with who it's for, its kind and note, in one entry (`Store::add_event_with`).
    pub fn add_event_with(
        &mut self,
        who: Who,
        new: &crate::NewEvent,
        family: &EventFamily,
        opts: &SaveOptions,
    ) -> SyncResult<crate::EventAdded> {
        Ok(self.store_mut().add_event_with(who, new, family, opts)?)
    }
    /// `Store::add_event_on_screen`.
    pub fn add_event_on_screen(
        &mut self,
        new: &crate::NewEvent,
        family: &EventFamily,
        code: Option<&str>,
        opts: &SaveOptions,
    ) -> SyncResult<crate::EventAdded> {
        Ok(self
            .store_mut()
            .add_event_on_screen(new, family, code, opts)?)
    }
    /// `Store::change_own_event_with_code`.
    pub fn change_own_event_with_code(
        &mut self,
        code: &str,
        event: &RowId,
        change: &OwnEventChange,
        whom: Option<&[RowId]>,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self
            .store_mut()
            .change_own_event_with_code(code, event, change, whom, opts)?)
    }
    /// `Store::remove_own_event_with_code`.
    pub fn remove_own_event_with_code(
        &mut self,
        code: &str,
        event: &RowId,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self
            .store_mut()
            .remove_own_event_with_code(code, event, opts)?)
    }
    /// `Store::set_event_for_with_code`.
    pub fn set_event_for_with_code(
        &mut self,
        code: &str,
        event: &RowId,
        whom: &[RowId],
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self
            .store_mut()
            .set_event_for_with_code(code, event, whom, opts)?)
    }
    /// `Store::change_own_event`.
    pub fn change_own_event(
        &mut self,
        by: &RowId,
        event: &RowId,
        change: &OwnEventChange,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self.store_mut().change_own_event(by, event, change, opts)?)
    }
    /// `Store::change_own_event` with an optional `whom` replacement in the same entry.
    pub fn change_own_event_with_whom(
        &mut self,
        by: &RowId,
        event: &RowId,
        change: &OwnEventChange,
        whom: Option<&[RowId]>,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self.store_mut().edit_event(
            by,
            event,
            EventEdit::Change { change, whom },
            None,
            opts,
        )?)
    }
    /// `Store::remove_own_event`.
    pub fn remove_own_event(
        &mut self,
        by: &RowId,
        event: &RowId,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self.store_mut().remove_own_event(by, event, opts)?)
    }
    /// `Store::set_event_for`.
    pub fn set_event_for(
        &mut self,
        by: &RowId,
        event: &RowId,
        whom: &[RowId],
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self.store_mut().set_event_for(by, event, whom, opts)?)
    }
    /// `Store::set_event_kind`.
    pub fn set_event_kind(
        &mut self,
        by: &RowId,
        event: &RowId,
        kind: Option<&str>,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self.store_mut().set_event_kind(by, event, kind, opts)?)
    }
    /// `Store::set_event_note`.
    pub fn set_event_note(
        &mut self,
        by: &RowId,
        event: &RowId,
        note: Option<&str>,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        Ok(self.store_mut().set_event_note(by, event, note, opts)?)
    }
}
