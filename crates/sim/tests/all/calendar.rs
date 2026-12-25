//! One calendar event through real devices and the real mailbox: read on Sam's phone, it reaches Jo's once,
//! follows its moves, keeps who it's for, and an event added in Homefellow comes back as itself. Once on a clean
//! line and once on a rough one with restarts; both end the same.

use homefellow_core::calendar::link_for;
use homefellow_core::{
    CalendarReading, MatchedBy, NewEvent, ReadCalendar, ReadEvent, SaveOptions, Who, Write,
};
use homefellow_protocol::{EventStart, EventTime, Kind, RowId};
use homefellow_sim::{Interference, Sim, SimDevice};

use crate::common::*;

fn reading(key: &str, name: &str, events: Vec<ReadEvent>) -> CalendarReading {
    CalendarReading {
        calendar: ReadCalendar {
            key: key.into(),
            id: None,
            name: name.into(),
            colour: None,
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

fn ev(sid: &str, title: &str, starts: &str, ends: &str, link: Option<String>) -> ReadEvent {
    ReadEvent {
        source_id: sid.into(),
        link,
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

fn events(d: &mut SimDevice) -> Vec<(String, String, String)> {
    let mut v: Vec<_> = d
        .dev()
        .store()
        .rows("event", false)
        .unwrap()
        .iter()
        .map(|r| {
            (
                r.id.clone(),
                r.get("title").as_text().unwrap_or("").to_owned(),
                r.get("starts").as_text().unwrap_or("").to_owned(),
            )
        })
        .collect();
    v.sort();
    v
}

fn run(rough: bool) -> Vec<(String, String)> {
    let mut sim = Sim::new(if rough { 41 } else { 40 }, 2);
    let (mut devices, _) = family(&mut sim, &[("jo", true)]);
    let mut jo = devices.pop().unwrap();
    let mut sam = devices.pop().unwrap();
    if rough {
        sam.wire.set_interference(Interference::ROUGH);
        jo.wire.set_interference(Interference::ROUGH);
    }
    let restart = |sam: &mut SimDevice, jo: &mut SimDevice| {
        if rough {
            sam.restart();
            jo.restart();
        }
    };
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

    let dentist = |starts: &str, ends: &str| ev("EK-dentist", "Dentist", starts, ends, None);
    let taken = sam
        .dev()
        .take_calendar_reading(
            &reading(
                "EK-family",
                "Family",
                vec![dentist("2026-12-09T09:00", "2026-12-09T10:00")],
            ),
            &SaveOptions::default(),
        )
        .unwrap();
    let id = taken.events[0].event.clone();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        events(&mut jo),
        [(id.to_text(), "Dentist".into(), "2026-12-09T09:00".into())]
    );
    restart(&mut sam, &mut jo);

    save(
        &mut jo,
        jo_p(),
        Kind::Add,
        vec![Write::add(
            "event_for",
            [("event", t(&id.to_text())), ("entity", t(&eli.to_text()))],
        )],
    );
    settle(&mut [&mut sam, &mut jo]);
    sam.dev()
        .take_calendar_reading(
            &reading(
                "EK-family",
                "Family",
                vec![dentist("2026-12-10T09:00", "2026-12-10T10:00")],
            ),
            &SaveOptions::default(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        events(&mut jo),
        [(id.to_text(), "Dentist".into(), "2026-12-10T09:00".into())]
    );
    let fors = jo.dev().store().rows("event_for", false).unwrap();
    assert_eq!(fors.len(), 1);
    assert_eq!(fors[0].get("event"), &t(&id.to_text()));
    restart(&mut sam, &mut jo);

    // An event added in Homefellow on the calendar for new events, written, then read back by its link.
    save(
        &mut sam,
        sam_p(),
        Kind::Edit,
        vec![Write::set(
            "household",
            RowId::HOUSEHOLD,
            [(
                "new_events_calendar",
                t(&taken.calendar.clone().unwrap().to_text()),
            )],
        )],
    );
    let time = EventTime {
        starts: Some(EventStart::parse("2026-12-18T18:30").unwrap()),
        ends: Some(EventStart::parse("2026-12-18T19:30").unwrap()),
        all_day: Some(false),
        time_zone: Some("UTC".into()),
        repeats: None,
    };
    let added = sam
        .dev()
        .add_event(
            Who::person(sam_p()),
            &NewEvent {
                title: "Piano recital".into(),
                time,
                place: None,
            },
            &SaveOptions::default(),
        )
        .unwrap();
    let write = added.write.expect("Sam's phone sends Family");
    restart(&mut sam, &mut jo);
    assert_eq!(
        sam.dev().calendar_writes().unwrap().len(),
        1,
        "handed back after a restart"
    );
    sam.dev().event_written(&added.event, "EK-recital").unwrap();
    let back = sam
        .dev()
        .take_calendar_reading(
            &reading(
                "EK-family",
                "Family",
                vec![
                    dentist("2026-12-10T09:00", "2026-12-10T10:00"),
                    ev(
                        "EK-recital",
                        "Piano recital",
                        "2026-12-18T18:30",
                        "2026-12-18T19:30",
                        Some(write.link.clone()),
                    ),
                ],
            ),
            &SaveOptions::default(),
        )
        .unwrap();
    assert_eq!(
        (back.events[1].event.clone(), back.events[1].by),
        (added.event.clone(), MatchedBy::Link)
    );
    assert_eq!(write.link, link_for(&added.event));
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let mut out: Vec<(String, String)> = events(&mut jo)
        .into_iter()
        .map(|(_, title, starts)| (title, starts))
        .collect();
    out.sort();
    out
}

#[test]
fn a_calendar_event_reaches_the_other_phone_once_and_follows_it() {
    let clean = run(false);
    assert_eq!(
        clean,
        [
            ("Dentist".to_owned(), "2026-12-10T09:00".to_owned()),
            ("Piano recital".to_owned(), "2026-12-18T18:30".to_owned())
        ]
    );
    assert_eq!(run(true), clean);
}
