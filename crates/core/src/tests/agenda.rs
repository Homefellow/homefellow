//! The agenda against hand-made expectations: two calendars from two phones, one shown as busy only, a
//! repeating practice with a skipped and a moved week, an event for two people, an all-day trip that began
//! before the month, an event in another zone, a birthday of Homefellow's own, and what's left out.

use std::time::Instant;

use homefellow_protocol::{EventStart, EventTime, Kind, Moment, RowId};

use super::calendar::{cal, ev, ev_in, reading, take, JO, SAM};
use super::harness::{eli, jo, sam, t, World};
use crate::agenda::{AgendaOptions, MAX_AGENDA_DAYS};
use crate::calendar::{ReadEvent, ReadOccurrence};
use crate::{CoreError, Write};

fn nora() -> RowId {
    RowId::from_bytes([0x40; 16])
}

fn m(s: &str) -> Moment {
    Moment::parse(s).unwrap()
}

/// December 2026 in Chicago: from its first midnight to the next month's.
fn december() -> (Moment, Moment) {
    (m("2026-12-01T06:00:00.000Z"), m("2027-01-01T06:00:00.000Z"))
}

fn soccer() -> ReadEvent {
    let mut e = ev(
        "EK-soccer",
        "Soccer practice",
        "2026-12-01T17:00",
        "2026-12-01T18:00",
    );
    e.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    e.place = Some("Field 2".into());
    e.occurrences = vec![
        ReadOccurrence {
            original_start: "2026-12-22T17:00".into(),
            skipped: true,
            starts: None,
            ends: None,
            title: None,
            place: None,
            notes: Default::default(),
        },
        ReadOccurrence {
            original_start: "2026-12-29T17:00".into(),
            skipped: false,
            starts: Some("2026-12-30T17:00".into()),
            ends: Some("2026-12-30T18:00".into()),
            title: None,
            place: None,
            notes: Default::default(),
        },
    ];
    e
}

/// The Riveras in Chicago: Sam's phone sends Family, Jo's sends her Work calendar shown as busy only.
fn household() -> (World, RowId, RowId, RowId) {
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
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add_with_id(
            "entity",
            nora(),
            [("type", t("person")), ("name", t("Nora"))],
        )],
    );
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add_with_id(
            "entity",
            jo(),
            [("type", t("person")), ("name", t("Jo"))],
        )],
    );
    w.sync();
    let mut cancelled = ev(
        "EK-party",
        "Alex's party",
        "2026-12-12T14:00",
        "2026-12-12T16:00",
    );
    cancelled.cancelled = true;
    let family = take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-11-01",
            "2027-01-31",
            vec![
                ev(
                    "EK-dentist",
                    "Dentist",
                    "2026-12-09T09:00",
                    "2026-12-09T10:00",
                ),
                soccer(),
                ev("EK-trip", "Grandma's", "2026-11-28", "2026-12-03"),
                cancelled,
                ev_in(
                    "EK-tokyo",
                    "Call with Tokyo",
                    "2026-12-10T08:00",
                    "2026-12-10T09:00",
                    "Asia/Tokyo",
                ),
                ev(
                    "EK-later",
                    "Haircut",
                    "2027-01-05T10:00",
                    "2027-01-05T10:30",
                ),
            ],
        ),
    );
    let work = take(
        &mut w,
        JO,
        &reading(
            cal("EK-work", "Work"),
            "2026-11-01",
            "2027-01-31",
            vec![ev(
                "EK-board",
                "Board meeting",
                "2026-12-09T13:00",
                "2026-12-09T14:00",
            )],
        ),
    );
    let work_id = work.calendar.clone().unwrap();
    w.save(
        JO,
        Kind::Edit,
        vec![Write::set(
            "calendar",
            work_id.clone(),
            [("shown_as", t("busy_only")), ("whose", t(&jo().to_text()))],
        )],
    );
    let dentist = family
        .events
        .iter()
        .find(|e| e.source_id == "EK-dentist")
        .unwrap()
        .event
        .clone();
    w.sync();
    for who in [eli(), nora()] {
        w.save(
            JO,
            Kind::Add,
            vec![Write::add(
                "event_for",
                [
                    ("event", t(&dentist.to_text())),
                    ("entity", t(&who.to_text())),
                ],
            )],
        );
    }
    // Eli's birthday, Homefellow's own: all day, every year.
    let birthday = EventTime {
        starts: Some(EventStart::parse("2018-12-05").unwrap()),
        ends: Some(EventStart::parse("2018-12-06").unwrap()),
        all_day: Some(true),
        time_zone: None,
        repeats: Some("FREQ=YEARLY".into()),
    };
    w.save(
        JO,
        Kind::Add,
        vec![Write::add(
            "event",
            [
                ("title", t("Eli's birthday")),
                ("kind", t("birthday")),
                ("time", birthday.to_value()),
            ],
        )],
    );
    w.sync();
    (w, family.calendar.unwrap(), work_id, dentist)
}

#[test]
fn december_on_the_family_calendar_as_the_screens_get_it() {
    let (w, family, work, dentist) = household();
    let (from, to) = december();
    for d in [SAM, JO] {
        let a = w.devices[d]
            .store
            .agenda(from, to, &AgendaOptions::default())
            .unwrap();
        assert_eq!(
            (a.zone.as_str(), a.zone_known, a.cut_short),
            ("America/Chicago", true, false)
        );
        let got: Vec<(String, String, Option<String>, bool)> = a
            .items
            .iter()
            .map(|i| (i.starts.clone(), i.ends.clone(), i.title.clone(), i.all_day))
            .collect();
        let want = |s: &str, e: &str, title: Option<&str>, all_day: bool| {
            (
                s.to_owned(),
                e.to_owned(),
                title.map(str::to_owned),
                all_day,
            )
        };
        assert_eq!(
            got,
            vec![
                want("2026-11-28", "2026-12-03", Some("Grandma's"), true),
                want(
                    "2026-12-01T17:00",
                    "2026-12-01T18:00",
                    Some("Soccer practice"),
                    false
                ),
                want("2026-12-05", "2026-12-06", Some("Eli's birthday"), true),
                want(
                    "2026-12-08T17:00",
                    "2026-12-08T18:00",
                    Some("Soccer practice"),
                    false
                ),
                want(
                    "2026-12-09T09:00",
                    "2026-12-09T10:00",
                    Some("Dentist"),
                    false
                ),
                // Jo's work calendar is busy only: a time and nothing else.
                want("2026-12-09T13:00", "2026-12-09T14:00", None, false),
                // 8:00 in Tokyo on the 10th is 5:00 pm in Chicago on the 9th.
                want(
                    "2026-12-09T17:00",
                    "2026-12-09T18:00",
                    Some("Call with Tokyo"),
                    false
                ),
                want(
                    "2026-12-15T17:00",
                    "2026-12-15T18:00",
                    Some("Soccer practice"),
                    false
                ),
                // The 22nd is skipped; the 29th moved to the 30th.
                want(
                    "2026-12-30T17:00",
                    "2026-12-30T18:00",
                    Some("Soccer practice"),
                    false
                ),
            ],
            "device {d}"
        );
        let dentist_item = a.items.iter().find(|i| i.event == dentist).unwrap();
        assert_eq!(
            dentist_item
                .for_whom
                .iter()
                .map(|w| w.name.clone().unwrap())
                .collect::<Vec<_>>(),
            ["Nora", "Eli"],
            "in the order of their ids"
        );
        assert_eq!(dentist_item.starts_at, m("2026-12-09T15:00:00.000Z"));
        let family_cal = dentist_item.calendar.as_ref().unwrap();
        assert_eq!(
            (
                family_cal.id.clone(),
                family_cal.name.as_deref(),
                family_cal.colour.as_deref(),
                family_cal.busy_only
            ),
            (family.clone(), Some("Family"), Some("#3A7BD5"), false)
        );
        assert!(!dentist_item.repeats && dentist_item.occurrence.is_none());
        let board = &a.items[5];
        let work_cal = board.calendar.as_ref().unwrap();
        assert_eq!(
            (work_cal.id.clone(), work_cal.busy_only, board.place.clone()),
            (work.clone(), true, None)
        );
        assert_eq!(
            work_cal.whose.as_ref().and_then(|w| w.name.as_deref()),
            Some("Jo")
        );
        let soccer: Vec<_> = a
            .items
            .iter()
            .filter(|i| i.title.as_deref() == Some("Soccer practice"))
            .collect();
        assert!(soccer
            .iter()
            .all(|i| i.repeats && i.place.as_deref() == Some("Field 2")));
        assert_eq!(
            soccer
                .iter()
                .map(|i| i.occurrence.clone().unwrap())
                .collect::<Vec<_>>(),
            [
                "2026-12-01T17:00",
                "2026-12-08T17:00",
                "2026-12-15T17:00",
                "2026-12-29T17:00"
            ]
        );
        assert_eq!(
            soccer.iter().map(|i| i.moved).collect::<Vec<_>>(),
            [false, false, false, true]
        );
        let birthday = &a.items[2];
        assert!(birthday.calendar.is_none() && birthday.kind.as_deref() == Some("birthday"));
        assert_eq!(birthday.occurrence.as_deref(), Some("2026-12-05"));
        assert_eq!(
            (birthday.starts_at, birthday.ends_at),
            (m("2026-12-05T06:00:00.000Z"), m("2026-12-06T06:00:00.000Z"))
        );
    }
}

/// Who an item is for, by name, and whether its calendar's person is standing in.
fn people(i: &crate::AgendaItem) -> (Vec<&str>, bool) {
    (
        i.for_whom
            .iter()
            .filter_map(|w| w.name.as_deref())
            .collect(),
        i.for_whom_from_calendar,
    )
}

#[test]
fn an_event_with_nobody_said_is_its_calendars_persons() {
    let (mut w, family, work, dentist) = household();
    let (from, to) = december();
    let read = |w: &World, d: usize| {
        w.devices[d]
            .store
            .agenda(from, to, &AgendaOptions::default())
            .unwrap()
            .items
    };
    let titled = |items: &[crate::AgendaItem], title: &str| {
        items
            .iter()
            .find(|i| i.title.as_deref() == Some(title))
            .unwrap()
            .clone()
    };
    for d in [SAM, JO] {
        let items = read(&w, d);
        // Family is nobody's own: an event there with nobody said is the whole family's.
        assert_eq!(people(&titled(&items, "Call with Tokyo")), (vec![], false));
        // The people said on an event are who it's for, whatever its calendar.
        let dentist_item = items.iter().find(|i| i.event == dentist).unwrap();
        assert_eq!(people(dentist_item), (vec!["Nora", "Eli"], false));
        // Jo's Work calendar is Jo's, and busy only: its times are hers, with no title.
        let board = items
            .iter()
            .find(|i| i.calendar.as_ref().is_some_and(|c| c.id == work))
            .unwrap();
        assert_eq!(
            (people(board), board.title.as_deref()),
            ((vec!["Jo"], true), None)
        );
        // Homefellow's own events have no calendar to stand in.
        assert_eq!(people(&titled(&items, "Eli's birthday")), (vec![], false));
    }

    // Family is said to be Eli's: every event there with nobody said is his, on both phones.
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set(
            "calendar",
            family.clone(),
            [("whose", t(&eli().to_text()))],
        )],
    );
    w.sync();
    for d in [SAM, JO] {
        let items = read(&w, d);
        assert_eq!(
            people(&titled(&items, "Call with Tokyo")),
            (vec!["Eli"], true)
        );
        assert!(items
            .iter()
            .filter(|i| i.title.as_deref() == Some("Soccer practice"))
            .all(|i| people(i) == (vec!["Eli"], true)));
        // What was said on the event still wins, and isn't the calendar's doing.
        let dentist_item = items.iter().find(|i| i.event == dentist).unwrap();
        assert_eq!(people(dentist_item), (vec!["Nora", "Eli"], false));
        // The event's own page says the same as the agenda.
        let tokyo = titled(&items, "Call with Tokyo");
        let view = w.devices[d].store.event_view(&tokyo.event, None).unwrap();
        assert_eq!(people(&view.item), (vec!["Eli"], true));
        let view = w.devices[d].store.event_view(&dentist, None).unwrap();
        assert_eq!(people(&view.item), (vec!["Nora", "Eli"], false));
    }

    // Saying who one event is for takes it out of the calendar's hands; the rest stay Eli's.
    let tokyo = titled(&read(&w, SAM), "Call with Tokyo").event;
    w.save(
        JO,
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", t(&tokyo.to_text())),
                ("entity", t(&jo().to_text())),
            ],
        )],
    );
    w.sync();
    for d in [SAM, JO] {
        let items = read(&w, d);
        assert_eq!(
            people(&titled(&items, "Call with Tokyo")),
            (vec!["Jo"], false)
        );
        assert_eq!(people(&titled(&items, "Grandma's")), (vec!["Eli"], true));
    }

    // Family is shared again: nobody stands in.
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set(
            "calendar",
            family,
            [("whose", homefellow_protocol::Value::Null)],
        )],
    );
    w.sync();
    for d in [SAM, JO] {
        let items = read(&w, d);
        assert_eq!(people(&titled(&items, "Grandma's")), (vec![], false));
        assert_eq!(
            people(&titled(&items, "Call with Tokyo")),
            (vec!["Jo"], false)
        );
    }
}

#[test]
fn cancelled_and_gone_are_left_out_unless_asked_for() {
    let (mut w, _, _, dentist) = household();
    let (from, to) = december();
    let titles = |w: &World, opts: &AgendaOptions| -> Vec<Option<String>> {
        w.devices[SAM]
            .store
            .agenda(from, to, opts)
            .unwrap()
            .items
            .into_iter()
            .map(|i| i.title)
            .collect()
    };
    assert!(!titles(&w, &AgendaOptions::default()).contains(&Some("Alex's party".into())));
    assert!(titles(
        &w,
        &AgendaOptions {
            include_cancelled: true,
            include_gone: false
        }
    )
    .contains(&Some("Alex's party".into())));
    // The dentist deleted from the calendar: gone from it, left out.
    take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-12-01",
            "2026-12-31",
            vec![soccer()],
        ),
    );
    let left = titles(&w, &AgendaOptions::default());
    assert!(
        !left.contains(&Some("Dentist".into())) && left.contains(&Some("Soccer practice".into()))
    );
    let all = w.devices[SAM]
        .store
        .agenda(
            from,
            to,
            &AgendaOptions {
                include_cancelled: false,
                include_gone: true,
            },
        )
        .unwrap();
    let gone = all.items.iter().find(|i| i.event == dentist).unwrap();
    assert_eq!(gone.status.as_deref(), Some("gone_from_its_calendar"));
}

#[test]
fn a_calendar_shown_as_off_shows_nothing_and_ranges_are_bounded() {
    let (mut w, _, work, _) = household();
    let (from, to) = december();
    w.save(
        JO,
        Kind::Edit,
        vec![Write::set("calendar", work, [("shown_as", t("off"))])],
    );
    let a = w.devices[JO]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    assert!(a.items.iter().all(|i| i
        .calendar
        .as_ref()
        .is_none_or(|c| c.name.as_deref() != Some("Work"))));
    let s = &w.devices[SAM].store;
    assert!(matches!(
        s.agenda(to, from, &AgendaOptions::default()),
        Err(CoreError::BadAgendaRange)
    ));
    assert!(matches!(
        s.agenda(from, from, &AgendaOptions::default()),
        Err(CoreError::BadAgendaRange)
    ));
    let far = Moment::from_millis(from.as_millis() + (MAX_AGENDA_DAYS + 1) * 86_400_000).unwrap();
    assert!(matches!(
        s.agenda(from, far, &AgendaOptions::default()),
        Err(CoreError::BadAgendaRange)
    ));
    // A range of centuries is refused, never worked through.
    assert!(matches!(
        s.agenda(
            m("0001-01-01T00:00:00.000Z"),
            m("9999-01-01T00:00:00.000Z"),
            &AgendaOptions::default()
        ),
        Err(CoreError::BadAgendaRange)
    ));
}

#[test]
fn a_pattern_not_understood_shows_once_with_why_and_an_unknown_zone_is_read_in_the_households() {
    let mut w = World::new(&[sam()]);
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
    let mut odd = ev("EK-odd", "Swim", "2026-12-02T07:00", "2026-12-02T08:00");
    odd.repeats = Some("FREQ=YEARLY;BYWEEKNO=49;BYDAY=WE".into());
    let mut mars = ev("EK-mars", "Rover", "2026-12-03T07:00", "2026-12-03T08:00");
    mars.time_zone = Some("Mars/Olympus_Mons".into());
    take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-12-01",
            "2026-12-31",
            vec![odd, mars],
        ),
    );
    let (from, to) = december();
    let a = w.devices[SAM]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    assert_eq!(a.items.len(), 2);
    assert_eq!(a.items[0].title.as_deref(), Some("Swim"));
    assert!(a.items[0].repeats);
    assert!(matches!(
        a.items[0].repeat_problem,
        Some(crate::repeats::RepeatProblem::PatternNotUnderstood { .. })
    ));
    assert_eq!(
        (
            a.items[1].starts.as_str(),
            a.items[1].zone_not_known.as_deref()
        ),
        ("2026-12-03T07:00", Some("Mars/Olympus_Mons"))
    );
}

/// A month with three thousand events, among twenty-three thousand over three years and three hundred
/// repeating ones, each with someone it's for. The rows are put straight into the tables (what the door makes
/// them is tested above) so this measures the agenda alone. Prints what it measured; the bound is loose so a
/// busy machine doesn't fail it.
#[test]
fn a_busy_month_is_fast() {
    let mut w = World::new(&[sam()]);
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
    let conn = &mut w.store(SAM).conn;
    let tx = conn.transaction().unwrap();
    let day = |n: i64| {
        Moment::from_millis(m("2026-01-01T12:00:00.000Z").as_millis() + n * 86_400_000)
            .unwrap()
            .to_text()[..10]
            .to_owned()
    };
    let mut n = 0u64;
    for (first, count, spread) in [
        (334i64, 3000u64, 31i64),
        (0, 10_000, 334),
        (365, 10_000, 730),
    ] {
        for i in 0..count {
            n += 1;
            let d = day(first + (i as i64 * 7919) % spread);
            let hour = 6 + i % 14;
            let repeats = (first == 0 && i < 300).then(|| {
                [
                    "FREQ=WEEKLY",
                    "FREQ=DAILY;INTERVAL=3",
                    "FREQ=MONTHLY;BYDAY=2TU",
                    "FREQ=YEARLY",
                ][(i % 4) as usize]
            });
            let id = RowId::random().to_text();
            tx.execute(
                r#"INSERT INTO "event" ("id", "title", "starts", "ends", "all_day", "time_zone", "repeats", "status", "gone") VALUES (?1, ?2, ?3, ?4, 0, 'America/Chicago', ?5, 'confirmed', 0)"#,
                rusqlite::params![id, format!("Event {n}"), format!("{d}T{hour:02}:00"), format!("{d}T{hour:02}:45"), repeats],
            )
            .unwrap();
            tx.execute(r#"INSERT INTO "event_for" ("id", "event", "entity", "gone") VALUES (?1, ?2, ?3, 0)"#, rusqlite::params![RowId::random().to_text(), id, eli().to_text()]).unwrap();
        }
    }
    tx.commit().unwrap();
    let (from, to) = december();
    let started = Instant::now();
    let a = w.devices[SAM]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    let took = started.elapsed();
    eprintln!(
        "agenda: {} items for December among {n} events in {took:?}",
        a.items.len()
    );
    assert!(a.items.len() >= 3000 && a.items.iter().all(|i| i.for_whom.len() == 1));
    assert!(took.as_millis() < 3000, "{took:?}");
}

/// Hundreds of events whose patterns each take all the work one event may (a count that runs from the year
/// 100): the agenda shares one bound across them, so it stays quick, and each past the bound is shown at its
/// first occurrence with why.
#[test]
fn many_costly_patterns_together_are_bounded() {
    let mut w = World::new(&[sam()]);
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
    let conn = &mut w.store(SAM).conn;
    let tx = conn.transaction().unwrap();
    for i in 0..300 {
        tx.execute(
            r#"INSERT INTO "event" ("id", "title", "starts", "ends", "all_day", "time_zone", "repeats", "status", "gone") VALUES (?1, ?2, '0100-01-01T09:00', '0100-01-01T10:00', 0, 'America/Chicago', 'FREQ=DAILY;COUNT=4000000000', 'confirmed', 0)"#,
            rusqlite::params![RowId::random().to_text(), format!("Hostile {i}")],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    let (from, to) = december();
    let started = Instant::now();
    let a = w.devices[SAM]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    let took = started.elapsed();
    eprintln!("agenda over 300 costly patterns: {took:?}");
    // Their first occurrences are in the year 100, so nothing is in December, and it took little time.
    assert!(a.items.is_empty());
    assert!(took.as_millis() < 5000, "{took:?}");
}

/// Events put straight into the table (what the door makes them is tested above): `n` of them repeating by
/// `pattern` from December 10, 2019.
fn many(w: &mut World, n: usize, pattern: &str) {
    let conn = &mut w.store(SAM).conn;
    let tx = conn.transaction().unwrap();
    for i in 0..n {
        tx.execute(
            r#"INSERT INTO "event" ("id", "title", "starts", "ends", "all_day", "time_zone", "repeats", "status", "gone") VALUES (?1, ?2, '2019-12-10T08:00', '2019-12-10T09:00', 0, 'America/Chicago', ?3, 'confirmed', 0)"#,
            rusqlite::params![RowId::random().to_text(), format!("{pattern} {i}"), pattern],
        )
        .unwrap();
    }
    tx.commit().unwrap();
}

/// From the review (its a4): three thousand yearly events, every one on the agenda for its month and its year;
/// and where the work does run out, the agenda says so and which events, never dropping them in silence.
#[test]
fn thousands_of_yearly_events_are_all_there_and_running_out_is_said() {
    let mut w = World::new(&[sam()]);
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
    many(&mut w, 3000, "FREQ=YEARLY");
    let (from, to) = december();
    let a = w.devices[SAM]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    assert_eq!((a.items.len(), a.cut_short), (3000, false));
    let year = w.devices[SAM]
        .store
        .agenda(m("2026-01-01T06:00:00.000Z"), to, &AgendaOptions::default())
        .unwrap();
    assert_eq!((year.items.len(), year.cut_short), (3000, false));
    // Weekly with a count, since 2019: every occurrence has to be counted from the first, which runs out.
    many(&mut w, 1500, "FREQ=WEEKLY;COUNT=600");
    let a = w.devices[SAM]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    assert!(a.cut_short);
    assert_eq!(a.cut_short_because, [crate::agenda::CutShort::TooMuchWork]);
    let counted = a
        .items
        .iter()
        .filter(|i| {
            i.title
                .as_deref()
                .is_some_and(|t| t.starts_with("FREQ=WEEKLY"))
        })
        .map(|i| i.event.clone())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        counted.len() + a.not_worked_out.len(),
        1500,
        "each weekly event is either worked out or named"
    );
}

#[test]
fn a_week_starts_on_the_households_day() {
    let mut w = World::new(&[sam()]);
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
    let day = homefellow_protocol::FullDate::parse("2026-12-09").unwrap(); // a Wednesday
    assert_eq!(
        w.devices[SAM].store.week_around(day).unwrap(),
        (m("2026-12-07T06:00:00.000Z"), m("2026-12-14T06:00:00.000Z"))
    );
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set(
            "household",
            RowId::HOUSEHOLD,
            [("week_starts", t("sunday"))],
        )],
    );
    assert_eq!(
        w.devices[SAM].store.week_around(day).unwrap(),
        (m("2026-12-06T06:00:00.000Z"), m("2026-12-13T06:00:00.000Z"))
    );
    let (from, to) = december();
    assert_eq!(
        w.devices[SAM]
            .store
            .agenda(from, to, &AgendaOptions::default())
            .unwrap()
            .week_starts,
        crate::due::WeekStarts::Sunday
    );
}
