//! What is due (formats section 13): each open to-do's next due date, whether it's showing yet, overdue, done
//! for this round or undated, and the lists for Today. Pure functions over the to-dos' facts, with events reached
//! through [`Occurrences`], the small interface to the calendar.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use homefellow_protocol::{
    Clock, EffectiveClock, EventStart, FullDate, Length, Moment, RowId, TodoTiming, Value,
};

use crate::error::Result;
use crate::home::{row_id_of, text_of};
use crate::rounds::{self, Tick};
use crate::store::Store;

/// The most occurrences one reading of the calendar returns.
pub const MAX_EVENTS: usize = 200;

/// One occurrence of an event: a single event, or one date of a repeating one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Occurrence {
    /// The event.
    pub event: RowId,
    /// Its title (none from a "busy only" calendar).
    pub title: Option<String>,
    /// The day it starts.
    pub day: FullDate,
    /// When it starts: a day if all day, else the time on the wall in `time_zone`.
    pub starts: EventStart,
    /// When it ends.
    pub ends: Option<EventStart>,
    /// Whether it's all day.
    pub all_day: bool,
    /// The zone its times are in.
    pub time_zone: Option<String>,
    /// Where.
    pub place: Option<String>,
    /// For an occurrence of a repeating event, when it would have started: the occurrence's name.
    pub original_start: Option<EventStart>,
    /// The calendar event's own notes (none from a "busy only" calendar).
    pub calendar_notes: Option<String>,
    /// Its calendar's colour, as the sending device gave it; none for Homefellow's own or not yet known.
    pub colour: Option<String>,
    /// The rule that made it, if one did: `person.birthday_event`.
    pub made_by: Option<String>,
}

/// What the home and to-dos need from the calendar. The calendar's own package provides the real one, which
/// works repeats out into dates; [`StoredEvents`] stands in for it until then.
pub trait Occurrences {
    /// The day an event happens, or one occurrence of a repeating one named by its original start; `None` when
    /// the event isn't there, is gone, cancelled or gone from its calendar, or that occurrence is skipped. With
    /// no occurrence named, a repeating event's first.
    fn day_of(&self, event: &RowId, occurrence: Option<&EventStart>) -> Result<Option<FullDate>>;
    /// Every occurrence starting between two days, both included, in order of start, at most [`MAX_EVENTS`].
    fn between(&self, from: FullDate, to: FullDate) -> Result<Vec<Occurrence>>;
    /// Whether the event is there and happening, cancelled, or gone (from its calendar, or removed).
    fn state(&self, event: &RowId) -> Result<EventState>;
    /// Whether the event repeats.
    fn repeats(&self, event: &RowId) -> Result<bool>;
    /// The day of the event's first occurrence on or after `from` that isn't skipped; `None` if there's none.
    fn next_on_or_after(&self, event: &RowId, from: FullDate) -> Result<Option<FullDate>>;
}

/// Whether an event is happening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventState {
    /// There, and not cancelled.
    Happening,
    /// Cancelled.
    Cancelled,
    /// Gone from its calendar, removed, or never here.
    Gone,
}

/// Why a to-do has stopped showing: what it's timed from has ended. It's still listed with all to-dos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stopped {
    /// The event it's timed from is cancelled.
    EventCancelled,
    /// The event it's timed from is gone from its calendar or removed.
    EventGone,
    /// The occurrence it's timed from is skipped.
    OccurrenceSkipped,
    /// The to-do it's timed from is "not needed" or removed.
    TodoEnded,
}

/// A stand-in for the calendar's occurrences, read straight from the `event` and `event_change` tables. A
/// single event is exact, and so is a named occurrence (moved or skipped through `event_change`); a repeating
/// event's other dates aren't worked out here, so `between` gives only its first.
pub struct StoredEvents<'a>(pub &'a Store);

/// The day an event's start falls on: the day itself, or the wall time's date in the event's zone.
pub fn start_day(s: &EventStart) -> FullDate {
    rounds::event_day(s)
}

fn parse_start(v: &Value) -> Option<EventStart> {
    v.as_text().and_then(|s| EventStart::parse(s).ok())
}

fn event_shows(r: &crate::store::Row) -> bool {
    !crate::home::is_gone(r)
        && !matches!(
            r.get("status").as_text(),
            Some("cancelled" | "gone_from_its_calendar")
        )
}

impl Occurrences for StoredEvents<'_> {
    fn day_of(&self, event: &RowId, occurrence: Option<&EventStart>) -> Result<Option<FullDate>> {
        let Some(r) = self.0.row("event", event)? else {
            return Ok(None);
        };
        if !event_shows(&r) {
            return Ok(None);
        }
        let Some(occ) = occurrence else {
            return Ok(parse_start(r.get("starts")).map(|s| start_day(&s)));
        };
        let change = self
            .0
            .row("event_change", &RowId::event_change(event, occ))?;
        Ok(match change {
            Some(c) if !crate::home::is_gone(&c) => match c.get("what").as_text() {
                Some("skipped") => None,
                _ => Some(
                    parse_start(c.get("starts")).map_or_else(|| start_day(occ), |s| start_day(&s)),
                ),
            },
            _ => Some(start_day(occ)),
        })
    }

    fn between(&self, from: FullDate, to: FullDate) -> Result<Vec<Occurrence>> {
        let mut out = Vec::new();
        for r in self.0.rows("event", false)? {
            if !event_shows(&r) {
                continue;
            }
            let (Ok(event), Some(starts)) = (RowId::parse(&r.id), parse_start(r.get("starts")))
            else {
                continue;
            };
            let day = start_day(&starts);
            if day < from || day > to {
                continue;
            }
            out.push(Occurrence {
                event,
                title: text_of(r.get("title")),
                day,
                ends: parse_start(r.get("ends")),
                all_day: matches!(r.get("all_day"), Value::Bool(true)),
                time_zone: text_of(r.get("time_zone")),
                place: text_of(r.get("place")),
                original_start: r.get("repeats").as_text().map(|_| starts),
                calendar_notes: text_of(r.get("calendar_notes")),
                colour: match r
                    .get("calendar")
                    .as_text()
                    .and_then(|c| RowId::parse(c).ok())
                {
                    Some(c) => self
                        .0
                        .row("calendar", &c)?
                        .and_then(|cal| text_of(cal.get("colour"))),
                    None => None,
                },
                made_by: text_of(r.get("made_by")),
                starts,
            });
        }
        out.sort_by(|a, b| {
            (a.day, a.starts.to_text(), &a.event).cmp(&(b.day, b.starts.to_text(), &b.event))
        });
        out.truncate(MAX_EVENTS);
        Ok(out)
    }

    fn state(&self, event: &RowId) -> Result<EventState> {
        Ok(match self.0.row("event", event)? {
            None => EventState::Gone,
            Some(r) if crate::home::is_gone(&r) => EventState::Gone,
            Some(r) => match r.get("status").as_text() {
                Some("cancelled") => EventState::Cancelled,
                Some("gone_from_its_calendar") => EventState::Gone,
                _ => EventState::Happening,
            },
        })
    }

    fn repeats(&self, event: &RowId) -> Result<bool> {
        Ok(self
            .0
            .row("event", event)?
            .is_some_and(|r| r.get("repeats").as_text().is_some_and(|s| !s.is_empty())))
    }

    fn next_on_or_after(&self, event: &RowId, from: FullDate) -> Result<Option<FullDate>> {
        // Only the first occurrence is known here.
        Ok(self.day_of(event, None)?.filter(|d| *d >= from))
    }
}

/// What the store holds about one to-do that's there and not gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoFacts {
    /// Its id.
    pub id: RowId,
    /// Its title.
    pub title: String,
    /// The person doing it; `None` is anyone.
    pub who: Option<RowId>,
    /// `false` once it's "not needed".
    pub open: bool,
    /// Its timing; every member empty when it has none.
    pub timing: TodoTiming,
    /// How far ahead it appears and notifies.
    pub shows_before: Option<Length>,
    /// Its standing ticks.
    pub ticks: Vec<Tick>,
    /// Its standing ticks made since its timing was last set (all of them if it never was).
    pub counting: Vec<Tick>,
    /// The day its timing was last set, by the clock of the device that set it.
    pub timing_set_on: Option<FullDate>,
    /// What it's about.
    pub about: Vec<RowId>,
    /// Its note.
    pub note: Option<String>,
    /// Everything it's about is gone (the Sienna is sold): it stops showing, and comes back if one is brought
    /// back. False when it's about nothing, or one of several is still here.
    pub about_gone: bool,
    /// Whether it's private: never shown on a family screen.
    pub private: bool,
}

impl TodoFacts {
    /// Whether it repeats from when it was last done.
    pub fn repeats(&self) -> bool {
        self.timing.repeats_every.is_some()
    }
}

/// Where one to-do stands on a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DueTodo {
    /// Its id.
    pub id: RowId,
    /// Its title.
    pub title: String,
    /// The person doing it; `None` is anyone.
    pub who: Option<RowId>,
    /// Its next due date, if it has one.
    pub due: Option<FullDate>,
    /// True when `due` is a repeating to-do's last time plus its gap, not yet booked: shown as "the week of"
    /// `week_of`. A first due date is a day, and isn't a target.
    pub target: bool,
    /// For a target, the first day of its week (Sunday or Monday, the household's setting).
    pub week_of: Option<FullDate>,
    /// The day it starts showing (its due date less `shows_before`).
    pub shows_from: Option<FullDate>,
    /// Showing on Today: not stopped, and dated and on or after `shows_from`, or undated.
    pub showing: bool,
    /// Its due date has passed and it isn't done.
    pub overdue: bool,
    /// Done (it doesn't repeat and has a standing tick made since its timing was set), or done for this round.
    pub done: bool,
    /// Whether it repeats.
    pub repeats: bool,
    /// For a repeating one, the last time it was done (skips aside).
    pub last_done: Option<FullDate>,
    /// For a repeating one, the gap between times: 8 weeks.
    pub repeats_every: Option<Length>,
    /// Whether it's still open (not "not needed").
    pub open: bool,
    /// Why it has stopped showing, when what it's timed from has ended.
    pub stopped: Option<Stopped>,
    /// What it's about.
    pub about: Vec<RowId>,
    /// Everything it's about is gone (rules.md, "When things change"): it isn't showing or overdue, and isn't
    /// notified, but stays listed with all to-dos; it comes back if one is brought back.
    pub about_gone: bool,
    /// Whether it's private: never shown on a family screen.
    pub private: bool,
}

/// Which day a week starts on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WeekStarts {
    /// Sunday.
    Sunday,
    /// Monday, also when nobody has said.
    #[default]
    Monday,
}

impl WeekStarts {
    /// From the household's `week_starts`.
    pub fn from_word(w: Option<&str>) -> WeekStarts {
        if w == Some("sunday") {
            WeekStarts::Sunday
        } else {
            WeekStarts::Monday
        }
    }
    /// The first day of `d`'s week.
    pub fn week_of(self, d: FullDate) -> Option<FullDate> {
        let back = match self {
            WeekStarts::Monday => rounds::weekday(d),
            WeekStarts::Sunday => (rounds::weekday(d) + 1) % 7,
        };
        rounds::add_days(d, -i64::from(back))
    }
}

/// An effective clock read from `entry_state`.
pub(crate) fn effective(clock: Option<&Value>, stamp: Option<&Value>) -> Option<EffectiveClock> {
    let clock = Clock::parse(clock?.as_text()?).ok()?;
    let stamp = match stamp {
        Some(Value::Number(n)) => Moment::from_millis(*n).ok(),
        _ => None,
    };
    Some(clock.effective(stamp))
}

impl Store {
    /// Every to-do that's there and not gone, with its standing ticks and what it's about.
    pub fn todo_facts(&self) -> Result<BTreeMap<RowId, TodoFacts>> {
        let mut out = BTreeMap::new();
        // A private to-do never reaches a family screen's reads, nor a lookup answered outside the household.
        let screen = self.hides_private()?;
        for r in self.rows("todo", false)? {
            let Ok(id) = RowId::parse(&r.id) else {
                continue;
            };
            let private = matches!(r.get("private"), Value::Bool(true) | Value::Number(1));
            if screen && private {
                continue;
            }
            let start = |c: &str| parse_start(r.get(c));
            let date = |c: &str| r.get(c).as_text().and_then(|s| FullDate::parse(s).ok());
            let row = |c: &str| row_id_of(r.get(c));
            let timing = TodoTiming {
                due: date("due"),
                before_event: row("before_event"),
                before_occurrence: start("before_occurrence"),
                before_todo: row("before_todo"),
                days_before: match r.get("days_before") {
                    Value::Number(n) => Some(*n),
                    _ => None,
                },
                repeats_every: r
                    .get("repeats_every")
                    .as_text()
                    .and_then(|s| Length::parse(s).ok()),
                first_due: date("first_due"),
                appointment: row("appointment"),
            };
            out.insert(
                id.clone(),
                TodoFacts {
                    id,
                    title: text_of(r.get("title")).unwrap_or_default(),
                    who: row("who"),
                    open: r.get("status").as_text() != Some("not_needed"),
                    timing,
                    shows_before: r
                        .get("shows_before")
                        .as_text()
                        .and_then(|s| Length::parse(s).ok()),
                    ticks: Vec::new(),
                    counting: Vec::new(),
                    timing_set_on: None,
                    about: Vec::new(),
                    note: text_of(r.get("note")),
                    about_gone: false,
                    private,
                },
            );
        }
        // When each to-do's timing was last set: the clock of the change that's winning its timing line.
        let mut timing_clock: BTreeMap<RowId, EffectiveClock> = BTreeMap::new();
        let timings = self.query_rows(
            r#"SELECT w."row", s."clock", s."stamp", l."at" FROM "winner" w JOIN "entry_state" s ON s."log" = w."log"
               JOIN "log" l ON l."id" = w."log" WHERE w."table" = 'todo' AND w."column" = 'timing'"#,
            &[],
        )?;
        for r in timings {
            let Some(todo) = r.first().and_then(row_id_of) else {
                continue;
            };
            let Some(f) = out.get_mut(&todo) else {
                continue;
            };
            if let Some(c) = effective(r.get(1), r.get(2)) {
                timing_clock.insert(todo, c);
            }
            f.timing_set_on = r
                .get(3)
                .and_then(|v| v.as_text())
                .and_then(|t| t.get(..10))
                .and_then(|d| FullDate::parse(d).ok());
        }
        let ticks = self.query_rows(
            r#"SELECT d."todo", d."on", d."skipped", s."clock", s."stamp" FROM "todo_done" d
               LEFT JOIN "winner" w ON w."table" = 'todo_done' AND w."row" = d."id" AND w."column" = 'todo'
               LEFT JOIN "entry_state" s ON s."log" = w."log" WHERE d."gone" IS NOT 1"#,
            &[],
        )?;
        for r in ticks {
            let (Some(todo), Some(on)) = (
                r.first().and_then(row_id_of),
                r.get(1)
                    .and_then(|v| v.as_text())
                    .and_then(|s| FullDate::parse(s).ok()),
            ) else {
                continue;
            };
            let skipped = matches!(r.get(2), Some(Value::Bool(true)) | Some(Value::Number(1)));
            let Some(f) = out.get_mut(&todo) else {
                continue;
            };
            let tick = Tick { on, skipped };
            f.ticks.push(tick);
            // A tick made in the same entry as the timing (a repeating to-do's "last done") counts.
            let counts = match (timing_clock.get(&todo), effective(r.get(3), r.get(4))) {
                (Some(t), Some(c)) => c >= *t,
                _ => true,
            };
            if counts {
                f.counting.push(tick);
            }
        }
        // A delete can race a task on another device. Check the winning departure only for
        // missing subjects, once per ID. A subject whose add is still in transit remains live.
        let mut gone = BTreeSet::new();
        let mut deleted = BTreeSet::new();
        let mut checked_missing = BTreeSet::new();
        for r in self.query_rows(
            r#"SELECT a."todo", a."entity", e."id", e."gone" FROM "todo_about" a
               LEFT JOIN "entity" e ON e."id" = a."entity" WHERE a."gone" IS NOT 1 ORDER BY a."entity""#,
            &[],
        )? {
            let (Some(todo), Some(entity)) =
                (r.first().and_then(row_id_of), r.get(1).and_then(row_id_of))
            else {
                continue;
            };
            let Some(f) = out.get_mut(&todo) else { continue };
            if matches!(r.get(3), Some(Value::Number(1) | Value::Bool(true))) {
                gone.insert(entity.clone());
            } else if matches!(r.get(2), Some(Value::Null))
                && checked_missing.insert(entity.clone())
                && crate::apply::deleted(&self.conn, &entity.to_text())?
            {
                deleted.insert(entity.clone());
            }
            f.about.push(entity);
        }
        for f in out.values_mut() {
            // Decide visibility before dropping deleted links, or a task about a deleted
            // subject alone would be treated like an ordinary task with no subject.
            f.about_gone = !f.about.is_empty()
                && f.about
                    .iter()
                    .all(|e| gone.contains(e) || deleted.contains(e));
            f.about.retain(|e| !deleted.contains(e));
            f.ticks.sort_by_key(|t| (t.on, t.skipped));
            f.counting.sort_by_key(|t| (t.on, t.skipped));
        }
        Ok(out)
    }

    /// The household's first day of the week.
    pub fn week_starts(&self) -> Result<WeekStarts> {
        Ok(WeekStarts::from_word(
            self.household()?.and_then(|h| h.week_starts).as_deref(),
        ))
    }

    /// Where every to-do stands on `today`, with the loop rule applied.
    pub fn due_on(
        &self,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<BTreeMap<RowId, DueTodo>> {
        self.due_from(&self.todo_facts()?, today, events)
    }

    fn due_from(
        &self,
        facts: &BTreeMap<RowId, TodoFacts>,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<BTreeMap<RowId, DueTodo>> {
        let ignored = rounds::ignored_links(&self.timing_links()?);
        work_out(facts, &ignored, today, self.week_starts()?, events)
    }

    /// Today's list for a person: what needs them, showing or overdue, theirs or nobody's; dated before undated,
    /// then by date and title.
    pub fn today_for(
        &self,
        person: &RowId,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Vec<DueTodo>> {
        Ok(today_list(
            self.due_on(today, events)?.into_values(),
            Some(person),
        ))
    }

    /// Today's list for the whole household.
    pub fn today_for_household(
        &self,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Vec<DueTodo>> {
        Ok(today_list(self.due_on(today, events)?.into_values(), None))
    }
}

/// Where each to-do stands on `today`. `ignored` are the to-dos whose link to another is ignored by the loop
/// rule; they're treated as undated. The result is the same whatever order the to-dos' ids are in.
pub fn work_out(
    facts: &BTreeMap<RowId, TodoFacts>,
    ignored: &BTreeSet<RowId>,
    today: FullDate,
    week: WeekStarts,
    events: &dyn Occurrences,
) -> Result<BTreeMap<RowId, DueTodo>> {
    let mut w = Worker {
        facts,
        ignored,
        events,
        today,
        next: BTreeMap::new(),
    };
    let mut out = BTreeMap::new();
    for f in facts.values() {
        let next = w.resolve(&f.id)?;
        let done = w.done(f);
        let repeats = f.repeats();
        let shows_from = next.date.map(|d| {
            f.shows_before
                .and_then(|s| rounds::sub_length(d, s))
                .unwrap_or(d)
        });
        let live = next.stopped.is_none() && !f.about_gone;
        out.insert(
            f.id.clone(),
            DueTodo {
                id: f.id.clone(),
                title: f.title.clone(),
                who: f.who.clone(),
                due: next.date,
                target: next.target,
                week_of: if next.target {
                    next.date.and_then(|d| week.week_of(d))
                } else {
                    None
                },
                shows_from,
                showing: live && shows_from.is_none_or(|s| today >= s),
                overdue: live && !done && next.date.is_some_and(|d| today > d),
                done,
                repeats,
                last_done: if repeats {
                    rounds::last_done(&f.ticks)
                } else {
                    None
                },
                repeats_every: f.timing.repeats_every,
                open: f.open,
                stopped: next.stopped,
                about: f.about.clone(),
                about_gone: f.about_gone,
                private: f.private,
            },
        );
    }
    Ok(out)
}

/// What needs doing: open, not done, not stopped, showing or overdue; for a person, theirs or nobody's. Dated
/// before undated, then by date, title and id.
pub fn today_list(all: impl IntoIterator<Item = DueTodo>, person: Option<&RowId>) -> Vec<DueTodo> {
    let mut list: Vec<DueTodo> = all
        .into_iter()
        .filter(|d| d.open && !d.done && d.stopped.is_none() && (d.showing || d.overdue))
        .filter(|d| person.is_none_or(|p| d.who.as_ref().is_none_or(|w| w == p)))
        .collect();
    sort_due(&mut list);
    list
}

/// Dated before undated, then by date, title and id.
pub fn sort_due(list: &mut [DueTodo]) {
    list.sort_by(|a, b| {
        (a.due.is_none(), a.due, a.title.to_lowercase(), &a.id).cmp(&(
            b.due.is_none(),
            b.due,
            b.title.to_lowercase(),
            &b.id,
        ))
    });
}

/// The open to-dos about an entity, not done, in Today's order, leaving out those whose every subject is gone
/// (the sold Sienna's registration).
pub fn todos_about(
    store: &Store,
    entity: &RowId,
    today: FullDate,
    events: &dyn Occurrences,
) -> Result<Vec<DueTodo>> {
    todos_about_from(store, &store.todo_facts()?, entity, today, events)
}

/// A page also needs standing skips and booked visits when offering a completion.
/// Read the household's to-dos once for both views.
pub(crate) fn todos_about_from(
    store: &Store,
    facts: &BTreeMap<RowId, TodoFacts>,
    entity: &RowId,
    today: FullDate,
    events: &dyn Occurrences,
) -> Result<Vec<DueTodo>> {
    let mut list: Vec<DueTodo> = store
        .due_from(facts, today, events)?
        .into_values()
        .filter(|d| d.open && !d.done && !d.about_gone && d.about.contains(entity))
        .collect();
    sort_due(&mut list);
    Ok(list)
}

/// A to-do's next date, where it came from, and why it stopped, if it did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Next {
    date: Option<FullDate>,
    target: bool,
    stopped: Option<Stopped>,
}

impl Next {
    fn on(date: Option<FullDate>) -> Next {
        Next {
            date,
            ..Default::default()
        }
    }
    fn stop(why: Stopped) -> Next {
        Next {
            stopped: Some(why),
            ..Default::default()
        }
    }
}

struct Worker<'a> {
    facts: &'a BTreeMap<RowId, TodoFacts>,
    ignored: &'a BTreeSet<RowId>,
    events: &'a dyn Occurrences,
    today: FullDate,
    next: BTreeMap<RowId, Next>,
}

impl Worker<'_> {
    /// The to-do this one is timed from, unless the loop rule ignores the link.
    fn before<'b>(&self, f: &'b TodoFacts) -> Option<&'b RowId> {
        f.timing
            .before_todo
            .as_ref()
            .filter(|_| !self.ignored.contains(&f.id))
    }

    /// The appointment's day, if it has one that's happening.
    fn appointment_day(&self, f: &TodoFacts) -> Result<Option<FullDate>> {
        match &f.timing.appointment {
            Some(a) if self.events.state(a)? == EventState::Happening => {
                self.events.day_of(a, None)
            }
            _ => Ok(None),
        }
    }

    /// Works out a to-do's next date, and first those of the to-dos it's timed from, from the top of its chain
    /// down. No depth cut: the chain is followed as far as it goes, so every device gets the same dates.
    fn resolve(&mut self, id: &RowId) -> Result<Next> {
        if let Some(n) = self.next.get(id) {
            return Ok(*n);
        }
        let mut chain = vec![id.clone()];
        let mut seen = BTreeSet::from([id.clone()]);
        while let Some(f) = chain.last().and_then(|l| self.facts.get(l)) {
            match self.before(f) {
                Some(o)
                    if self.facts.contains_key(o)
                        && !self.next.contains_key(o)
                        && seen.insert(o.clone()) =>
                {
                    chain.push(o.clone())
                }
                _ => break,
            }
        }
        for t in chain.iter().rev() {
            let n = self.own(t)?;
            self.next.insert(t.clone(), n);
        }
        Ok(self.next.get(id).copied().unwrap_or_default())
    }

    /// A to-do's next date, given those of the to-dos above it in its chain.
    fn own(&self, id: &RowId) -> Result<Next> {
        let Some(f) = self.facts.get(id) else {
            return Ok(Next::default());
        };
        let t = &f.timing;
        let days = t.days_before.unwrap_or(0).clamp(0, 4_000_000);
        let back = |d: Option<FullDate>| d.and_then(|d| rounds::add_days(d, -days));
        // One way only, taken in schema.md's order; an entry from elsewhere with more than one is read this way.
        if let Some(d) = t.due {
            return Ok(Next::on(Some(d)));
        }
        if let Some(e) = &t.before_event {
            match self.events.state(e)? {
                EventState::Cancelled => return Ok(Next::stop(Stopped::EventCancelled)),
                EventState::Gone => return Ok(Next::stop(Stopped::EventGone)),
                EventState::Happening => {}
            }
            if let Some(occ) = &t.before_occurrence {
                return Ok(match self.events.day_of(e, Some(occ))? {
                    Some(d) => Next::on(back(Some(d))),
                    None => Next::stop(Stopped::OccurrenceSkipped),
                });
            }
            if self.events.repeats(e)? {
                // Formats section 13: before the next occurrence after it was last ticked (the one the tick was
                // for is the first on or after the tick's day), or after its timing was set if never ticked.
                let next = match f.counting.iter().map(|t| t.on).max() {
                    Some(last) => match self.events.next_on_or_after(e, last)? {
                        Some(covered) => rounds::add_days(covered, 1)
                            .map(|d| self.events.next_on_or_after(e, d))
                            .transpose()?
                            .flatten(),
                        None => None,
                    },
                    None => self
                        .events
                        .next_on_or_after(e, f.timing_set_on.unwrap_or(self.today))?,
                };
                return Ok(Next::on(back(next)));
            }
            return Ok(Next::on(back(self.events.day_of(e, None)?)));
        }
        if let Some(other) = self.before(f) {
            return Ok(match self.facts.get(other) {
                Some(o) if o.open => {
                    let n = self.next.get(other).copied().unwrap_or_default();
                    match n.stopped {
                        Some(why) => Next::stop(why),
                        None => Next::on(back(n.date)),
                    }
                }
                _ => Next::stop(Stopped::TodoEnded),
            });
        }
        if let Some(gap) = t.repeats_every {
            let moved = rounds::moved_on_from(&f.ticks);
            let appointment = self.appointment_day(f)?;
            if rounds::appointment_counts(appointment, moved) {
                return Ok(Next::on(appointment));
            }
            if let Some(m) = moved {
                return Ok(Next {
                    date: rounds::add_length(m, gap),
                    target: true,
                    stopped: None,
                });
            }
            return Ok(Next::on(t.first_due));
        }
        Ok(Next::default())
    }

    /// The nearest repeating to-do this one is timed from, directly or through others.
    fn repeating_ancestor(&self, f: &TodoFacts) -> Option<&TodoFacts> {
        let mut at = self.before(f)?;
        let mut seen = BTreeSet::new();
        while seen.insert(at.clone()) {
            let o = self.facts.get(at)?;
            if o.repeats() {
                return Some(o);
            }
            at = self.before(o)?;
        }
        None
    }

    /// Whether it comes round each time: timed from a repeating event with no occurrence named.
    fn comes_round(&self, f: &TodoFacts) -> bool {
        match (
            &f.timing.before_event,
            &f.timing.before_occurrence,
            f.timing.due,
        ) {
            (Some(e), None, None) => self.events.repeats(e).unwrap_or(false),
            _ => false,
        }
    }

    fn done(&self, f: &TodoFacts) -> bool {
        if f.repeats() || self.comes_round(f) {
            return false;
        }
        // A to-do timed through others follows the nearest repeating one up its chain.
        match self.repeating_ancestor(f) {
            Some(r) => rounds::done_for_round(&f.ticks, rounds::moved_on_from(&r.ticks)),
            None => rounds::is_done(&f.counting),
        }
    }
}
