//! The review of K1's cases, asserting what must happen (its t1 to t4 and b1): a second phone never doubles a
//! shared calendar, whichever reads first, and linking repairs a doubling; a take-over keeps every event on
//! its latest day; busy only and off survive a new key and a take-over; two take-overs at once settle without
//! doubles; and the birthday rule, worked by `sync`, never writes over the family. Through real devices and
//! the real mailbox, every store equal to the others and to a rebuild of its own record.

use homefellow_core::birthdays::birthday_event;
use homefellow_core::calendar::link_for;
use homefellow_core::{
    AgendaOptions, CalendarReading, CoreError, LocalCalendar, MatchedBy, NewEvent, ReadCalendar,
    ReadEvent, SaveOptions, ShownAs, SyncError, Who, Write,
};
use homefellow_protocol::{EventStart, EventTime, Kind, Moment, RowId, Value};
use homefellow_sim::{retry, Interference, Sim, SimDevice};

use crate::common::*;

fn reading_of(
    key: &str,
    name: &str,
    from: &str,
    to: &str,
    to_excl: &str,
    events: Vec<ReadEvent>,
) -> CalendarReading {
    CalendarReading {
        calendar: ReadCalendar {
            key: key.into(),
            id: None,
            name: name.into(),
            colour: Some("#3A7BD5".into()),
            account: Some("iCloud".into()),
            confirmed_new: false,
        },
        from: from.into(),
        to: to.into(),
        from_at: format!("{from}T00:00:00.000Z"),
        to_at: format!("{to_excl}T00:00:00.000Z"),
        part: None,
        permission: true,
        finished: true,
        events,
    }
}

/// December and January, UTC midnights.
fn reading(key: &str, name: &str, events: Vec<ReadEvent>) -> CalendarReading {
    reading_of(key, name, "2026-12-01", "2027-01-31", "2027-02-01", events)
}

fn ev(sid: &str, title: &str, starts: &str, ends: &str) -> ReadEvent {
    ReadEvent {
        source_id: sid.into(),
        link: None,
        title: Some(title.into()),
        starts: starts.into(),
        ends: ends.into(),
        starts_at: format!("{starts}:00.000Z"),
        ends_at: format!("{ends}:00.000Z"),
        all_day: false,
        time_zone: Some("UTC".into()),
        repeats: None,
        place: None,
        cancelled: false,
        changed_at: None,
        occurrences: Vec::new(),
        occurrence_starts: None,
        notes: Default::default(),
    }
}

fn new_event(title: &str, starts: &str, ends: &str) -> NewEvent {
    let t = EventTime {
        starts: Some(EventStart::parse(starts).unwrap()),
        ends: Some(EventStart::parse(ends).unwrap()),
        all_day: Some(false),
        time_zone: Some("UTC".into()),
        repeats: None,
    };
    NewEvent {
        title: title.into(),
        time: t,
        place: None,
    }
}

fn opts() -> SaveOptions {
    SaveOptions::default()
}

fn three(seed: u64) -> (SimDevice, SimDevice, SimDevice) {
    let mut sim = Sim::new(seed, 2);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("ipad", true)]);
    let ipad = d.pop().unwrap();
    let jo = d.pop().unwrap();
    let sam = d.pop().unwrap();
    // The devices keep their files in the sim's folder; it must outlive them.
    std::mem::forget(sim);
    (sam, jo, ipad)
}

/// December's agenda on a device: when each starts and its title.
fn december(d: &mut SimDevice) -> Vec<(String, Option<String>)> {
    let (from, to) = (
        Moment::parse("2026-12-01T00:00:00.000Z").unwrap(),
        Moment::parse("2027-01-01T00:00:00.000Z").unwrap(),
    );
    d.dev()
        .agenda(from, to, &AgendaOptions::default())
        .unwrap()
        .items
        .into_iter()
        .map(|i| (i.starts, i.title))
        .collect()
}

fn agree_and_rebuild(devices: &mut [&mut SimDevice]) {
    agree(devices);
    let dir = homefellow_sim::temp_dir();
    for d in devices.iter_mut() {
        let path = dir.path().join(format!("{}.sqlite", d.name));
        let rebuilt = d.dev().store().rebuild(path).unwrap();
        let (a, b) = (d.snapshot(), rebuilt.snapshot().unwrap());
        assert!(
            a == b,
            "{} differs from its rebuild in {:?}",
            d.name,
            a.differences(&b)
        );
    }
}

fn family_offer(d: &mut SimDevice, key: &str) -> RowId {
    let offer = d
        .dev()
        .likely_calendar_matches(&[LocalCalendar {
            key: key.into(),
            name: "Family".into(),
            account: Some("iCloud".into()),
        }])
        .unwrap();
    assert_eq!(offer.len(), 1, "{offer:?}");
    offer[0].calendar.clone()
}

fn looks_like(r: Result<homefellow_core::ReadingTaken, SyncError>) -> RowId {
    match r {
        Err(SyncError::Core(CoreError::LooksLikeCalendar { calendar })) => {
            RowId::parse(&calendar).unwrap()
        }
        other => panic!("expected LooksLikeCalendar, got {other:?}"),
    }
}

/// Item 2, the review's t1: both phones have Family, in both orders of who reads first. The second phone's
/// first reading is refused as looking like the household's Family; it links instead; one Family, one dentist.
#[test]
fn a_second_phone_never_doubles_a_shared_calendar_whichever_reads_first() {
    for sam_first in [true, false] {
        let (mut sam, mut jo, mut ipad) = three(if sam_first { 101 } else { 102 });
        let dentist = |sid: &str| ev(sid, "Dentist", "2026-12-09T09:00", "2026-12-09T10:00");
        let (first_key, second_key) = if sam_first {
            ("EK-family", "JO-family")
        } else {
            ("JO-family", "EK-family")
        };
        let first = if sam_first { &mut sam } else { &mut jo };
        let made = first
            .dev()
            .take_calendar_reading(
                &reading(first_key, "Family", vec![dentist("ID-1")]),
                &opts(),
            )
            .unwrap()
            .calendar
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        let (first, second) = if sam_first {
            (&mut sam, &mut jo)
        } else {
            (&mut jo, &mut sam)
        };
        let refused = looks_like(second.dev().take_calendar_reading(
            &reading(second_key, "Family", vec![dentist("ID-1")]),
            &opts(),
        ));
        assert_eq!(refused, made);
        assert_eq!(family_offer(second, second_key), made);
        second.dev().link_local_calendar(&made, second_key).unwrap();
        // The linked phone adds an event: written to its own copy, met by the sender by its link.
        save(
            second,
            if sam_first { jo_p() } else { sam_p() },
            Kind::Edit,
            vec![Write::set(
                "household",
                RowId::HOUSEHOLD,
                [("new_events_calendar", t(&made.to_text()))],
            )],
        );
        let added = second
            .dev()
            .add_event(
                Who::person(sam_p()),
                &new_event("Vet", "2026-12-15T09:00", "2026-12-15T10:00"),
                &opts(),
            )
            .unwrap();
        assert_eq!(
            added.write.as_ref().map(|w| w.calendar_key.as_str()),
            Some(second_key)
        );
        second.dev().event_written(&added.event, "ID-2").unwrap();
        let mut vet = ev("ID-2", "Vet", "2026-12-15T09:00", "2026-12-15T10:00");
        vet.link = Some(link_for(&added.event));
        let back = first
            .dev()
            .take_calendar_reading(
                &reading(first_key, "Family", vec![dentist("ID-1"), vet]),
                &opts(),
            )
            .unwrap();
        assert_eq!(back.events[1].by, MatchedBy::Link);
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        assert_eq!(ipad.dev().calendars().unwrap().len(), 1);
        assert_eq!(
            december(&mut ipad),
            [
                ("2026-12-09T09:00".to_owned(), Some("Dentist".to_owned())),
                ("2026-12-15T09:00".to_owned(), Some("Vet".to_owned()))
            ]
        );
        agree_and_rebuild(&mut [&mut sam, &mut jo, &mut ipad]);
    }
}

/// Item 2: a doubling that already happened (Jo said "a different one" by mistake), with what the family
/// attached to Jo's copies, is repaired by linking: matched by link, the calendar's own id, and title and
/// start; merged onto Sam's events with who it's for, its note and the to-do timed from it; Jo's calendar gone.
#[test]
fn linking_repairs_a_doubled_calendar() {
    for rough in [false, true] {
        let (mut sam, mut jo, mut ipad) = three(if rough { 104 } else { 103 });
        if rough {
            for d in [&mut sam, &mut jo, &mut ipad] {
                d.wire.set_interference(Interference::ROUGH);
            }
        }
        let eli = RowId::from_bytes([0xe1; 16]);
        save(
            &mut sam,
            sam_p(),
            Kind::Add,
            vec![Write::add_with_id(
                "entity",
                eli.clone(),
                [("type", t("person")), ("name", t("Eli"))],
            )],
        );
        let sams = sam
            .dev()
            .take_calendar_reading(
                &reading(
                    "EK-family",
                    "Family",
                    vec![
                        ev("S-1", "Dentist", "2026-12-09T09:00", "2026-12-09T10:00"),
                        ev(
                            "ICLOUD-2",
                            "Haircut",
                            "2026-12-11T15:00",
                            "2026-12-11T16:00",
                        ),
                    ],
                ),
                &opts(),
            )
            .unwrap();
        let family_cal = sams.calendar.clone().unwrap();
        let by = |sid: &str| {
            sams.events
                .iter()
                .find(|e| e.source_id == sid)
                .unwrap()
                .event
                .clone()
        };
        let (sam_dentist, sam_haircut) = (by("S-1"), by("ICLOUD-2"));
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        // Sam adds a recital to Family; it's written, and read back by its link.
        save(
            &mut sam,
            sam_p(),
            Kind::Edit,
            vec![Write::set(
                "household",
                RowId::HOUSEHOLD,
                [("new_events_calendar", t(&family_cal.to_text()))],
            )],
        );
        let added = sam
            .dev()
            .add_event(
                Who::person(sam_p()),
                &new_event("Recital", "2026-12-18T18:00", "2026-12-18T19:00"),
                &opts(),
            )
            .unwrap();
        sam.dev().event_written(&added.event, "S-3").unwrap();
        let mut recital = ev("S-3", "Recital", "2026-12-18T18:00", "2026-12-18T19:00");
        recital.link = Some(link_for(&added.event));
        let sams_family = vec![
            ev("S-1", "Dentist", "2026-12-09T09:00", "2026-12-09T10:00"),
            ev(
                "ICLOUD-2",
                "Haircut",
                "2026-12-11T15:00",
                "2026-12-11T16:00",
            ),
            recital.clone(),
        ];
        sam.dev()
            .take_calendar_reading(
                &reading("EK-family", "Family", sams_family.clone()),
                &opts(),
            )
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        // Jo's phone reads its copy as a new calendar: the dentist under its own id, the haircut under the id iCloud
        // shares, and the recital carrying its link.
        recital.source_id = "J-3".into();
        let mut mine = reading(
            "JO-family",
            "Family",
            vec![
                ev("J-1", "Dentist", "2026-12-09T09:00", "2026-12-09T10:00"),
                ev(
                    "ICLOUD-2",
                    "Haircut",
                    "2026-12-11T15:00",
                    "2026-12-11T16:00",
                ),
                recital,
            ],
        );
        mine.calendar.confirmed_new = true;
        let jos = jo.dev().take_calendar_reading(&mine, &opts()).unwrap();
        let doubled = jos.calendar.clone().unwrap();
        let jo_dentist = jos
            .events
            .iter()
            .find(|e| e.source_id == "J-1")
            .unwrap()
            .event
            .clone();
        let jo_haircut = jos
            .events
            .iter()
            .find(|e| e.source_id == "ICLOUD-2")
            .unwrap()
            .event
            .clone();
        // The family attaches things to Jo's copies.
        save(
            &mut jo,
            jo_p(),
            Kind::Add,
            vec![Write::add(
                "event_for",
                [
                    ("event", t(&jo_dentist.to_text())),
                    ("entity", t(&eli.to_text())),
                ],
            )],
        );
        save(
            &mut jo,
            jo_p(),
            Kind::Edit,
            vec![Write::set(
                "event",
                jo_haircut.clone(),
                [("note", t("ask for the short one"))],
            )],
        );
        let todo = save(
            &mut jo,
            jo_p(),
            Kind::Add,
            vec![Write::add(
                "todo",
                [
                    ("title", t("Find the insurance card")),
                    (
                        "timing",
                        homefellow_sim::timing(&[
                            ("before_event", t(&jo_dentist.to_text())),
                            ("days_before", Value::Number(1)),
                        ]),
                    ),
                ],
            )],
        )
        .ids[0]
            .clone();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        assert_eq!(
            december(&mut ipad).len(),
            5,
            "doubled: two dentists and two haircuts, one recital"
        );
        // Jo's phone offers its copy as the household's Family; Jo says it's the same.
        assert_eq!(family_offer(&mut jo, "JO-family"), family_cal);
        jo.dev()
            .link_local_calendar(&family_cal, "JO-family")
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        // The recital, the household's own event met by its link, stays one event; Sam's next reading puts it
        // back on Family.
        sam.dev()
            .take_calendar_reading(
                &reading("EK-family", "Family", sams_family.clone()),
                &opts(),
            )
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        let info = ipad.dev().calendars().unwrap();
        assert_eq!(
            info.iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
            std::slice::from_ref(&family_cal)
        );
        assert_eq!(
            december(&mut ipad),
            [
                ("2026-12-09T09:00".to_owned(), Some("Dentist".to_owned())),
                ("2026-12-11T15:00".to_owned(), Some("Haircut".to_owned())),
                ("2026-12-18T18:00".to_owned(), Some("Recital".to_owned())),
            ]
        );
        let store = ipad.dev().store();
        let fors = store.rows("event_for", false).unwrap();
        assert!(
            fors.iter()
                .any(|r| r.get("event") == &t(&sam_dentist.to_text())
                    && r.get("entity") == &t(&eli.to_text())),
            "for Eli kept"
        );
        assert_eq!(
            store
                .row("event", &sam_haircut)
                .unwrap()
                .unwrap()
                .get("note"),
            &t("ask for the short one")
        );
        assert_eq!(
            store
                .row("todo", &todo)
                .unwrap()
                .unwrap()
                .get("before_event"),
            &t(&sam_dentist.to_text())
        );
        assert_eq!(
            store
                .row("calendar", &doubled)
                .unwrap()
                .unwrap()
                .get("gone"),
            &Value::Bool(true)
        );
        agree_and_rebuild(&mut [&mut sam, &mut jo, &mut ipad]);
        // Jo's phone now reads nothing of its own for Family: its reading is refused as another device's.
        assert!(matches!(
            jo.dev()
                .take_calendar_reading(&reading("JO-family", "Family", vec![]), &opts()),
            Err(SyncError::Core(CoreError::CalendarSentByAnother { .. }))
        ));
    }
}

/// Item 1, the review's t3: an event added in Homefellow for December 14 and moved in Apple Calendar to the
/// 21st stays on the 21st when Jo takes over, before Jo reads, after a reading that covers it, and after one
/// that doesn't; with Sam's phone removed or not.
#[test]
fn a_take_over_keeps_every_event_on_its_latest_day() {
    for removed in [false, true] {
        let (mut sam, mut jo, mut ipad) = three(if removed { 106 } else { 105 });
        let soccer = || ev("S-1", "Soccer", "2026-12-12T09:00", "2026-12-12T10:00");
        let fam = sam
            .dev()
            .take_calendar_reading(&reading("EK-family", "Family", vec![soccer()]), &opts())
            .unwrap()
            .calendar
            .unwrap();
        save(
            &mut sam,
            sam_p(),
            Kind::Edit,
            vec![Write::set(
                "household",
                RowId::HOUSEHOLD,
                [("new_events_calendar", t(&fam.to_text()))],
            )],
        );
        let added = sam
            .dev()
            .add_event(
                Who::person(sam_p()),
                &new_event("Dentist", "2026-12-14T09:00", "2026-12-14T10:00"),
                &opts(),
            )
            .unwrap();
        sam.dev().event_written(&added.event, "S-2").unwrap();
        let mut moved = ev("S-2", "Dentist", "2026-12-21T09:00", "2026-12-21T10:00");
        moved.link = Some(link_for(&added.event));
        sam.dev()
            .take_calendar_reading(
                &reading("EK-family", "Family", vec![soccer(), moved.clone()]),
                &opts(),
            )
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        let want = vec![
            ("2026-12-12T09:00".to_owned(), Some("Soccer".to_owned())),
            ("2026-12-21T09:00".to_owned(), Some("Dentist".to_owned())),
        ];
        assert_eq!(december(&mut ipad), want);
        if removed {
            let sam_id = sam.dev().device_id().unwrap();
            retry(20, || jo.dev().remove_device(sam_id, Some(jo_p()))).unwrap();
            settle(&mut [&mut jo, &mut ipad]);
        }
        jo.dev()
            .take_over_calendar(Who::person(jo_p()), &fam, "JO-family", &opts())
            .unwrap();
        settle(&mut [&mut jo, &mut ipad]);
        assert_eq!(december(&mut ipad), want, "before Jo's phone reads");
        let a = ipad
            .dev()
            .agenda(
                Moment::parse("2026-12-01T00:00:00.000Z").unwrap(),
                Moment::parse("2027-01-01T00:00:00.000Z").unwrap(),
                &AgendaOptions::default(),
            )
            .unwrap();
        assert!(
            a.items
                .iter()
                .all(|i| i.calendar.as_ref().map(|c| c.id.clone()) == Some(fam.clone())),
            "still on Family"
        );
        // A reading that doesn't cover December: nothing moves.
        jo.dev()
            .take_calendar_reading(
                &reading_of(
                    "JO-family",
                    "Family",
                    "2027-01-01",
                    "2027-01-31",
                    "2027-02-01",
                    vec![],
                ),
                &opts(),
            )
            .unwrap();
        settle(&mut [&mut jo, &mut ipad]);
        assert_eq!(
            december(&mut ipad),
            want,
            "after a reading that doesn't cover it"
        );
        // One that does.
        let mut mine = moved.clone();
        mine.source_id = "J-2".into();
        let r = jo
            .dev()
            .take_calendar_reading(
                &reading(
                    "JO-family",
                    "Family",
                    vec![
                        ev("J-1", "Soccer", "2026-12-12T09:00", "2026-12-12T10:00"),
                        mine,
                    ],
                ),
                &opts(),
            )
            .unwrap();
        assert!(r.gone.is_empty());
        settle(&mut [&mut jo, &mut ipad]);
        assert_eq!(december(&mut ipad), want, "after a reading that covers it");
        agree_and_rebuild(&mut [&mut jo, &mut ipad]);
        if !removed {
            // Sam's phone hears it no longer sends Family, and stays one with the others.
            settle(&mut [&mut sam, &mut jo, &mut ipad]);
            assert_eq!(december(&mut sam), want);
            agree_and_rebuild(&mut [&mut sam, &mut jo, &mut ipad]);
        }
    }
}

/// Item 3, the review's t2: busy only and off survive the phone's key for a calendar changing; and a take-over
/// keeps a busy-only calendar busy only.
#[test]
fn busy_only_and_off_survive_a_new_key_and_a_take_over() {
    for mode in [ShownAs::BusyOnly, ShownAs::Off] {
        let (mut sam, mut jo, mut ipad) = three(107);
        jo.dev()
            .set_shown_as(Who::person(jo_p()), "K1", ShownAs::BusyOnly)
            .unwrap();
        let cal = jo
            .dev()
            .take_calendar_reading(
                &reading(
                    "K1",
                    "Work",
                    vec![ev("J-1", "Board", "2026-12-09T09:00", "2026-12-09T10:00")],
                ),
                &opts(),
            )
            .unwrap()
            .calendar
            .unwrap();
        jo.dev()
            .set_shown_as(Who::person(jo_p()), "K1", mode)
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        // After a full sync EventKit gives the calendar a new identifier; the app knows which calendar it is.
        let mut next = reading(
            "K2",
            "Work",
            vec![
                ev("J-1", "Board", "2026-12-09T09:00", "2026-12-09T10:00"),
                ev(
                    "J-2",
                    "Secret interview",
                    "2026-12-10T09:00",
                    "2026-12-10T10:00",
                ),
            ],
        );
        next.calendar.id = Some(cal.to_text());
        jo.dev().take_calendar_reading(&next, &opts()).unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        assert_eq!(jo.dev().store().shown_as("K2").unwrap(), mode);
        assert_eq!(sam.dev().calendars().unwrap()[0].shown_as, Some(mode));
        let leaked = |d: &mut SimDevice| {
            format!("{:?}", d.dev().store().rows("event", true).unwrap()).contains("Secret")
                || format!("{:?}", d.dev().store().rows("event", true).unwrap()).contains("Board")
        };
        assert!(!leaked(&mut sam), "{mode:?}: no title was sent");
        // Sam's phone takes over sending Work: it stays as it was shown.
        sam.dev()
            .take_over_calendar(Who::person(sam_p()), &cal, "EK-work", &opts())
            .unwrap();
        assert_eq!(sam.dev().store().shown_as("EK-work").unwrap(), mode);
        sam.dev()
            .take_calendar_reading(
                &reading(
                    "EK-work",
                    "Work",
                    vec![ev(
                        "S-9",
                        "Another secret",
                        "2026-12-11T09:00",
                        "2026-12-11T10:00",
                    )],
                ),
                &opts(),
            )
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        assert!(
            !format!("{:?}", ipad.dev().store().rows("event", true).unwrap()).contains("secret"),
            "{mode:?}"
        );
        assert_eq!(ipad.dev().calendars().unwrap()[0].shown_as, Some(mode));
        agree_and_rebuild(&mut [&mut sam, &mut jo, &mut ipad]);
    }
}

/// Item 8, the review's t4: Sam's phone removed, Jo's phone and the iPad take over at once while offline, each
/// reading a new event. Once they've heard each other, the one that lost withdraws what it added as sender, so
/// nothing shows twice; after the winner reads again, one of everything.
#[test]
fn two_take_overs_at_once_never_show_an_event_twice() {
    for rough in [false, true] {
        let (mut sam, mut jo, mut ipad) = three(if rough { 109 } else { 108 });
        let base = vec![
            ev("S-1", "Soccer", "2026-12-12T09:00", "2026-12-12T10:00"),
            ev("S-2", "Dentist", "2026-12-14T09:00", "2026-12-14T10:00"),
        ];
        let fam = sam
            .dev()
            .take_calendar_reading(&reading("EK-family", "Family", base), &opts())
            .unwrap()
            .calendar
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut ipad]);
        let sam_id = sam.dev().device_id().unwrap();
        retry(20, || jo.dev().remove_device(sam_id, Some(jo_p()))).unwrap();
        settle(&mut [&mut jo, &mut ipad]);
        if rough {
            jo.wire.set_interference(Interference::ROUGH);
            ipad.wire.set_interference(Interference::ROUGH);
        }
        jo.wire.set_offline(true);
        ipad.wire.set_offline(true);
        jo.dev()
            .take_over_calendar(Who::person(jo_p()), &fam, "JO-family", &opts())
            .unwrap();
        ipad.dev()
            .take_over_calendar(Who::person(sam_p()), &fam, "PAD-family", &opts())
            .unwrap();
        let mine = |p: &str| {
            vec![
                ev(
                    &format!("{p}-1"),
                    "Soccer",
                    "2026-12-12T09:00",
                    "2026-12-12T10:00",
                ),
                ev(
                    &format!("{p}-2"),
                    "Dentist",
                    "2026-12-14T09:00",
                    "2026-12-14T10:00",
                ),
                ev(
                    &format!("{p}-9"),
                    "Book club",
                    "2026-12-16T19:00",
                    "2026-12-16T20:00",
                ),
            ]
        };
        jo.dev()
            .take_calendar_reading(&reading("JO-family", "Family", mine("J")), &opts())
            .unwrap();
        ipad.dev()
            .take_calendar_reading(&reading("PAD-family", "Family", mine("P")), &opts())
            .unwrap();
        jo.wire.set_offline(false);
        ipad.wire.set_offline(false);
        settle(&mut [&mut jo, &mut ipad]);
        let titles = |d: &mut SimDevice| {
            december(d)
                .into_iter()
                .map(|(_, t)| t.unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            titles(&mut ipad),
            ["Soccer", "Dentist", "Book club"],
            "once each, as soon as they've heard each other"
        );
        agree_and_rebuild(&mut [&mut jo, &mut ipad]);
        // The winner reads again; the loser's reading is refused.
        let winner_is_jo = jo.dev().calendars().unwrap()[0].sent_here;
        let (winner, key, p) = if winner_is_jo {
            (&mut jo, "JO-family", "J")
        } else {
            (&mut ipad, "PAD-family", "P")
        };
        winner
            .dev()
            .take_calendar_reading(&reading(key, "Family", mine(p)), &opts())
            .unwrap();
        settle(&mut [&mut jo, &mut ipad]);
        assert_eq!(titles(&mut ipad), ["Soccer", "Dentist", "Book club"]);
        agree_and_rebuild(&mut [&mut jo, &mut ipad]);
    }
}

/// Items 8 and 10, the review's b1: the birthday rule is worked by `sync`; a phone that was away and opens
/// offline makes no birthday event of its own, so it never writes over the family's edit made meanwhile.
#[test]
fn the_birthday_rule_worked_by_sync_never_writes_over_the_family() {
    let mut sim = Sim::new(110, 2);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let mut jo = d.pop().unwrap();
    let mut sam = d.pop().unwrap();
    let eli = RowId::from_bytes([0xe1; 16]);
    save(
        &mut sam,
        sam_p(),
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                eli.clone(),
                [("type", t("person")), ("name", t("Eli"))],
            ),
            Write::add_with_id("person", eli.clone(), [("birthday", t("2018-05-09"))]),
        ],
    );
    settle(&mut [&mut sam, &mut jo]);
    let id = birthday_event(&eli);
    // Sync worked the rule: the event is there on both, without anyone asking.
    assert_eq!(
        jo.dev()
            .store()
            .row("event", &id)
            .unwrap()
            .unwrap()
            .get("title"),
        &t("Eli's birthday")
    );
    // Jo's phone goes away; the family renames the event on Sam's; Jo's opens offline and works the rule.
    jo.wire.set_offline(true);
    save(
        &mut sam,
        sam_p(),
        Kind::Edit,
        vec![Write::set(
            "event",
            id.clone(),
            [("title", t("Eli turns 9! Party at 2"))],
        )],
    );
    jo.dev().apply_birthday_rule().unwrap();
    jo.dev().sync().unwrap();
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        sam.dev()
            .store()
            .row("event", &id)
            .unwrap()
            .unwrap()
            .get("title"),
        &t("Eli turns 9! Party at 2")
    );
    // A birthday changed while offline still moves the event (it's one the rule made, as Jo's phone knows).
    jo.wire.set_offline(true);
    save(
        &mut jo,
        jo_p(),
        Kind::Edit,
        vec![Write::set(
            "person",
            eli.clone(),
            [("birthday", t("2018-05-10"))],
        )],
    );
    jo.dev().sync().unwrap();
    assert_eq!(
        jo.dev()
            .store()
            .row("event", &id)
            .unwrap()
            .unwrap()
            .get("starts"),
        &t("2018-05-10")
    );
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        sam.dev()
            .store()
            .row("event", &id)
            .unwrap()
            .unwrap()
            .get("title"),
        &t("Eli turns 9! Party at 2")
    );
    agree_and_rebuild(&mut [&mut sam, &mut jo]);
    // A device that never received the event, offline: makes none.
    let mut sim2 = Sim::new(111, 2);
    let (mut d, _) = family(&mut sim2, &[("jo", true)]);
    let mut jo2 = d.pop().unwrap();
    let mut sam2 = d.pop().unwrap();
    jo2.wire.set_offline(true);
    save(
        &mut jo2,
        jo_p(),
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                eli.clone(),
                [("type", t("person")), ("name", t("Eli"))],
            ),
            Write::add_with_id("person", eli.clone(), [("birthday", t("2018-05-09"))]),
        ],
    );
    jo2.dev().sync().unwrap();
    assert!(
        jo2.dev().store().row("event", &id).unwrap().is_none(),
        "not made while offline"
    );
    jo2.wire.set_offline(false);
    settle(&mut [&mut sam2, &mut jo2]);
    assert!(
        jo2.dev().store().row("event", &id).unwrap().is_some(),
        "made once it's online"
    );
    agree_and_rebuild(&mut [&mut sam2, &mut jo2]);
}
