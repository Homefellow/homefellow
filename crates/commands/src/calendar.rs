//! The calendar's commands: take a reading, add an event in Homefellow and mark it written, the writes still
//! to make, the events with who each is for and their `event_source` rows, and who an event is for. The list,
//! with each command's fields and reply, is in docs/ffi.md.

use homefellow_core::{
    events::EventEdit, CalendarReading, EventFamily, EventToWrite, LocalCalendar, NewEvent,
    OwnEventChange, ReadingTaken, Row, ShownAs, Who, Write,
};
use homefellow_protocol::{EventStart, EventTime, Kind, RowId, Value};
use serde_json::{json, Value as Json};

use homefellow_protocol::value::nfc;

use crate::args::{done, to_json, Args};
use crate::catalog::AddEvent;
use crate::error::Failure;
use crate::Commands;

/// What an event Homefellow added must look like in the phone's calendar.
pub(crate) fn write_json(w: &EventToWrite) -> Json {
    let time = w.time.as_ref();
    json!({
        "event": w.event.to_text(),
        "calendar": w.calendar.to_text(),
        "calendar_key": w.calendar_key,
        "link": w.link,
        "title": w.title,
        "starts": time.and_then(|t| t.starts).map(|s| s.to_text()),
        "ends": time.and_then(|t| t.ends).map(|s| s.to_text()),
        "all_day": time.and_then(|t| t.all_day),
        "time_zone": time.and_then(|t| t.time_zone.clone()),
        "repeats": time.and_then(|t| t.repeats.clone()),
        "place": w.place,
    })
}

fn taken_json(t: &ReadingTaken) -> Json {
    json!({
        "calendar": t.calendar.as_ref().map(RowId::to_text),
        "new_calendar": t.new_calendar,
        "taken": t.taken,
        "judged": t.judged,
        "entries": t.entries.iter().map(|e| e.to_text()).collect::<Vec<_>>(),
        "events": t.events.iter().map(|m| json!({
            "source_id": m.source_id,
            "event": m.event.to_text(),
            "by": m.by,
            "unknown_link": m.unknown_link,
            "foreign_link": m.foreign_link,
        })).collect::<Vec<_>>(),
        "gone": t.gone.iter().map(RowId::to_text).collect::<Vec<_>>(),
        "repeated": t.repeated,
        "skips_not_judged": serde_json::to_value(&t.skips_not_judged).unwrap_or(Json::Null),
    })
}

/// The most of this phone's calendars listed at once for matching.
const MAX_LOCAL_CALENDARS: usize = 500;

/// A save's reply: its entry, and `repeated` when the command id was used before.
fn saved_json(saved: &homefellow_core::Saved) -> Json {
    let mut out = json!({"entry": saved.entry.as_ref().map(|e| e.id.to_text())});
    if saved.repeated {
        out["repeated"] = json!(true);
    }
    out
}

/// A row's columns as JSON, the id included.
fn row_json(r: &Row) -> Json {
    let mut m = serde_json::Map::new();
    m.insert("id".into(), json!(r.id));
    for (k, v) in &r.values {
        m.insert(k.clone(), serde_json::to_value(v).unwrap_or(Json::Null));
    }
    Json::Object(m)
}

/// An event's start or end from a command field.
fn start(a: &Args, name: &str) -> Result<EventStart, Failure> {
    let s = a.text(name)?;
    EventStart::parse(&s)
        .ok()
        .filter(|t| t.to_text() == s)
        .ok_or_else(|| Failure::arg(format!("{name:?} isn't YYYY-MM-DD or YYYY-MM-DDTHH:MM")))
}

impl Commands {
    /// Runs a calendar command, or says it isn't one.
    pub(crate) fn calendar_command(
        &mut self,
        name: &str,
        a: &Args,
    ) -> Option<Result<Json, Failure>> {
        Some(match name {
            "take_calendar_reading" => self.take_calendar_reading(a),
            AddEvent::NAME => AddEvent::handle(self, a),
            "event_written" => self.event_written(a),
            "calendar_writes" => self.calendar_writes(),
            "events" => self.events(),
            "set_event_for" => self.set_event_for(a),
            "set_new_events_calendar" => self.set_new_events_calendar(a),
            "calendars" => self.calendars(),
            "likely_calendar_matches" => self.likely_calendar_matches(a),
            "link_local_calendar" => self.link_local_calendar(a),
            "unlink_local_calendar" => self.unlink_local_calendar(a),
            "take_over_calendar" => self.take_over_calendar(a),
            "set_calendar_whose" => self.set_calendar_whose(a),
            "set_shown_as" => self.set_shown_as(a),
            "shown_as" => self.shown_as(a),
            "remove_event_for" => self.remove_event_for(a),
            "set_event_whom" => self.set_event_whom(a),
            "set_event_kind" => self.set_event_kind(a),
            "set_event_note" => self.set_event_note(a),
            "change_event" => self.change_event(a),
            "change_own_event" => self.change_own_event(a),
            "remove_event" | "remove_own_event" => self.remove_own_event(a),
            _ => return None,
        })
    }

    /// Every household calendar as this device sees it.
    fn calendars(&self) -> Result<Json, Failure> {
        Ok(json!({"calendars": to_json(&self.device.calendars()?)?}))
    }

    /// For the household calendars this device doesn't send and isn't linked to, the one of `local` (this
    /// phone's calendars: `key`, `name`, `account`) that is likely the same.
    fn likely_calendar_matches(&self, a: &Args) -> Result<Json, Failure> {
        let local: Vec<LocalCalendar> = a.json("local")?;
        if local.len() > MAX_LOCAL_CALENDARS {
            return Err(Failure::arg(format!(
                "\"local\" holds more than {MAX_LOCAL_CALENDARS}"
            )));
        }
        Ok(json!({"matches": to_json(&self.device.likely_calendar_matches(&local)?)?}))
    }

    /// "Is this the same calendar?" answered yes: this phone's calendar `key` is the household's `calendar`.
    fn link_local_calendar(&mut self, a: &Args) -> Result<Json, Failure> {
        let (calendar, key) = (a.row("calendar")?, a.text("key")?);
        self.device.link_local_calendar(&calendar, &key)?;
        Ok(json!({"calendar": calendar.to_text(), "key": key}))
    }

    fn unlink_local_calendar(&mut self, a: &Args) -> Result<Json, Failure> {
        let calendar = a.row("calendar")?;
        self.device.unlink_local_calendar(&calendar)?;
        Ok(json!({"calendar": calendar.to_text()}))
    }

    /// "Keep it up to date from this iPhone": this device sends the household's `calendar`, which it reads as
    /// its own calendar `key`. Read the calendar next.
    fn take_over_calendar(&mut self, a: &Args) -> Result<Json, Failure> {
        let (calendar, key) = (a.row("calendar")?, a.text("key")?);
        let (who, opts) = (Who::person(self.author()?), self.save_options());
        let restore_from =
            a.0.contains_key("restore_from")
                .then(|| a.device("restore_from").map(|id| id.to_text()))
                .transpose()?;
        Ok(saved_json(
            &self.device.store_mut().take_over_calendar_from(
                who,
                &calendar,
                &key,
                restore_from.as_deref(),
                &opts,
            )?,
        ))
    }

    /// Says who a household calendar belongs to (`whose` entity id, or null/omitted for shared).
    fn set_calendar_whose(&mut self, a: &Args) -> Result<Json, Failure> {
        let calendar = a.row("calendar")?;
        let whose = a.opt_row("whose")?;
        let (who, opts) = (Who::person(self.author()?), self.save_options());
        Ok(saved_json(&self.device.set_calendar_whose(
            who,
            &calendar,
            whose.as_ref(),
            &opts,
        )?))
    }

    /// How this phone's calendar `key` shows: `everything`, `busy_only` or `off`.
    fn set_shown_as(&mut self, a: &Args) -> Result<Json, Failure> {
        let key = a.text("key")?;
        let shown: ShownAs = a.json("shown_as")?;
        let who = Who::person(self.author()?);
        let opts = self.save_options();
        let saved = self
            .device
            .store_mut()
            .set_shown_as_with(who, &key, shown, &opts)?;
        Ok(saved
            .as_ref()
            .map_or_else(|| json!({"entry": null}), saved_json))
    }

    fn shown_as(&self, a: &Args) -> Result<Json, Failure> {
        let key = a.text("key")?;
        Ok(json!({"shown_as": self.device.store().shown_as(&key)?.word()}))
    }

    /// Who an event is for now: its `event_for` rows that are there.
    fn whom(&self, event: &RowId) -> Result<Vec<RowId>, Failure> {
        let text = event.to_text();
        Ok(self
            .device
            .store()
            .rows("event_for", false)?
            .iter()
            .filter(|r| r.get("event").as_text() == Some(text.as_str()))
            .filter_map(|r| r.get("entity").as_text().and_then(|e| RowId::parse(e).ok()))
            .collect())
    }

    /// One role-aware save for the whole reviewed event, including V1's individual setters.
    fn edit_event(
        &mut self,
        a: &Args,
        event: &RowId,
        edit: EventEdit<'_>,
    ) -> Result<Json, Failure> {
        let revision = a.revision("revision")?;
        let opts = self.save_options();
        let saved = if self.device.store().role()? == homefellow_core::limits::Role::Shared {
            self.device.store_mut().edit_event_on_screen(
                a.opt_text("code")?.as_deref(),
                event,
                edit,
                revision.as_deref(),
                &opts,
            )?
        } else {
            let by = self.author()?;
            self.device
                .store_mut()
                .edit_event(&by, event, edit, revision.as_deref(), &opts)?
        };
        Ok(done(&saved))
    }

    /// Says an event is no longer for someone (the rest stay).
    fn remove_event_for(&mut self, a: &Args) -> Result<Json, Failure> {
        let (event, entity) = (a.row("event")?, a.row("entity")?);
        let whom: Vec<RowId> = self
            .whom(&event)?
            .into_iter()
            .filter(|e| *e != entity)
            .collect();
        self.edit_event(a, &event, EventEdit::For(&whom))
    }

    /// Who an event is for, exactly these (`for`, a list; empty is nobody), in one entry.
    fn set_event_whom(&mut self, a: &Args) -> Result<Json, Failure> {
        let event = a.row("event")?;
        let whom = a.rows("for", crate::args::MAX_FOR)?;
        self.edit_event(a, &event, EventEdit::For(&whom))
    }

    /// An event's kind (`appointment`, `practice`…), or none.
    fn set_event_kind(&mut self, a: &Args) -> Result<Json, Failure> {
        let event = a.row("event")?;
        let kind = a.opt_text("kind")?;
        self.edit_event(a, &event, EventEdit::Kind(kind.as_deref()))
    }

    /// The family's note on an event, or none.
    fn set_event_note(&mut self, a: &Args) -> Result<Json, Failure> {
        let event = a.row("event")?;
        let note = a.opt_text("note")?;
        self.edit_event(a, &event, EventEdit::Note(note.as_deref()))
    }

    /// Changes an event of Homefellow's own from the New event form's fields (`title`, `starts`, `ends`,
    /// `all_day`, `time_zone`, `repeats`, `place`): kept for the app's first screens; `change_own_event` takes the
    /// core's `OwnEventChange`. An event on a calendar is `not_yours_to_set`: the app opens the phone's editor.
    fn change_event(&mut self, a: &Args) -> Result<Json, Failure> {
        let event = a.row("event")?;
        let time = EventTime {
            starts: Some(start(a, "starts")?),
            ends: Some(start(a, "ends")?),
            all_day: Some(a.flag("all_day", false)?),
            // None given: the household's, as when it was added; never dropped.
            time_zone: match a.opt_text("time_zone")? {
                Some(z) => Some(nfc(&z)),
                None => self.device.store().household()?.and_then(|h| h.time_zone),
            },
            repeats: a.opt_text("repeats")?.map(|r| nfc(&r)),
        };
        let change = OwnEventChange {
            title: homefellow_core::Field::Set(nfc(&a.text("title")?)),
            repeats: time.repeats.clone().into(),
            time: Some(time),
            place: a.opt_text("place")?.map(|p| nfc(&p)).into(),
            note: homefellow_core::Field::Keep,
        };
        self.change_own(a, &event, &change)
    }

    fn change_own_event(&mut self, a: &Args) -> Result<Json, Failure> {
        self.change_own(a, &a.row("event")?, &a.typed("change")?)
    }

    fn change_own(
        &mut self,
        a: &Args,
        event: &RowId,
        change: &OwnEventChange,
    ) -> Result<Json, Failure> {
        let whom = if a.raw("for").is_some() {
            Some(a.rows("for", crate::args::MAX_FOR)?)
        } else {
            None
        };
        self.edit_event(
            a,
            event,
            EventEdit::Change {
                change,
                whom: whom.as_deref(),
            },
        )
    }

    fn remove_own_event(&mut self, a: &Args) -> Result<Json, Failure> {
        self.edit_event(a, &a.row("event")?, EventEdit::Remove)
    }

    /// Takes what this device read from one of its calendars (the `reading` field, in the core's JSON form).
    pub(crate) fn take_calendar_reading(&mut self, a: &Args) -> Result<Json, Failure> {
        let raw = a
            .raw("reading")
            .ok_or_else(|| Failure::arg("missing field \"reading\""))?;
        let reading: CalendarReading = serde_json::from_value(raw.clone())
            .map_err(|e| Failure::arg(format!("not a calendar reading: {e}")))?;
        let opts = self.save_options();
        let taken = self.device.take_calendar_reading(&reading, &opts)?;
        Ok(taken_json(&taken))
    }

    /// Records that the app wrote an event to the phone's calendar, with the id the calendar gave it.
    pub(crate) fn event_written(&mut self, a: &Args) -> Result<Json, Failure> {
        let event = a.row("event")?;
        let source_id = a.text("source_id")?;
        self.device.event_written(&event, &source_id)?;
        Ok(json!({"event": event.to_text(), "source_id": source_id, "state": "written"}))
    }

    /// The events still to be written to the phone's calendar, oldest first.
    pub(crate) fn calendar_writes(&self) -> Result<Json, Failure> {
        let writes = self.device.calendar_writes()?;
        Ok(json!({"writes": writes.iter().map(write_json).collect::<Vec<_>>()}))
    }

    /// Every event (gone ones included, so a test can see one gone from its calendar), each with who it's for,
    /// its `event_source` rows and its changed occurrences, and the calendars, in the order of their ids.
    /// When this device is on a family screen, per-screen calendar visibility applies: `off` calendars and their
    /// events are omitted, and `busy_only` events have their title, place and notes stripped.
    pub(crate) fn events(&self) -> Result<Json, Failure> {
        let store = self.device.store();
        let on_screen = store.on_family_screen()?;
        let effective_shown: std::collections::BTreeMap<String, String> = if on_screen {
            store
                .this_device_settings()?
                .calendars
                .into_iter()
                .map(|c| (c.calendar.to_text(), c.shown_as))
                .collect()
        } else {
            std::collections::BTreeMap::new()
        };
        let fors = store.rows("event_for", false)?;
        let sources = store.rows("event_source", true)?;
        let changes = store.rows("event_change", false)?;
        let of = |rows: &[Row], event: &str| -> Vec<Json> {
            rows.iter()
                .filter(|r| r.get("event").as_text() == Some(event))
                .map(row_json)
                .collect()
        };
        let mut events = store.rows("event", true)?;
        events.sort_by(|a, b| a.id.cmp(&b.id));
        let mut calendars = store.rows("calendar", true)?;
        calendars.sort_by(|a, b| a.id.cmp(&b.id));
        let cal_gone: std::collections::BTreeSet<&str> = calendars
            .iter()
            .filter(|c| matches!(c.get("gone"), Value::Bool(true) | Value::Number(1)))
            .map(|c| c.id.as_str())
            .collect();
        let list: Vec<Json> = events
            .iter()
            .filter_map(|e| {
                let cal_id = e.get("calendar").as_text();
                let mut busy_only = false;
                if on_screen {
                    if let Some(cid) = cal_id {
                        if cal_gone.contains(cid) {
                            return None;
                        }
                        match effective_shown.get(cid).map(String::as_str) {
                            Some("off") => return None,
                            Some("everything") => {}
                            Some(_) => busy_only = true,
                            None => {}
                        }
                    }
                }
                let mut j = row_json(e);
                let mut ch = of(&changes, &e.id);
                if busy_only {
                    j["title"] = Json::Null;
                    j["kind"] = Json::Null;
                    j["place"] = Json::Null;
                    j["note"] = Json::Null;
                    j["calendar_notes"] = Json::Null;
                    j["calendar_notes_cut"] = json!(false);
                    for c in &mut ch {
                        c["title"] = Json::Null;
                        c["place"] = Json::Null;
                        c["calendar_notes"] = Json::Null;
                        c["calendar_notes_cut"] = json!(false);
                    }
                }
                j["for"] = fors
                    .iter()
                    .filter(|r| r.get("event").as_text() == Some(e.id.as_str()))
                    .map(|r| r.get("entity").clone())
                    .map(|v| serde_json::to_value(v).unwrap_or(Json::Null))
                    .collect();
                j["changes"] = Json::Array(ch);
                if on_screen {
                    j["made_by"] = Json::Null;
                    j["sources"] = json!([]);
                    return Some(j);
                }
                j["sources"] = Json::Array(of(&sources, &e.id));
                if let Some((state, sid)) = RowId::parse(&e.id)
                    .ok()
                    .and_then(|id| store.write_intent(&id).ok().flatten())
                {
                    j["write"] = json!({"state": state, "source_id": sid});
                }
                Some(j)
            })
            .collect();
        let calendars: Vec<Json> = calendars
            .iter()
            .filter_map(|c| {
                if on_screen
                    && (cal_gone.contains(c.id.as_str())
                        || effective_shown.get(&c.id).map(String::as_str) == Some("off"))
                {
                    return None;
                }
                let mut j = row_json(c);
                if let Some(shown) = effective_shown.get(&c.id) {
                    j["shown_as"] = json!(shown);
                }
                if on_screen {
                    j["account"] = Json::Null;
                    j["key"] = Json::Null;
                    j["sent_by"] = Json::Null;
                    return Some(j);
                }
                // This device's own key for it, if it sends it.
                j["key"] = json!(RowId::parse(&c.id)
                    .ok()
                    .and_then(|id| store.calendar_key(&id).ok().flatten()));
                Some(j)
            })
            .collect();
        Ok(json!({"events": list, "calendars": calendars}))
    }

    /// Says an event is for someone too (the others stay), in one entry. The reply's `event_for` is the row.
    pub(crate) fn set_event_for(&mut self, a: &Args) -> Result<Json, Failure> {
        let (event, entity) = (a.row("event")?, a.row("entity")?);
        let mut whom = self.whom(&event)?;
        if !whom.contains(&entity) {
            whom.push(entity.clone());
        }
        let mut out = self.edit_event(a, &event, EventEdit::For(&whom))?;
        out["event_for"] = json!(RowId::event_for(&event, &entity).to_text());
        Ok(out)
    }

    /// Adds a person to the household: Eli, so an event can be for him.
    pub fn add_person(&mut self, a: &Args) -> Result<Json, Failure> {
        let name = a.text("name")?;
        let values = [
            ("type", Value::text("person")),
            ("name", Value::text(&name)),
        ];
        let (who, opts) = (Who::person(self.author()?), self.save_options());
        let saved = self.device.store_mut().save_with(
            who,
            Kind::Add,
            vec![Write::add("entity", values)],
            &opts,
        )?;
        let mut out = json!({"person": saved.ids.first().map(RowId::to_text), "entry": saved.entry.as_ref().map(|e| e.id.to_text())});
        if saved.repeated {
            out["repeated"] = json!(true);
        }
        Ok(out)
    }

    /// Picks the household's calendar for events added in Homefellow (or none, with no `calendar`).
    pub(crate) fn set_new_events_calendar(&mut self, a: &Args) -> Result<Json, Failure> {
        let calendar = a.opt_row("calendar")?;
        let value = calendar
            .as_ref()
            .map_or(Value::Null, |c| Value::text(&c.to_text()));
        let (who, opts) = (Who::person(self.author()?), self.save_options());
        let saved = self.device.store_mut().save_with(
            who,
            Kind::Edit,
            vec![Write::set(
                "household",
                RowId::HOUSEHOLD,
                [("new_events_calendar", value)],
            )],
            &opts,
        )?;
        let mut out = json!({"entry": saved.entry.as_ref().map(|e| e.id.to_text())});
        if saved.repeated {
            out["repeated"] = json!(true);
        }
        Ok(out)
    }
}

/// Checked V1 fields for one addition, including the selected round when booking.
pub(crate) struct EventCreation {
    new: NewEvent,
    family: EventFamily,
    booking: Option<homefellow_core::todos::Booking>,
    code: Option<String>,
}

impl Args<'_> {
    pub(crate) fn event_form(&self, _name: &str) -> Result<EventCreation, Failure> {
        let new = NewEvent {
            title: nfc(&self.text("title")?),
            time: EventTime {
                starts: Some(start(self, "starts")?),
                ends: Some(start(self, "ends")?),
                all_day: Some(self.flag("all_day", false)?),
                time_zone: self.opt_text("time_zone")?.map(|s| nfc(&s)),
                repeats: self.opt_text("repeats")?.map(|s| nfc(&s)),
            },
            place: self.opt_text("place")?.map(|s| nfc(&s)),
        };
        // Who it's for, its kind and note go in the event's own entry: one undo takes back all of it.
        let family = EventFamily {
            for_whom: self.rows("for", crate::args::MAX_FOR)?,
            kind: self.opt_text("kind")?,
            note: self.opt_text("note")?,
        };
        Ok(EventCreation {
            new,
            family,
            booking: self
                .raw("booking")
                .map(|_| self.typed("booking"))
                .transpose()?,
            code: self.opt_text("code")?,
        })
    }
}

impl AddEvent {
    pub(crate) fn execute(
        self,
        session: &mut Commands,
    ) -> Result<homefellow_core::EventAdded, Failure> {
        let EventCreation {
            new,
            family,
            booking,
            code,
        } = self.draft;
        let opts = session.save_options();
        if let Some(booking) = booking {
            let by = session.author()?;
            Ok(session
                .device
                .store_mut()
                .book_appointment(&by, &new, &family, &booking, &opts)?)
        } else if session.device.store().role()? == homefellow_core::limits::Role::Shared {
            Ok(session
                .device
                .add_event_on_screen(&new, &family, code.as_deref(), &opts)?)
        } else {
            let who = Who::person(session.author()?);
            Ok(session.device.add_event_with(who, &new, &family, &opts)?)
        }
    }
}
