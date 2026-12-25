//! A calendar event's own notes, read in: kept apart from the family's note, following the calendar's rules
//! (only its sender sets them; changed and removed as the calendar has them), never for a busy-only calendar,
//! bounded, and untouched by a reading from an app that doesn't send them.

use homefellow_protocol::{Kind, Moment, RowId, Value};

use super::calendar::{cal, ev, full, get, take, JO, SAM};
use super::harness::{eli, jo, sam, t, World};
use crate::calendar::{ReadEvent, ReadOccurrence, MAX_NOTES};
use crate::edits::Field;
use crate::{AgendaOptions, SaveOptions, ShownAs, Who, Write};

const CARD: &str = "Bring insurance card. Ask about sealants.";

/// The Riveras in Chicago, Sam's phone sending Family.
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
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add_with_id(
            "entity",
            eli(),
            [("type", t("person")), ("name", t("Eli"))],
        )],
    );
    w.sync();
    w
}

fn dentist(notes: Field<String>) -> ReadEvent {
    let mut e = ev(
        "EK-dentist",
        "Dentist",
        "2026-12-09T09:00",
        "2026-12-09T10:00",
    );
    e.notes = notes;
    e
}

fn read(w: &mut World, events: Vec<ReadEvent>) -> RowId {
    let taken = take(w, SAM, &full(cal("EK-family", "Family"), events));
    taken
        .events
        .iter()
        .find(|e| e.source_id == "EK-dentist")
        .map(|e| e.event.clone())
        .unwrap_or_else(|| RowId::from_bytes([0; 16]))
}

fn notes_on(w: &World, d: usize, event: &RowId) -> (Option<String>, bool) {
    let v = w.devices[d].store.event_view(event, None).unwrap();
    (v.item.calendar_notes, v.item.calendar_notes_cut)
}

fn december() -> (Moment, Moment) {
    (
        Moment::parse("2026-12-01T06:00:00.000Z").unwrap(),
        Moment::parse("2027-01-01T06:00:00.000Z").unwrap(),
    )
}

#[test]
fn notes_are_read_changed_and_removed_as_the_calendar_has_them_and_reach_the_other_phone() {
    let mut w = household();
    let event = read(&mut w, vec![dentist(Field::Set(CARD.into()))]);
    w.sync();
    // Kept apart from the family's note, which stays as it is.
    w.store(JO)
        .set_event_note(
            &jo(),
            &event,
            Some("Eli's first visit"),
            &SaveOptions::default(),
        )
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(notes_on(&w, JO, &event), (Some(CARD.to_owned()), false));
    assert_eq!(
        w.devices[JO]
            .store
            .event_view(&event, None)
            .unwrap()
            .item
            .note
            .as_deref(),
        Some("Eli's first visit")
    );
    // On the agenda, and in Ask's answer about the day.
    let (from, to) = december();
    let a = w.devices[JO]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    assert_eq!(a.items[0].calendar_notes.as_deref(), Some(CARD));
    let store = &w.devices[JO].store;
    let answer = store
        .lookup(
            "events_between",
            &serde_json::json!({"from": "2026-12-09", "to": "2026-12-09"}),
            super::home::day("2026-12-01"),
            &store.calendar_events(),
        )
        .unwrap();
    assert!(
        answer.to_text().contains("insurance card"),
        "{}",
        answer.to_text()
    );

    // Changed in the calendar: changed here; the same again makes no entry.
    assert!(!take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![dentist(Field::Set("Bring the card.".into()))]
        )
    )
    .entries
    .is_empty());
    assert!(take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![dentist(Field::Set("Bring the card.".into()))]
        )
    )
    .entries
    .is_empty());
    w.sync();
    assert_eq!(
        notes_on(&w, JO, &event).0.as_deref(),
        Some("Bring the card.")
    );
    // Removed in the calendar (the app sends blank or null): gone here; the family's note stays.
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![dentist(Field::Set("  ".into()))],
        ),
    );
    w.sync();
    assert_eq!(notes_on(&w, JO, &event), (None, false));
    assert_eq!(
        w.devices[JO]
            .store
            .event_view(&event, None)
            .unwrap()
            .item
            .note
            .as_deref(),
        Some("Eli's first visit")
    );
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![dentist(Field::Set(CARD.into()))],
        ),
    );
    take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist(Field::Clear)]),
    );
    w.sync();
    assert_eq!(notes_on(&w, JO, &event), (None, false));
    w.assert_converged();
}

#[test]
fn a_reading_that_says_nothing_about_notes_keeps_them() {
    // An app from before notes were read sends no `notes` at all: that's "not said", not "none".
    let mut w = household();
    let event = read(&mut w, vec![dentist(Field::Set(CARD.into()))]);
    let taken = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist(Field::Keep)]),
    );
    assert!(taken.entries.is_empty(), "nothing changed");
    assert_eq!(notes_on(&w, SAM, &event).0.as_deref(), Some(CARD));
    // A reading from such an app as JSON, with no notes member, reads as "not said".
    let json = serde_json::to_value(dentist(Field::Keep)).unwrap();
    assert!(json.get("notes").is_none());
    let back: ReadEvent = serde_json::from_value(json).unwrap();
    assert_eq!(back.notes, Field::Keep);
    let null: ReadEvent = serde_json::from_value(serde_json::json!({"source_id": "x", "starts": "2026-12-09T09:00", "ends": "2026-12-09T10:00", "starts_at": "2026-12-09T15:00:00.000Z", "ends_at": "2026-12-09T16:00:00.000Z", "all_day": false, "notes": null})).unwrap();
    assert_eq!(null.notes, Field::Clear);
    // A moved event from it moves, and its notes stay.
    let mut moved = dentist(Field::Keep);
    moved = ReadEvent {
        starts: "2026-12-10T09:00".into(),
        ends: "2026-12-10T10:00".into(),
        starts_at: super::calendar::at("2026-12-10T09:00", "America/Chicago"),
        ends_at: super::calendar::at("2026-12-10T10:00", "America/Chicago"),
        ..moved
    };
    take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![moved]));
    let v = w.devices[SAM].store.event_view(&event, None).unwrap();
    assert_eq!(
        (v.item.starts.as_str(), v.item.calendar_notes.as_deref()),
        ("2026-12-10T09:00", Some(CARD))
    );
}

#[test]
fn long_notes_are_cut_at_a_character_and_say_so() {
    let mut w = household();
    // Four bytes a character, so a byte limit would cut one in half.
    let long: String = "🦷".repeat(MAX_NOTES + 500);
    let event = read(&mut w, vec![dentist(Field::Set(long))]);
    let (notes, cut) = notes_on(&w, SAM, &event);
    let notes = notes.unwrap();
    assert_eq!((notes.chars().count(), cut), (MAX_NOTES, true));
    assert!(notes.chars().all(|c| c == '🦷'));
    // Exactly at the limit isn't cut.
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![dentist(Field::Set("x".repeat(MAX_NOTES)))],
        ),
    );
    assert!(!notes_on(&w, SAM, &event).1);
}

#[test]
fn an_occurrence_has_its_own_notes_where_they_differ() {
    let mut w = household();
    let mut soccer = ev(
        "EK-soccer",
        "Soccer practice",
        "2026-12-01T17:00",
        "2026-12-01T18:00",
    );
    soccer.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    soccer.notes = Field::Set("Shin guards.".into());
    soccer.occurrences = vec![ReadOccurrence {
        original_start: "2026-12-15T17:00".into(),
        skipped: false,
        starts: None,
        ends: None,
        title: None,
        place: None,
        notes: Field::Set("Picture day: wear the jersey.".into()),
    }];
    let taken = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![soccer.clone()]),
    );
    let event = taken.events[0].event.clone();
    w.sync();
    let (from, to) = december();
    let a = w.devices[JO]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    let by_day: Vec<(String, Option<String>)> = a
        .items
        .iter()
        .map(|i| (i.starts[..10].to_owned(), i.calendar_notes.clone()))
        .collect();
    assert_eq!(
        by_day[0],
        ("2026-12-01".into(), Some("Shin guards.".into()))
    );
    assert_eq!(
        by_day[2],
        (
            "2026-12-15".into(),
            Some("Picture day: wear the jersey.".into())
        )
    );
    let one = w.devices[JO]
        .store
        .event_view(
            &event,
            Some(homefellow_protocol::EventStart::parse("2026-12-15T17:00").unwrap()),
        )
        .unwrap();
    assert_eq!(
        one.item.calendar_notes.as_deref(),
        Some("Picture day: wear the jersey.")
    );
    // Its own notes removed: the event's show again.
    soccer.occurrences[0].notes = Field::Clear;
    take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![soccer.clone()]),
    );
    let one = w.devices[SAM]
        .store
        .event_view(
            &event,
            Some(homefellow_protocol::EventStart::parse("2026-12-15T17:00").unwrap()),
        )
        .unwrap();
    assert_eq!(one.item.calendar_notes.as_deref(), Some("Shin guards."));
    // A skipped occurrence can't have notes of its own.
    soccer.occurrences[0] = ReadOccurrence {
        skipped: true,
        notes: Field::Set("x".into()),
        ..soccer.occurrences[0].clone()
    };
    assert!(w
        .store(SAM)
        .take_calendar_reading(
            &full(cal("EK-family", "Family"), vec![soccer]),
            &SaveOptions::default()
        )
        .is_err());
    w.sync();
    w.assert_converged();
}

#[test]
fn a_busy_only_calendar_never_carries_notes() {
    let mut w = household();
    w.store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::BusyOnly)
        .unwrap();
    let event = read(&mut w, vec![dentist(Field::Set(CARD.into()))]);
    assert_eq!(
        get(&w, SAM, &event, "calendar_notes"),
        Value::Null,
        "not sent"
    );
    w.sync();
    assert_eq!(notes_on(&w, JO, &event), (None, false));

    // Read while shown as everything, then switched to busy only: never shown again.
    let mut w = household();
    let event = read(&mut w, vec![dentist(Field::Set(CARD.into()))]);
    w.store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::BusyOnly)
        .unwrap();
    w.sync();
    let (from, to) = december();
    for d in [SAM, JO] {
        assert_eq!(notes_on(&w, d, &event), (None, false));
        assert!(w.devices[d]
            .store
            .agenda(from, to, &AgendaOptions::default())
            .unwrap()
            .items
            .iter()
            .all(|i| i.calendar_notes.is_none()));
    }
}

#[test]
fn only_the_calendars_sender_sets_its_notes() {
    let mut w = household();
    let event = read(&mut w, vec![dentist(Field::Set(CARD.into()))]);
    w.sync();
    // Jo's phone doesn't send Family: its change to the calendar's notes is refused.
    let r = w.store(JO).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "event",
            event.clone(),
            [("calendar_notes", t("Something else"))],
        )],
    );
    assert!(
        matches!(r, Err(crate::CoreError::NotYoursToSet { .. })),
        "{r:?}"
    );
    assert_eq!(notes_on(&w, JO, &event).0.as_deref(), Some(CARD));
}

#[test]
fn a_store_from_before_notes_gets_them_from_its_record() {
    // An older build kept the notes' lines in its record without a column to show them in; opened by this
    // build, the column is added and filled from the record.
    let mut w = household();
    let event = read(&mut w, vec![dentist(Field::Set(CARD.into()))]);
    w.sync();
    w.store(JO).conn.execute_batch(r#"ALTER TABLE "event" DROP COLUMN "calendar_notes"; ALTER TABLE "event" DROP COLUMN "calendar_notes_cut";"#).unwrap();
    w.restart(JO, 1);
    assert_eq!(notes_on(&w, JO, &event).0.as_deref(), Some(CARD));
    w.assert_converged();
}

#[test]
fn a_store_written_by_the_build_before_notes_opens_as_a_rebuild_of_its_record_would() {
    // `tests/fixtures/before-notes.sqlite`: the store of a phone on the build before notes were read. It took in a
    // newer phone's readings with notes (keeping their lines in its record, with no column to show them),
    // took the calendar over, read it without notes, then took in the newer phone's late reading.
    let dir = super::harness::test_dir();
    let path = dir.path().join("old.sqlite");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/before-notes.sqlite"
        ),
        &path,
    )
    .unwrap();
    let opened = crate::Store::open(&path, crate::StoreOptions::default()).unwrap();
    let have: Vec<String> = opened
        .conn
        .prepare(r#"PRAGMA table_info("event")"#)
        .unwrap()
        .query_map([], |r| r.get(1))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(
        have.iter().any(|c| c == "calendar_notes")
            && have.iter().any(|c| c == "calendar_notes_cut")
    );
    let snap = opened.snapshot().unwrap();
    let rebuilt = opened
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap()
        .snapshot()
        .unwrap();
    assert!(
        snap == rebuilt,
        "differs from a rebuild of its own record in {:?}",
        snap.differences(&rebuilt)
    );
    // The phone that sends Family now never sent notes (it's the older build), and the late reading of the phone
    // that no longer sends it doesn't count, for the event or its occurrence.
    let notes: Vec<Option<String>> = opened
        .conn
        .prepare(r#"SELECT "calendar_notes" FROM "event" ORDER BY "title""#)
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(
        notes.iter().all(|n| n
            .as_deref()
            .is_none_or(|n| !n.contains("NO LONGER") && !n.contains("late"))),
        "{notes:?}"
    );
    let occurrence: Vec<Option<String>> = opened
        .conn
        .prepare(r#"SELECT "calendar_notes" FROM "event_change""#)
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(
        occurrence
            .iter()
            .all(|n| n.as_deref().is_none_or(|n| !n.contains("late"))),
        "{occurrence:?}"
    );
    drop(opened);
    // Opened again: nothing changes.
    let again = crate::Store::open(&path, crate::StoreOptions::default()).unwrap();
    assert!(again.snapshot().unwrap() == snap);
}
