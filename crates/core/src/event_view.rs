//! One event as its sheet shows it, and the to-dos timed from it: what Today's event sheet reads in one call
//! each, instead of finding the event in a year of the agenda.

use std::collections::HashMap;

use rusqlite::OptionalExtension;
use serde::Serialize;

use homefellow_protocol::{EventStart, FullDate, Kind, Line, Moment, RowId};

use crate::agenda::{self, AgendaItem, Series, Whom};
use crate::calendar::setting;
use crate::device::Device;
use crate::due::{self, DueTodo, Occurrences};
use crate::edits::{refuse, Refusal};
use crate::error::Result;
use crate::repeats::{self, OneOccurrence, RepeatProblem};
use crate::sending::ID_TO_KEY;
use crate::store::{Standing, Store};
use crate::SyncResult;

/// One event, or one occurrence of a repeating one, as its sheet shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventView {
    /// Opaque version of the event and its explicit assignments shared by every occurrence.
    pub edit_revision: String,
    /// Exact recurrence to carry through a time edit when this is a Homefellow event.
    /// Calendar source rules are never part of this field.
    pub own_repeat: Option<String>,
    /// The occurrence as the agenda shows it: its calendar, its times in the household's zone, who it's for,
    /// its kind, the family's note, its place (the calendar's, for an event from a calendar), how it repeats.
    /// Cancelled and gone events are given too, saying so in `status` and `gone`.
    pub item: AgendaItem,
    /// The occurrence named is one of the series that's skipped: `item` has the times it would have had.
    pub skipped: bool,
    /// Homefellow's own (on no calendar), rather than from a calendar.
    pub own: bool,
    /// Whether its title, time and place can be changed from this phone: one of Homefellow's own, with
    /// `change_own_event`; one from a calendar this phone has (it sends it, or was told which of its calendars
    /// it is), in the phone's own editor. Who it's for, its kind and the family's note can be set on any event.
    pub can_change: bool,
    /// The person who added it in Homefellow, from the record; none for an event read from a calendar or made
    /// by a rule (a birthday).
    pub added_by: Option<Whom>,
    /// When they added it, by their phone's clock.
    pub added_at: Option<Moment>,
    /// This phone's own key for the event's calendar, when it has its own copy of it.
    pub calendar_key: Option<String>,
    /// The phone calendar's own id for the event, on a phone that has it: the one that sends its calendar (from
    /// what it read), or one that wrote it there. None on every other phone.
    pub source_id: Option<String>,
}

/// How a to-do is tied to an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tie {
    /// Timed from it: due some days before it, or before one occurrence.
    Before,
    /// The appointment booked for a repeating to-do's round.
    Appointment,
}

/// A to-do tied to an event: where it stands, as the due list gives it, and how it's tied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventTodo {
    /// Where it stands on the day asked about: the due list's fields.
    #[serde(flatten)]
    pub todo: DueTodo,
    /// Timed from the event, or its appointment.
    pub tie: Tie,
    /// For one timed from it, how many days before.
    pub days_before: Option<i64>,
    /// For one timed from one occurrence, that occurrence's original start; none when it comes round each time.
    pub occurrence: Option<String>,
}

impl Store {
    /// One event as its sheet shows it; for a repeating one, the occurrence named by its original start (as the
    /// agenda's `occurrence` gives it), or its first with none named. Refused with `NotThere` for an event that
    /// isn't there or an occurrence the series doesn't have, `NotARepeatingEvent` for an occurrence named on an
    /// event that doesn't repeat (other than its own start).
    pub fn event_view(&self, event: &RowId, occurrence: Option<EventStart>) -> Result<EventView> {
        let conn = &self.conn;
        let row = conn
            .prepare_cached(&format!(
                r#"SELECT {} FROM "event" WHERE "id" = ?1"#,
                agenda::EVENT_COLUMNS
            ))?
            .query_row([event.to_text()], agenda::event_row)
            .optional()?;
        let Some(e) = row else {
            return refuse(Refusal::NotThere {
                table: "event",
                id: event.to_text(),
            });
        };
        let (_, hz, _) = agenda::household_zone(conn)?;
        let (zone, zone_not_known) = agenda::event_zone(&e.time, &hz, &mut HashMap::new());
        let changes = if e.time.repeats.is_some() {
            agenda::changes_of(conn, &e.id)?
        } else {
            Vec::new()
        };
        let (o, skipped) = match repeats::one_occurrence(&e.time, &zone, &changes, occurrence) {
            OneOccurrence::Found(o) => (o, false),
            OneOccurrence::Skipped(o) => (o, true),
            OneOccurrence::NotOne if e.time.repeats.is_none() && occurrence.is_some() => {
                return refuse(Refusal::NotARepeatingEvent)
            }
            OneOccurrence::NotOne => {
                let id = occurrence.map_or_else(|| event.to_text(), |o| o.to_text());
                return refuse(Refusal::NotThere {
                    table: "occurrence",
                    id,
                });
            }
        };
        let names = agenda::entity_names(conn)?;
        let calendars = agenda::calendar_rows(conn)?;
        let on_screen = self.on_family_screen()?;
        if on_screen {
            if let Some(cal_id) = e.calendar.as_deref() {
                if let Some(c) = calendars.get(cal_id) {
                    if c.gone || c.shown_as.as_deref() == Some("off") {
                        return refuse(Refusal::NotThere {
                            table: "event",
                            id: event.to_text(),
                        });
                    }
                }
            }
        }
        let calendar = e
            .calendar
            .as_deref()
            .and_then(|c| agenda::agenda_calendar(c, calendars.get(c), &names));
        let busy_only = calendar.as_ref().is_some_and(|c| c.busy_only);
        let problem = e
            .time
            .repeats
            .as_deref()
            .and_then(|p| repeats::Pattern::parse(p).err())
            .map(|problem| RepeatProblem::PatternNotUnderstood { problem });
        let (for_whom, for_whom_from_calendar) =
            agenda::whom_for(conn, &e.id, calendar.as_ref(), &names)?;
        let series = Series {
            event: event.clone(),
            for_whom,
            for_whom_from_calendar,
            repeat_rule: repeats::describe(&e.time, &zone),
            calendar,
            zone_not_known,
            repeats: e.time.repeats.is_some(),
            problem,
        };
        let Some(item) = series.item(&e, &hz, o) else {
            return refuse(Refusal::NotThere {
                table: "occurrence",
                id: event.to_text(),
            });
        };
        let calendar_id = e.calendar.as_deref().and_then(|c| RowId::parse(c).ok());
        let calendar_key = match &calendar_id {
            Some(c) => setting(conn, &format!("{ID_TO_KEY}{}", c.to_text()))?,
            None => None,
        };
        let (added_by, added_at) = if busy_only || self.role()? == crate::limits::Role::Shared {
            (None, None)
        } else {
            match self.added_by(event)? {
                Some((by, at)) => (agenda::whom_of(&names, &by.to_text()), Some(at)),
                None => (None, None),
            }
        };
        Ok(EventView {
            edit_revision: self.row_revision("event", event)?,
            own_repeat: if e.calendar.is_none() {
                e.time.repeats
            } else {
                None
            },
            item,
            skipped,
            own: calendar_id.is_none(),
            can_change: calendar_id.is_none() || calendar_key.is_some(),
            added_by,
            added_at,
            source_id: match &calendar_id {
                Some(c) => self.own_source_id(event, c)?,
                None => None,
            },
            calendar_key,
        })
    }

    /// The person whose `add` made an event, and when: the earliest add by a person among the changes to its
    /// time that still count. None when it was read from a calendar or made by a rule.
    fn added_by(&self, event: &RowId) -> Result<Option<(RowId, Moment)>> {
        let line = Line::plain("event", event.clone(), "time")?;
        let adds = self.history(&line)?.into_iter().filter(|h| {
            h.kind == Kind::Add && matches!(h.standing, Standing::Winning | Standing::Lost)
        });
        Ok(adds
            .filter_map(|h| Some((h.clock, h.by?, h.at)))
            .min_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, by, at)| (by, at)))
    }

    /// This phone's own calendar id for an event on one of its calendars: what it read for the event's
    /// `event_source` rows on that calendar, else what it was given when it wrote the event there.
    fn own_source_id(&self, event: &RowId, calendar: &RowId) -> Result<Option<String>> {
        let read: Option<String> = self
            .conn
            .prepare_cached(
                r#"SELECT s."source_id" FROM "event_source" s JOIN "calendar_read" r ON r."calendar" = s."calendar" AND r."source_id" = s."source_id"
                   WHERE s."event" = ?1 AND s."calendar" = ?2 AND s."gone" IS NOT 1 ORDER BY s."source_id" LIMIT 1"#,
            )?
            .query_row([event.to_text(), calendar.to_text()], |r| r.get(0))
            .optional()?;
        if read.is_some() {
            return Ok(read);
        }
        Ok(self
            .write_intent(event)?
            .filter(|(state, _)| state == "written")
            .and_then(|(_, sid)| sid))
    }

    /// The to-dos tied to an event: timed from it (for one occurrence, those timed from that occurrence and those
    /// that come round each time) and those it's the appointment of, each where it stands on `today` with the
    /// due list's fields, in the due list's order. Done and ended ones are included, saying so. Refused with
    /// `NotThere` for an event that isn't there, `NotARepeatingEvent` for an occurrence named on an event that
    /// doesn't repeat (other than its own start).
    pub fn todos_for_event(
        &self,
        event: &RowId,
        occurrence: Option<EventStart>,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Vec<EventTodo>> {
        let time = crate::calendar::value_of(&self.conn, "event", event, "time")?;
        if !crate::calendar::is_there(&self.conn, "event", event)? {
            return refuse(Refusal::NotThere {
                table: "event",
                id: event.to_text(),
            });
        }
        let time = time.and_then(|v| homefellow_protocol::EventTime::from_value(&v).ok());
        if let (Some(occ), Some(t)) = (occurrence, &time) {
            if t.repeats.is_none() && t.starts != Some(occ) {
                return refuse(Refusal::NotARepeatingEvent);
            }
        }
        let facts = self.todo_facts()?;
        let ignored = crate::rounds::ignored_links(&self.timing_links()?);
        let due = due::work_out(&facts, &ignored, today, self.week_starts()?, events)?;
        let mut out = Vec::new();
        for f in facts.values() {
            let t = &f.timing;
            let tie = if t.before_event.as_ref() == Some(event)
                && occurrence.is_none_or(|o| t.before_occurrence.is_none_or(|b| b == o))
            {
                Tie::Before
            } else if t.appointment.as_ref() == Some(event) {
                Tie::Appointment
            } else {
                continue;
            };
            let Some(todo) = due.get(&f.id).cloned() else {
                continue;
            };
            let before = tie == Tie::Before;
            out.push(EventTodo {
                todo,
                tie,
                days_before: if before { t.days_before } else { None },
                occurrence: if before {
                    t.before_occurrence.map(|o| o.to_text())
                } else {
                    None
                },
            });
        }
        out.sort_by(|a, b| {
            let key = |d: &DueTodo| (d.due.is_none(), d.due, d.title.to_lowercase(), d.id.clone());
            key(&a.todo).cmp(&key(&b.todo))
        });
        Ok(out)
    }
}

impl Device {
    /// One event as its sheet shows it (`Store::event_view`).
    pub fn event_view(
        &self,
        event: &RowId,
        occurrence: Option<EventStart>,
    ) -> SyncResult<EventView> {
        Ok(self.store().event_view(event, occurrence)?)
    }

    /// The to-dos tied to an event, against the calendar with repeats worked out (`Store::todos_for_event`).
    pub fn todos_for_event(
        &self,
        event: &RowId,
        occurrence: Option<EventStart>,
        today: FullDate,
    ) -> SyncResult<Vec<EventTodo>> {
        let s = self.store();
        Ok(s.todos_for_event(event, occurrence, today, &s.calendar_events())?)
    }
}
