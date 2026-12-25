//! The calendar's side of what's due: the real [`Occurrences`], backed by the stored events and their repeats
//! worked out into dates, so a to-do timed from a repeating event comes round each time. The stand-in
//! [`crate::due::StoredEvents`] stays for the to-dos' own tests.

use homefellow_protocol::{EventStart, EventTime, FullDate, Moment, RowId, WallDateTime};
use jiff::tz::TimeZone;
use serde_json::Value as Json;

use crate::agenda::{changes_of, household_zone, AgendaOptions};
use crate::device::Device;
use crate::due::{self, DueTodo, EventState, Occurrence, Occurrences, MAX_EVENTS};
use crate::error::Result;
use crate::home::EntityPage;
use crate::lookups::Answer;
use crate::notify::{NotifyPlan, NotifySettings};
use crate::repeats::{self, RepeatProblem, MAX_DAYS_LOOKED_AT_IN_ALL};
use crate::store::{Row, Store};
use crate::SyncResult;

/// How far ahead `next_on_or_after` looks for a repeating event's next occurrence: thirty years.
const LOOK_AHEAD_YEARS: i64 = 30;
/// The longest stretch worked out at once.
const STRETCH_DAYS: i64 = 366;

/// The calendar's occurrences, as the to-dos, the home pages, lookups and notifications see them.
pub struct CalendarEvents<'a>(pub &'a Store);

fn text(r: &Row, c: &str) -> Option<String> {
    r.get(c).as_text().map(str::to_owned)
}

fn start(r: &Row, c: &str) -> Option<EventStart> {
    r.get(c).as_text().and_then(|s| EventStart::parse(s).ok())
}

fn time_of(r: &Row) -> EventTime {
    EventTime {
        starts: start(r, "starts"),
        ends: start(r, "ends"),
        all_day: match r.get("all_day") {
            homefellow_protocol::Value::Bool(b) => Some(*b),
            _ => None,
        },
        time_zone: text(r, "time_zone"),
        repeats: text(r, "repeats").filter(|s| !s.is_empty()),
    }
}

fn shows(r: &Row) -> bool {
    !crate::home::is_gone(r)
        && !matches!(
            r.get("status").as_text(),
            Some("cancelled" | "gone_from_its_calendar")
        )
}

fn ms(d: FullDate, zone: &TimeZone, days: i64) -> Option<i64> {
    repeats::day_start(zone, crate::rounds::add_days(d, days)?)
}

impl CalendarEvents<'_> {
    /// The zone an event's times are in: its own if the database knows it, else the household's (always, for
    /// an all-day event).
    fn zone_of(&self, time: &EventTime) -> Result<TimeZone> {
        let household = household_zone(&self.0.conn)?.1;
        Ok(match (&time.time_zone, time.starts) {
            (Some(name), Some(EventStart::At(_))) => repeats::zone(name).unwrap_or(household),
            _ => household,
        })
    }

    fn row(&self, event: &RowId) -> Result<Option<Row>> {
        self.0.row("event", event)
    }
}

impl Occurrences for CalendarEvents<'_> {
    fn day_of(&self, event: &RowId, occurrence: Option<&EventStart>) -> Result<Option<FullDate>> {
        let Some(r) = self.row(event)? else {
            return Ok(None);
        };
        if !shows(&r) {
            return Ok(None);
        }
        let time = time_of(&r);
        let Some(first) = time.starts else {
            return Ok(None);
        };
        let Some(occ) = occurrence else {
            return Ok(Some(due::start_day(&first)));
        };
        if time.repeats.is_none() {
            return Ok((*occ == first).then(|| due::start_day(&first)));
        }
        if let Some(c) = changes_of(&self.0.conn, &event.to_text())?
            .into_iter()
            .find(|c| c.original_start == *occ)
        {
            return Ok(if c.skipped {
                None
            } else {
                Some(due::start_day(&c.time.map_or(*occ, |(s, _)| s)))
            });
        }
        let zone = self.zone_of(&time)?;
        // A start the pattern doesn't make isn't an occurrence; a pattern not worked out is taken at its word.
        Ok(match repeats::is_original_start(&time, &zone, *occ) {
            Some(false) => None,
            _ => Some(due::start_day(occ)),
        })
    }

    fn between(&self, from: FullDate, to: FullDate) -> Result<Vec<Occurrence>> {
        let mut out = Vec::new();
        if to < from {
            return Ok(out);
        }
        let hz = household_zone(&self.0.conn)?.1;
        let mut seen: std::collections::BTreeSet<(RowId, String)> =
            std::collections::BTreeSet::new();
        // In stretches the agenda takes, each with a day's margin either side for other zones.
        let mut at = from;
        while at <= to && out.len() < MAX_EVENTS {
            let end = crate::rounds::add_days(at, STRETCH_DAYS - 3).map_or(to, |e| e.min(to));
            let (Some(a), Some(b)) = (ms(at, &hz, -1), ms(end, &hz, 2)) else {
                break;
            };
            let (Ok(a), Ok(b)) = (Moment::from_millis(a), Moment::from_millis(b)) else {
                break;
            };
            let agenda = self.0.agenda(a, b, &AgendaOptions::default())?;
            for item in agenda.items {
                let Some(r) = self.row(&item.event)? else {
                    continue;
                };
                let time = time_of(&r);
                let zone = self.zone_of(&time)?;
                let starts = if item.all_day {
                    EventStart::parse(&item.starts).ok()
                } else {
                    repeats::wall_text(&zone, item.starts_at.as_millis())
                        .and_then(|s| WallDateTime::parse(&s).ok())
                        .map(EventStart::At)
                };
                let Some(starts) = starts else { continue };
                let ends = if item.all_day {
                    EventStart::parse(&item.ends).ok()
                } else {
                    repeats::wall_text(&zone, item.ends_at.as_millis())
                        .and_then(|s| WallDateTime::parse(&s).ok())
                        .map(EventStart::At)
                };
                let day = due::start_day(&starts);
                // Multi-day events overlap `[at, end]` when `day <= end && last_day >= at`.
                // All-day `ends` is exclusive (RFC 5545 DTEND), so a single-day event on Dec 4
                // with `ends = Dec 5` has `last_day = Dec 4` and does not bleed onto Dec 5.
                let last_day = match &ends {
                    Some(e) if item.all_day => {
                        let ed = due::start_day(e);
                        if ed > day {
                            crate::rounds::add_days(ed, -1).unwrap_or(day).max(day)
                        } else {
                            day
                        }
                    }
                    Some(e) => due::start_day(e).max(day),
                    None => day,
                };
                if last_day < at || day > end {
                    continue;
                }
                if !seen.insert((item.event.clone(), starts.to_text())) {
                    continue;
                }
                out.push(Occurrence {
                    event: item.event.clone(),
                    title: item.title.clone(),
                    day,
                    starts,
                    ends,
                    all_day: item.all_day,
                    time_zone: if item.all_day {
                        None
                    } else {
                        time.time_zone.clone()
                    },
                    place: item.place.clone(),
                    original_start: item
                        .occurrence
                        .as_deref()
                        .and_then(|s| EventStart::parse(s).ok()),
                    calendar_notes: item.calendar_notes.clone(),
                    colour: item.calendar.as_ref().and_then(|c| c.colour.clone()),
                    made_by: item.made_by.clone(),
                });
            }
            match crate::rounds::add_days(end, 1) {
                Some(next) => at = next,
                None => break,
            }
        }
        out.sort_by(|a, b| {
            (
                a.day,
                a.starts.to_text(),
                &a.event,
                a.original_start.map(|s| s.to_text()),
            )
                .cmp(&(
                    b.day,
                    b.starts.to_text(),
                    &b.event,
                    b.original_start.map(|s| s.to_text()),
                ))
        });
        out.dedup_by(|a, b| {
            a.event == b.event && a.original_start == b.original_start && a.day == b.day
        });
        out.truncate(MAX_EVENTS);
        Ok(out)
    }

    fn state(&self, event: &RowId) -> Result<EventState> {
        Ok(match self.row(event)? {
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
            .row(event)?
            .is_some_and(|r| time_of(&r).repeats.is_some()))
    }

    fn next_on_or_after(&self, event: &RowId, from: FullDate) -> Result<Option<FullDate>> {
        let Some(r) = self.row(event)? else {
            return Ok(None);
        };
        if !shows(&r) {
            return Ok(None);
        }
        let time = time_of(&r);
        if time.repeats.is_none() {
            return Ok(time
                .starts
                .map(|s| due::start_day(&s))
                .filter(|d| *d >= from));
        }
        let zone = self.zone_of(&time)?;
        let changes = changes_of(&self.0.conn, &event.to_text())?;
        let mut budget = MAX_DAYS_LOOKED_AT_IN_ALL;
        for stretch in 0..(LOOK_AHEAD_YEARS * 365 / STRETCH_DAYS + 1) {
            let (Some(a), Some(b)) = (
                ms(from, &zone, stretch * STRETCH_DAYS - 2),
                ms(from, &zone, (stretch + 1) * STRETCH_DAYS),
            ) else {
                break;
            };
            let worked =
                repeats::occurrences_within(&time, &zone, &changes, a, b, 4000, &mut budget);
            let found = worked
                .occurrences
                .iter()
                .map(|o| due::start_day(&o.starts))
                .filter(|d| *d >= from)
                .min();
            if found.is_some() {
                return Ok(found);
            }
            if matches!(
                worked.problem,
                Some(RepeatProblem::PatternNotUnderstood { .. } | RepeatProblem::TooMuchWork)
            ) {
                // Only its first occurrence is known.
                return Ok(time
                    .starts
                    .map(|s| due::start_day(&s))
                    .filter(|d| *d >= from));
            }
        }
        Ok(None)
    }
}

impl Store {
    /// The calendar's occurrences, with repeats worked out: what the to-dos, pages, lookups and notifications
    /// are worked out against.
    pub fn calendar_events(&self) -> CalendarEvents<'_> {
        CalendarEvents(self)
    }
}

impl Device {
    /// Where every to-do stands on `today`, against the calendar with repeats worked out.
    pub fn due_on(
        &self,
        today: FullDate,
    ) -> SyncResult<std::collections::BTreeMap<RowId, DueTodo>> {
        let s = self.store();
        Ok(s.due_on(today, &s.calendar_events())?)
    }

    /// Today's list for a person.
    pub fn today_for(&self, person: &RowId, today: FullDate) -> SyncResult<Vec<DueTodo>> {
        let s = self.store();
        Ok(s.today_for(person, today, &s.calendar_events())?)
    }

    /// Today's list for the whole household.
    pub fn today_for_household(&self, today: FullDate) -> SyncResult<Vec<DueTodo>> {
        let s = self.store();
        Ok(s.today_for_household(today, &s.calendar_events())?)
    }

    /// An entity's page.
    pub fn entity_page(&self, id: &RowId, today: FullDate) -> SyncResult<Option<EntityPage>> {
        let s = self.store();
        Ok(s.entity_page(id, today, &s.calendar_events())?)
    }

    /// The notifications to set for this device.
    pub fn notification_plan(
        &self,
        settings: &NotifySettings,
        now: WallDateTime,
    ) -> SyncResult<NotifyPlan> {
        let s = self.store();
        Ok(s.notification_plan(settings, now, &s.calendar_events())?)
    }

    /// One of Ask's lookups.
    pub fn lookup(&self, name: &str, args: &Json, today: FullDate) -> SyncResult<Answer> {
        let s = self.store();
        Ok(s.lookup(name, args, today, &s.calendar_events())?)
    }
}
