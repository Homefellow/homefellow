//! To-dos: typed functions over the one door to add one, change its title, who, note and what it's about, set
//! its timing as the one group, tick it, skip a round, end it, take each back, and tie a repeating one to an
//! appointment. Each saves only what changed, takes an optional save token, and says which entry to undo.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use homefellow_protocol::{
    EventStart, FullDate, GroupKind, Kind, Length, RowId, TodoTiming, Value,
};

use crate::edits::{
    field_value, refuse, short_text, text_within, Done, Field, Refusal, MAX_LONG_TEXT,
};
use crate::error::{CoreError, Result, TimingProblem};
use crate::home::{row_id_of, EntityType, MAX_PER_SAVE};
use crate::save::{SaveOptions, Who, Write};
use crate::store::Store;

/// The most days before an event or another to-do a to-do can be timed: ten years.
pub const MAX_DAYS_BEFORE: u32 = 3650;
/// The most links in a chain of to-dos timed from each other (formats section 13).
pub const MAX_CHAIN: usize = 8;

/// When a to-do is due: one way, or none at all ("Buy stamps").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "way", rename_all = "snake_case", deny_unknown_fields)]
pub enum Timing {
    /// No date.
    #[default]
    None,
    /// On a date: renew the registration by March 31.
    On {
        /// The day.
        due: FullDate,
    },
    /// Some days before an event, or one occurrence of a repeating one: it moves when the event moves.
    BeforeEvent {
        /// The event.
        event: RowId,
        /// For a repeating event, which occurrence, by its original start.
        #[serde(default)]
        occurrence: Option<EventStart>,
        /// How many days before.
        #[serde(default)]
        days_before: u32,
    },
    /// Some days before another to-do is due: booking the grooming before the grooming.
    BeforeTodo {
        /// The other to-do.
        todo: RowId,
        /// How many days before.
        #[serde(default)]
        days_before: u32,
    },
    /// A while after it was last done: every eight weeks.
    Repeats {
        /// The gap.
        every: Length,
        /// When it's first due, if it has never been done.
        #[serde(default)]
        first_due: Option<FullDate>,
    },
}

impl Timing {
    /// The group's value, keeping `appointment` (which only a repeating timing has).
    pub(crate) fn to_group(&self, appointment: Option<RowId>) -> TodoTiming {
        let mut t = TodoTiming::default();
        match self {
            Timing::None => {}
            Timing::On { due } => t.due = Some(*due),
            Timing::BeforeEvent {
                event,
                occurrence,
                days_before,
            } => {
                t.before_event = Some(event.clone());
                t.before_occurrence = *occurrence;
                t.days_before = Some(i64::from(*days_before));
            }
            Timing::BeforeTodo { todo, days_before } => {
                t.before_todo = Some(todo.clone());
                t.days_before = Some(i64::from(*days_before));
            }
            Timing::Repeats { every, first_due } => {
                t.repeats_every = Some(*every);
                t.first_due = *first_due;
                t.appointment = appointment;
            }
        }
        t
    }
}

/// A new to-do. Only the title is required.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTodo {
    /// "Book Biscuit's grooming".
    pub title: String,
    /// The person doing it; `None` is anyone.
    #[serde(default)]
    pub who: Option<RowId>,
    /// A note.
    #[serde(default)]
    pub note: Option<String>,
    /// What it's about: Biscuit, Paws & Claws.
    #[serde(default)]
    pub about: Vec<RowId>,
    /// When it's due.
    #[serde(default)]
    pub timing: Timing,
    /// How far ahead it appears and notifies.
    #[serde(default)]
    pub shows_before: Option<Length>,
    /// For a repeating one, when it was last done ("When was it last done?"), recorded as a tick that day.
    #[serde(default)]
    pub last_done: Option<FullDate>,
    /// Hide from the Family Screen from the first delivery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}

/// A standing tick or skip in the same order used by the editor and by a correction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TodoTick {
    pub id: RowId,
    pub on: FullDate,
    pub by: Option<RowId>,
    pub skipped: bool,
}

/// One edit to a to-do. Omitted members keep changes made elsewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodoChange {
    /// Its title; can't be emptied.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub title: Field<String>,
    /// The person doing it; emptied is anyone.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub who: Field<RowId>,
    /// Its note.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub note: Field<String>,
    /// How far ahead it appears and notifies.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub shows_before: Field<Length>,
    /// A complete timing, including `Timing::None` to remove a date.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub timing: Option<Timing>,
    /// Replace the set, including an empty set.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub about: Option<Vec<RowId>>,
    /// Whether this to-do is hidden from a Family Screen.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub private: Option<bool>,
    /// The revision of the reviewed sheet (including links and ticks).
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub revision: Option<String>,
    /// A correction to standing completions. A person replaces the credit on the most recent
    /// completion day. Null takes back the reviewed ticks (only the latest for a repeat).
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub done_by: Field<RowId>,
    /// Reissue the reviewed one-off completions with the new timing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_done: bool,
    /// Last completion given while converting to a repeating to-do.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub last_done: Option<FullDate>,
}

/// A repeating to-do as reviewed before choosing a new appointment.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Booking {
    /// The task receiving the appointment.
    pub todo: RowId,
    /// The task sheet, including the round and previous bookings.
    pub revision: String,
}

impl Booking {
    /// Called inside the event's savepoint, after checking for a retry.
    pub(crate) fn write(
        &self,
        conn: &rusqlite::Connection,
        event: &RowId,
        start: Option<&EventStart>,
    ) -> Result<Write> {
        if crate::home::row_revision(conn, "todo", &self.todo)? != self.revision {
            return refuse(Refusal::RecordChanged);
        }
        let write = appointment_write(conn, &self.todo, Some(event))?;
        check_round(conn, &self.todo, start.map(crate::due::start_day))?;
        Ok(write)
    }
}

/// A new booking and a reviewed link must both affect the next due date.
/// Compare the event's own day, just as CalendarEvents::day_of does.
/// The caller holds the writer and has already handled retries.
fn check_round(conn: &rusqlite::Connection, todo: &RowId, day: Option<FullDate>) -> Result<()> {
    let latest: Option<String> = conn.query_row(
        r#"SELECT MAX("on") FROM "todo_done" WHERE "todo"=?1 AND "gone" IS NOT 1"#,
        [todo.to_text()],
        |row| row.get(0),
    )?;
    let moved = latest
        .as_deref()
        .map(FullDate::parse)
        .transpose()
        .map_err(|_| CoreError::Refused(Refusal::RecordChanged))?;
    if !crate::rounds::appointment_counts(day, moved) {
        return refuse(Refusal::RecordChanged);
    }
    Ok(())
}

fn appointment_write(
    conn: &rusqlite::Connection,
    id: &RowId,
    event: Option<&RowId>,
) -> Result<Write> {
    let live: bool = conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "todo" WHERE "id" = ?1 AND "gone" IS NOT 1)"#,
        [id.to_text()],
        |r| r.get(0),
    )?;
    if !live {
        return refuse(Refusal::NotThere {
            table: "todo",
            id: id.to_text(),
        });
    }
    let mut timing = match crate::calendar::value_of(conn, "todo", id, timing_line())? {
        Some(value) if !value.is_null() => TodoTiming::from_value(&value)?,
        _ => return refuse(Refusal::NotRepeating),
    };
    if timing.repeats_every.is_none() {
        return refuse(Refusal::NotRepeating);
    }
    timing.appointment = event.cloned();
    Ok(Write::set(
        "todo",
        id.clone(),
        [(timing_line(), timing.to_value())],
    ))
}

fn timing_line() -> &'static str {
    GroupKind::TodoTiming.column()
}

impl Store {
    /// Refuses unless the to-do is there and not gone.
    fn need_todo(&self, id: &RowId) -> Result<()> {
        if self.live("todo", id)? {
            Ok(())
        } else {
            refuse(Refusal::NotThere {
                table: "todo",
                id: id.to_text(),
            })
        }
    }

    fn need_person(&self, id: &RowId) -> Result<()> {
        self.need_entity(id, Some(EntityType::Person)).map(|_| ())
    }

    /// Refuses unless the event is there and still happening (not cancelled, gone from its calendar or
    /// removed). Returns whether it repeats.
    fn need_live_event(&self, event: &RowId) -> Result<bool> {
        let Some(r) = self.row("event", event)? else {
            return refuse(Refusal::NotThere {
                table: "event",
                id: event.to_text(),
            });
        };
        if crate::home::is_gone(&r)
            || matches!(
                r.get("status").as_text(),
                Some("cancelled" | "gone_from_its_calendar")
            )
        {
            return refuse(Refusal::EventEnded);
        }
        Ok(r.get("repeats").as_text().is_some_and(|s| !s.is_empty()))
    }

    /// Checks what a timing points at: an event that's there and happening (an occurrence only on one that
    /// repeats), another to-do that's there and isn't this one, and a chain no longer than formats section 13
    /// allows.
    fn check_timing_refs(&self, todo: Option<&RowId>, timing: &Timing) -> Result<()> {
        match timing {
            Timing::BeforeEvent {
                event,
                days_before,
                occurrence,
            } => {
                let repeats = self.need_live_event(event)?;
                if occurrence.is_some() && !repeats {
                    return refuse(Refusal::NotARepeatingEvent);
                }
                check_days(*days_before)
            }
            Timing::BeforeTodo {
                todo: other,
                days_before,
            } => {
                if todo == Some(other) {
                    return refuse(Refusal::TimedFromItself);
                }
                self.need_todo(other)?;
                check_days(*days_before)?;
                if self.chain_links(todo, other)? > MAX_CHAIN {
                    return refuse(Refusal::ChainTooLong { max: MAX_CHAIN });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// How many links the longest chain through a new link (`todo` timed from `before`) would have: those
    /// above `before`, this one, and those below `todo`. A loop is left to the door.
    fn chain_links(&self, todo: Option<&RowId>, before: &RowId) -> Result<usize> {
        let facts = self.todo_facts()?;
        let mut up = 0;
        let mut seen = BTreeSet::new();
        let mut at = facts.get(before).and_then(|f| f.timing.before_todo.clone());
        while let Some(t) = at {
            if !seen.insert(t.clone()) || Some(&t) == todo {
                break;
            }
            up += 1;
            at = facts.get(&t).and_then(|f| f.timing.before_todo.clone());
        }
        let mut down = 0;
        if let Some(me) = todo {
            // Breadth first from this to-do through the to-dos timed from it.
            let mut level = vec![me.clone()];
            let mut seen = BTreeSet::from([me.clone()]);
            loop {
                let next: Vec<RowId> = facts
                    .values()
                    .filter(|f| {
                        f.timing
                            .before_todo
                            .as_ref()
                            .is_some_and(|b| level.contains(b))
                            && seen.insert(f.id.clone())
                    })
                    .map(|f| f.id.clone())
                    .collect();
                if next.is_empty() {
                    break;
                }
                down += 1;
                level = next;
            }
        }
        Ok(up + 1 + down)
    }

    /// Adds a to-do with whatever of its title, who, note, about, timing and shows-before are given, in one
    /// entry. A repeating one given `last_done` gets a tick on that day in the same entry.
    pub fn add_todo(&mut self, by: &RowId, new: &NewTodo, opts: &SaveOptions) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            let id = saved.ids.first().cloned().unwrap_or_else(RowId::random);
            return Ok(Done::from_saved(id, &saved));
        }
        let id = RowId::random();
        let writes = self.new_todo_writes(by, &id, new, None)?;
        let saved = self.typed_save(by, Kind::Add, writes, opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// The writes that add a to-do with this id, checked. `adding` is an entity being added in the same save,
    /// which the to-do may be about before it's there.
    pub(crate) fn new_todo_writes(
        &self,
        by: &RowId,
        id: &RowId,
        new: &NewTodo,
        adding: Option<&RowId>,
    ) -> Result<Vec<Write>> {
        let mut values = vec![
            ("title", short_text("title", &new.title)?),
            ("status", Value::text("open")),
        ];
        if new.private {
            values.push(("private", Value::Bool(true)));
        }
        if let Some(w) = &new.who {
            self.need_person(w)?;
            values.push(("who", Value::from(w)));
        }
        if let Some(n) = new.note.as_deref().filter(|n| !n.trim().is_empty()) {
            values.push(("note", text_within("note", n, MAX_LONG_TEXT)?));
        }
        if let Some(s) = new.shows_before {
            values.push(("shows_before", Value::from(s)));
        }
        self.check_timing_refs(None, &new.timing)?;
        if new.timing != Timing::None {
            values.push((timing_line(), new.timing.to_group(None).to_value()));
        }
        let mut writes = vec![Write::add_with_id("todo", id.clone(), values)];
        let about: BTreeSet<&RowId> = new.about.iter().collect();
        if about.len() > MAX_PER_SAVE {
            return refuse(Refusal::TooMany {
                what: "things it's about",
                max: MAX_PER_SAVE,
            });
        }
        for e in about {
            if Some(e) != adding {
                self.need_entity(e, None)?;
            }
            writes.push(Write::add(
                "todo_about",
                [("todo", Value::from(id)), ("entity", Value::from(e))],
            ));
        }
        if let Some(on) = new.last_done {
            if !matches!(new.timing, Timing::Repeats { .. }) {
                return refuse(Refusal::NotRepeating);
            }
            writes.push(tick_write(None, id, on, Some(by), false));
        } else if matches!(
            new.timing,
            Timing::Repeats {
                first_due: None,
                ..
            }
        ) {
            // With neither, it would have no day until first ticked: never on a day, never reminded.
            return refuse(Refusal::RepeatsUndated);
        }
        Ok(writes)
    }

    /// Version for the reviewed details, relationships and completion history.
    pub fn todo_revision(&self, id: &RowId) -> Result<String> {
        self.row_revision("todo", id)
    }

    /// Most recent day first. Break same-day ties by ID on every device, including after a rebuild.
    pub fn todo_ticks(&self, id: &RowId) -> Result<Vec<TodoTick>> {
        if self.hides_private()?
            && self.row("todo", id)?.is_some_and(|row| {
                matches!(row.get("private"), Value::Bool(true) | Value::Number(1))
            })
        {
            return refuse(Refusal::NotThere {
                table: "todo",
                id: id.to_text(),
            });
        }
        self.query_rows(
            r#"SELECT "id","on","by","skipped" FROM "todo_done"
               WHERE "todo"=?1 AND "gone" IS NOT 1 ORDER BY "on" DESC, "id""#,
            &[Value::from(id)],
        )?
        .iter()
        .map(|row| {
            let (Some(id), Some(on)) = (
                row.first().and_then(row_id_of),
                row.get(1)
                    .and_then(Value::as_text)
                    .and_then(|s| FullDate::parse(s).ok()),
            ) else {
                return refuse(Refusal::RecordChanged);
            };
            Ok(TodoTick {
                id,
                on,
                by: row.get(2).and_then(row_id_of),
                skipped: matches!(row.get(3), Some(Value::Bool(true) | Value::Number(1))),
            })
        })
        .collect()
    }

    /// Checks the whole form before making a single undoable entry. Only what differs is saved.
    pub fn change_todo(
        &mut self,
        by: &RowId,
        id: &RowId,
        change: &TodoChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        self.need_todo(id)?;
        let mut values = Vec::new();
        if let Some(v) = field_value(&change.title, |s| short_text("title", s))? {
            if v.is_null() {
                return refuse(Refusal::Blank { field: "title" });
            }
            values.push(("title", v));
        }
        if let Field::Set(w) = &change.who {
            self.need_person(w)?;
        }
        if let Some(v) = field_value(&change.who, |w| Ok(Value::from(w)))? {
            values.push(("who", v));
        }
        let note = field_value(&change.note, |n| {
            if n.trim().is_empty() {
                Ok(Value::Null)
            } else {
                text_within("note", n, MAX_LONG_TEXT)
            }
        })?;
        if let Some(v) = note {
            values.push(("note", v));
        }
        if let Some(v) = field_value(&change.shows_before, |s| Ok(Value::from(s)))? {
            values.push(("shows_before", v));
        }
        if let Some(timing) = &change.timing {
            self.check_timing_refs(Some(id), timing)?;
            let value = match timing {
                Timing::None => Value::Null,
                t => {
                    let appointment = self.current_timing(id)?.and_then(|t| t.appointment);
                    t.to_group(appointment).to_value()
                }
            };
            values.push((timing_line(), value));
        }
        if let Some(private) = change.private {
            values.push((
                "private",
                if private {
                    Value::Bool(true)
                } else {
                    Value::Null
                },
            ));
        }
        let mut writes = Vec::new();
        if !values.is_empty() {
            writes.push(Write::set("todo", id.clone(), values));
        }
        if let Some(about) = &change.about {
            writes.extend(self.todo_about_writes(id, about)?);
        }
        if !change.done_by.is_keep() {
            self.correct_ticks(by, id, change, &mut writes)?;
        }
        if change.keep_done || change.last_done.is_some() {
            self.retime_ticks(by, id, change, &mut writes)?;
        }
        self.save_record_edit(by, "todo", id, change.revision.as_deref(), writes, opts)
    }

    /// One correction acts on the same ordered history as the sheet. The write transaction
    /// checks its revision, so a later tick from another device cannot be taken back unseen.
    fn correct_ticks(
        &self,
        by: &RowId,
        id: &RowId,
        change: &TodoChange,
        writes: &mut Vec<Write>,
    ) -> Result<()> {
        if change.revision.is_none() {
            return refuse(Refusal::RecordChanged);
        }
        if change.timing.is_some() || change.keep_done || change.last_done.is_some() {
            return refuse(Refusal::OutOfRange { field: "done_by" });
        }
        let ticks = self.todo_ticks(id)?;
        let Some(latest) = ticks.first() else {
            return refuse(Refusal::RecordChanged);
        };
        let Some(due) = self
            .due_on(latest.on, &crate::StoredEvents(self))?
            .remove(id)
        else {
            return refuse(Refusal::RecordChanged);
        };
        if !due.open {
            return refuse(Refusal::RecordChanged);
        }
        if due.repeats {
            if !matches!(change.done_by, Field::Clear) {
                return refuse(Refusal::OutOfRange { field: "done_by" });
            }
            writes.push(Write::gone("todo_done", latest.id.clone()));
            return Ok(());
        }
        let mut standing = ticks.iter().filter(|tick| !tick.skipped);
        let Some(last) = standing.next() else {
            return refuse(Refusal::RecordChanged);
        };
        if !due.done {
            return refuse(Refusal::RecordChanged);
        }
        if let Field::Set(person) = &change.done_by {
            if person != by {
                self.need_person(person)?;
            }
            if last.by.as_ref() == Some(person) && standing.clone().next().is_none() {
                return Ok(());
            }
            writes.push(tick_write(None, id, last.on, Some(person), false));
        }
        for tick in std::iter::once(last).chain(standing) {
            writes.push(Write::gone("todo_done", tick.id.clone()));
        }
        Ok(())
    }

    /// A tick recorded in the same entry as the new timing counts. Keep each
    /// person's day once, with the original credit. Skips are not completions.
    fn retime_ticks(
        &self,
        by: &RowId,
        id: &RowId,
        change: &TodoChange,
        writes: &mut Vec<Write>,
    ) -> Result<()> {
        if change.revision.is_none() || change.timing.is_none() {
            return refuse(Refusal::RecordChanged);
        }
        if change.last_done.is_some() && !matches!(change.timing, Some(Timing::Repeats { .. })) {
            return refuse(Refusal::NotRepeating);
        }
        if change.keep_done
            && self
                .current_timing(id)?
                .is_some_and(|t| t.repeats_every.is_some())
        {
            return refuse(Refusal::OutOfRange { field: "keep_done" });
        }
        let mut keep = BTreeSet::new();
        if let Some(on) = change.last_done {
            keep.insert((on, by.clone()));
        }
        for tick in self
            .todo_ticks(id)?
            .into_iter()
            .filter(|tick| !tick.skipped)
        {
            let Some(person) = tick.by else {
                return refuse(Refusal::RecordChanged);
            };
            let completion = (tick.on, person);
            if change.keep_done || keep.contains(&completion) {
                writes.push(Write::gone("todo_done", tick.id));
                keep.insert(completion);
            }
        }
        if change.keep_done && keep.is_empty() {
            return refuse(Refusal::RecordChanged);
        }
        for (on, person) in keep {
            writes.push(tick_write(None, id, on, Some(&person), false));
        }
        Ok(())
    }

    /// Says what a to-do is about, as a whole set: what's new is added, what's left out is removed.
    pub fn set_todo_about(
        &mut self,
        by: &RowId,
        id: &RowId,
        about: &[RowId],
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_todo(id)?;
        let writes = self.todo_about_writes(id, about)?;
        self.save_writes(by, id, Kind::Edit, writes, opts)
    }

    fn todo_about_writes(&self, id: &RowId, about: &[RowId]) -> Result<Vec<Write>> {
        let wanted: BTreeSet<&RowId> = about.iter().collect();
        if wanted.len() > MAX_PER_SAVE {
            return refuse(Refusal::TooMany {
                what: "things it's about",
                max: MAX_PER_SAVE,
            });
        }
        let current: BTreeSet<RowId> = self
            .query_rows(
                r#"SELECT "entity" FROM "todo_about" WHERE "todo" = ?1 AND "gone" IS NOT 1"#,
                &[Value::from(id)],
            )?
            .iter()
            .filter_map(|r| r.first().and_then(row_id_of))
            .collect();
        let mut writes = Vec::new();
        for e in &wanted {
            if !current.contains(*e) {
                self.need_entity(e, None)?;
                writes.push(Write::add(
                    "todo_about",
                    [("todo", Value::from(id)), ("entity", Value::from(*e))],
                ));
            }
        }
        for e in &current {
            if !wanted.contains(e) {
                writes.push(Write::gone("todo_about", RowId::todo_about(id, e)));
            }
        }
        Ok(writes)
    }

    /// Sets a to-do's timing, written as the one group. A repeating to-do that stays repeating keeps its
    /// appointment.
    pub fn set_timing(
        &mut self,
        by: &RowId,
        id: &RowId,
        timing: &Timing,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.change_todo(
            by,
            id,
            &TodoChange {
                timing: Some(timing.clone()),
                ..Default::default()
            },
            opts,
        )
    }

    /// The timing as it stands, if it has one that reads.
    fn current_timing(&self, id: &RowId) -> Result<Option<TodoTiming>> {
        Ok(self
            .todo_facts()?
            .remove(id)
            .map(|f| f.timing)
            .filter(|t| *t != TodoTiming::default()))
    }

    /// Ties a repeating to-do to the appointment booked for this round (an event), or unties it (`None`). The
    /// appointment counts only while it's after the latest tick, so nothing has to clear it.
    pub fn tie_appointment(
        &mut self,
        by: &RowId,
        id: &RowId,
        event: Option<&RowId>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.tie_appointment_if(by, id, event, None, opts)
    }

    /// Link an existing event only if the selected round is still current.
    /// Prior clients can still omit the revision.
    pub fn tie_appointment_if(
        &mut self,
        by: &RowId,
        id: &RowId,
        event: Option<&RowId>,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.tie_appointment_at(by, id, event, revision, None, opts)
    }

    /// Link the exact event chosen in the agenda. Its start is in the
    /// household's zone, as displayed. V1 links a row, never one occurrence
    /// of a series. A change to calendar sharing can leave the row intact.
    pub fn tie_appointment_at(
        &mut self,
        by: &RowId,
        id: &RowId,
        event: Option<&RowId>,
        revision: Option<&str>,
        starts: Option<EventStart>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if self.conn.is_autocommit() {
            return crate::edit_group(self, |s| {
                s.tie_appointment_at(by, id, event, revision, starts, opts)
            });
        }
        self.refuse_on_screen()?;
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        let write = appointment_write(&self.conn, id, event)?;
        if let Some(e) = event {
            if self.need_live_event(e)? {
                return refuse(Refusal::RecordChanged);
            }
            let item = self.event_view(e, None)?.item;
            if let Some(calendar) = item.calendar {
                if calendar.busy_only || !self.live("calendar", &calendar.id)? {
                    return refuse(Refusal::RecordChanged);
                }
            }
            if let Some(start) = starts {
                use crate::due::Occurrences;
                if revision.is_none() || item.starts != start.to_text() {
                    return refuse(Refusal::RecordChanged);
                }
                check_round(&self.conn, id, self.calendar_events().day_of(e, None)?)?;
            }
        } else if starts.is_some() {
            return refuse(Refusal::RecordChanged);
        }
        self.save_record_edit(by, "todo", id, revision, vec![write], opts)
    }

    /// Ticks a to-do: done on `on` (which can be in the past) by `done_by` (a person; the caller if `None`), so
    /// Sam can record that Jo did it. The tick is its own row, so two people's ticks both stand. The same person
    /// ticked the same day again saves nothing. A repeating one ticked before its appointment's day is untied
    /// from it in the same entry (formats section 13), as is one skipped.
    pub fn tick(
        &mut self,
        by: &RowId,
        todo: &RowId,
        on: FullDate,
        done_by: Option<&RowId>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if self.conn.is_autocommit() {
            return crate::edit_group(self, |s| s.tick(by, todo, on, done_by, opts));
        }
        let shared = self.role()? == crate::limits::Role::Shared;
        if let Some(p) = done_by {
            if shared || p != by {
                self.need_person(p)?;
            }
        } else if shared {
            self.need_person(by)?;
        }
        if self.on_family_screen()? {
            self.need_shared_todo(todo)?;
        }
        self.add_tick(
            Who::person(by.clone()),
            Some(done_by.unwrap_or(by)),
            todo,
            on,
            false,
            opts,
        )
    }

    /// An API completion is attributed to the hub's named automation.
    /// Its optional person says who did the work. Omission stays unknown.
    /// Only a joined hub with a live grant can take this path, even on a retry.
    pub fn tick_from_hub(
        &mut self,
        actor: &str,
        todo: &RowId,
        on: FullDate,
        done_by: Option<&RowId>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if self.conn.is_autocommit() {
            return crate::edit_group(self, |s| s.tick_from_hub(actor, todo, on, done_by, opts));
        }
        if !self.active_node_writes()?.is_some_and(|w| w.todos) {
            return refuse(Refusal::ChildsDevice);
        }
        self.need_shared_todo(todo)?;
        if let Some(person) = done_by {
            if !self.live("entity", person)? {
                return refuse(Refusal::RecordChanged);
            }
            self.need_person(person)?;
        }
        self.add_tick(Who::actor(actor), done_by, todo, on, false, opts)
    }

    fn need_shared_todo(&self, todo: &RowId) -> Result<()> {
        let visible = self.row("todo", todo)?.is_some_and(|r| {
            !crate::home::is_gone(&r)
                && !matches!(r.get("private"), Value::Bool(true) | Value::Number(1))
        });
        if !visible {
            return refuse(Refusal::NotThere {
                table: "todo",
                id: todo.to_text(),
            });
        }
        Ok(())
    }

    /// "Skip this time": moves a repeating to-do on, or a to-do timed from a repeating one through this round,
    /// without counting as done.
    pub fn skip(
        &mut self,
        by: &RowId,
        todo: &RowId,
        on: FullDate,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_todo(todo)?;
        let facts = self.todo_facts()?;
        let mut at = facts.get(todo);
        let mut steps = 0;
        let repeating = loop {
            match at {
                Some(f) if f.repeats() => break true,
                // Timed from a repeating event with no occurrence named: it comes round each time too.
                Some(f)
                    if f.timing.before_event.is_some() && f.timing.before_occurrence.is_none() =>
                {
                    let e = f.timing.before_event.clone();
                    break e.is_some_and(|e| {
                        self.row("event", &e).ok().flatten().is_some_and(|r| {
                            r.get("repeats").as_text().is_some_and(|s| !s.is_empty())
                        })
                    });
                }
                Some(f) if steps < MAX_CHAIN => {
                    steps += 1;
                    at = f.timing.before_todo.as_ref().and_then(|b| facts.get(b));
                }
                _ => break false,
            }
        };
        if !repeating {
            return refuse(Refusal::NotRepeating);
        }
        self.add_tick(Who::person(by.clone()), Some(by), todo, on, true, opts)
    }

    fn add_tick(
        &mut self,
        who: Who,
        done_by: Option<&RowId>,
        todo: &RowId,
        on: FullDate,
        skipped: bool,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            let id = saved.ids.first().cloned().unwrap_or_else(|| todo.clone());
            return Ok(Done::from_saved(id, &saved));
        }
        self.need_todo(todo)?;
        let same = self.query_rows(
            r#"SELECT "id" FROM "todo_done" WHERE "todo" = ?1 AND "by" IS ?2 AND "on" = ?3 AND "skipped" IS ?4 AND "gone" IS NOT 1 LIMIT 1"#,
            &[Value::from(todo), done_by.map_or(Value::Null, Value::from), Value::from(on), Value::Bool(skipped)],
        )?;
        if let Some(existing) = same.first().and_then(|r| r.first()).and_then(row_id_of) {
            return self.unchanged_returning(existing.clone(), &[existing], opts);
        }
        let id = RowId::random();
        let mut writes = vec![tick_write(Some(id.clone()), todo, on, done_by, skipped)];
        if let Some(untied) = self.untied_by(todo, on)? {
            writes.push(Write::set(
                "todo",
                todo.clone(),
                [(timing_line(), untied.to_value())],
            ));
        }
        let through = if skipped {
            crate::limits::Through::Door
        } else {
            crate::limits::Through::ScreenTick
        };
        let saved = self.save_through(who, Kind::Done, writes, opts, through)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Formats section 13: a tick or a skip dated before a repeating to-do's appointment unties it, in the same
    /// entry, so the round ends there and the next is counted from the tick; undoing the entry brings both
    /// back. The timing to write then (the group whole, `appointment` cleared), or none when nothing unties.
    fn untied_by(&self, todo: &RowId, on: FullDate) -> Result<Option<TodoTiming>> {
        let Some(t) = self
            .current_timing(todo)?
            .filter(|t| t.repeats_every.is_some())
        else {
            return Ok(None);
        };
        let Some(appointment) = &t.appointment else {
            return Ok(None);
        };
        // An appointment whose day isn't known (cancelled, gone) doesn't count, so there's nothing to untie.
        let Some(day) =
            crate::due::Occurrences::day_of(&self.calendar_events(), appointment, None)?
        else {
            return Ok(None);
        };
        if on >= day {
            return Ok(None);
        }
        Ok(Some(TodoTiming {
            appointment: None,
            ..t
        }))
    }

    /// Takes back one tick (or skip), anyone's: the row is marked gone. Another person's tick still stands. It
    /// doesn't bring back an appointment the tick untied (formats section 13): `undo` of the tick's entry does both.
    pub fn take_back_tick(&mut self, by: &RowId, tick: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.remove_row(by, "todo_done", tick, opts)
    }

    /// "Not needed": ends a to-do; a repeating one stops repeating.
    pub fn not_needed(&mut self, by: &RowId, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.set_status(by, id, "not_needed", opts)
    }

    /// Takes back "not needed": the to-do is open again.
    pub fn reopen(&mut self, by: &RowId, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.set_status(by, id, "open", opts)
    }

    fn set_status(
        &mut self,
        by: &RowId,
        id: &RowId,
        status: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_todo(id)?;
        let writes = vec![Write::set(
            "todo",
            id.clone(),
            [("status", Value::text(status))],
        )];
        self.save_writes(by, id, Kind::Edit, writes, opts)
    }

    /// Removes a to-do added by mistake (it's marked gone).
    pub fn remove_todo(&mut self, by: &RowId, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.remove_row(by, "todo", id, opts)
    }

    /// Remove only the version shown when the person chose Remove.
    pub fn remove_todo_if(
        &mut self,
        by: &RowId,
        id: &RowId,
        revision: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.save_record_edit(
            by,
            "todo",
            id,
            Some(revision),
            vec![Write::gone("todo", id.clone())],
            opts,
        )
    }
}

fn check_days(days: u32) -> Result<()> {
    if days > MAX_DAYS_BEFORE {
        return Err(CoreError::BadTiming(TimingProblem::DaysBefore));
    }
    Ok(())
}

pub(crate) fn tick_write(
    id: Option<RowId>,
    todo: &RowId,
    on: FullDate,
    by: Option<&RowId>,
    skipped: bool,
) -> Write {
    let mut values = vec![
        ("todo", Value::from(todo)),
        ("on", Value::from(on)),
        ("skipped", Value::Bool(skipped)),
    ];
    if let Some(person) = by {
        values.push(("by", Value::from(person)));
    }
    match id {
        Some(id) => Write::add_with_id("todo_done", id, values),
        None => Write::add("todo_done", values),
    }
}
