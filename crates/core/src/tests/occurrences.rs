//! The real occurrences behind what's due: to-dos timed from repeating events come round each time, follow a
//! moved occurrence and pass over a skipped one; and a range lists every occurrence, not just the first.

use homefellow_protocol::{FullDate, Kind, RowId};

use super::calendar::{cal, ev, reading, take, SAM};
use super::harness::{eli, jo, sam, t, World};
use crate::birthdays::birthday_event;
use crate::calendar::{ReadEvent, ReadOccurrence};
use crate::due::{DueTodo, EventState, Occurrences};
use crate::todos::{NewTodo, Timing};
use crate::{SaveOptions, Write};

fn day(s: &str) -> FullDate {
    FullDate::parse(s).unwrap()
}

fn household() -> World {
    let mut w = World::new(&[sam(), jo()]);
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add(
            "household",
            [
                ("name", t("The Riveras")),
                ("time_zone", t("America/Chicago")),
            ],
        )],
    );
    w
}

fn before(w: &mut World, title: &str, event: &RowId, days: u32) -> RowId {
    let new = NewTodo {
        title: title.into(),
        timing: Timing::BeforeEvent {
            event: event.clone(),
            occurrence: None,
            days_before: days,
        },
        ..Default::default()
    };
    w.store(SAM)
        .add_todo(&sam(), &new, &SaveOptions::default())
        .unwrap()
        .id
}

fn due(w: &World, todo: &RowId, today: &str) -> DueTodo {
    let s = &w.devices[SAM].store;
    s.due_on(day(today), &s.calendar_events())
        .unwrap()
        .remove(todo)
        .unwrap()
}

fn tick(w: &mut World, todo: &RowId, on: &str) {
    w.store(SAM)
        .tick(&sam(), todo, day(on), None, &SaveOptions::default())
        .unwrap();
}

#[test]
fn a_week_before_elis_birthday_comes_round_every_year() {
    let mut w = household();
    w.save(
        SAM,
        Kind::Add,
        vec![
            Write::add_with_id("entity", eli(), [("type", t("person")), ("name", t("Eli"))]),
            Write::add_with_id("person", eli(), [("birthday", t("2018-05-09"))]),
        ],
    );
    w.store(SAM).apply_birthday_rule().unwrap();
    let todo = before(&mut w, "Plan Eli's party", &birthday_event(&eli()), 7);
    let d = due(&w, &todo, "2027-04-01");
    assert_eq!((d.due, d.done), (Some(day("2027-05-02")), false));
    tick(&mut w, &todo, "2027-05-03");
    let d = due(&w, &todo, "2027-06-01");
    assert_eq!(
        (d.due, d.done),
        (Some(day("2028-05-02")), false),
        "next year's"
    );
}

/// Soccer on Tuesdays at 5:00 pm from December 1.
fn soccer(occurrences: Vec<ReadOccurrence>) -> ReadEvent {
    let mut e = ev(
        "EK-soccer",
        "Soccer",
        "2026-12-01T17:00",
        "2026-12-01T18:00",
    );
    e.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    e.occurrences = occurrences;
    e
}

fn family(w: &mut World, e: ReadEvent) -> RowId {
    take(
        w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-12-01",
            "2027-02-28",
            vec![e],
        ),
    )
    .events[0]
        .event
        .clone()
}

#[test]
fn two_days_before_a_weekly_practice_each_week_moved_and_skipped() {
    let mut w = household();
    let practice = family(&mut w, soccer(vec![]));
    // Set up on Wednesday December 2: the next practice is the 8th, so it's due the 6th.
    let todo = before(&mut w, "Wash the kit", &practice, 2);
    assert_eq!(due(&w, &todo, "2026-12-03").due, Some(day("2026-12-06")));
    // Done for that week: it comes round for the 15th.
    tick(&mut w, &todo, "2026-12-06");
    let d = due(&w, &todo, "2026-12-09");
    assert_eq!((d.due, d.done), (Some(day("2026-12-13")), false));
    // The 15th moved to the 16th in the calendar: due the 14th.
    let moved = ReadOccurrence {
        original_start: "2026-12-15T17:00".into(),
        skipped: false,
        starts: Some("2026-12-16T17:00".into()),
        ends: Some("2026-12-16T18:00".into()),
        title: None,
        place: None,
        notes: Default::default(),
    };
    family(&mut w, soccer(vec![moved]));
    assert_eq!(due(&w, &todo, "2026-12-09").due, Some(day("2026-12-14")));
    // Skipped instead: the next is the 22nd, due the 20th.
    let skipped = ReadOccurrence {
        original_start: "2026-12-15T17:00".into(),
        skipped: true,
        starts: None,
        ends: None,
        title: None,
        place: None,
        notes: Default::default(),
    };
    family(&mut w, soccer(vec![skipped]));
    assert_eq!(due(&w, &todo, "2026-12-09").due, Some(day("2026-12-20")));
    // What the calendar says of single occurrences.
    let ev = w.devices[SAM].store.calendar_events();
    let start = |s: &str| homefellow_protocol::EventStart::parse(s).unwrap();
    assert_eq!(
        ev.day_of(&practice, Some(&start("2026-12-15T17:00")))
            .unwrap(),
        None,
        "skipped"
    );
    assert_eq!(
        ev.day_of(&practice, Some(&start("2026-12-22T17:00")))
            .unwrap(),
        Some(day("2026-12-22"))
    );
    assert_eq!(
        ev.day_of(&practice, Some(&start("2026-12-23T17:00")))
            .unwrap(),
        None,
        "not one of the series'"
    );
    assert_eq!(
        ev.next_on_or_after(&practice, day("2026-12-14")).unwrap(),
        Some(day("2026-12-22"))
    );
    assert_eq!(
        (ev.state(&practice).unwrap(), ev.repeats(&practice).unwrap()),
        (EventState::Happening, true)
    );
}

#[test]
fn a_range_lists_every_occurrence() {
    let mut w = household();
    let practice = family(&mut w, soccer(vec![]));
    let ev = w.devices[SAM].store.calendar_events();
    let list = ev.between(day("2026-12-01"), day("2026-12-31")).unwrap();
    assert_eq!(
        list.iter().map(|o| o.day.to_text()).collect::<Vec<_>>(),
        [
            "2026-12-01",
            "2026-12-08",
            "2026-12-15",
            "2026-12-22",
            "2026-12-29"
        ]
    );
    assert!(list
        .iter()
        .all(|o| o.event == practice && o.time_zone.as_deref() == Some("America/Chicago")));
    assert_eq!(list[2].starts.to_text(), "2026-12-15T17:00");
    assert_eq!(
        list[2].original_start.map(|s| s.to_text()).as_deref(),
        Some("2026-12-15T17:00")
    );
    // A year at once, in stretches.
    assert_eq!(
        ev.between(day("2026-12-01"), day("2027-12-31"))
            .unwrap()
            .len(),
        57
    );
}
