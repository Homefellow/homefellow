//! Events from a phone's calendar: package H's cases, driven by readings made here, with no simulator.

use homefellow_protocol::{EntryId, EventTime, Kind, Line, RowId, Value};

use super::harness::{eli, jo, sam, t, World};
use super::raw::{ch, dev, incoming, raw};
use crate::calendar::{
    link_for, CalendarReading, MatchedBy, NewEvent, ReadCalendar, ReadEvent, ReadOccurrence,
    ReadingProblem, ReadingTaken, MAX_EVENTS,
};
use crate::{CoreError, Incoming, SaveOptions, Standing, Who, Write};

pub(super) const SAM: usize = 0;
pub(super) const JO: usize = 1;

pub(super) fn cal(key: &str, name: &str) -> ReadCalendar {
    ReadCalendar {
        key: key.into(),
        id: None,
        name: name.into(),
        colour: Some("#3A7BD5".into()),
        account: Some("iCloud".into()),
        confirmed_new: false,
    }
}

/// The exact moment of a wall time in a zone, for the zones the tests use (winter offsets).
pub fn at(wall: &str, zone: &str) -> String {
    let hours: i64 = match zone {
        "America/Chicago" => 6,
        "Asia/Tokyo" => -9,
        "Europe/London" => 0,
        "UTC" => 0,
        other => panic!("no offset for {other}"),
    };
    let wall = if wall.contains('T') {
        wall.to_owned()
    } else {
        format!("{wall}T00:00")
    };
    // A wall time that isn't one (the hostile cases) gives no moment; the reading is refused for its time first.
    let Ok(m) = homefellow_protocol::Moment::parse(&format!("{wall}:00.000Z")) else {
        return String::new();
    };
    homefellow_protocol::Moment::from_millis(m.as_millis() + hours * 3_600_000)
        .map(|m| m.to_text())
        .unwrap_or_default()
}

pub(super) fn ev(sid: &str, title: &str, starts: &str, ends: &str) -> ReadEvent {
    ev_in(sid, title, starts, ends, "America/Chicago")
}

/// An event in a zone; an all-day one has no zone and its moments are the phone's (Chicago) midnights.
pub(super) fn ev_in(sid: &str, title: &str, starts: &str, ends: &str, zone: &str) -> ReadEvent {
    let all_day = !starts.contains('T');
    let moment_zone = if all_day { "America/Chicago" } else { zone };
    ReadEvent {
        source_id: sid.into(),
        link: None,
        title: Some(title.into()),
        starts: starts.into(),
        ends: ends.into(),
        starts_at: if starts.is_empty() {
            String::new()
        } else {
            at(starts.get(..16).unwrap_or(starts), moment_zone)
        },
        ends_at: if ends.is_empty() {
            String::new()
        } else {
            at(ends.get(..16).unwrap_or(ends), moment_zone)
        },
        all_day,
        time_zone: (!all_day).then(|| zone.into()),
        repeats: None,
        place: None,
        cancelled: false,
        changed_at: None,
        occurrences: Vec::new(),
        occurrence_starts: None,
        notes: Default::default(),
    }
}

/// A reading by a phone in Chicago: its range from the first day's midnight to the midnight after the last.
pub(super) fn reading(
    c: ReadCalendar,
    from: &str,
    to: &str,
    events: Vec<ReadEvent>,
) -> CalendarReading {
    let to_at = homefellow_protocol::Moment::parse(&at(to, "America/Chicago"))
        .map(|m| {
            // The end of time is as far as a moment goes.
            homefellow_protocol::Moment::from_millis(m.as_millis() + 86_400_000)
                .map_or_else(|_| "9999-12-31T23:59:59.999Z".to_owned(), |m| m.to_text())
        })
        .unwrap_or_default();
    CalendarReading {
        calendar: c,
        from: from.into(),
        to: to.into(),
        permission: true,
        finished: true,
        from_at: homefellow_protocol::Moment::parse(&at(from, "America/Chicago"))
            .map(|m| m.to_text())
            .unwrap_or_default(),
        to_at,
        part: None,
        events,
    }
}

/// The whole of December and January, which holds every test event.
pub(super) fn full(c: ReadCalendar, events: Vec<ReadEvent>) -> CalendarReading {
    reading(c, "2026-12-01", "2027-01-31", events)
}

pub(super) fn take(w: &mut World, d: usize, r: &CalendarReading) -> ReadingTaken {
    w.store(d)
        .take_calendar_reading(r, &SaveOptions::default())
        .unwrap()
}

pub(super) fn refused(w: &mut World, d: usize, r: &CalendarReading) -> CoreError {
    w.store(d)
        .take_calendar_reading(r, &SaveOptions::default())
        .unwrap_err()
}

/// The events that are there and not gone on a device, by title.
pub(super) fn titles(w: &World, d: usize) -> Vec<String> {
    let mut v: Vec<String> = w.devices[d]
        .store
        .rows("event", false)
        .unwrap()
        .iter()
        .filter_map(|r| r.get("title").as_text().map(str::to_owned))
        .collect();
    v.sort();
    v
}

pub(super) fn get(w: &World, d: usize, event: &RowId, column: &str) -> Value {
    w.row(d, "event", event)
        .map(|r| r.get(column).clone())
        .unwrap_or(Value::Null)
}

pub(super) fn for_whom(w: &World, d: usize, event: &RowId) -> Vec<String> {
    w.devices[d]
        .store
        .rows("event_for", false)
        .unwrap()
        .iter()
        .filter(|r| r.get("event").as_text() == Some(event.to_text().as_str()))
        .filter_map(|r| r.get("entity").as_text().map(str::to_owned))
        .collect()
}

/// Sam's household: the household row, Eli, and Sam's device as the sender of whatever it reads.
pub(super) fn riveras() -> World {
    let mut w = World::new(&[sam(), jo()]);
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add("household", [("name", t("The Riveras"))])],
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

pub(super) fn dentist() -> ReadEvent {
    ev(
        "EK-dentist",
        "Dentist",
        "2026-12-09T09:00",
        "2026-12-09T10:00",
    )
}

#[test]
fn the_dentist_arrives_once_follows_its_moves_and_keeps_who_its_for() {
    let mut w = riveras();
    // 1. Sam reads Family with the dentist next week; Jo has it once, on the right day and time.
    let first = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    );
    assert!(first.new_calendar);
    assert_eq!(first.events[0].by, MatchedBy::New);
    let dentist_id = first.events[0].event.clone();
    w.sync();
    assert_eq!(titles(&w, JO), ["Dentist"]);
    assert_eq!(get(&w, JO, &dentist_id, "starts"), t("2026-12-09T09:00"));
    assert_eq!(get(&w, JO, &dentist_id, "ends"), t("2026-12-09T10:00"));
    assert_eq!(
        get(&w, JO, &dentist_id, "calendar"),
        t(&first.calendar.clone().unwrap().to_text())
    );
    let source = w.devices[JO].store.rows("event_source", false).unwrap();
    assert_eq!(source.len(), 1);
    assert_eq!(source[0].get("source_id"), &t("EK-dentist"));
    let calendar = w
        .row(JO, "calendar", &first.calendar.clone().unwrap())
        .unwrap();
    assert_eq!(
        calendar.get("sent_by"),
        &t(&w.devices[SAM].store.device_id().unwrap().to_text())
    );
    assert_eq!(
        (calendar.get("read_from"), calendar.get("read_to")),
        (&t("2026-12-01"), &t("2027-01-31"))
    );
    w.assert_converged();

    // 2. The same reading again makes no entry and sends nothing.
    let count = w.devices[SAM].store.clock_state().unwrap().1;
    let again = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    );
    assert!(again.entries.is_empty() && !again.new_calendar);
    assert_eq!(again.events[0].by, MatchedBy::Source);
    assert_eq!(w.devices[SAM].store.clock_state().unwrap().1, count);
    assert!(w.devices[SAM].store.unsent().unwrap().is_empty());

    // 3. Jo says it's for Eli; Sam moves it to the next day. Same event, new day, still for Eli, still one.
    w.save(
        JO,
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", t(&dentist_id.to_text())),
                ("entity", t(&eli().to_text())),
            ],
        )],
    );
    w.sync();
    let mut moved = dentist();
    moved.starts = "2026-12-10T09:00".into();
    moved.ends = "2026-12-10T10:00".into();
    let r = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![moved.clone()]),
    );
    assert_eq!(r.events[0].event, dentist_id);
    let e = w.devices[SAM].store.entry(&r.entries[0]).unwrap().unwrap();
    // The move is one change: the event's whole time.
    assert_eq!(e.changes.len(), 1);
    assert_eq!(e.kind, Kind::Calendar);
    assert_eq!(
        (e.by.clone(), e.actor.clone()),
        (
            None,
            Some(format!(
                "calendar:{}",
                r.calendar.clone().unwrap().to_text()
            ))
        )
    );
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Dentist"]);
        assert_eq!(get(&w, d, &dentist_id, "starts"), t("2026-12-10T09:00"));
        assert_eq!(for_whom(&w, d, &dentist_id), [eli().to_text()]);
    }
    w.assert_converged();

    // 4. Renamed in the phone's calendar: the title follows.
    let mut renamed = moved.clone();
    renamed.title = Some("Dentist (Eli)".into());
    take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![renamed.clone()]),
    );
    w.sync();
    assert_eq!(get(&w, JO, &dentist_id, "title"), t("Dentist (Eli)"));

    // 5. A range that doesn't include it: not marked gone.
    let narrow = take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2027-01-01",
            "2027-01-31",
            vec![],
        ),
    );
    assert!(narrow.gone.is_empty());
    w.sync();
    assert_eq!(get(&w, JO, &dentist_id, "status"), t("confirmed"));
    // The narrower range is recorded.
    assert_eq!(
        w.row(JO, "calendar", &r.calendar.clone().unwrap())
            .unwrap()
            .get("read_from"),
        &t("2027-01-01")
    );

    // 6. Deleted in the phone's calendar and the full range read: gone from its calendar on both, for Eli kept.
    let deleted = take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![]));
    assert_eq!(deleted.gone, std::slice::from_ref(&dentist_id));
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(
            get(&w, d, &dentist_id, "status"),
            t("gone_from_its_calendar")
        );
        assert_eq!(for_whom(&w, d, &dentist_id), [eli().to_text()]);
    }
    // Gone once is enough: reading again says nothing more.
    assert!(take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![]))
        .entries
        .is_empty());
    w.assert_converged();
}

/// Sam's household with Family read once by Sam's device and set as the calendar for new events.
pub(super) fn with_family() -> (World, RowId) {
    let mut w = riveras();
    let family = take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![]))
        .calendar
        .unwrap();
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set(
            "household",
            RowId::HOUSEHOLD,
            [("new_events_calendar", t(&family.to_text()))],
        )],
    );
    w.sync();
    (w, family)
}

pub(super) fn recital_time() -> EventTime {
    EventTime {
        starts: Some(homefellow_protocol::EventStart::parse("2026-12-18T18:30").unwrap()),
        ends: Some(homefellow_protocol::EventStart::parse("2026-12-18T19:30").unwrap()),
        all_day: Some(false),
        time_zone: Some("America/Chicago".into()),
        repeats: None,
    }
}

pub(super) fn recital() -> NewEvent {
    NewEvent {
        title: "Piano recital".into(),
        time: recital_time(),
        place: Some("School hall".into()),
    }
}

/// The recital as the phone's calendar holds it once the app has written it.
pub(super) fn recital_in_calendar(event: &RowId, sid: &str) -> ReadEvent {
    let mut e = ev(sid, "Piano recital", "2026-12-18T18:30", "2026-12-18T19:30");
    e.link = Some(link_for(event));
    e.place = Some("School hall".into());
    e
}

#[test]
fn an_event_added_in_homefellow_is_written_once_and_read_back_as_itself() {
    let (mut w, family) = with_family();
    // 7. Sam adds the recital; the app writes it to Family with the link; Sam reads Family.
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    let write = added.write.clone().unwrap();
    assert_eq!(
        (write.calendar.clone(), write.calendar_key.as_str()),
        (family.clone(), "EK-family")
    );
    assert_eq!(
        write.link,
        format!("homefellow://event/{}", added.event.to_text())
    );
    assert_eq!(write.title.as_deref(), Some("Piano recital"));
    assert_eq!(
        w.devices[SAM].store.write_intent(&added.event).unwrap(),
        Some(("to_write".into(), None))
    );
    w.store(SAM)
        .event_written(&added.event, "EK-recital")
        .unwrap();
    // Saying so again is harmless.
    w.store(SAM)
        .event_written(&added.event, "EK-recital")
        .unwrap();
    assert!(w.devices[SAM].store.calendar_writes().unwrap().is_empty());
    let r = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-recital")],
        ),
    );
    assert_eq!(
        (r.events[0].event.clone(), r.events[0].by),
        (added.event.clone(), MatchedBy::Link)
    );
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
        assert_eq!(get(&w, d, &added.event, "calendar"), t(&family.to_text()));
    }
    w.assert_converged();

    // 9. Moved on the phone to Kids, which Sam's phone also sends, keeping its calendar id (as the simulator
    // does): the same event, by its link or its id.
    let kids = take(
        &mut w,
        SAM,
        &full(
            cal("EK-kids", "Kids"),
            vec![recital_in_calendar(&added.event, "EK-recital")],
        ),
    );
    assert_eq!(kids.events[0].event, added.event);
    let after_family = take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![]));
    assert!(after_family.gone.is_empty(), "moved away isn't gone");
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
        assert_eq!(
            get(&w, d, &added.event, "calendar"),
            t(&kids.calendar.clone().unwrap().to_text())
        );
        assert_eq!(get(&w, d, &added.event, "status"), t("confirmed"));
    }
    w.assert_converged();
}

/// Moved between two calendars one device sends, with its calendar id changing too: the first reading of the
/// new calendar still holds the old calendar's claim to the link, so it makes a new event; once the old calendar
/// is read, the next reading gives the link to the moved one and the stray is gone. It settles on one event.
#[test]
fn a_linked_event_moved_with_a_new_calendar_id_settles_on_one_event() {
    let (mut w, _family) = with_family();
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    w.store(SAM).event_written(&added.event, "EK-1").unwrap();
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-1")],
        ),
    );
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", t(&added.event.to_text())),
                ("entity", t(&eli().to_text())),
            ],
        )],
    );
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-kids", "Kids"),
            vec![recital_in_calendar(&added.event, "EK-2")],
        ),
    );
    take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![]));
    let r = take(
        &mut w,
        SAM,
        &full(
            cal("EK-kids", "Kids"),
            vec![recital_in_calendar(&added.event, "EK-2")],
        ),
    );
    assert_eq!(
        (r.events[0].event.clone(), r.events[0].by),
        (added.event.clone(), MatchedBy::Link)
    );
    let again = take(
        &mut w,
        SAM,
        &full(
            cal("EK-kids", "Kids"),
            vec![recital_in_calendar(&added.event, "EK-2")],
        ),
    );
    assert!(again.entries.is_empty());
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles_live(&w, d), ["Piano recital"]);
        assert_eq!(get(&w, d, &added.event, "status"), t("confirmed"));
        assert_eq!(for_whom(&w, d, &added.event), [eli().to_text()]);
    }
    w.assert_converged();
}

/// The events not gone from their calendar, by title.
pub(super) fn titles_live(w: &World, d: usize) -> Vec<String> {
    let mut v: Vec<String> = w.devices[d]
        .store
        .rows("event", false)
        .unwrap()
        .iter()
        .filter(|r| r.get("status").as_text() != Some("gone_from_its_calendar"))
        .filter_map(|r| r.get("title").as_text().map(str::to_owned))
        .collect();
    v.sort();
    v
}

#[test]
fn a_crash_between_writing_and_recording_never_writes_twice() {
    let (mut w, _family) = with_family();
    // 8. Written to the phone's calendar, then the app is killed before recording that it did.
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    let phone = vec![recital_in_calendar(&added.event, "EK-recital")];
    w.restart(SAM, 1);
    // On launch the intent is handed back, until it's marked written, however often the app starts.
    for _ in 0..2 {
        let pending = w.devices[SAM].store.calendar_writes().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].event, added.event);
        w.restart(SAM, 1);
    }
    let pending = w.devices[SAM].store.calendar_writes().unwrap();
    // The app looks for an event already carrying the link first, finds it, and only records it.
    let found = phone
        .iter()
        .find(|e| e.link.as_deref() == Some(pending[0].link.as_str()))
        .unwrap();
    w.store(SAM)
        .event_written(&added.event, &found.source_id.clone())
        .unwrap();
    assert!(w.devices[SAM].store.calendar_writes().unwrap().is_empty());
    take(&mut w, SAM, &full(cal("EK-family", "Family"), phone));
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
    }
    w.assert_converged();
}

#[test]
fn an_event_from_outside_homefellow_moved_between_two_calendars_one_device_sends_stays_the_same_event(
) {
    for kids_first in [true, false] {
        let mut w = riveras();
        // 10. Made in the phone's calendar, so no link, then moved from Family to Kids; its id survives.
        let soccer = ev(
            "EK-soccer",
            "Soccer",
            "2026-12-12T10:00",
            "2026-12-12T11:00",
        );
        let old = take(
            &mut w,
            SAM,
            &full(cal("EK-family", "Family"), vec![soccer.clone()]),
        )
        .events[0]
            .event
            .clone();
        let kids_cal = take(&mut w, SAM, &full(cal("EK-kids", "Kids"), vec![]))
            .calendar
            .unwrap();
        w.save(
            SAM,
            Kind::Add,
            vec![Write::add(
                "event_for",
                [
                    ("event", t(&old.to_text())),
                    ("entity", t(&eli().to_text())),
                ],
            )],
        );
        let kids =
            |w: &mut World| take(w, SAM, &full(cal("EK-kids", "Kids"), vec![soccer.clone()]));
        let family = |w: &mut World| take(w, SAM, &full(cal("EK-family", "Family"), vec![]));
        let m = if kids_first {
            let m = kids(&mut w);
            assert!(family(&mut w).gone.is_empty(), "moved away isn't gone");
            m
        } else {
            family(&mut w);
            kids(&mut w)
        };
        assert_eq!(
            (m.events[0].event.clone(), m.events[0].by),
            (old.clone(), MatchedBy::Source)
        );
        w.sync();
        for d in [SAM, JO] {
            assert_eq!(get(&w, d, &old, "status"), t("confirmed"));
            assert_eq!(get(&w, d, &old, "calendar"), t(&kids_cal.to_text()));
            assert_eq!(for_whom(&w, d, &old), [eli().to_text()]);
            assert_eq!(titles(&w, d), ["Soccer"]);
        }
        w.assert_converged();
    }
}

#[test]
fn a_reading_for_a_calendar_another_device_sends_is_refused() {
    let mut w = riveras();
    let family = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .calendar
    .unwrap();
    w.sync();
    let mut c = cal("EK-jo-family", "Family");
    c.id = Some(family.to_text());
    assert!(matches!(
        refused(&mut w, JO, &full(c.clone(), vec![dentist()])),
        CoreError::CalendarSentByAnother { .. }
    ));
    c.id = Some(RowId::random().to_text());
    assert!(matches!(
        refused(&mut w, JO, &full(c, vec![])),
        CoreError::UnknownCalendar { .. }
    ));
    // Refused whole: nothing recorded.
    assert!(w.devices[JO].store.unsent().unwrap().is_empty());
    // Jo's own calendar is Jo's to send.
    let work = take(&mut w, JO, &full(cal("EK-work", "Work"), vec![]));
    assert!(work.new_calendar);
    w.sync();
    w.assert_converged();
}

#[test]
fn a_local_save_may_not_set_a_calendar_line_but_the_first_add_may() {
    let (mut w, _family) = with_family();
    let dentist_id = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .events[0]
        .event
        .clone();
    w.sync();
    for (d, person) in [(SAM, sam()), (JO, jo())] {
        for (column, v) in [
            ("title", t("Orthodontist")),
            ("place", t("Dr. Lee")),
            ("status", t("cancelled")),
        ] {
            let e = w
                .store(d)
                .save(
                    Who::person(person.clone()),
                    Kind::Edit,
                    vec![Write::set("event", dentist_id.clone(), [(column, v)])],
                )
                .unwrap_err();
            assert!(
                matches!(e, CoreError::NotYoursToSet { column: ref c, .. } if c == column),
                "{e:?}"
            );
        }
        // The family's own lines are theirs.
        w.store(d)
            .save(
                Who::person(person),
                Kind::Edit,
                vec![Write::set(
                    "event",
                    dentist_id.clone(),
                    [("note", t("Bring the forms"))],
                )],
            )
            .unwrap();
    }
    // A calendar reading from a device that doesn't send the calendar is refused at the door too.
    let e = w
        .store(JO)
        .save(
            Who::actor("calendar"),
            Kind::Calendar,
            vec![Write::set("event", dentist_id.clone(), [("title", t("X"))])],
        )
        .unwrap_err();
    assert!(matches!(e, CoreError::NotYoursToSet { .. }));
    // An add of an event already on a calendar isn't the first add.
    let again = w
        .store(JO)
        .save(
            Who::person(jo()),
            Kind::Add,
            vec![Write::add_with_id(
                "event",
                dentist_id.clone(),
                [
                    (
                        "time",
                        EventTime {
                            repeats: None,
                            ..recital_time()
                        }
                        .to_value(),
                    ),
                    ("title", t("Dentist")),
                ],
            )],
        )
        .unwrap_err();
    assert!(matches!(again, CoreError::NotYoursToSet { .. }));
    // The first add of an event in Homefellow sets them, on a calendar or not.
    let on_calendar = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    assert!(on_calendar.write.is_some());
    let own = w
        .store(JO)
        .add_event(Who::person(jo()), &recital(), &SaveOptions::default())
        .unwrap();
    // Jo's phone doesn't send Family, so Jo's event is Homefellow's own, with nothing to write.
    assert!(own.write.is_none());
    assert_eq!(get(&w, JO, &own.event, "calendar"), Value::Null);
    // An event of Homefellow's own is the family's to change.
    w.store(JO)
        .save(
            Who::person(jo()),
            Kind::Edit,
            vec![Write::set(
                "event",
                own.event.clone(),
                [("title", t("Piano recital, Nora"))],
            )],
        )
        .unwrap();
    w.sync();
    assert_eq!(get(&w, SAM, &own.event, "title"), t("Piano recital, Nora"));
    w.assert_converged();
}

/// An entry another device made by hand, setting a calendar line it has no right to: it's ignored on every
/// device, whatever order it arrives in, and a rebuild agrees.
#[test]
fn a_foreign_change_to_a_calendar_line_is_ignored_everywhere_in_any_order() {
    let mut w = riveras();
    let dentist_id = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .events[0]
        .event
        .clone();
    w.sync();
    let mailbox_before = w.mailbox.clone();
    let rogue = dev(0x99);
    let at = (super::harness::START + 60_000) as u64;
    let bad = raw(
        EntryId::random(),
        Kind::Edit,
        Some(jo()),
        rogue,
        1,
        at,
        0,
        None,
        1,
        vec![
            ch("event", &dentist_id, "title", t("Hijacked")),
            ch(
                "event",
                &dentist_id,
                "note",
                t("a family line, which counts"),
            ),
        ],
    );
    let bad_in = incoming(&bad, 1000, at as i64);
    deliver_all(&mut w, SAM, std::slice::from_ref(&bad_in));
    deliver_all(&mut w, JO, std::slice::from_ref(&bad_in));
    for d in [SAM, JO] {
        assert_eq!(get(&w, d, &dentist_id, "title"), t("Dentist"));
        assert_eq!(
            get(&w, d, &dentist_id, "note"),
            t("a family line, which counts")
        );
    }
    let line = Line::plain("event", dentist_id.clone(), "title").unwrap();
    let h = w.devices[JO].store.history(&line).unwrap();
    assert!(h
        .iter()
        .any(|i| i.entry == bad.id && i.standing == Standing::Lost));
    w.assert_converged();
    // A third device handed the rogue entry first, before the calendar and the event it names.
    let third = w.add_device(eli(), 1);
    let mut order: Vec<Incoming> = vec![bad_in.clone()];
    order.extend(mailbox_before.iter().cloned());
    deliver_all(&mut w, third, &order);
    assert_eq!(get(&w, third, &dentist_id, "title"), t("Dentist"));
    let a = w.devices[SAM].store.snapshot().unwrap();
    let b = w.devices[third].store.snapshot().unwrap();
    assert!(a == b, "{:?}", a.differences(&b));
    // A calendar reading from a device that doesn't send the calendar is ignored the same way.
    let fake_reading = raw(
        EntryId::random(),
        Kind::Calendar,
        None,
        rogue,
        2,
        at + 1,
        0,
        None,
        1,
        vec![ch("event", &dentist_id, "time", Value::Null)],
    );
    let fake_in = incoming(&fake_reading, 1001, at as i64 + 1);
    for d in [SAM, JO, third] {
        deliver_all(&mut w, d, std::slice::from_ref(&fake_in));
        assert_eq!(get(&w, d, &dentist_id, "starts"), t("2026-12-09T09:00"));
    }
    w.assert_converged();
}

pub(super) fn change_row(w: &World, d: usize, id: &RowId) -> crate::Row {
    w.row(d, "event_change", id).unwrap()
}

pub(super) fn deliver_all(w: &mut World, d: usize, entries: &[Incoming]) {
    for r in w.store(d).receive(entries) {
        r.unwrap();
    }
}

#[test]
fn a_reading_cut_short_never_marks_anything_gone() {
    let mut w = riveras();
    let id = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .events[0]
        .event
        .clone();
    for (permission, finished) in [(false, true), (true, false), (false, false)] {
        let mut r = full(cal("EK-family", "Family"), vec![]);
        r.permission = permission;
        r.finished = finished;
        assert!(take(&mut w, SAM, &r).gone.is_empty());
        assert_eq!(get(&w, SAM, &id, "status"), t("confirmed"));
    }
    // The device still remembers sending it, so a complete read later does mark it.
    assert_eq!(
        take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![])).gone,
        [id]
    );
    w.sync();
    w.assert_converged();
}

#[test]
fn a_calendar_id_that_changes_while_the_link_stays_keeps_the_event() {
    let (mut w, _family) = with_family();
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    w.store(SAM).event_written(&added.event, "EK-1").unwrap();
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-1")],
        ),
    );
    w.save(
        JO,
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", t(&added.event.to_text())),
                ("entity", t(&eli().to_text())),
            ],
        )],
    );
    w.sync();
    let r = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-2")],
        ),
    );
    assert_eq!(
        (r.events[0].event.clone(), r.events[0].by),
        (added.event.clone(), MatchedBy::Link)
    );
    assert!(r.gone.is_empty());
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
        assert_eq!(for_whom(&w, d, &added.event), [eli().to_text()]);
        let mut ids: Vec<String> = w.devices[d]
            .store
            .rows("event_source", false)
            .unwrap()
            .iter()
            .map(|s| s.get("source_id").as_text().unwrap().to_owned())
            .collect();
        ids.sort();
        assert_eq!(ids, ["EK-1", "EK-2"]);
    }
    // With the link gone too, the mapping still finds it under the id it has now.
    let mut bare = recital_in_calendar(&added.event, "EK-2");
    bare.link = None;
    let r = take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![bare]));
    assert_eq!(
        (r.events[0].event.clone(), r.events[0].by),
        (added.event.clone(), MatchedBy::Source)
    );
    w.sync();
    w.assert_converged();
}

#[test]
fn a_calendar_id_that_changes_with_no_link_makes_a_new_event_and_the_old_one_gone_only_in_range() {
    let mut w = riveras();
    let old = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .events[0]
        .event
        .clone();
    let mut new_id = dentist();
    new_id.source_id = "EK-dentist-new".into();
    // The range stops the day before the dentist: the old one isn't marked.
    let r = take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-12-01",
            "2026-12-08",
            vec![new_id.clone()],
        ),
    );
    assert_eq!(r.events[0].by, MatchedBy::New);
    assert!(r.gone.is_empty());
    assert_eq!(get(&w, SAM, &old, "status"), t("confirmed"));
    // The full range holds it: marked now.
    let r = take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![new_id]));
    assert_eq!(r.events[0].by, MatchedBy::Source);
    assert_eq!(r.gone, std::slice::from_ref(&old));
    w.sync();
    assert_eq!(get(&w, JO, &old, "status"), t("gone_from_its_calendar"));
    w.assert_converged();
}

#[test]
fn changed_and_skipped_occurrences_are_rows_keyed_by_their_original_start() {
    let mut w = riveras();
    let mut piano = ev(
        "EK-piano",
        "Piano lesson",
        "2026-12-01T16:00",
        "2026-12-01T16:45",
    );
    piano.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    piano.occurrences = vec![
        ReadOccurrence {
            original_start: "2026-12-22T16:00".into(),
            skipped: true,
            starts: None,
            ends: None,
            title: None,
            place: None,
            notes: Default::default(),
        },
        ReadOccurrence {
            original_start: "2026-12-29T16:00".into(),
            skipped: false,
            starts: Some("2026-12-30T16:00".into()),
            ends: Some("2026-12-30T16:45".into()),
            title: None,
            place: None,
            notes: Default::default(),
        },
    ];
    let event = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![piano.clone()]),
    )
    .events[0]
        .event
        .clone();
    w.sync();
    let rows = w.devices[JO].store.rows("event_change", false).unwrap();
    assert_eq!(rows.len(), 2);
    let skipped = RowId::event_change(
        &event,
        &homefellow_protocol::EventStart::parse("2026-12-22T16:00").unwrap(),
    );
    let moved = RowId::event_change(
        &event,
        &homefellow_protocol::EventStart::parse("2026-12-29T16:00").unwrap(),
    );
    assert_eq!(change_row(&w, JO, &skipped).get("what"), &t("skipped"));
    assert_eq!(
        (
            change_row(&w, JO, &moved).get("what"),
            change_row(&w, JO, &moved).get("starts")
        ),
        (&t("moved"), &t("2026-12-30T16:00"))
    );
    // A second reading that changes one occurrence changes only that row.
    piano.occurrences[1].starts = Some("2026-12-31T16:00".into());
    piano.occurrences[1].ends = Some("2026-12-31T16:45".into());
    let r = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![piano.clone()]),
    );
    let entry = w.devices[SAM].store.entry(&r.entries[0]).unwrap().unwrap();
    assert_eq!(entry.changes.len(), 1);
    assert_eq!(entry.changes[0].line.row(), &moved);
    // An occurrence back to normal: its row is marked gone (the read was complete and it's in range).
    piano.occurrences.truncate(1);
    take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![piano.clone()]),
    );
    w.sync();
    assert_eq!(
        w.devices[JO]
            .store
            .rows("event_change", false)
            .unwrap()
            .len(),
        1
    );
    // Skipped again later: the same row comes back.
    piano.occurrences.push(ReadOccurrence {
        original_start: "2026-12-29T16:00".into(),
        skipped: true,
        starts: None,
        ends: None,
        title: None,
        place: None,
        notes: Default::default(),
    });
    take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![piano]));
    w.sync();
    assert_eq!(change_row(&w, JO, &moved).get("what"), &t("skipped"));
    assert_eq!(change_row(&w, JO, &moved).get("starts"), &Value::Null);
    w.assert_converged();
}

#[test]
fn hostile_readings_are_refused_or_handled_without_a_panic() {
    let mut w = riveras();
    let fam = || cal("EK-family", "Family");
    let problem = |w: &mut World, r: &CalendarReading| match refused(w, SAM, r) {
        CoreError::BadReading(p) => p,
        other => panic!("{other:?}"),
    };
    // Huge counts.
    let many: Vec<ReadEvent> = (0..=MAX_EVENTS)
        .map(|i| {
            ev(
                &format!("e{i}"),
                "x",
                "2026-12-09T09:00",
                "2026-12-09T10:00",
            )
        })
        .collect();
    assert_eq!(
        problem(&mut w, &full(fam(), many)),
        ReadingProblem::TooManyEvents
    );
    let mut lots = dentist();
    lots.repeats = Some("FREQ=DAILY".into());
    lots.occurrences = (0..1000)
        .map(|i| ReadOccurrence {
            original_start: format!("2026-12-{:02}T09:00", i % 28 + 1),
            skipped: true,
            starts: None,
            ends: None,
            title: None,
            place: None,
            notes: Default::default(),
        })
        .collect();
    assert_eq!(
        problem(&mut w, &full(fam(), vec![lots])),
        ReadingProblem::TooManyOccurrences
    );
    // Absurd dates.
    for (s, e) in [
        ("2026-13-01T09:00", "2026-13-01T10:00"),
        ("2026-12-09T25:00", "2026-12-09T26:00"),
        ("9999-99-99", "9999-99-99"),
        ("2026-12-9T09:00", "2026-12-9T10:00"),
        ("", ""),
    ] {
        assert!(
            matches!(
                problem(&mut w, &full(fam(), vec![ev("x", "x", s, e)])),
                ReadingProblem::BadTime { .. }
            ),
            "{s}"
        );
    }
    assert!(matches!(
        problem(
            &mut w,
            &full(
                fam(),
                vec![ev("x", "x", "2026-12-09T10:00", "2026-12-09T09:00")]
            )
        ),
        ReadingProblem::EndsBeforeStarts { .. }
    ));
    let mut mixed = dentist();
    mixed.all_day = true;
    assert!(matches!(
        problem(&mut w, &full(fam(), vec![mixed])),
        ReadingProblem::BadTime { .. }
    ));
    assert_eq!(
        problem(&mut w, &reading(fam(), "2027-01-01", "2026-01-01", vec![])),
        ReadingProblem::RangeBackwards
    );
    assert_eq!(
        problem(&mut w, &reading(fam(), "2000-01-01", "2030-01-01", vec![])),
        ReadingProblem::RangeTooLong
    );
    assert_eq!(
        problem(&mut w, &reading(fam(), "2026-1-1", "2026-12-31", vec![])),
        ReadingProblem::BadRange
    );
    let mut stale = dentist();
    stale.changed_at = Some("yesterday".into());
    assert!(matches!(
        problem(&mut w, &full(fam(), vec![stale])),
        ReadingProblem::BadChangedAt { .. }
    ));
    // An event listed twice.
    assert!(matches!(
        problem(&mut w, &full(fam(), vec![dentist(), dentist()])),
        ReadingProblem::EventListedTwice { .. }
    ));
    // Occurrences of an event that doesn't repeat.
    let mut odd = dentist();
    odd.occurrences = vec![ReadOccurrence {
        original_start: "2026-12-09T09:00".into(),
        skipped: true,
        starts: None,
        ends: None,
        title: None,
        place: None,
        notes: Default::default(),
    }];
    assert!(matches!(
        problem(&mut w, &full(fam(), vec![odd])),
        ReadingProblem::BadOccurrence { .. }
    ));
    // Blank or huge text, a blank key, a calendar id that isn't one.
    let mut blank = fam();
    blank.name = "  ".into();
    assert_eq!(
        problem(&mut w, &full(blank, vec![])),
        ReadingProblem::BadText { field: "name" }
    );
    let mut long = dentist();
    long.title = Some("x".repeat(5000));
    assert_eq!(
        problem(&mut w, &full(fam(), vec![long])),
        ReadingProblem::BadText { field: "title" }
    );
    let mut keyless = fam();
    keyless.key = String::new();
    assert_eq!(
        problem(&mut w, &full(keyless, vec![])),
        ReadingProblem::BadKey
    );
    let mut bad_id = fam();
    bad_id.id = Some("not an id".into());
    assert_eq!(
        problem(&mut w, &full(bad_id, vec![])),
        ReadingProblem::BadCalendarId
    );
    assert_eq!(
        problem(
            &mut w,
            &full(
                fam(),
                vec![ev("", "x", "2026-12-09T09:00", "2026-12-09T10:00")]
            )
        ),
        ReadingProblem::BadSourceId
    );
    // Nothing above recorded anything.
    assert!(w.devices[SAM]
        .store
        .rows("calendar", true)
        .unwrap()
        .is_empty());

    // Handled: a link that isn't ours is ignored; one of ours naming an event not received yet names it all the
    // same (formats section 12).
    let mut foreign = dentist();
    foreign.link = Some("https://example.org/meeting/42".into());
    let stray = link_for(&RowId::random());
    let mut unknown = ev("EK-other", "Other", "2026-12-10T09:00", "2026-12-10T10:00");
    unknown.link = Some(stray.clone());
    // Text not in composed form is stored composed; extremes of the calendar are fine.
    let mut decomposed = ev(
        "EK-ze\u{301}ro",
        "Ze\u{301}ro waste",
        "2026-12-11",
        "2026-12-12",
    );
    decomposed.place = Some("Cafe\u{301}".into());
    let r = take(
        &mut w,
        SAM,
        &full(fam(), vec![foreign, unknown, decomposed]),
    );
    assert!(r.events[0].foreign_link && r.events[0].by == MatchedBy::New);
    assert!(r.events[1].unknown_link && r.events[1].by == MatchedBy::Link);
    assert_eq!(link_for(&r.events[1].event), stray);
    assert_eq!(get(&w, SAM, &r.events[2].event, "title"), t("Zéro waste"));
    assert_eq!(get(&w, SAM, &r.events[2].event, "place"), t("Café"));
    assert_eq!(r.events[2].source_id, "EK-zéro");
    // Read again, with the same text decomposed: nothing changes.
    let mut decomposed = ev(
        "EK-ze\u{301}ro",
        "Ze\u{301}ro waste",
        "2026-12-11",
        "2026-12-12",
    );
    decomposed.place = Some("Cafe\u{301}".into());
    let mut foreign = dentist();
    foreign.link = Some("https://example.org/meeting/42".into());
    let mut unknown = ev("EK-other", "Other", "2026-12-10T09:00", "2026-12-10T10:00");
    unknown.link = Some(stray);
    let again = take(
        &mut w,
        SAM,
        &full(fam(), vec![foreign, unknown, decomposed]),
    );
    assert!(again.entries.is_empty(), "{again:?}");
    let edge = take(
        &mut w,
        SAM,
        &reading(
            cal("EK-far", "Far"),
            "9990-01-01",
            "9999-12-31",
            vec![ev("EK-end", "The end", "9999-12-31", "9999-12-31")],
        ),
    );
    assert_eq!(edge.events.len(), 1);
    assert_eq!(
        take(
            &mut w,
            SAM,
            &reading(cal("EK-far", "Far"), "9990-01-01", "9999-12-31", vec![])
        )
        .gone,
        [edge.events[0].event.clone()]
    );
    w.sync();
    w.assert_converged();
}

#[test]
fn a_reading_round_trips_through_its_json_form_and_unknown_fields_are_refused() {
    let mut r = full(cal("EK-family", "Family"), vec![dentist()]);
    r.events[0].occurrences.clear();
    let json = serde_json::to_string(&r).unwrap();
    let back: CalendarReading = serde_json::from_str(&json).unwrap();
    assert_eq!(back, r);
    assert!(back.check().is_ok());
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v["events"][0]["surprise"] = serde_json::json!(1);
    assert!(serde_json::from_value::<CalendarReading>(v).is_err());
}

#[test]
fn a_token_makes_a_reading_safe_to_deliver_twice() {
    let mut w = riveras();
    let opts = SaveOptions::token("read-1");
    let first = w
        .store(SAM)
        .take_calendar_reading(&full(cal("EK-family", "Family"), vec![dentist()]), &opts)
        .unwrap();
    let again = w
        .store(SAM)
        .take_calendar_reading(&full(cal("EK-family", "Family"), vec![]), &opts)
        .unwrap();
    assert!(again.repeated);
    assert_eq!(
        (again.calendar, again.entries.first()),
        (first.calendar.clone(), first.entries.first())
    );
    // Nothing was taken the second time: the dentist isn't gone.
    assert_eq!(
        get(&w, SAM, &first.events[0].event, "status"),
        t("confirmed")
    );
    // Adding an event, too.
    let opts = SaveOptions::token("add-1");
    let a = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &opts)
        .unwrap();
    let b = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &opts)
        .unwrap();
    assert!(b.saved.repeated);
    assert_eq!(a.event, b.event);
    assert_eq!(titles(&w, SAM), ["Dentist", "Piano recital"]);
}

#[test]
fn a_new_event_is_checked() {
    let mut w = riveras();
    let mut add = |n: NewEvent| {
        w.store(SAM)
            .add_event(Who::person(sam()), &n, &SaveOptions::default())
            .unwrap_err()
    };
    assert!(matches!(
        add(NewEvent {
            title: " ".into(),
            ..recital()
        }),
        CoreError::BadNewEvent
    ));
    assert!(matches!(
        add(NewEvent {
            time: EventTime {
                ends: None,
                ..recital_time()
            },
            ..recital()
        }),
        CoreError::BadNewEvent
    ));
    let backwards = EventTime {
        starts: recital_time().ends,
        ends: recital_time().starts,
        ..recital_time()
    };
    assert!(matches!(
        add(NewEvent {
            time: backwards,
            ..recital()
        }),
        CoreError::BadNewEvent
    ));
    assert!(matches!(
        add(NewEvent {
            time: EventTime {
                all_day: Some(true),
                ..recital_time()
            },
            ..recital()
        }),
        CoreError::BadNewEvent
    ));
    assert!(matches!(
        add(NewEvent {
            title: "Ze\u{301}ro".into(),
            ..recital()
        }),
        CoreError::BadNewEvent
    ));
    let none = |w: &mut World| {
        w.store(SAM)
            .event_written(&RowId::random(), "EK-1")
            .unwrap_err()
    };
    assert!(matches!(none(&mut w), CoreError::NoWriteIntent { .. }));
}

#[test]
fn two_calendar_events_carrying_one_link_stay_two_and_settle() {
    let (mut w, _family) = with_family();
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    // Someone copied the recital in the phone's calendar, link and all.
    let both = || {
        full(
            cal("EK-family", "Family"),
            vec![
                recital_in_calendar(&added.event, "EK-a"),
                recital_in_calendar(&added.event, "EK-b"),
            ],
        )
    };
    let r = take(&mut w, SAM, &both());
    assert_eq!(
        (r.events[0].event.clone(), r.events[0].by),
        (added.event.clone(), MatchedBy::Link)
    );
    assert_eq!(r.events[1].by, MatchedBy::New);
    assert!(!r.events[1].unknown_link);
    // Read again: each found where it was, nothing new.
    let again = take(&mut w, SAM, &both());
    assert!(again.entries.is_empty(), "{again:?}");
    assert_eq!(
        again.events[1],
        crate::calendar::EventMatch {
            by: MatchedBy::Source,
            ..r.events[1].clone()
        }
    );
    w.sync();
    assert_eq!(titles(&w, JO), ["Piano recital", "Piano recital"]);
    w.assert_converged();
}

#[test]
fn a_refused_booking_leaves_no_calendar_intent_or_event_to_send() {
    let (mut w, _) = with_family();
    let s = w.store(SAM);
    let before = s.unsent().unwrap();
    let opts = SaveOptions::token("recital");
    let result: crate::Result<()> = crate::edit_group(s, |s| {
        let added = s.add_event(Who::person(sam()), &recital(), &opts)?;
        assert_eq!(s.calendar_writes()?.len(), 1);
        s.tie_appointment(
            &sam(),
            &RowId::random(),
            Some(&added.event),
            &SaveOptions::default(),
        )?;
        Ok(())
    });
    assert!(matches!(result, Err(CoreError::Refused(_))));
    assert!(s.calendar_writes().unwrap().is_empty());
    assert_eq!(s.unsent().unwrap(), before);
    let saved = s.add_event(Who::person(sam()), &recital(), &opts).unwrap();
    assert!(!saved.saved.repeated);
    assert_eq!(s.calendar_writes().unwrap().len(), 1);
}
