//! Which device sends a calendar: a device told which of its own calendars a household calendar is writes the
//! events it adds there; another device takes over sending; and what a calendar is shown as. Two devices
//! through the stand-in mailbox, each ending equal to the other and to its rebuild. (The same through the real
//! mailbox, three devices and a rough line, is in crates/sim.)

use homefellow_protocol::{Kind, Moment, RowId};

use super::calendar::{
    cal, ev, for_whom, full, get, reading, recital, recital_in_calendar, refused, take, titles,
    with_family, JO, SAM,
};
use super::harness::{eli, jo, sam, t, World};
use crate::agenda::AgendaOptions;
use crate::calendar::{MatchedBy, ReadEvent};
use crate::sending::{LocalCalendar, ShownAs, MAX_LOCAL_CALENDARS};
use crate::{CoreError, SaveOptions, Who, Write};

fn local(key: &str, name: &str, account: &str) -> LocalCalendar {
    LocalCalendar {
        key: key.into(),
        name: name.into(),
        account: Some(account.into()),
    }
}

fn device(w: &World, d: usize) -> String {
    w.devices[d].store.device_id().unwrap().to_text()
}

#[test]
fn jo_who_doesnt_send_family_adds_an_event_and_both_phones_end_with_one() {
    let (mut w, family) = with_family();
    // Jo's phone has Family too, and Work; it offers the likely match, and Jo confirms it.
    let mine = [
        local("JO-family", "Family", "iCloud"),
        local("JO-work", "Work", "Google"),
        local("JO-home", "Home", "iCloud"),
    ];
    let offered = w.devices[JO].store.likely_calendar_matches(&mine).unwrap();
    assert_eq!(offered.len(), 1);
    assert_eq!(
        (offered[0].calendar.clone(), offered[0].key.as_str()),
        (family.clone(), "JO-family")
    );
    // Not when two of Jo's calendars could be it.
    let twins = [
        local("JO-family", "Family", "iCloud"),
        local("JO-family-2", "Family ", "iCloud"),
    ];
    assert!(w.devices[JO]
        .store
        .likely_calendar_matches(&twins)
        .unwrap()
        .is_empty());
    // Not when the account differs.
    assert!(w.devices[JO]
        .store
        .likely_calendar_matches(&[local("JO-g", "Family", "Google")])
        .unwrap()
        .is_empty());
    w.store(JO)
        .link_local_calendar(&family, "JO-family")
        .unwrap();
    assert!(
        w.devices[JO]
            .store
            .likely_calendar_matches(&mine)
            .unwrap()
            .is_empty(),
        "already linked"
    );
    let info = w.devices[JO].store.calendars().unwrap();
    assert_eq!(
        (info[0].key.as_deref(), info[0].sent_here),
        (Some("JO-family"), false)
    );

    // Jo adds the recital: it's written to Jo's copy of Family, with its link.
    let added = w
        .store(JO)
        .add_event(Who::person(jo()), &recital(), &SaveOptions::default())
        .unwrap();
    let write = added.write.clone().expect("Jo's phone has Family");
    assert_eq!(
        (write.calendar.clone(), write.calendar_key.as_str()),
        (family.clone(), "JO-family")
    );
    assert_eq!(w.devices[JO].store.calendar_writes().unwrap().len(), 1);
    w.store(JO)
        .event_written(&added.event, "JO-EK-recital")
        .unwrap();
    assert!(w.devices[JO].store.calendar_writes().unwrap().is_empty());
    assert!(
        w.devices[JO]
            .store
            .rows("event_source", false)
            .unwrap()
            .is_empty(),
        "only the sender makes event_source rows"
    );
    w.sync();

    // iCloud carries it to Sam's phone, which reads Family and meets it by its link: one recital.
    let met = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-recital")],
        ),
    );
    assert_eq!(
        (met.events[0].event.clone(), met.events[0].by),
        (added.event.clone(), MatchedBy::Link)
    );
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
        assert_eq!(get(&w, d, &added.event, "calendar"), t(&family.to_text()));
    }
    w.assert_converged();
}

#[test]
fn sams_phone_reading_first_still_ends_with_one_event() {
    let (mut w, family) = with_family();
    w.store(JO)
        .link_local_calendar(&family, "JO-family")
        .unwrap();
    let added = w
        .store(JO)
        .add_event(Who::person(jo()), &recital(), &SaveOptions::default())
        .unwrap();
    w.store(JO)
        .event_written(&added.event, "JO-EK-recital")
        .unwrap();
    // Sam's phone reads it before Jo's entry has arrived: the link names an event it doesn't have yet.
    let met = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-recital")],
        ),
    );
    assert!(met.events[0].unknown_link);
    assert_eq!(met.events[0].event, added.event);
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
    }
    w.assert_converged();
}

#[test]
fn linking_refuses_what_it_must() {
    let (mut w, family) = with_family();
    let work = take(&mut w, JO, &full(cal("JO-work", "Work"), vec![]))
        .calendar
        .unwrap();
    w.sync();
    assert!(matches!(
        w.store(SAM).link_local_calendar(&family, "EK-other"),
        Err(CoreError::CalendarSentHere { .. })
    ));
    assert!(matches!(
        w.store(SAM).link_local_calendar(&RowId::random(), "EK-x"),
        Err(CoreError::UnknownCalendar { .. })
    ));
    assert!(matches!(
        w.store(SAM).link_local_calendar(&work, ""),
        Err(CoreError::BadLocalCalendar)
    ));
    assert!(matches!(
        w.store(SAM).link_local_calendar(&work, &"k".repeat(2000)),
        Err(CoreError::BadLocalCalendar)
    ));
    // Sam's Family is read from EK-family; that key can't also be Jo's Work.
    assert!(matches!(
        w.store(SAM).link_local_calendar(&work, "EK-family"),
        Err(CoreError::LocalCalendarTaken { .. })
    ));
    let many = vec![local("k", "n", "a"); MAX_LOCAL_CALENDARS + 1];
    assert!(matches!(
        w.devices[SAM].store.likely_calendar_matches(&many),
        Err(CoreError::BadLocalCalendar)
    ));
    // Linking again moves the link; unlinking forgets it, and an event added then stays Homefellow's own.
    w.store(SAM)
        .link_local_calendar(&work, "EK-work-1")
        .unwrap();
    w.store(SAM)
        .link_local_calendar(&work, "EK-work-2")
        .unwrap();
    assert_eq!(
        w.devices[SAM].store.calendar_key(&work).unwrap().as_deref(),
        Some("EK-work-2")
    );
    w.store(SAM).unlink_local_calendar(&work).unwrap();
    assert_eq!(w.devices[SAM].store.calendar_key(&work).unwrap(), None);
    assert!(matches!(
        w.store(SAM).unlink_local_calendar(&family),
        Err(CoreError::CalendarSentHere { .. })
    ));
    w.store(JO)
        .link_local_calendar(&family, "JO-family")
        .unwrap();
    w.store(JO).unlink_local_calendar(&family).unwrap();
    let added = w
        .store(JO)
        .add_event(Who::person(jo()), &recital(), &SaveOptions::default())
        .unwrap();
    assert!(added.write.is_none());
}

/// Family as Sam's phone sends it: the dentist (for Eli), soccer on Tuesdays, a haircut, and a January trip.
fn sams_family() -> Vec<ReadEvent> {
    let mut soccer = ev(
        "EK-soccer",
        "Soccer",
        "2026-12-01T17:00",
        "2026-12-01T18:00",
    );
    soccer.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    vec![
        ev(
            "EK-dentist",
            "Dentist",
            "2026-12-09T09:00",
            "2026-12-09T10:00",
        ),
        soccer,
        ev(
            "EK-haircut",
            "Haircut",
            "2026-12-11T15:00",
            "2026-12-11T15:30",
        ),
        ev("EK-trip", "Trip", "2027-01-20", "2027-01-23"),
    ]
}

#[test]
fn jo_takes_over_sending_family_and_nothing_is_lost_or_doubled() {
    let (mut w, family) = with_family();
    let first = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), sams_family()),
    );
    let id = |sid: &str| {
        first
            .events
            .iter()
            .find(|e| e.source_id == sid)
            .unwrap()
            .event
            .clone()
    };
    let (dentist, soccer, haircut_id, trip) = (
        id("EK-dentist"),
        id("EK-soccer"),
        id("EK-haircut"),
        id("EK-trip"),
    );
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    w.store(SAM)
        .event_written(&added.event, "EK-recital")
        .unwrap();
    w.sync();
    w.save(
        JO,
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", t(&dentist.to_text())),
                ("entity", t(&eli().to_text())),
            ],
        )],
    );
    w.sync();

    // The family says Jo's phone sends Family from now on.
    let saved = w
        .store(JO)
        .take_over_calendar(
            Who::person(jo()),
            &family,
            "JO-family",
            &SaveOptions::default(),
        )
        .unwrap();
    assert!(saved.entry.is_some());
    // Saying so again changes nothing.
    assert!(w
        .store(JO)
        .take_over_calendar(
            Who::person(jo()),
            &family,
            "JO-family",
            &SaveOptions::default()
        )
        .unwrap()
        .entry
        .is_none());
    w.sync();
    assert_eq!(
        get_calendar(&w, SAM, &family, "sent_by"),
        t(&device(&w, JO))
    );
    assert!(matches!(
        refused(
            &mut w,
            SAM,
            &full(cal("EK-family", "Family"), sams_family())
        ),
        CoreError::CalendarSentByAnother { .. }
    ));

    // Jo's phone reads Family in two parts. Its ids: the dentist has the same one as on Sam's phone; soccer
    // has its own; the recital carries its link; the haircut was deleted; a new event appeared.
    let mut jo_soccer = sams_family()[1].clone();
    jo_soccer.source_id = "JO-soccer".into();
    let mut recital_back = recital_in_calendar(&added.event, "JO-recital");
    recital_back.source_id = "JO-recital".into();
    let december = vec![
        sams_family()[0].clone(),
        jo_soccer,
        recital_back,
        ev(
            "JO-new",
            "Book club",
            "2026-12-14T19:00",
            "2026-12-14T21:00",
        ),
    ];
    let mut part1 = full(cal("JO-family", "Family"), december);
    part1.part = Some(crate::calendar::ReadPart {
        pass: "p".into(),
        last: false,
    });
    let r1 = take(&mut w, JO, &part1);
    assert!(r1.gone.is_empty(), "a first part marks nothing gone");
    let by: Vec<(String, MatchedBy)> = r1
        .events
        .iter()
        .map(|e| (e.source_id.clone(), e.by))
        .collect();
    assert_eq!(
        by,
        [
            ("EK-dentist".to_owned(), MatchedBy::Source),
            ("JO-soccer".to_owned(), MatchedBy::TitleAndStart),
            ("JO-recital".to_owned(), MatchedBy::Link),
            ("JO-new".to_owned(), MatchedBy::New),
        ]
    );
    assert_eq!(
        (r1.events[0].event.clone(), r1.events[1].event.clone()),
        (dentist.clone(), soccer.clone())
    );
    let mut part2 = full(cal("JO-family", "Family"), vec![sams_family()[3].clone()]);
    part2.part = Some(crate::calendar::ReadPart {
        pass: "p".into(),
        last: true,
    });
    let r2 = take(&mut w, JO, &part2);
    assert_eq!(r2.events[0].event, trip);
    assert_eq!(
        r2.gone,
        std::slice::from_ref(&haircut_id),
        "only what its own finished reading shows absent"
    );
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(
            titles(&w, d),
            [
                "Book club",
                "Dentist",
                "Haircut",
                "Piano recital",
                "Soccer",
                "Trip"
            ]
        );
        assert_eq!(
            get(&w, d, &haircut_id, "status"),
            t("gone_from_its_calendar")
        );
        assert_eq!(for_whom(&w, d, &dentist), [eli().to_text()]);
        for e in [&dentist, &soccer, &trip, &added.event] {
            assert_eq!(get(&w, d, e, "calendar"), t(&family.to_text()));
            assert_eq!(get(&w, d, e, "status"), t("confirmed"));
        }
    }
    w.assert_converged();
    // From now on Jo's phone reads it as any sender: the same reading changes nothing.
    let mut again = full(
        cal("JO-family", "Family"),
        [part1.events.clone(), part2.events.clone()].concat(),
    );
    again.part = None;
    assert!(take(&mut w, JO, &again).entries.is_empty());
}

#[test]
fn a_take_over_reading_that_didnt_cover_an_event_leaves_it() {
    let (mut w, family) = with_family();
    let first = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), sams_family()),
    );
    let trip = first
        .events
        .iter()
        .find(|e| e.source_id == "EK-trip")
        .unwrap()
        .event
        .clone();
    w.sync();
    w.store(JO)
        .take_over_calendar(
            Who::person(jo()),
            &family,
            "JO-family",
            &SaveOptions::default(),
        )
        .unwrap();
    // Jo's first reading covers only December: January's trip isn't judged.
    let r = take(
        &mut w,
        JO,
        &reading(
            cal("JO-family", "Family"),
            "2026-12-01",
            "2026-12-31",
            sams_family()[..3].to_vec(),
        ),
    );
    assert!(r.gone.is_empty());
    assert_eq!(get(&w, JO, &trip, "status"), t("confirmed"));
    // Meanwhile it still shows, as the earlier sender read it.
    assert_eq!(get(&w, JO, &trip, "title"), t("Trip"));
    // An unfinished reading changes nothing at all.
    let mut unfinished = full(cal("JO-family", "Family"), vec![]);
    unfinished.finished = false;
    assert!(!take(&mut w, JO, &unfinished).taken);
    // A later reading that covers January finds the trip by the earlier sender's record: one trip, not two.
    let later = take(&mut w, JO, &full(cal("JO-family", "Family"), sams_family()));
    assert_eq!(
        (later.events[3].event.clone(), later.events[3].by),
        (trip.clone(), MatchedBy::Source)
    );
    assert!(later.gone.is_empty());
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Dentist", "Haircut", "Soccer", "Trip"]);
        assert_eq!(get(&w, d, &trip, "calendar"), t(&family.to_text()));
    }
    w.assert_converged();
}

fn get_calendar(w: &World, d: usize, calendar: &RowId, column: &str) -> homefellow_protocol::Value {
    w.row(d, "calendar", calendar)
        .map(|r| r.get(column).clone())
        .unwrap_or(homefellow_protocol::Value::Null)
}

fn agenda_titles(w: &World, d: usize) -> Vec<Option<String>> {
    let from = Moment::parse("2026-12-01T00:00:00.000Z").unwrap();
    let to = Moment::parse("2027-01-01T00:00:00.000Z").unwrap();
    w.devices[d]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap()
        .items
        .into_iter()
        .map(|i| i.title)
        .collect()
}

#[test]
fn busy_only_sends_times_and_nothing_else_from_then_on() {
    let mut w = World::new(&[sam(), jo()]);
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add("household", [("name", t("The Riveras"))])],
    );
    w.sync();
    // Jo chooses busy only for Work before it's first read: no title or place is ever sent.
    assert_eq!(
        w.devices[JO].store.shown_as("JO-work").unwrap(),
        ShownAs::Everything
    );
    assert!(
        w.store(JO)
            .set_shown_as(Who::person(jo()), "JO-work", ShownAs::BusyOnly)
            .unwrap()
            .is_none(),
        "no calendar yet to report it on"
    );
    let mut board = ev(
        "JO-board",
        "Board meeting",
        "2026-12-09T13:00",
        "2026-12-09T14:00",
    );
    board.place = Some("Room 4".into());
    let work = take(
        &mut w,
        JO,
        &full(cal("JO-work", "Work"), vec![board.clone()]),
    );
    w.sync();
    let event = work.events[0].event.clone();
    assert_eq!(
        get(&w, SAM, &event, "title"),
        homefellow_protocol::Value::Null
    );
    assert_eq!(
        get(&w, SAM, &event, "place"),
        homefellow_protocol::Value::Null
    );
    assert_eq!(get(&w, SAM, &event, "starts"), t("2026-12-09T13:00"));
    assert_eq!(
        get_calendar(&w, SAM, &work.calendar.clone().unwrap(), "shown_as"),
        t("busy_only")
    );
    assert_eq!(agenda_titles(&w, SAM), [None]);

    // Sam's Family, sent with titles, then switched to busy only: the titles already sent stay in the record,
    // new ones aren't sent, and every screen shows it as busy.
    let family = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![ev(
                "EK-dentist",
                "Dentist",
                "2026-12-10T09:00",
                "2026-12-10T10:00",
            )],
        ),
    );
    let dentist = family.events[0].event.clone();
    let reported = w
        .store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::BusyOnly)
        .unwrap();
    assert!(reported.unwrap().entry.is_some());
    let mut renamed = ev(
        "EK-dentist",
        "Dentist (Eli)",
        "2026-12-11T09:00",
        "2026-12-11T10:00",
    );
    renamed.place = Some("Dr. Lee".into());
    take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![renamed.clone()]),
    );
    w.sync();
    assert_eq!(get(&w, JO, &dentist, "title"), t("Dentist"));
    assert_eq!(
        get(&w, JO, &dentist, "place"),
        homefellow_protocol::Value::Null
    );
    assert_eq!(get(&w, JO, &dentist, "starts"), t("2026-12-11T09:00"));
    assert_eq!(agenda_titles(&w, JO), [None, None]);

    // Jo's phone doesn't send Family: the shared column is the sender's to set, so Jo's change is refused, and
    // what's sent and shown doesn't change.
    let family_id = family.calendar.clone().unwrap();
    let r = w.store(JO).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "calendar",
            family_id.clone(),
            [("shown_as", t("everything"))],
        )],
    );
    assert!(
        matches!(r, Err(crate::CoreError::NotYoursToSet { .. })),
        "{r:?}"
    );
    w.sync();
    let mut again = renamed.clone();
    again.title = Some("Dentist (Eli and Nora)".into());
    take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![again]));
    w.sync();
    assert_eq!(get(&w, JO, &dentist, "title"), t("Dentist"));
    assert_eq!(get_calendar(&w, JO, &family_id, "shown_as"), t("busy_only"));
    w.assert_converged();
}

#[test]
fn off_sends_nothing_and_marks_nothing_gone() {
    let mut w = World::new(&[sam(), jo()]);
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add("household", [("name", t("The Riveras"))])],
    );
    let family = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![ev(
                "EK-dentist",
                "Dentist",
                "2026-12-10T09:00",
                "2026-12-10T10:00",
            )],
        ),
    );
    let dentist = family.events[0].event.clone();
    w.store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::Off)
        .unwrap();
    // The dentist deleted, a new event added: with Family off, neither is sent.
    let r = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![ev("EK-new", "New", "2026-12-12T09:00", "2026-12-12T10:00")],
        ),
    );
    assert!(!r.taken && r.entries.is_empty() && r.gone.is_empty());
    w.sync();
    assert_eq!(get(&w, JO, &dentist, "status"), t("confirmed"));
    assert_eq!(
        get_calendar(&w, JO, &family.calendar.clone().unwrap(), "shown_as"),
        t("off")
    );
    assert!(
        agenda_titles(&w, JO).is_empty(),
        "a calendar shown as off isn't on the agenda"
    );
    // Back on: the next reading sends what changed and marks the dentist gone.
    w.store(SAM)
        .set_shown_as(Who::person(sam()), "EK-family", ShownAs::Everything)
        .unwrap();
    let r = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![ev("EK-new", "New", "2026-12-12T09:00", "2026-12-12T10:00")],
        ),
    );
    assert_eq!(r.gone, [dentist]);
    w.sync();
    w.assert_converged();
}

/// From the review: a device taking a calendar back starts afresh, so what it read long ago can't mark gone an
/// event that has since moved out of the range it reads (the test fails if a take-over keeps `calendar_read`).
#[test]
fn taking_a_calendar_back_forgets_what_was_read_before() {
    let mut w = super::calendar::riveras();
    let first = take(
        &mut w,
        JO,
        &full(
            cal("JO-family", "Family"),
            vec![ev("ID-X", "Party", "2026-12-09T09:00", "2026-12-09T10:00")],
        ),
    );
    let (family, party) = (
        first.calendar.clone().unwrap(),
        first.events[0].event.clone(),
    );
    w.sync();
    w.store(SAM)
        .take_over_calendar(
            Who::person(sam()),
            &family,
            "EK-family",
            &SaveOptions::default(),
        )
        .unwrap();
    // On Sam's watch the party moves to February.
    take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-12-01",
            "2027-02-28",
            vec![ev("ID-X", "Party", "2027-02-20T09:00", "2027-02-20T10:00")],
        ),
    );
    w.sync();
    w.store(JO)
        .take_over_calendar(
            Who::person(jo()),
            &family,
            "JO-family",
            &SaveOptions::default(),
        )
        .unwrap();
    let r = take(&mut w, JO, &full(cal("JO-family", "Family"), vec![]));
    assert!(
        r.gone.is_empty(),
        "the party is in February now, outside what Jo's phone read"
    );
    w.sync();
    assert_eq!(get(&w, SAM, &party, "status"), t("confirmed"));
    assert_eq!(get(&w, SAM, &party, "starts"), t("2027-02-20T09:00"));
    w.assert_converged();
}

#[test]
fn unreadable_calendar_visibility_never_expands_sharing() {
    let (mut w, _) = with_family();
    // A new device calendar keeps the V1 default. An unknown stored
    // setting on an existing calendar must never take that default.
    let store = w.store(SAM);
    assert_eq!(store.shown_as("New").unwrap(), ShownAs::Everything);
    store
        .local_set("calendar.shown.EK-family", "unknown")
        .unwrap();
    assert_eq!(store.shown_as("EK-family").unwrap(), ShownAs::Off);

    let private = ev("new", "Dentist", "2026-12-09T13:00", "2026-12-09T14:00");
    let read = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![private]),
    );
    assert!(read.entries.is_empty());
    w.sync();
    assert!(titles(&w, JO).is_empty());
}

#[test]
fn replaying_calendar_sharing_does_not_undo_a_newer_choice() {
    let (mut w, family) = with_family();
    for key in ["EK-family", "not-yet-read"] {
        let store = w.store(SAM);
        let token = SaveOptions::token(&format!("shown-{key}"));
        let save = |store: &mut crate::Store| {
            store
                .set_shown_as_with(Who::person(sam()), key, ShownAs::Everything, &token)
                .unwrap()
        };
        let first = save(store);
        store
            .set_shown_as(Who::person(sam()), key, ShownAs::Off)
            .unwrap();
        let replay = save(store).unwrap();
        assert!(replay.repeated);
        assert_eq!(first.and_then(|saved| saved.entry), replay.entry);
        assert_eq!(store.shown_as(key).unwrap(), ShownAs::Off);
    }
    w.sync();
    assert_eq!(get_calendar(&w, JO, &family, "shown_as"), t("off"));
    w.assert_converged();
}
