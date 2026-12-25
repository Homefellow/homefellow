//! A child's device does what a grown-up's does (adds, changes, ticks, removes, undoes, reads its own calendars)
//! and everyone takes it; it still can't manage who belongs: invite, remove a device, set or see the recovery code,
//! or become a grown-up. Through real devices and the real mailbox, every store equal to the others and to a
//! rebuild of its own record.

use homefellow_core::events::EventFamily;
use homefellow_core::home::{EntityChange, KindFields, NewEntity, PersonFields, VehicleFields};
use homefellow_core::todos::{NewTodo, Timing};
use homefellow_core::{
    CalendarReading, CoreError, Field, NewEvent, Person, ReadCalendar, ReadEvent, Refusal,
    SaveOptions, ShownAs, SyncError, Who,
};
use homefellow_protocol::{EventStart, EventTime, FullDate, Length, RowId};
use homefellow_sim::Sim;

use crate::common::*;

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn day(s: &str) -> FullDate {
    FullDate::parse(s).unwrap()
}

fn kids_calendar() -> CalendarReading {
    let e = ReadEvent {
        source_id: "EK-swim".into(),
        link: None,
        title: Some("Swim meet".into()),
        starts: "2026-12-12T09:00".into(),
        ends: "2026-12-12T11:00".into(),
        starts_at: "2026-12-12T09:00:00.000Z".into(),
        ends_at: "2026-12-12T11:00:00.000Z".into(),
        all_day: false,
        time_zone: Some("UTC".into()),
        repeats: None,
        place: Some("Pool".into()),
        cancelled: false,
        changed_at: None,
        occurrences: Vec::new(),
        occurrence_starts: None,
        notes: Field::Set("Bring goggles.".into()),
    };
    CalendarReading {
        calendar: ReadCalendar {
            key: "EK-eli".into(),
            id: None,
            name: "Eli's".into(),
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
        events: vec![e],
    }
}

#[test]
fn a_childs_device_writes_like_any_other_and_everyone_takes_it() {
    let mut sim = Sim::new(31, 50);
    let (mut devices, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut devices[..] else {
        unreachable!()
    };
    // Eli is a child in the household, and his device says it's his.
    let eli_p = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Eli".into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    role: Field::Set("child".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [sam, jo, eli]);
    eli.dev()
        .set_device_person(Person::Existing(eli_p.clone()), false, "iPad", &none())
        .unwrap();
    assert!(matches!(
        eli.status(),
        homefellow_core::Status::Member {
            adult: Some(false),
            ..
        }
    ));

    // Every kind of change, from the child's device.
    let s = eli.dev().store_mut();
    let bike = s
        .add_entity(
            &eli_p,
            &NewEntity {
                name: "Eli's bike".into(),
                picture: None,
                fields: KindFields::Vehicle(VehicleFields {
                    kind: Field::Set("bicycle".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    s.change_entity(
        &eli_p,
        &bike,
        &EntityChange {
            name: Field::Set("The red bike".into()),
            ..Default::default()
        },
        &none(),
    )
    .unwrap();
    s.add_note(&eli_p, &bike, day("2026-12-01"), "New chain", &none())
        .unwrap();
    let pump = s
        .add_todo(
            &eli_p,
            &NewTodo {
                title: "Pump the tyres".into(),
                // A repeating to-do needs a first day or a last time (the core refuses one with neither).
                timing: Timing::Repeats {
                    every: Length::parse("P2W").unwrap(),
                    first_due: Some(day("2026-12-02")),
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    s.tick(&eli_p, &pump, day("2026-12-02"), None, &none())
        .unwrap();
    s.skip(&eli_p, &pump, day("2026-12-16"), &none()).unwrap();
    let mistake = s
        .add_todo(
            &eli_p,
            &NewTodo {
                title: "Typo".into(),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    s.remove_todo(&eli_p, &mistake.id, &none()).unwrap();
    let undone = s
        .add_todo(
            &eli_p,
            &NewTodo {
                title: "Never mind".into(),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    s.undo(undone.entry.unwrap(), eli_p.clone()).unwrap();
    let time = EventTime {
        starts: Some(EventStart::parse("2026-12-20T15:00").unwrap()),
        ends: Some(EventStart::parse("2026-12-20T17:00").unwrap()),
        all_day: Some(false),
        time_zone: Some("UTC".into()),
        repeats: None,
    };
    let party = s
        .add_event_with(
            Who::person(eli_p.clone()),
            &NewEvent {
                title: "Max's party".into(),
                time,
                place: None,
            },
            &EventFamily {
                for_whom: vec![eli_p.clone()],
                kind: Some("birthday_party".into()),
                note: None,
            },
            &none(),
        )
        .unwrap()
        .event;
    s.set_event_note(&eli_p, &party, Some("Bring a present"), &none())
        .unwrap();
    // Its own calendar, read and sent.
    eli.dev()
        .set_shown_as(Who::person(eli_p.clone()), "EK-eli", ShownAs::Everything)
        .unwrap();
    let taken = eli
        .dev()
        .take_calendar_reading(&kids_calendar(), &none())
        .unwrap();
    let swim = taken.events[0].event.clone();
    let calendar = taken.calendar.unwrap();
    // The child can choose a calendar and answer Household questions.
    // A settings edit mixed with an answer cannot partially apply.
    let store = eli.dev().store_mut();
    let settings = homefellow_core::HouseholdChange {
        name: Field::Set("Changed name".into()),
        animals_list: Field::Set("none".into()),
        ..Default::default()
    };
    assert!(matches!(
        store.set_household(&eli_p, &settings, &none()),
        Err(CoreError::Refused(Refusal::ChildsDevice))
    ));
    store
        .set_household(
            &eli_p,
            &homefellow_core::HouseholdChange {
                vehicles_list: Field::Set("complete".into()),
                new_events_calendar: Field::Set(calendar.clone()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();

    settle(&mut [sam, jo, eli]);
    agree(&mut [sam, jo, eli]);
    // Everyone took it.
    for d in [&mut *sam, &mut *jo] {
        let st = d.dev().store();
        let household = st.household().unwrap().unwrap();
        assert_eq!(household.animals_list, "unknown");
        assert_eq!(household.vehicles_list, "complete");
        assert_eq!(household.new_events_calendar.as_ref(), Some(&calendar));
        assert_eq!(
            row(st, "entity", &bike)
                .and_then(|r| r.get("name").as_text().map(str::to_owned))
                .as_deref(),
            Some("The red bike")
        );
        assert!(row(st, "todo", &pump).is_some());
        assert!(row(st, "todo", &mistake.id)
            .is_some_and(|r| r.get("gone") == &homefellow_protocol::Value::Bool(true)));
        assert!(
            row(st, "todo", &undone.id).is_none(),
            "the child's undo counts"
        );
        assert_eq!(
            row(st, "event", &party)
                .and_then(|r| r.get("note").as_text().map(str::to_owned))
                .as_deref(),
            Some("Bring a present")
        );
        let v = st.event_view(&swim, None).unwrap();
        assert_eq!(
            (v.item.title.as_deref(), v.item.calendar_notes.as_deref()),
            (Some("Swim meet"), Some("Bring goggles."))
        );
        let due = st.due_on(day("2026-12-16"), &st.calendar_events()).unwrap();
        assert_eq!(due[&pump].last_done, Some(day("2026-12-02")));
    }
    for d in [sam, jo, eli] {
        let path = sim
            .dir()
            .join(format!("rebuild-{}-{}.sqlite", d.name, RowId::random()));
        assert!(
            d.dev().store().rebuild(&path).unwrap().snapshot().unwrap() == d.snapshot(),
            "{} differs from its rebuild",
            d.name
        );
    }
}

#[test]
fn a_childs_device_still_cant_manage_who_belongs() {
    let mut sim = Sim::new(32, 50);
    let (mut devices, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let jo_device = devices[1].dev().device_id().unwrap();
    let jo_p = devices[0]
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Jo".into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    role: Field::Set("adult".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    {
        let [sam, jo, eli] = &mut devices[..] else {
            unreachable!()
        };
        settle(&mut [sam, jo, eli]);
    }
    let eli = &mut devices[2];
    assert!(matches!(eli.dev().invite(true), Err(SyncError::NotAdult)));
    assert!(matches!(eli.dev().invite(false), Err(SyncError::NotAdult)));
    assert!(matches!(
        eli.dev().remove_device(jo_device, None),
        Err(SyncError::NotAdult)
    ));
    assert!(matches!(eli.dev().set_recovery(), Err(SyncError::NotAdult)));
    assert!(
        eli.dev().recovery_words().unwrap().is_none(),
        "it never holds the words"
    );
    // Nor can it say it's a grown-up's.
    let r = eli
        .dev()
        .set_device_person(Person::Existing(jo_p), false, "iPad", &none());
    assert!(
        matches!(
            r,
            Err(SyncError::Core(CoreError::Refused(Refusal::NotA {
                wanted: "child",
                ..
            })))
        ),
        "{r:?}"
    );
    // Jo is still a member.
    assert!(devices[0]
        .dev()
        .members()
        .unwrap()
        .unwrap()
        .get(&jo_device)
        .is_some_and(|m| m.removed_at.is_none()));
}

/// From the review of K4 (p7): set_recovery makes its words only once the device is confirmed a current
/// grown-up's; a child's, a removed one's, or one that can't reach the mailbox leaves nothing behind.
#[test]
fn set_recovery_makes_no_words_on_a_device_that_cant_set_them() {
    use homefellow_core::{KeyItem, KeyStore};
    use homefellow_protocol::mailbox::{CollectAfter, Request};
    let mut sim = Sim::new(33, 50);
    let (mut devices, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let nothing_left = |d: &mut homefellow_sim::SimDevice| {
        assert!(
            d.keys.get(KeyItem::RecoveryWords).unwrap().is_none(),
            "{}: words left in secure storage",
            d.name
        );
        assert!(!d.dev().recovery_waiting().unwrap(), "{}", d.name);
    };
    // A child's.
    assert!(matches!(
        devices[2].dev().set_recovery(),
        Err(SyncError::NotAdult)
    ));
    nothing_left(&mut devices[2]);
    // A removed grown-up's.
    let jo_id = devices[1].dev().device_id().unwrap();
    devices[0].dev().remove_device(jo_id, None).unwrap();
    assert!(matches!(
        devices[1].dev().set_recovery(),
        Err(SyncError::Removed)
    ));
    nothing_left(&mut devices[1]);
    // A grown-up's that joined while collecting failed: the mailbox's silence, not "not a grown-up".
    let text = devices[0].dev().invite(true).unwrap().to_text();
    let mut nora = sim.device("nora");
    nora.wire.block(&[CollectAfter::PATH]);
    let _ = nora.dev().join(&text, "Nora's iPhone", Person::Nobody);
    let r = nora.dev().set_recovery();
    assert!(
        matches!(r, Err(SyncError::Mailbox(_)) | Err(SyncError::Stopped(_))),
        "{r:?}"
    );
    nothing_left(&mut nora);
    // Once it can reach the mailbox, it can.
    nora.wire.block(&[]);
    assert!(nora.dev().set_recovery().is_ok());
}
