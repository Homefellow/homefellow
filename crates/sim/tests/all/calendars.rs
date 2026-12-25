//! Calendars across real devices and the real mailbox: a phone that has a calendar it doesn't send writes an
//! event there and the sender meets it once; a phone takes over sending after the sender is removed; and
//! "shown as" is the sender's own. Two and three devices, each on a clean line and a rough one with restarts,
//! every store ending equal to the others and to a rebuild of its own record.

use homefellow_core::calendar::link_for;
use homefellow_core::{
    AgendaOptions, CalendarReading, LocalCalendar, MatchedBy, NewEvent, ReadCalendar, ReadEvent,
    ReadPart, SaveOptions, ShownAs, Who, Write,
};
use homefellow_protocol::{EventStart, EventTime, Kind, Moment, RowId};
use homefellow_sim::{retry, Interference, Sim, SimDevice};

use crate::common::*;

fn reading(key: &str, name: &str, events: Vec<ReadEvent>) -> CalendarReading {
    CalendarReading {
        calendar: ReadCalendar {
            key: key.into(),
            id: None,
            name: name.into(),
            colour: Some("#3A7BD5".into()),
            account: Some("iCloud".into()),
            confirmed_new: false,
        },
        from: "2026-12-01".into(),
        to: "2027-01-31".into(),
        from_at: "2026-12-01T00:00:00.000Z".into(),
        to_at: "2027-02-01T00:00:00.000Z".into(),
        part: None,
        permission: true,
        finished: true,
        events,
    }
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

fn dentist(time: &str) -> NewEvent {
    let t = EventTime {
        starts: Some(EventStart::parse(&format!("2026-12-17T{time}")).unwrap()),
        ends: Some(EventStart::parse("2026-12-17T11:00").unwrap()),
        all_day: Some(false),
        time_zone: Some("UTC".into()),
        repeats: None,
    };
    NewEvent {
        title: "Dentist".into(),
        time: t,
        place: Some("Dr. Lee".into()),
    }
}

/// An event as these tests compare it: title, start and status.
type Seen = (String, String, String);

/// Each device's events that are there and not gone, in order.
fn events(d: &mut SimDevice) -> Vec<Seen> {
    let mut v: Vec<_> = d
        .dev()
        .store()
        .rows("event", false)
        .unwrap()
        .iter()
        .map(|r| {
            let s = |c: &str| r.get(c).as_text().unwrap_or("").to_owned();
            (s("title"), s("starts"), s("status"))
        })
        .collect();
    v.sort();
    v
}

/// Every device equal to the others, and each to a rebuild of its own record.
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

fn rough_line(devices: &mut [&mut SimDevice], rough: bool) {
    if rough {
        for d in devices.iter_mut() {
            d.wire.set_interference(Interference::ROUGH);
        }
    }
}

fn restart(devices: &mut [&mut SimDevice], rough: bool) {
    if rough {
        for d in devices.iter_mut() {
            d.restart();
        }
    }
}

/// Item 4: Jo's phone has Family, which Sam's sends. Jo adds the dentist; it's written on Jo's phone; Sam's
/// phone reads it from its own copy; both end with one dentist.
fn linked(rough: bool) -> Vec<Seen> {
    let mut sim = Sim::new(if rough { 51 } else { 50 }, 2);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let mut jo = d.pop().unwrap();
    let mut sam = d.pop().unwrap();
    rough_line(&mut [&mut sam, &mut jo], rough);
    let family_cal = sam
        .dev()
        .take_calendar_reading(
            &reading("EK-family", "Family", vec![]),
            &SaveOptions::default(),
        )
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
            [("new_events_calendar", t(&family_cal.to_text()))],
        )],
    );
    settle(&mut [&mut sam, &mut jo]);
    restart(&mut [&mut sam, &mut jo], rough);

    let mine = [LocalCalendar {
        key: "JO-family".into(),
        name: "Family".into(),
        account: Some("iCloud".into()),
    }];
    let offer = jo.dev().likely_calendar_matches(&mine).unwrap();
    assert_eq!(offer.len(), 1);
    jo.dev()
        .link_local_calendar(&offer[0].calendar, &offer[0].key)
        .unwrap();
    let added = jo
        .dev()
        .add_event(
            Who::person(jo_p()),
            &dentist("10:00"),
            &SaveOptions::token("add-dentist"),
        )
        .unwrap();
    let write = added.write.clone().expect("written on Jo's phone");
    assert_eq!(write.calendar_key, "JO-family");
    restart(&mut [&mut sam, &mut jo], rough);
    // After a restart the app is handed the write again, finds nothing carrying the link, writes it.
    assert_eq!(jo.dev().calendar_writes().unwrap().len(), 1);
    jo.dev().event_written(&added.event, "JO-EK-1").unwrap();
    settle(&mut [&mut sam, &mut jo]);

    let mut there = ev(
        "EK-dentist-on-sams-phone",
        "Dentist",
        "2026-12-17T10:00",
        "2026-12-17T11:00",
    );
    there.link = Some(link_for(&added.event));
    there.place = Some("Dr. Lee".into());
    let met = sam
        .dev()
        .take_calendar_reading(
            &reading("EK-family", "Family", vec![there]),
            &SaveOptions::default(),
        )
        .unwrap();
    assert_eq!(
        (met.events[0].event.clone(), met.events[0].by),
        (added.event.clone(), MatchedBy::Link)
    );
    settle(&mut [&mut sam, &mut jo]);
    restart(&mut [&mut sam, &mut jo], rough);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&mut [&mut sam, &mut jo]);
    events(&mut jo)
}

#[test]
fn a_phone_that_doesnt_send_family_adds_an_event_and_both_end_with_one() {
    let clean = linked(false);
    assert_eq!(
        clean,
        [(
            "Dentist".to_owned(),
            "2026-12-17T10:00".to_owned(),
            "confirmed".to_owned()
        )]
    );
    assert_eq!(linked(true), clean);
}

fn sams_family() -> Vec<ReadEvent> {
    vec![
        ev(
            "EK-dentist",
            "Dentist",
            "2026-12-09T09:00",
            "2026-12-09T10:00",
        ),
        ev(
            "EK-haircut",
            "Haircut",
            "2026-12-11T15:00",
            "2026-12-11T15:30",
        ),
        ev("EK-trip", "Trip", "2027-01-20T08:00", "2027-01-23T18:00"),
    ]
}

/// Item 5: Sam's phone sends Family and is lost; Jo removes it and Jo's phone takes over, reading Family in
/// two parts. The iPad sees the same. Nothing is lost or doubled; only what Jo's finished reading lacks is gone.
fn take_over(rough: bool) -> Vec<Seen> {
    let mut sim = Sim::new(if rough { 61 } else { 60 }, 2);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("ipad", true)]);
    let mut ipad = d.pop().unwrap();
    let mut jo = d.pop().unwrap();
    let mut sam = d.pop().unwrap();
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
    let first = sam
        .dev()
        .take_calendar_reading(
            &reading("EK-family", "Family", sams_family()),
            &SaveOptions::default(),
        )
        .unwrap();
    let family_cal = first.calendar.clone().unwrap();
    let dentist_id = first.events[0].event.clone();
    save(
        &mut jo,
        jo_p(),
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", t(&dentist_id.to_text())),
                ("entity", t(&eli.to_text())),
            ],
        )],
    );
    settle(&mut [&mut sam, &mut jo, &mut ipad]);
    agree(&mut [&mut sam, &mut jo, &mut ipad]);

    // Sam's phone is lost: Jo removes it. The calendar's page offers Jo's phone the sending.
    rough_line(&mut [&mut jo, &mut ipad], rough);
    let sam_id = sam.dev().device_id().unwrap();
    retry(20, || jo.dev().remove_device(sam_id, Some(jo_p()))).unwrap();
    settle(&mut [&mut jo, &mut ipad]);
    let info = jo.dev().calendars().unwrap();
    assert!(info[0].sender_removed && !info[0].sent_here);
    restart(&mut [&mut jo, &mut ipad], rough);
    jo.dev()
        .take_over_calendar(
            Who::person(jo_p()),
            &family_cal,
            "JO-family",
            &SaveOptions::token("take-over"),
        )
        .unwrap();
    settle(&mut [&mut jo, &mut ipad]);
    assert_eq!(
        ipad.dev().calendars().unwrap()[0].sent_by.as_deref(),
        Some(jo.dev().device_id().unwrap().to_text().as_str())
    );

    // Jo's phone: the dentist by the same id, the trip with its own; the haircut was deleted; a new event.
    let mut trip = sams_family()[2].clone();
    trip.source_id = "JO-trip".into();
    let mut part1 = reading(
        "JO-family",
        "Family",
        vec![
            sams_family()[0].clone(),
            ev(
                "JO-book",
                "Book club",
                "2026-12-14T19:00",
                "2026-12-14T21:00",
            ),
        ],
    );
    part1.part = Some(ReadPart {
        pass: "jo-1".into(),
        last: false,
    });
    let r1 = jo
        .dev()
        .take_calendar_reading(&part1, &SaveOptions::default())
        .unwrap();
    assert!(r1.gone.is_empty());
    restart(&mut [&mut jo, &mut ipad], rough);
    let mut part2 = reading("JO-family", "Family", vec![trip]);
    part2.part = Some(ReadPart {
        pass: "jo-1".into(),
        last: true,
    });
    let r2 = jo
        .dev()
        .take_calendar_reading(&part2, &SaveOptions::default())
        .unwrap();
    assert_eq!(r2.events[0].by, MatchedBy::TitleAndStart);
    assert_eq!(r2.gone.len(), 1);
    settle(&mut [&mut jo, &mut ipad]);
    restart(&mut [&mut jo, &mut ipad], rough);
    settle(&mut [&mut jo, &mut ipad]);
    agree_and_rebuild(&mut [&mut jo, &mut ipad]);
    let fors = ipad.dev().store().rows("event_for", false).unwrap();
    assert_eq!(fors.len(), 1);
    assert_eq!(fors[0].get("event"), &t(&dentist_id.to_text()));
    events(&mut ipad)
}

#[test]
fn a_phone_takes_over_sending_after_the_sender_is_removed() {
    let clean = take_over(false);
    let want = |title: &str, starts: &str, status: &str| {
        (title.to_owned(), starts.to_owned(), status.to_owned())
    };
    assert_eq!(
        clean,
        [
            want("Book club", "2026-12-14T19:00", "confirmed"),
            want("Dentist", "2026-12-09T09:00", "confirmed"),
            want("Haircut", "2026-12-11T15:00", "gone_from_its_calendar"),
            want("Trip", "2027-01-20T08:00", "confirmed"),
        ]
    );
    assert_eq!(take_over(true), clean);
}

/// The agenda's titles on a device for December and January.
fn agenda_titles(d: &mut SimDevice) -> Vec<Option<String>> {
    let (from, to) = (
        Moment::parse("2026-12-01T00:00:00.000Z").unwrap(),
        Moment::parse("2027-02-01T00:00:00.000Z").unwrap(),
    );
    d.dev()
        .agenda(from, to, &AgendaOptions::default())
        .unwrap()
        .items
        .into_iter()
        .map(|i| i.title)
        .collect()
}

/// Item 6: Jo shows Work as busy only: the other two see times only, whatever they set in the shared row; Jo
/// turns it off and nothing more is sent or marked gone.
fn shown_as(rough: bool) -> (Vec<Option<String>>, Vec<Seen>) {
    let mut sim = Sim::new(if rough { 71 } else { 70 }, 2);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("ipad", true)]);
    let mut ipad = d.pop().unwrap();
    let mut jo = d.pop().unwrap();
    let mut sam = d.pop().unwrap();
    rough_line(&mut [&mut sam, &mut jo, &mut ipad], rough);
    jo.dev()
        .set_shown_as(Who::person(jo_p()), "JO-work", ShownAs::BusyOnly)
        .unwrap();
    let work = jo
        .dev()
        .take_calendar_reading(
            &reading(
                "JO-work",
                "Work",
                vec![ev(
                    "JO-board",
                    "Board meeting",
                    "2026-12-09T13:00",
                    "2026-12-09T14:00",
                )],
            ),
            &SaveOptions::default(),
        )
        .unwrap();
    let work_cal = work.calendar.clone().unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad]);
    restart(&mut [&mut sam, &mut jo, &mut ipad], rough);
    assert_eq!(agenda_titles(&mut sam), [None]);
    // Sam's phone doesn't send Work: setting its shown-as is the sender's alone, so it's refused, and nothing
    // about what's sent or shown changes.
    let r = sam.dev().store_mut().save(
        Who::person(sam_p()),
        Kind::Edit,
        vec![Write::set(
            "calendar",
            work_cal.clone(),
            [("shown_as", t("everything"))],
        )],
    );
    assert!(
        matches!(r, Err(homefellow_core::CoreError::NotYoursToSet { .. })),
        "{r:?}"
    );
    assert_eq!(agenda_titles(&mut sam), [None]);
    settle(&mut [&mut sam, &mut jo, &mut ipad]);
    let renamed = vec![
        ev(
            "JO-board",
            "Board meeting (budget)",
            "2026-12-09T13:30",
            "2026-12-09T14:30",
        ),
        ev(
            "JO-lunch",
            "Lunch with Ana",
            "2026-12-10T12:00",
            "2026-12-10T13:00",
        ),
    ];
    jo.dev()
        .take_calendar_reading(
            &reading("JO-work", "Work", renamed),
            &SaveOptions::default(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad]);
    assert_eq!(
        ipad.dev().calendars().unwrap()[0].shown_as,
        Some(ShownAs::BusyOnly)
    );
    // Off: the lunch deleted and a new event added on Jo's phone; neither is sent.
    jo.dev()
        .set_shown_as(Who::person(jo_p()), "JO-work", ShownAs::Off)
        .unwrap();
    let off = jo
        .dev()
        .take_calendar_reading(
            &reading(
                "JO-work",
                "Work",
                vec![ev(
                    "JO-new",
                    "Interview",
                    "2026-12-11T09:00",
                    "2026-12-11T10:00",
                )],
            ),
            &SaveOptions::default(),
        )
        .unwrap();
    assert!(!off.taken);
    settle(&mut [&mut sam, &mut jo, &mut ipad]);
    restart(&mut [&mut sam, &mut jo, &mut ipad], rough);
    settle(&mut [&mut sam, &mut jo, &mut ipad]);
    agree_and_rebuild(&mut [&mut sam, &mut jo, &mut ipad]);
    assert!(
        agenda_titles(&mut ipad).is_empty(),
        "off: not on the agenda"
    );
    (agenda_titles(&mut sam), events(&mut ipad))
}

#[test]
fn shown_as_is_the_sending_phones_own() {
    let clean = shown_as(false);
    let want = |starts: &str| (String::new(), starts.to_owned(), "confirmed".to_owned());
    assert_eq!(
        clean.1,
        [want("2026-12-09T13:30"), want("2026-12-10T12:00")]
    );
    assert_eq!(shown_as(true), clean);
}

#[test]
fn recovered_calendar_rechecks_the_sender_and_keeps_busy_only_after_restart() {
    let mut sim = Sim::new(73, 2);
    let (mut devices, _) = family(&mut sim, &[]);
    let mut sam = devices.pop().unwrap();
    let invite = sam.dev().invite(true).unwrap().to_text();
    let mut phone = sim.device("new");
    phone
        .dev()
        .join(&invite, "New phone", Some(sam_p()).into())
        .unwrap();
    sam.dev()
        .set_shown_as(Who::person(sam_p()), "Old", ShownAs::BusyOnly)
        .unwrap();
    sam.dev()
        .take_calendar_reading(&reading("Old", "Work", vec![]), &SaveOptions::default())
        .unwrap();
    rough_line(&mut [&mut sam, &mut phone], true);
    settle(&mut [&mut sam, &mut phone]);
    let local = [LocalCalendar {
        key: "New".into(),
        name: "Work".into(),
        account: Some("iCloud".into()),
    }];
    let matched = phone
        .dev()
        .likely_calendar_matches(&local)
        .unwrap()
        .remove(0);
    let sender = sam.dev().device_id().unwrap().to_text();
    assert_eq!(matched.restore_from.as_deref(), Some(sender.as_str()));
    let restore = |d: &mut SimDevice| {
        d.dev().store_mut().take_over_calendar_from(
            Who::person(sam_p()),
            &matched.calendar,
            &matched.key,
            matched.restore_from.as_deref(),
            &SaveOptions::token("resume-work"),
        )
    };
    phone
        .dev()
        .set_shown_as(Who::person(sam_p()), "New", ShownAs::Off)
        .unwrap();
    assert!(phone.dev().likely_calendar_matches(&local).unwrap()[0]
        .restore_from
        .is_none());
    assert!(matches!(
        restore(&mut phone),
        Err(homefellow_core::CoreError::Refused(
            homefellow_core::Refusal::RecordChanged
        ))
    ));
    phone
        .dev()
        .set_shown_as(Who::person(sam_p()), "New", ShownAs::Everything)
        .unwrap();
    let saved = restore(&mut phone).unwrap();
    phone.restart();
    let replay = restore(&mut phone).unwrap();
    assert!(replay.repeated);
    assert_eq!(saved.entry, replay.entry);
    assert_eq!(
        phone.dev().store().shown_as("New").unwrap(),
        ShownAs::BusyOnly
    );
    settle(&mut [&mut sam, &mut phone]);
    assert_eq!(
        sam.dev().calendars().unwrap()[0].shown_as,
        Some(ShownAs::BusyOnly)
    );
    agree_and_rebuild(&mut [&mut sam, &mut phone]);
}
