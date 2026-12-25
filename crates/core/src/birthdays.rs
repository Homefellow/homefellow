//! Birthdays on the calendar (docs/rules.md, `person.birthday_event`): a person's birthday makes a yearly
//! all-day event of Homefellow's own, the one rule in version 1 that writes without being asked.
//!
//! The event's id is made from the rule's name and the person, so two devices that both work the rule make
//! the same row. Each line is written only when what the rule wants differs from what the rule itself last
//! wrote there, so the family's own edits to the event stand until the birthday or name behind them changes,
//! and a device that has received another's rule entry writes nothing more.

use rusqlite::{params, Connection, OptionalExtension};

use homefellow_protocol::{Date, DateParts, EventStart, EventTime, FullDate, Kind, RowId, Value};

use crate::device::Device;
use crate::error::Result;
use crate::save::{save_in, Saved, Who, Write};
use crate::store::Store;
use crate::SyncResult;

/// The rule's name: the event's `made_by`, and part of its id.
pub const BIRTHDAY_RULE: &str = "person.birthday_event";
/// Who writes it: the rule, as the entry's actor.
pub const BIRTHDAY_ACTOR: &str = "rule:person.birthday_event";
/// The year a birthday whose year nobody has said starts from: a leap year, so February 29 is a day in it.
const NO_YEAR: u32 = 2000;

/// The event a person's birthday makes.
pub fn birthday_event(person: &RowId) -> RowId {
    RowId::event_by_rule(BIRTHDAY_RULE, person)
}

/// The birthday on the person's page, even beyond its calendar window.
/// The day comes from their saved birthday, independently of calendar edits.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NextBirthday {
    /// The rule's event ID, so a page can replace precisely that occurrence.
    pub event: RowId,
    /// The next celebration, including today.
    pub day: FullDate,
    /// A positive age only when the family supplied a year.
    pub turns: Option<u32>,
}

fn birthday_parts(birthday: &str) -> Option<(Option<u32>, u32, u32)> {
    match Date::parse(birthday).ok()?.parts() {
        DateParts::Full(d) => Some((Some(d.year()), d.month(), d.day())),
        DateParts::NoYear { month, day } => Some((None, u32::from(month), u32::from(day))),
        _ => None,
    }
}

pub(crate) fn next_birthday(
    person: &RowId,
    birthday: &str,
    today: FullDate,
) -> Option<NextBirthday> {
    let (born, month, day) = birthday_parts(birthday)?;
    let year = today.year() + u32::from((month, day) < (today.month(), today.day()));
    // Match the yearly rule on a non-leap year without inventing a birth year.
    let on = if (month, day) == (2, 29) {
        FullDate::new(year, 2, 29).or_else(|_| FullDate::new(year, 2, 28))
    } else {
        FullDate::new(year, month, day)
    }
    .ok()?;
    Some(NextBirthday {
        event: birthday_event(person),
        day: on,
        turns: born
            .and_then(|birth| year.checked_sub(birth))
            .filter(|age| *age > 0),
    })
}

/// The event's time for a birthday: all day, from the day of birth (or that day in 2000 when the year isn't
/// known), every year; February 29 falls on the last day of February in other years. None for a value that
/// isn't a day and month.
fn birthday_time(birthday: &str) -> Option<EventTime> {
    let (born, month, day) = birthday_parts(birthday)?;
    let year = born.unwrap_or(NO_YEAR);
    let start = FullDate::new(year, month, day).ok()?;
    let next = FullDate::new(year, month, day + 1)
        .or_else(|_| FullDate::new(year, month + 1, 1))
        .or_else(|_| FullDate::new(year + 1, 1, 1))
        .ok()?;
    let repeats = if (month, day) == (2, 29) {
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1"
    } else {
        "FREQ=YEARLY"
    };
    Some(EventTime {
        starts: Some(EventStart::Day(start)),
        ends: Some(EventStart::Day(next)),
        all_day: Some(true),
        time_zone: None,
        repeats: Some(repeats.into()),
    })
}

/// The value the rule itself last wrote to a line, among its changes that stand; none if it never has.
fn rules_last(conn: &Connection, table: &str, row: &RowId, column: &str) -> Result<Option<Value>> {
    let v: Option<String> = conn
        .query_row(
            r#"SELECT c."value" FROM "change" c JOIN "log" l ON l."id" = c."log" JOIN "entry_state" s ON s."log" = c."log"
               WHERE c."table" = ?1 AND c."row" = ?2 AND c."column" = ?3 AND l."actor" = ?4 AND s."state" = 'kept' AND s."held" = 0
                 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")
               ORDER BY s."clock" DESC LIMIT 1"#,
            params![table, row.to_text(), column, BIRTHDAY_ACTOR],
            |r| r.get(0),
        )
        .optional()?;
    Ok(v.map(|v| Value::parse(&v)).transpose()?)
}

/// One person as the rule sees them.
struct Person {
    id: RowId,
    name: Option<String>,
    here: bool,
    birthday: Option<String>,
}

fn people(conn: &Connection) -> Result<Vec<Person>> {
    let rows: Vec<(Option<RowId>, Person)> = conn
        .prepare(r#"SELECT e."id", e."name", e."gone", p."birthday" FROM "entity" e LEFT JOIN "person" p ON p."entity" = e."id" WHERE e."type" = 'person' ORDER BY e."id""#)?
        .query_map([], |r| {
            let id: String = r.get(0)?;
            let gone: Option<i64> = r.get(2)?;
            Ok((RowId::parse(&id).ok(), Person { id: RowId::HOUSEHOLD, name: r.get(1)?, here: gone != Some(1), birthday: r.get(3)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, p)| Some(Person { id: id?, ..p }))
        .collect())
}

/// What the rule wants of each person's birthday event, and the writes that get there.
/// `caught_up`: this device holds everything the mailbox has. Without it, a birthday event the rule hasn't
/// made as far as this device knows isn't made here: another device may have made it, and the family edited it
/// since, and a late add would win over that edit.
fn plan(conn: &Connection, caught_up: bool) -> Result<(Vec<Write>, Vec<Write>)> {
    let (mut adds, mut edits) = (Vec::new(), Vec::new());
    let people = people(conn)?;
    let mut wanted = std::collections::BTreeSet::new();
    for p in &people {
        let event = birthday_event(&p.id);
        let time = if p.here {
            p.birthday.as_deref().and_then(birthday_time)
        } else {
            None
        };
        let Some(time) = time else { continue };
        wanted.insert(event.clone());
        let title = match &p.name {
            Some(n) if !n.trim().is_empty() => format!("{n}'s birthday"),
            _ => "Birthday".to_owned(),
        };
        let want = [
            ("title", Value::text(&title)),
            ("time", time.to_value()),
            ("kind", Value::text("birthday")),
            ("made_by", Value::text(BIRTHDAY_RULE)),
            ("status", Value::text("confirmed")),
        ];
        let gone_last = rules_last(conn, "event", &event, "gone")?;
        if !caught_up && gone_last.is_none() {
            continue;
        }
        let mut changed = Vec::new();
        for (column, value) in want.iter() {
            if rules_last(conn, "event", &event, column)?.as_ref() != Some(value) {
                changed.push((*column, value.clone()));
            }
        }
        let there: bool = conn.query_row(
            r#"SELECT EXISTS (SELECT 1 FROM "event" WHERE "id" = ?1)"#,
            [event.to_text()],
            |r| r.get(0),
        )?;
        // Brought back if the rule took it away; left alone if the family removed it.
        if !there || gone_last != Some(Value::Bool(false)) {
            adds.push(Write::add_with_id(
                "event",
                event.clone(),
                want.iter().cloned(),
            ));
        } else if !changed.is_empty() {
            edits.push(Write::set("event", event.clone(), changed));
        }
        let for_row = RowId::event_for(&event, &p.id);
        if rules_last(conn, "event_for", &for_row, "gone")? != Some(Value::Bool(false)) {
            adds.push(Write::add(
                "event_for",
                [
                    ("event", Value::text(&event.to_text())),
                    ("entity", Value::text(&p.id.to_text())),
                ],
            ));
        }
    }
    // Any birthday event the rule made that no person wants now, the rule takes away.
    let made: Vec<String> = conn
        .prepare(
            r#"SELECT "id" FROM "event" WHERE "made_by" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#,
        )?
        .query_map([BIRTHDAY_RULE], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in made {
        let Ok(event) = RowId::parse(&id) else {
            continue;
        };
        if !wanted.contains(&event)
            && rules_last(conn, "event", &event, "gone")? == Some(Value::Bool(false))
        {
            edits.push(Write::gone("event", event));
        }
    }
    Ok((adds, edits))
}

impl Store {
    /// Works the birthday rule: each person who is part of the household and has a birthday has a yearly
    /// all-day event of Homefellow's own, "Eli's birthday", for them, with kind `birthday` and `made_by`
    /// `person.birthday_event`; it follows the birthday and the name when they change, and goes when the
    /// person, or their birthday, does. Written by the rule (as the entries' actor), in at most two entries in
    /// one transaction; nothing if nothing needs changing. This takes the device to hold everything the
    /// mailbox has; `Device::sync` works the rule itself, after collecting.
    pub fn apply_birthday_rule(&mut self) -> Result<Vec<Saved>> {
        self.apply_birthday_rule_when(true)
    }

    /// The birthday rule, saying whether this device holds everything the mailbox has: if not, it only follows
    /// changes to events the rule made as far as it knows, and makes none.
    pub fn apply_birthday_rule_when(&mut self, caught_up: bool) -> Result<Vec<Saved>> {
        let now = self.now();
        let tx = self.conn.transaction()?;
        let (adds, edits) = plan(&tx, caught_up)?;
        let who = Who::actor(BIRTHDAY_ACTOR);
        let mut out = Vec::new();
        for (kind, writes) in [(Kind::Add, adds), (Kind::Edit, edits)] {
            if writes.is_empty() {
                continue;
            }
            let (entry, ids) = save_in(&tx, &who, kind, writes, None, now)?;
            if entry.is_some() {
                out.push(Saved {
                    entry,
                    ids,
                    repeated: false,
                });
            }
        }
        tx.commit()?;
        Ok(out)
    }
}

impl Device {
    /// Works the birthday rule now: collects first, and makes new birthday events only if that reached the end
    /// (`Store::apply_birthday_rule_when`); then `sync()` sends what it wrote. `sync` does this itself.
    pub fn apply_birthday_rule(&mut self) -> SyncResult<Vec<Saved>> {
        let report = self.catch_up()?;
        let caught_up = report.stopped.is_none();
        Ok(self.store_mut().apply_birthday_rule_when(caught_up)?)
    }

    /// What `sync` does after each collecting round: a device holding everything that has lost the sending of a
    /// calendar withdraws what it added as its sender, and the birthday rule is worked (making new events only when `stop` is
    /// none, the device holding everything). Nothing on a device removed or refused.
    pub(crate) fn calendar_upkeep(&mut self, stop: Option<&crate::device::Stop>) -> SyncResult<()> {
        use crate::device::Stop;
        // A device that hasn't said whose it is saves nothing yet, so it leaves the upkeep to the others.
        if matches!(
            stop,
            Some(Stop::Removed | Stop::NotAMember | Stop::RecoveryRefused)
        ) || self.household()?.is_none()
            || !crate::save::person_said(&self.store().conn)?
        {
            return Ok(());
        }
        if stop.is_none() {
            self.store_mut().withdraw_lost_calendars()?;
        }
        self.store_mut().apply_birthday_rule_when(stop.is_none())?;
        // The photo of something deleted goes from this phone too.
        self.forget_gone_files()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_birthday_includes_today_and_never_supplies_a_missing_year() {
        let next = |birthday: &str, today: &str| {
            next_birthday(&RowId::HOUSEHOLD, birthday, FullDate::parse(today).unwrap())
                .map(|b| (b.day.to_text(), b.turns))
        };
        for (birthday, today, day, turns) in [
            ("2017-03-03", "2026-11-25", "2027-03-03", Some(10)),
            ("2016-02-29", "2027-02-28", "2027-02-28", Some(11)),
            ("2016-02-29", "2027-03-01", "2028-02-29", Some(12)),
            ("--02-29", "2028-02-28", "2028-02-29", None),
            ("--02-29", "2028-03-01", "2029-02-28", None),
            ("2026-12-01", "2026-12-01", "2026-12-01", None),
            ("2027-12-01", "2026-12-01", "2026-12-01", None),
        ] {
            assert_eq!(next(birthday, today), Some((day.into(), turns)));
        }
        for missing in ["", "2017", "2017-03", "2017-02-29", "--04-31"] {
            assert_eq!(next(missing, "2026-12-01"), None);
        }
        assert_eq!(next("--01-01", "9999-12-31"), None);
    }

    #[test]
    fn a_birthdays_time_with_and_without_a_year_and_on_a_leap_day() {
        let t = birthday_time("2018-05-09").unwrap();
        assert_eq!(
            (
                t.starts.unwrap().to_text(),
                t.ends.unwrap().to_text(),
                t.repeats.as_deref()
            ),
            (
                "2018-05-09".into(),
                "2018-05-10".into(),
                Some("FREQ=YEARLY")
            )
        );
        let t = birthday_time("--03-03").unwrap();
        assert_eq!(t.starts.unwrap().to_text(), "2000-03-03");
        let t = birthday_time("--02-29").unwrap();
        assert_eq!(
            (t.starts.unwrap().to_text(), t.ends.unwrap().to_text()),
            ("2000-02-29".into(), "2000-03-01".into())
        );
        assert_eq!(
            t.repeats.as_deref(),
            Some("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1")
        );
        assert_eq!(
            birthday_time("2019-12-31").unwrap().ends.unwrap().to_text(),
            "2020-01-01"
        );
        assert!(birthday_time("2022-06").is_none() && birthday_time("soon").is_none());
    }
}
