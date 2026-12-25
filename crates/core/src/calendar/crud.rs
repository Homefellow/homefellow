//! Homefellow-owned events and calendar write intents: `NewEvent`, `EventToWrite`, `EventAdded`, `add_event`,
//! `add_event_with`, `event_written`, `calendar_writes`, `write_intent`, and `calendar_key`.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use homefellow_protocol::value::nfc;
use homefellow_protocol::{EventTime, Kind, RowId, Value};

use super::{
    is_there, link_for, opt_value, setting, text_value, value_of, EventFamily, ReadingProblem,
    MAX_ID, MAX_PATTERN, MAX_TEXT,
};
use crate::error::{CoreError, Result};
use crate::limits::Through;
use crate::save::{
    record_extras, save_in, save_in_through, used_token, SaveOptions, Saved, Who, Write,
};
use crate::sending::ID_TO_KEY;
use crate::store::{load_state, Store};

/// An event someone adds in Homefellow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvent {
    /// Its title.
    pub title: String,
    /// When it is.
    pub time: EventTime,
    /// Its place.
    pub place: Option<String>,
}

impl NewEvent {
    /// A title that isn't blank, within `MAX_TEXT`, in composed form; both ends of the time, in the form
    /// `all_day` says, the end no earlier than the start; a zone; text within its limits.
    fn check(&self) -> Result<()> {
        let bad = || CoreError::BadNewEvent;
        let t = &self.time;
        let composed = |s: &str| nfc(s) == s;
        if self.title.trim().is_empty() || self.title.len() > MAX_TEXT || !composed(&self.title) {
            return Err(bad());
        }
        if self
            .place
            .as_ref()
            .is_some_and(|p| p.trim().is_empty() || p.len() > MAX_TEXT || !composed(p))
        {
            return Err(bad());
        }
        let short = |s: &Option<String>| {
            s.as_ref()
                .is_none_or(|s| !s.trim().is_empty() && s.len() <= MAX_PATTERN && composed(s))
        };
        if t.time_zone.is_none() || !short(&t.time_zone) || !short(&t.repeats) {
            return Err(bad());
        }
        let (Some(starts), Some(ends), Some(all_day)) = (t.starts, t.ends, t.all_day) else {
            return Err(bad());
        };
        if !super::valid_event_range(starts, ends, all_day) {
            return Err(bad());
        }
        Ok(())
    }
}

/// What the app must write to the phone's calendar for an event added in Homefellow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventToWrite {
    /// The event.
    pub event: RowId,
    /// The household's calendar it goes on.
    pub calendar: RowId,
    /// This device's own key for that calendar.
    pub calendar_key: String,
    /// What goes in its URL field.
    pub link: String,
    /// Its title, as the record has it now.
    pub title: Option<String>,
    /// Its time, as the record has it now.
    pub time: Option<EventTime>,
    /// Its place, as the record has it now.
    pub place: Option<String>,
}

/// What adding an event did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventAdded {
    /// The save.
    pub saved: Saved,
    /// The event's id.
    pub event: RowId,
    /// What to write to the phone's calendar; none when the event is kept in Homefellow only.
    pub write: Option<EventToWrite>,
}

impl Store {
    /// Adds an event in Homefellow (by a person, kind `add`): on the household's calendar for new events if
    /// this device has its own copy of it (it sends it and has read it, or was told which of its calendars it
    /// is), recording in the same transaction the intent to write it there; otherwise as Homefellow's own.
    /// Returns what the app must write, link included.
    pub fn add_event(
        &mut self,
        who: Who,
        new: &NewEvent,
        opts: &SaveOptions,
    ) -> Result<EventAdded> {
        self.add_event_with(who, new, &EventFamily::default(), opts)
    }

    /// `add_event`, with who it's for, its kind and the family's note, all in the event's one entry: one undo
    /// takes back all of it, and a crash can't separate them. Each entity must be there and not gone
    /// (`Refused(NotThere)`); at most `MAX_FOR` of them.
    pub fn add_event_with(
        &mut self,
        who: Who,
        new: &NewEvent,
        family: &EventFamily,
        opts: &SaveOptions,
    ) -> Result<EventAdded> {
        self.add_event_through(who, new, family, opts, Through::Door)
    }

    /// `add_event_with` through a typed entry point (`Through::Door`, `Through::ScreenEvent` or `Through::ScreenCode`).
    pub(crate) fn add_event_through(
        &mut self,
        who: Who,
        new: &NewEvent,
        family: &EventFamily,
        opts: &SaveOptions,
        through: Through,
    ) -> Result<EventAdded> {
        self.add_and_book(who, new, family, None, opts, through)
    }

    /// Adds one appointment and ties it to the reviewed round. The family
    /// fields, appointment link and calendar intent share the event's commit.
    pub fn book_appointment(
        &mut self,
        by: &RowId,
        new: &NewEvent,
        family: &EventFamily,
        booking: &crate::todos::Booking,
        opts: &SaveOptions,
    ) -> Result<EventAdded> {
        self.refuse_on_screen()?;
        if new.time.repeats.is_some() {
            return Err(CoreError::Refused(crate::Refusal::BadRepeat));
        }
        self.add_and_book(
            Who::person(by.clone()),
            new,
            family,
            Some(booking),
            opts,
            Through::Door,
        )
    }

    fn add_and_book(
        &mut self,
        who: Who,
        new: &NewEvent,
        family: &EventFamily,
        booking: Option<&crate::todos::Booking>,
        opts: &SaveOptions,
        through: Through,
    ) -> Result<EventAdded> {
        opts.check()?;
        // A zone given must be a real one (`Refused(BadTimeZone)`); none given takes the household's, below.
        crate::home::known_zone(new.time.time_zone.as_deref())?;
        let family_writes = family.writes_for_new(&self.conn)?;
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        // Always with a zone: the one given, else the household's, so it reads back from the phone as written.
        let mut new = new.clone();
        if new.time.time_zone.is_none() {
            new.time.time_zone =
                text_value(value_of(&tx, "household", &RowId::HOUSEHOLD, "time_zone")?);
        }
        new.check()?;
        if let Some((log, ids)) = used_token(&tx, opts)? {
            let entry = log
                .map(|l| crate::store::load_entry(&tx, &l)?.ok_or(CoreError::UnknownEntry(l)))
                .transpose()?;
            let event = ids.first().cloned().ok_or(CoreError::BadToken)?;
            let write = to_write(&tx, &event)?;
            return Ok(EventAdded {
                saved: Saved {
                    entry,
                    ids,
                    repeated: true,
                },
                event,
                write,
            });
        }
        // The calendar for new events, if this device has its own copy of it: one it sends and has read, or one
        // it was told is the same (`link_local_calendar`).
        let target = text_value(value_of(
            &tx,
            "household",
            &RowId::HOUSEHOLD,
            "new_events_calendar",
        )?)
        .and_then(|s| RowId::parse(&s).ok());
        let target = match target {
            Some(c)
                if is_there(&tx, "calendar", &c)?
                    && setting(&tx, &format!("{ID_TO_KEY}{}", c.to_text()))?.is_some() =>
            {
                Some(c)
            }
            _ => None,
        };
        let event = RowId::random();
        let mut values = vec![
            ("title", Value::text(&new.title)),
            ("time", new.time.to_value()),
            ("place", opt_value(&new.place)),
            ("status", Value::text("confirmed")),
            (
                "calendar",
                target
                    .as_ref()
                    .map_or(Value::Null, |c| Value::text(&c.to_text())),
            ),
        ];
        values.extend(family_writes.lines.iter().cloned());
        values.retain(|(_, v)| !v.is_null());
        let mut writes = vec![Write::add_with_id("event", event.clone(), values)];
        writes.extend(family_writes.for_whom.iter().map(|e| {
            Write::add(
                "event_for",
                [
                    ("event", Value::text(&event.to_text())),
                    ("entity", Value::text(&e.to_text())),
                ],
            )
        }));
        if let Some(booking) = booking {
            writes.push(booking.write(&tx, &event, new.time.starts.as_ref())?);
        }
        let (entry, ids) = save_in_through(&tx, &who, Kind::Add, writes, None, now, through)?;
        if target.is_some() {
            tx.execute(r#"INSERT INTO "calendar_write" ("event", "state", "source_id") VALUES (?1, 'to_write', NULL)"#, [event.to_text()])?;
        }
        let write = to_write(&tx, &event)?;
        record_extras(&tx, opts, entry.as_ref().map(|e| &e.id), &ids)?;
        tx.commit()?;
        Ok(EventAdded {
            saved: Saved {
                entry,
                ids,
                repeated: false,
            },
            event,
            write,
        })
    }

    /// Records that the app wrote an event to the phone's calendar, with the id the calendar gave it: the intent
    /// is settled and, in the same transaction, the event's `event_source` row is made (an entry of kind
    /// `calendar`, as this device sends that calendar), so the first reading after writing finds nothing to
    /// change. Saying so again with the same id changes nothing.
    pub fn event_written(&mut self, event: &RowId, source_id: &str) -> Result<()> {
        let source_id = nfc(source_id);
        if source_id.trim().is_empty() || source_id.len() > MAX_ID {
            return Err(CoreError::BadReading(ReadingProblem::BadSourceId));
        }
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        let n = tx.execute(
            r#"UPDATE "calendar_write" SET "state" = 'written', "source_id" = ?2 WHERE "event" = ?1"#,
            params![event.to_text(), source_id],
        )?;
        if n == 0 {
            return Err(CoreError::NoWriteIntent {
                event: event.to_text(),
            });
        }
        let me = load_state(&tx)?.device.to_text();
        let calendar = text_value(value_of(&tx, "event", event, "calendar")?)
            .and_then(|s| RowId::parse(&s).ok());
        if let Some(calendar) = calendar.filter(|c| {
            text_value(value_of(&tx, "calendar", c, "sent_by").ok().flatten()).as_deref()
                == Some(me.as_str())
        }) {
            let row = RowId::event_source(&calendar, &source_id);
            let mapped = is_there(&tx, "event_source", &row)?
                && text_value(value_of(&tx, "event_source", &row, "event")?).as_deref()
                    == Some(event.to_text().as_str());
            if !mapped {
                let who = Who::actor(&format!("calendar:{}", calendar.to_text()));
                let values = [
                    ("event", Value::text(&event.to_text())),
                    ("calendar", Value::text(&calendar.to_text())),
                    ("source_id", Value::text(&source_id)),
                ];
                save_in(
                    &tx,
                    &who,
                    Kind::Calendar,
                    vec![Write::add("event_source", values)],
                    None,
                    now,
                )?;
            }
            tx.execute(
                r#"INSERT INTO "calendar_read" ("calendar", "source_id", "link") VALUES (?1, ?2, ?3)
                   ON CONFLICT ("calendar", "source_id") DO UPDATE SET "link" = excluded."link""#,
                params![calendar.to_text(), source_id, link_for(event)],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Every event still to be written to the phone's calendar, oldest intent first: what the app does on
    /// launch, looking first for an event already carrying the link. An intent for an event that is no longer
    /// there is left out.
    pub fn calendar_writes(&self) -> Result<Vec<EventToWrite>> {
        let events: Vec<String> = self
            .conn
            .prepare(
                r#"SELECT "event" FROM "calendar_write" WHERE "state" = 'to_write' ORDER BY rowid"#,
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for e in events {
            if let Some(w) = to_write(&self.conn, &RowId::parse(&e)?)? {
                out.push(w);
            }
        }
        Ok(out)
    }

    /// The state of the intent to write an event, if there is one: `to_write` or `written`, and the id the
    /// calendar gave it.
    pub fn write_intent(&self, event: &RowId) -> Result<Option<(String, Option<String>)>> {
        Ok(self
            .conn
            .query_row(
                r#"SELECT "state", "source_id" FROM "calendar_write" WHERE "event" = ?1"#,
                [event.to_text()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    /// This device's own key for a household calendar it sends, if it has read it.
    pub fn calendar_key(&self, calendar: &RowId) -> Result<Option<String>> {
        setting(&self.conn, &format!("{ID_TO_KEY}{}", calendar.to_text()))
    }
}

/// What the app must write for an event with an intent: the record's values now, on the calendar it's on.
fn to_write(conn: &Connection, event: &RowId) -> Result<Option<EventToWrite>> {
    let has_intent: bool = conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "calendar_write" WHERE "event" = ?1)"#,
        [event.to_text()],
        |r| r.get(0),
    )?;
    if !has_intent || !is_there(conn, "event", event)? {
        return Ok(None);
    }
    let Some(calendar) =
        text_value(value_of(conn, "event", event, "calendar")?).and_then(|s| RowId::parse(&s).ok())
    else {
        return Ok(None);
    };
    let Some(calendar_key) = setting(conn, &format!("{ID_TO_KEY}{}", calendar.to_text()))? else {
        return Ok(None);
    };
    Ok(Some(EventToWrite {
        event: event.clone(),
        calendar,
        calendar_key,
        link: link_for(event),
        title: text_value(value_of(conn, "event", event, "title")?),
        time: value_of(conn, "event", event, "time")?.and_then(|v| EventTime::from_value(&v).ok()),
        place: text_value(value_of(conn, "event", event, "place")?),
    }))
}
