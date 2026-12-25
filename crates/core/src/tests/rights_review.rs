//! Adopted from the review of package K4 (its proofs p1 to p8): what a calendar's sender alone sets (its
//! `shown_as`, an occurrence's row), what's hidden unless a calendar is shown as everything, a `device` row as its
//! own device's, blank notes, and Ask's answers keeping every event. Each change arrives as another device's
//! entry too, not only through this device's door.

use homefellow_protocol::{Change, Entry, EntryId, EventStart, Kind, Moment, RowId, Value};

use super::calendar::{cal, ev, full, take, JO, SAM};
use super::harness::{deliver, eli, jo, sam, t, World};
use super::raw::{ch, incoming, raw};
use crate::calendar::{ReadEvent, ReadOccurrence};
use crate::edits::Field;
use crate::{AgendaOptions, CoreError, SaveOptions, ShownAs, Who, Write};

const CARD: &str = "Bring insurance card. Ask about sealants.";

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

fn dentist(notes: &str) -> ReadEvent {
    let mut e = ev(
        "EK-dentist",
        "Dentist",
        "2026-12-09T09:00",
        "2026-12-09T10:00",
    );
    e.notes = Field::Set(notes.into());
    e.place = Some("Dr. Lee".into());
    e
}

fn soccer(occurrence_notes: &str) -> ReadEvent {
    let mut s = ev(
        "EK-soccer",
        "Soccer",
        "2026-12-01T17:00",
        "2026-12-01T18:00",
    );
    s.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    s.notes = Field::Set("Shin guards.".into());
    s.occurrences = vec![ReadOccurrence {
        original_start: "2026-12-15T17:00".into(),
        skipped: false,
        starts: None,
        ends: None,
        title: None,
        place: None,
        notes: Field::Set(occurrence_notes.into()),
    }];
    s
}

/// What a phone shows of an event: title, place, notes.
fn shows(
    w: &World,
    d: usize,
    event: &RowId,
    occurrence: Option<&str>,
) -> (Option<String>, Option<String>, Option<String>) {
    let v = w.devices[d]
        .store
        .event_view(event, occurrence.map(|o| EventStart::parse(o).unwrap()))
        .unwrap();
    (v.item.title, v.item.place, v.item.calendar_notes)
}

fn lookup(w: &World, d: usize) -> String {
    let st = &w.devices[d].store;
    st.lookup(
        "events_between",
        &serde_json::json!({"from": "2026-12-01", "to": "2026-12-31"}),
        super::home::day("2026-12-01"),
        &st.calendar_events(),
    )
    .unwrap()
    .to_text()
}

/// Jo's phone's next entry, made by hand as it would arrive: the changes a door elsewhere would have refused.
fn from_jo(w: &World, kind: Kind, changes: Vec<Change>) -> Entry {
    let store = &w.devices[JO].store;
    let (hlc, count) = store.clock_state().unwrap();
    let time = (w.now().as_millis() as u64).max(hlc.time()) + 60_000;
    raw(
        EntryId::random(),
        kind,
        Some(jo()),
        store.device_id().unwrap(),
        count + 1,
        time,
        0,
        None,
        1,
        changes,
    )
}

fn arrives_on_sams(w: &mut World, e: &Entry) {
    let stamp = w.now().as_millis() + 60_000;
    deliver(w.store(SAM), &[incoming(e, 10_000, stamp)]);
}

#[test]
fn busy_only_then_off_keeps_title_place_and_notes_hidden_everywhere() {
    let mut w = household();
    let taken = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist(CARD)]),
    );
    let event = taken.events[0].event.clone();
    w.sync();
    assert_eq!(
        shows(&w, JO, &event, None),
        (
            Some("Dentist".into()),
            Some("Dr. Lee".into()),
            Some(CARD.into())
        )
    );
    for mode in [ShownAs::BusyOnly, ShownAs::Off] {
        w.store(SAM)
            .set_shown_as(Who::person(sam()), "EK-family", mode)
            .unwrap();
        w.sync();
        for d in [SAM, JO] {
            assert_eq!(
                shows(&w, d, &event, None),
                (None, None, None),
                "{mode:?} on device {d}"
            );
            let (from, to) = (
                Moment::parse("2026-12-01T06:00:00.000Z").unwrap(),
                Moment::parse("2027-01-01T06:00:00.000Z").unwrap(),
            );
            let a = w.devices[d]
                .store
                .agenda(from, to, &AgendaOptions::default())
                .unwrap();
            assert!(
                a.items
                    .iter()
                    .all(|i| i.title.is_none() && i.place.is_none() && i.calendar_notes.is_none()),
                "{mode:?}"
            );
            let text = lookup(&w, d);
            assert!(
                !text.contains("insurance") && !text.contains("Dentist"),
                "{mode:?}: {text}"
            );
        }
    }
    // Everything again: what was sent before shows again (switching stops showing; it unsends nothing).
    w.store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::Everything)
        .unwrap();
    w.sync();
    assert_eq!(shows(&w, JO, &event, None).2.as_deref(), Some(CARD));
    w.assert_converged();
}

#[test]
fn only_the_sender_sets_a_calendars_shown_as_at_the_door_and_on_arrival() {
    let mut w = household();
    let taken = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist(CARD)]),
    );
    let (event, calendar) = (
        taken.events[0].event.clone(),
        taken.calendar.clone().unwrap(),
    );
    w.store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::BusyOnly)
        .unwrap();
    w.sync();
    let r = w.store(JO).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "calendar",
            calendar.clone(),
            [("shown_as", t("everything"))],
        )],
    );
    assert!(matches!(r, Err(CoreError::NotYoursToSet { .. })), "{r:?}");
    // The same change arriving from Jo's phone (as one whose door didn't check would send it) never wins.
    let e = from_jo(
        &w,
        Kind::Edit,
        vec![ch("calendar", &calendar, "shown_as", t("everything"))],
    );
    arrives_on_sams(&mut w, &e);
    assert_eq!(shows(&w, SAM, &event, None), (None, None, None));
    assert_eq!(
        w.devices[SAM]
            .store
            .row("calendar", &calendar)
            .unwrap()
            .unwrap()
            .get("shown_as"),
        &t("busy_only")
    );
    // And the event's own notes line, from a phone that doesn't send its calendar: never wins either.
    let e = from_jo(
        &w,
        Kind::Calendar,
        vec![ch("event", &event, "calendar_notes", t("Jo's notes"))],
    );
    arrives_on_sams(&mut w, &e);
    w.store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::Everything)
        .unwrap();
    assert_eq!(shows(&w, SAM, &event, None).2.as_deref(), Some(CARD));
}

#[test]
fn an_occurrences_row_is_its_calendars_senders_alone() {
    let mut w = household();
    let taken = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![soccer("Picture day.")]),
    );
    let event = taken.events[0].event.clone();
    w.sync();
    let occ = "2026-12-15T17:00";
    let row = RowId::event_change(&event, &EventStart::parse(occ).unwrap());
    // At Jo's door: refused.
    let r = w.store(JO).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "event_change",
            row.clone(),
            [
                ("calendar_notes", t("Jo wrote this")),
                ("title", t("Jo's title")),
            ],
        )],
    );
    assert!(matches!(r, Err(CoreError::NotYoursToSet { .. })), "{r:?}");
    // Arriving from Jo's phone, a new row for another week and a change to this one: neither counts.
    let other = RowId::event_change(&event, &EventStart::parse("2026-12-22T17:00").unwrap());
    let e = from_jo(
        &w,
        Kind::Calendar,
        vec![
            ch("event_change", &other, "event", t(&event.to_text())),
            ch(
                "event_change",
                &other,
                "original_start",
                t("2026-12-22T17:00"),
            ),
            ch("event_change", &other, "what", t("skipped")),
            ch("event_change", &other, "gone", Value::Bool(false)),
            ch("event_change", &row, "calendar_notes", t("Jo wrote this")),
            ch("event_change", &row, "title", t("Jo's title")),
        ],
    );
    arrives_on_sams(&mut w, &e);
    assert_eq!(
        shows(&w, SAM, &event, Some(occ)),
        (Some("Soccer".into()), None, Some("Picture day.".into()))
    );
    assert!(
        w.devices[SAM]
            .store
            .event_view(&event, Some(EventStart::parse("2026-12-22T17:00").unwrap()))
            .is_ok_and(|v| !v.skipped),
        "Jo's skip doesn't count"
    );
}

#[test]
fn after_a_take_over_the_earlier_senders_late_reading_loses_for_occurrences_too() {
    let mut w = household();
    let taken = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![soccer("Picture day.")]),
    );
    let (event, calendar) = (
        taken.events[0].event.clone(),
        taken.calendar.clone().unwrap(),
    );
    w.sync();
    // Jo's phone takes Family over; Sam's, not knowing yet, reads it once more with other notes.
    w.store(JO)
        .take_over_calendar(
            Who::person(jo()),
            &calendar,
            "JO-family",
            &SaveOptions::default(),
        )
        .unwrap();
    w.advance(5_000);
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![soccer("Sam's late occurrence notes")],
        ),
    );
    w.sync();
    w.assert_converged();
    for d in [SAM, JO] {
        // What the earlier sender left, said again by the new one at the take-over, stands.
        assert_eq!(
            shows(&w, d, &event, Some("2026-12-15T17:00")).2.as_deref(),
            Some("Picture day."),
            "device {d}"
        );
    }
}

#[test]
fn a_device_row_is_its_own_devices() {
    let mut w = household();
    let sam_row = RowId::from_bytes(*w.devices[SAM].store.device_id().unwrap().as_bytes());
    let jo_row = RowId::from_bytes(*w.devices[JO].store.device_id().unwrap().as_bytes());
    w.store(SAM)
        .save_membership(
            Who::person(sam()),
            Kind::Join,
            vec![Write::add_with_id(
                "device",
                sam_row.clone(),
                [("name", t("Sam's iPhone"))],
            )],
        )
        .unwrap();
    w.store(JO)
        .save_membership(
            Who::person(jo()),
            Kind::Join,
            vec![Write::add_with_id(
                "device",
                jo_row.clone(),
                [("name", t("Jo's iPhone")), ("person", t(&jo().to_text()))],
            )],
        )
        .unwrap();
    w.sync();
    // At the door: another device's row, or its own `adult`, is refused.
    let r = w.store(JO).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "device",
            sam_row.clone(),
            [("name", t("Not Sam's"))],
        )],
    );
    assert!(matches!(r, Err(CoreError::NotYoursToSet { .. })), "{r:?}");
    let r = w.store(JO).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "device",
            jo_row.clone(),
            [("adult", Value::Bool(true))],
        )],
    );
    assert!(matches!(r, Err(CoreError::NotYoursToSet { .. })), "{r:?}");
    // Its own name: fine.
    w.store(JO)
        .save(
            Who::person(jo()),
            Kind::Edit,
            vec![Write::set(
                "device",
                jo_row.clone(),
                [("name", t("Jo's new iPhone"))],
            )],
        )
        .unwrap();
    w.sync();
    // Arriving: Jo's phone giving itself `adult` and renaming Sam's never counts; its own name does.
    let e = from_jo(
        &w,
        Kind::Edit,
        vec![
            ch("device", &jo_row, "adult", Value::Bool(true)),
            ch("device", &sam_row, "name", t("Not Sam's")),
            ch("device", &sam_row, "adult", Value::Bool(false)),
        ],
    );
    arrives_on_sams(&mut w, &e);
    let st = &w.devices[SAM].store;
    let jo_dev = st.row("device", &jo_row).unwrap().unwrap();
    assert_eq!(
        (jo_dev.get("name"), jo_dev.get("adult")),
        (&t("Jo's new iPhone"), &Value::Null)
    );
    assert!(st
        .row("device", &sam_row)
        .unwrap()
        .is_none_or(|r| r.get("name") != &t("Not Sam's")));
}

#[test]
fn notes_blank_after_cutting_are_none() {
    let mut w = household();
    let mut e = ev(
        "EK-dentist",
        "Dentist",
        "2026-12-09T09:00",
        "2026-12-09T10:00",
    );
    e.notes = Field::Set(format!(
        "{}text past the limit",
        " ".repeat(crate::calendar::MAX_NOTES)
    ));
    let taken = take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![e]));
    assert_eq!(shows(&w, SAM, &taken.events[0].event, None).2, None);
}

#[test]
fn asks_answer_keeps_every_event_however_long_their_notes() {
    let mut w = household();
    let invite = "Join Zoom Meeting https://example.org/j/1234567890?pwd=abcdefghijklmnop Meeting ID: 123 456 7890 Passcode: 123456 One tap mobile +15555550100,,1234567890# Dial by your location +1 555 555 0100 ".repeat(20);
    let events: Vec<ReadEvent> = (0..10)
        .map(|i| {
            let day = 7 + i % 5;
            let mut e = ev(
                &format!("EK-{i}"),
                &format!("Event {i}"),
                &format!("2026-12-{day:02}T{:02}:00", 8 + i),
                &format!("2026-12-{day:02}T{:02}:30", 8 + i),
            );
            e.notes = Field::Set(invite.clone());
            e
        })
        .collect();
    take(&mut w, SAM, &full(cal("EK-family", "Family"), events));
    let st = &w.devices[SAM].store;
    let a = st
        .lookup(
            "events_between",
            &serde_json::json!({"from": "2026-12-07", "to": "2026-12-11"}),
            super::home::day("2026-12-01"),
            &st.calendar_events(),
        )
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(&a.to_text()).unwrap();
    let list = v["result"]["events"].as_array().unwrap();
    assert_eq!(list.len(), 10, "{}", a.to_text());
    assert!(list
        .iter()
        .all(|e| e["title"].as_str().is_some_and(|t| t.starts_with("Event"))));
    assert!(a.to_text().len() <= crate::lookups::MAX_ANSWER);
}
