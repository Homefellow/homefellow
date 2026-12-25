//! What the app's screens read in one call: how an event repeats, one event by id, the to-dos tied to an event,
//! Home's lists with what each row shows and what's gone, who set a line, the reasons offered for leaving, and
//! zones refused by the core itself.

use homefellow_protocol::{EventStart, EventTime, FullDate, Kind, RowId};
use jiff::tz::TimeZone;

use super::calendar::{cal, ev, full, take, JO, SAM};
use super::harness::{eli, jo, sam, t, World};
use crate::edits::{Field, Refusal};
use crate::events::{EventFamily, OwnEventChange};
use crate::home::HouseholdChange;
use crate::repeats::{self, Frequency, RepeatRule, Weekday};
use crate::todos::{NewTodo, Timing};
use crate::{CoreError, NewEvent, SaveOptions, Tie, Who, Write};

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn s(text: &str) -> EventStart {
    EventStart::parse(text).unwrap()
}

fn day(text: &str) -> FullDate {
    FullDate::parse(text).unwrap()
}

fn refusal<T: std::fmt::Debug>(r: crate::Result<T>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn chicago() -> TimeZone {
    repeats::zone("America/Chicago").unwrap()
}

/// How a pattern starting at `starts` (Chicago) is described.
fn described(starts: &str, pattern: &str) -> RepeatRule {
    let time = EventTime {
        starts: Some(s(starts)),
        ends: Some(s(starts)),
        all_day: Some(!starts.contains('T')),
        time_zone: Some("America/Chicago".into()),
        repeats: Some(pattern.into()),
    };
    repeats::describe(&time, &chicago()).unwrap()
}

fn rule(frequency: Frequency) -> RepeatRule {
    RepeatRule {
        frequency: Some(frequency),
        interval: 1,
        weekdays: vec![],
        position: None,
        days_of_month: vec![],
        months: vec![],
        until: None,
        count: None,
        complicated: false,
    }
}

#[test]
fn a_repeat_is_described_in_parts_a_screen_can_word() {
    use Weekday::*;
    // 2026-12-01 is a Tuesday; 2027-03-09 is a Tuesday the 9th.
    let cases: Vec<(&str, &str, RepeatRule)> = vec![
        (
            "2026-12-01T17:00",
            "FREQ=WEEKLY",
            RepeatRule {
                weekdays: vec![Tuesday],
                ..rule(Frequency::Weekly)
            },
        ),
        (
            "2026-12-01T17:00",
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=TH,MO",
            RepeatRule {
                interval: 2,
                weekdays: vec![Monday, Thursday],
                ..rule(Frequency::Weekly)
            },
        ),
        (
            "2026-03-03",
            "FREQ=YEARLY",
            RepeatRule {
                months: vec![3],
                days_of_month: vec![3],
                ..rule(Frequency::Yearly)
            },
        ),
        (
            "2027-03-09T08:00",
            "FREQ=MONTHLY",
            RepeatRule {
                days_of_month: vec![9],
                ..rule(Frequency::Monthly)
            },
        ),
        (
            "2027-03-09T08:00",
            "FREQ=MONTHLY;BYMONTHDAY=-1",
            RepeatRule {
                days_of_month: vec![-1],
                ..rule(Frequency::Monthly)
            },
        ),
        (
            "2027-03-09T08:00",
            "FREQ=MONTHLY;BYDAY=2TU",
            RepeatRule {
                weekdays: vec![Tuesday],
                position: Some(2),
                ..rule(Frequency::Monthly)
            },
        ),
        (
            "2027-03-31T08:00",
            "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
            RepeatRule {
                weekdays: vec![Monday, Tuesday, Wednesday, Thursday, Friday],
                position: Some(-1),
                ..rule(Frequency::Monthly)
            },
        ),
        (
            "2026-11-26",
            "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH",
            RepeatRule {
                weekdays: vec![Thursday],
                position: Some(4),
                months: vec![11],
                ..rule(Frequency::Yearly)
            },
        ),
        (
            "2026-12-01T17:00",
            "FREQ=DAILY;COUNT=10",
            RepeatRule {
                count: Some(10),
                ..rule(Frequency::Daily)
            },
        ),
        (
            "2026-12-01T17:00",
            "FREQ=WEEKLY;UNTIL=20270601",
            RepeatRule {
                weekdays: vec![Tuesday],
                until: Some(day("2027-06-01")),
                ..rule(Frequency::Weekly)
            },
        ),
        (
            "2026-12-01T17:00",
            "FREQ=WEEKLY;UNTIL=20270601T170000",
            RepeatRule {
                weekdays: vec![Tuesday],
                until: Some(day("2027-06-01")),
                ..rule(Frequency::Weekly)
            },
        ),
        // An exact moment is the day it falls on where the event is: 04:59 UTC is still May 31 in Chicago.
        (
            "2026-12-01T17:00",
            "FREQ=WEEKLY;UNTIL=20270601T045959Z",
            RepeatRule {
                weekdays: vec![Tuesday],
                until: Some(day("2027-05-31")),
                ..rule(Frequency::Weekly)
            },
        ),
        (
            "2026-12-01T17:00",
            "RRULE:freq=weekly;byday=tu;wkst=su",
            RepeatRule {
                weekdays: vec![Tuesday],
                ..rule(Frequency::Weekly)
            },
        ),
    ];
    for (starts, pattern, want) in cases {
        assert_eq!(described(starts, pattern), want, "{pattern}");
    }
    // What the parts can't hold says so, keeping what they can.
    for pattern in [
        "FREQ=YEARLY;BYYEARDAY=100",
        "FREQ=MONTHLY;BYDAY=1MO,3MO",
        "FREQ=MONTHLY;BYDAY=1MO,TU",
        "FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1",
        "FREQ=WEEKLY;BYDAY=MO,TU;BYSETPOS=1",
    ] {
        let r = described("2026-12-07T08:00", pattern);
        assert!(r.complicated && r.frequency.is_some(), "{pattern}: {r:?}");
    }
    for pattern in ["FREQ=HOURLY", "FREQ=WEEKLY;BYWEEKNO=3", "nonsense"] {
        let r = described("2026-12-07T08:00", pattern);
        assert!(r.complicated && r.frequency.is_none(), "{pattern}: {r:?}");
    }
    let once = EventTime {
        starts: Some(s("2026-12-01T17:00")),
        ends: Some(s("2026-12-01T18:00")),
        all_day: Some(false),
        time_zone: None,
        repeats: None,
    };
    assert_eq!(repeats::describe(&once, &chicago()), None);
}

/// Sam's phone reads Family (the dentist, a weekly practice with a skipped and a moved week); the household is
/// in Chicago, with Eli.
fn household() -> (World, RowId, RowId) {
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
            jo(),
            [("type", t("person")), ("name", t("Jo"))],
        )],
    );
    let mut soccer = ev(
        "EK-soccer",
        "Soccer practice",
        "2026-12-01T17:00",
        "2026-12-01T18:00",
    );
    soccer.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    soccer.place = Some("Field 2".into());
    soccer.occurrences = vec![
        crate::calendar::ReadOccurrence {
            original_start: "2026-12-22T17:00".into(),
            skipped: true,
            starts: None,
            ends: None,
            title: None,
            place: None,
            notes: Default::default(),
        },
        crate::calendar::ReadOccurrence {
            original_start: "2026-12-29T17:00".into(),
            skipped: false,
            starts: Some("2026-12-30T17:00".into()),
            ends: Some("2026-12-30T18:00".into()),
            title: None,
            place: None,
            notes: Default::default(),
        },
    ];
    let taken = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![
                ev(
                    "EK-dentist",
                    "Dentist",
                    "2026-12-09T09:00",
                    "2026-12-09T10:00",
                ),
                soccer,
            ],
        ),
    );
    let id = |sid: &str| {
        taken
            .events
            .iter()
            .find(|e| e.source_id == sid)
            .unwrap()
            .event
            .clone()
    };
    let (dentist, soccer) = (id("EK-dentist"), id("EK-soccer"));
    w.sync();
    (w, dentist, soccer)
}

#[test]
fn the_agenda_says_how_each_item_repeats() {
    let (w, _, soccer) = household();
    let from = homefellow_protocol::Moment::parse("2026-12-01T06:00:00.000Z").unwrap();
    let to = homefellow_protocol::Moment::parse("2027-01-01T06:00:00.000Z").unwrap();
    let a = w.devices[JO]
        .store
        .agenda(from, to, &crate::AgendaOptions::default())
        .unwrap();
    let practice: Vec<_> = a.items.iter().filter(|i| i.event == soccer).collect();
    assert_eq!(practice.len(), 4);
    assert!(practice.iter().all(|i| i.repeat_rule
        == Some(RepeatRule {
            weekdays: vec![Weekday::Tuesday],
            ..rule(Frequency::Weekly)
        })));
    assert!(a
        .items
        .iter()
        .filter(|i| i.event != soccer)
        .all(|i| i.repeat_rule.is_none()));
}

#[test]
fn one_event_by_id_is_as_the_agenda_shows_it_with_what_only_its_sheet_needs() {
    let (mut w, dentist, soccer) = household();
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

    // On the phone that sends Family: its own key and the calendar's id for the event, so Apple's editor opens.
    let v = w.devices[SAM].store.event_view(&dentist, None).unwrap();
    assert_eq!(
        (
            v.item.title.as_deref(),
            v.item.starts.as_str(),
            v.item.calendar.as_ref().and_then(|c| c.name.as_deref())
        ),
        (Some("Dentist"), "2026-12-09T09:00", Some("Family"))
    );
    assert_eq!(
        v.item
            .for_whom
            .iter()
            .map(|f| f.name.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("Eli")]
    );
    assert_eq!((v.own, v.can_change, v.skipped), (false, true, false));
    assert_eq!(
        (
            v.calendar_key.as_deref(),
            v.source_id.as_deref(),
            v.added_by.as_ref()
        ),
        (Some("EK-family"), Some("EK-dentist"), None)
    );
    // On Jo's phone, which doesn't have Family: nothing of the phone's, and nothing to change but the family's lines.
    let v = w.devices[JO].store.event_view(&dentist, None).unwrap();
    assert_eq!(
        (
            v.own,
            v.can_change,
            v.calendar_key.as_deref(),
            v.source_id.as_deref()
        ),
        (false, false, None, None)
    );

    // One occurrence of the practice: moved, skipped, the first when none is named, and one it doesn't have.
    let jo_store = &w.devices[JO].store;
    let moved = jo_store
        .event_view(&soccer, Some(s("2026-12-29T17:00")))
        .unwrap();
    assert!(moved.own_repeat.is_none(), "a calendar owns its pattern");
    assert_eq!(
        (
            moved.item.starts.as_str(),
            moved.item.moved,
            moved.item.occurrence.as_deref(),
            moved.skipped
        ),
        ("2026-12-30T17:00", true, Some("2026-12-29T17:00"), false)
    );
    assert_eq!(
        moved.item.repeat_rule.as_ref().map(|r| r.weekdays.clone()),
        Some(vec![Weekday::Tuesday])
    );
    let skipped = jo_store
        .event_view(&soccer, Some(s("2026-12-22T17:00")))
        .unwrap();
    assert_eq!(
        (skipped.item.starts.as_str(), skipped.skipped),
        ("2026-12-22T17:00", true)
    );
    let first = jo_store.event_view(&soccer, None).unwrap();
    assert_eq!(
        (first.item.starts.as_str(), first.item.place.as_deref()),
        ("2026-12-01T17:00", Some("Field 2"))
    );
    assert_eq!(
        jo_store
            .event_view(&soccer, Some(s("2026-12-15T17:00")))
            .unwrap()
            .item
            .starts,
        "2026-12-15T17:00"
    );
    assert!(matches!(
        refusal(jo_store.event_view(&soccer, Some(s("2026-12-16T17:00")))),
        Refusal::NotThere {
            table: "occurrence",
            ..
        }
    ));
    assert!(matches!(
        refusal(jo_store.event_view(&soccer, Some(s("2026-12-15")))),
        Refusal::NotThere { .. }
    ));
    assert_eq!(
        refusal(jo_store.event_view(&dentist, Some(s("2026-12-10T09:00")))),
        Refusal::NotARepeatingEvent
    );
    assert_eq!(
        jo_store
            .event_view(&dentist, Some(s("2026-12-09T09:00")))
            .unwrap()
            .item
            .starts,
        "2026-12-09T09:00"
    );
    assert!(matches!(
        refusal(jo_store.event_view(&RowId::random(), None)),
        Refusal::NotThere { table: "event", .. }
    ));

    // Homefellow's own, added by Jo: who added it and when; anyone can change it. Removed, it still opens.
    let new = NewEvent {
        title: "Piano recital".into(),
        time: EventTime {
            starts: Some(s("2026-12-18T18:30")),
            ends: Some(s("2026-12-18T19:30")),
            all_day: Some(false),
            time_zone: None,
            repeats: None,
        },
        place: None,
    };
    let added = w
        .store(JO)
        .add_event_with(
            Who::person(jo()),
            &new,
            &EventFamily {
                kind: Some("practice".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    let v = w.devices[SAM].store.event_view(&added.event, None).unwrap();
    assert_eq!(
        (v.own, v.can_change, v.item.kind.as_deref()),
        (true, true, Some("practice"))
    );
    assert_eq!(
        v.added_by
            .as_ref()
            .map(|a| (a.entity.clone(), a.name.clone())),
        Some((jo(), Some("Jo".into())))
    );
    assert_eq!(
        v.added_at,
        Some(
            w.store(JO)
                .entry(&added.saved.entry.unwrap().id)
                .unwrap()
                .unwrap()
                .at
        )
    );
    w.store(SAM)
        .remove_own_event(&sam(), &added.event, &none())
        .unwrap();
    assert!(
        w.devices[SAM]
            .store
            .event_view(&added.event, None)
            .unwrap()
            .item
            .gone
    );
}

#[test]
fn an_existing_appointment_still_needs_a_visible_single_event_at_save() {
    for hidden in ["busy_only", "off", "removed", "repeating"] {
        let (mut w, dentist, soccer) = household();
        let todo = w
            .store(JO)
            .add_todo(
                &jo(),
                &NewTodo {
                    title: "Book a visit".into(),
                    timing: Timing::Repeats {
                        every: homefellow_protocol::Length::parse("P6M").unwrap(),
                        first_due: Some(day("2026-12-10")),
                    },
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .id;
        let revision = w.store(JO).todo_revision(&todo).unwrap();
        let calendar = w
            .store(JO)
            .event_view(&dentist, None)
            .unwrap()
            .item
            .calendar
            .unwrap()
            .id;
        let event = if hidden == "repeating" {
            // An appointment has no place for an occurrence identifier.
            soccer
        } else {
            let change = if hidden == "removed" {
                Write::gone("calendar", calendar)
            } else {
                Write::set("calendar", calendar, [("shown_as", t(hidden))])
            };
            w.save(SAM, Kind::Edit, vec![change]);
            dentist
        };
        w.sync();
        let store = w.store(JO);
        let before = store.unsent().unwrap();
        assert_eq!(
            refusal(
                store.tie_appointment_if(&jo(), &todo, Some(&event), Some(&revision), &none(),)
            ),
            Refusal::RecordChanged,
            "{hidden}"
        );
        assert_eq!(before, store.unsent().unwrap());
        assert_eq!(store.todo_revision(&todo).unwrap(), revision);
        assert!(store.todo_facts().unwrap()[&todo]
            .timing
            .appointment
            .is_none());
    }
}

#[test]
fn the_todos_tied_to_an_event_or_one_occurrence_are_in_the_due_lists_order() {
    let (mut w, dentist, soccer) = household();
    let todo = |w: &mut World, title: &str, timing: Timing| {
        w.store(JO)
            .add_todo(
                &jo(),
                &NewTodo {
                    title: title.into(),
                    timing,
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let before = |event: &RowId, occurrence: Option<&str>, days_before: u32| Timing::BeforeEvent {
        event: event.clone(),
        occurrence: occurrence.map(s),
        days_before,
    };
    let floss = todo(&mut w, "Floss more", before(&dentist, None, 7));
    let card = todo(&mut w, "Find the insurance card", before(&dentist, None, 1));
    let bag = todo(&mut w, "Pack the bag", before(&soccer, None, 0));
    let shin = todo(
        &mut w,
        "Buy shin guards",
        before(&soccer, Some("2026-12-15T17:00"), 2),
    );
    let cleats = todo(
        &mut w,
        "New cleats",
        before(&soccer, Some("2026-12-08T17:00"), 2),
    );
    let haircut = todo(
        &mut w,
        "Haircut",
        Timing::Repeats {
            every: homefellow_protocol::Length::parse("P6W").unwrap(),
            first_due: Some(FullDate::parse("2027-01-20").unwrap()),
        },
    );
    w.store(JO)
        .tie_appointment(&jo(), &haircut, Some(&dentist), &none())
        .unwrap();
    todo(&mut w, "Unrelated", Timing::None);
    w.sync();

    let store = &w.devices[SAM].store;
    let events = store.calendar_events();
    let list = store
        .todos_for_event(&dentist, None, day("2026-12-01"), &events)
        .unwrap();
    // The due list's order: by date (the dentist is the 9th: the card the 8th, floss the 2nd), then title.
    assert_eq!(
        list.iter()
            .map(|t| (t.todo.id.clone(), t.tie, t.days_before))
            .collect::<Vec<_>>(),
        vec![
            (floss.clone(), Tie::Before, Some(7)),
            (card, Tie::Before, Some(1)),
            (haircut.clone(), Tie::Appointment, None),
        ]
    );
    assert_eq!(list[0].todo.due, Some(day("2026-12-02")));
    // One occurrence: what's timed from it and what comes round each time; not another week's.
    let week = store
        .todos_for_event(
            &soccer,
            Some(s("2026-12-15T17:00")),
            day("2026-12-01"),
            &events,
        )
        .unwrap();
    let ids: Vec<_> = week.iter().map(|t| t.todo.id.clone()).collect();
    assert!(
        ids.contains(&bag) && ids.contains(&shin) && !ids.contains(&cleats),
        "{week:?}"
    );
    assert_eq!(
        week.iter()
            .find(|t| t.todo.id == shin)
            .unwrap()
            .occurrence
            .as_deref(),
        Some("2026-12-15T17:00")
    );
    // The whole series: every to-do timed from it.
    assert_eq!(
        store
            .todos_for_event(&soccer, None, day("2026-12-01"), &events)
            .unwrap()
            .len(),
        3
    );
    // Ticked, it stays, saying so.
    w.store(SAM)
        .tick(&sam(), &floss, day("2026-12-02"), None, &none())
        .unwrap();
    let store = &w.devices[SAM].store;
    let events = store.calendar_events();
    assert!(store
        .todos_for_event(&dentist, None, day("2026-12-03"), &events)
        .unwrap()
        .iter()
        .any(|t| t.todo.id == floss && t.todo.done));
    // Refusals: no such event; an occurrence named on one that doesn't repeat.
    assert!(matches!(
        refusal(store.todos_for_event(&RowId::random(), None, day("2026-12-01"), &events)),
        Refusal::NotThere { .. }
    ));
    assert_eq!(
        refusal(store.todos_for_event(
            &dentist,
            Some(s("2026-12-10T09:00")),
            day("2026-12-01"),
            &events
        )),
        Refusal::NotARepeatingEvent
    );
}

#[test]
fn a_zone_the_database_doesnt_know_is_refused_by_the_core() {
    let (mut w, _, _) = household();
    let mars = HouseholdChange {
        time_zone: Field::Set("Mars/Olympus".into()),
        ..Default::default()
    };
    assert_eq!(
        refusal(w.store(SAM).set_household(&sam(), &mars, &none())),
        Refusal::BadTimeZone
    );
    let tokyo = HouseholdChange {
        time_zone: Field::Set("Asia/Tokyo".into()),
        ..Default::default()
    };
    assert!(w
        .store(SAM)
        .set_household(&sam(), &tokyo, &none())
        .unwrap()
        .entry
        .is_some());
    let time = |zone: &str| EventTime {
        starts: Some(s("2026-12-18T18:30")),
        ends: Some(s("2026-12-18T19:30")),
        all_day: Some(false),
        time_zone: Some(zone.into()),
        repeats: None,
    };
    let new = NewEvent {
        title: "Recital".into(),
        time: time("Mars/Olympus"),
        place: None,
    };
    assert_eq!(
        refusal(w.store(SAM).add_event_with(
            Who::person(sam()),
            &new,
            &EventFamily::default(),
            &none()
        )),
        Refusal::BadTimeZone
    );
    let own = w
        .store(SAM)
        .add_event_with(
            Who::person(sam()),
            &NewEvent {
                time: time("UTC"),
                ..new
            },
            &EventFamily::default(),
            &none(),
        )
        .unwrap()
        .event;
    let change = OwnEventChange {
        time: Some(time("Mars/Olympus")),
        ..Default::default()
    };
    assert_eq!(
        refusal(
            w.store(SAM)
                .change_own_event(&sam(), &own, &change, &none())
        ),
        Refusal::BadTimeZone
    );
    // Before anything else: a zone that isn't one is the answer even for an event that isn't there.
    assert_eq!(
        refusal(
            w.store(SAM)
                .change_own_event(&sam(), &RowId::random(), &change, &none())
        ),
        Refusal::BadTimeZone
    );
}

/// How many statements `f` runs on the store's connection.
fn statements<T>(store: &mut crate::Store, f: impl FnOnce(&crate::Store) -> T) -> (usize, T) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let count = Arc::new(AtomicUsize::new(0));
    let c = count.clone();
    store
        .conn
        .trace_v2(
            rusqlite::trace::TraceEventCodes::SQLITE_TRACE_STMT,
            Some(move |_: rusqlite::trace::TraceEvent<'_>| {
                c.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .unwrap();
    let out = f(store);
    store
        .conn
        .trace_v2(
            rusqlite::trace::TraceEventCodes::empty(),
            None::<fn(rusqlite::trace::TraceEvent<'_>)>,
        )
        .unwrap();
    (count.load(Ordering::SeqCst), out)
}

/// A household of `n` of each type, every provider looking after someone.
fn home_of(n: usize) -> World {
    use crate::home::{
        AnimalFields, ApplianceFields, KindFields, NewEntity, PersonFields, ProviderFields,
        VehicleFields,
    };
    let mut w = World::new(&[sam()]);
    for i in 0..n {
        let add = |w: &mut World, name: String, fields: KindFields| {
            w.store(0)
                .add_entity(
                    &sam(),
                    &NewEntity {
                        name,
                        picture: None,
                        fields,
                    },
                    &none(),
                )
                .unwrap()
                .id
        };
        let kid = add(
            &mut w,
            format!("Kid {i}"),
            KindFields::Person(PersonFields {
                role: Field::Set("child".into()),
                lives_here: Field::Set(true),
                ..Default::default()
            }),
        );
        add(
            &mut w,
            format!("Dog {i}"),
            KindFields::Animal(AnimalFields {
                kind: Field::Set("dog".into()),
                breed: Field::Set("Beagle".into()),
                ..Default::default()
            }),
        );
        add(
            &mut w,
            format!("Car {i}"),
            KindFields::Vehicle(VehicleFields {
                kind: Field::Set("car".into()),
                make: Field::Set("Honda".into()),
                ..Default::default()
            }),
        );
        add(
            &mut w,
            format!("Furnace {i}"),
            KindFields::Appliance(ApplianceFields {
                kind: Field::Set("furnace".into()),
                ..Default::default()
            }),
        );
        let p = add(
            &mut w,
            format!("Dentist {i}"),
            KindFields::Provider(ProviderFields {
                does: Field::Set("dentist".into()),
                ..Default::default()
            }),
        );
        w.store(0)
            .add_use(&sam(), Some(&kid), &p, "dentist", &none())
            .unwrap();
    }
    w
}

#[test]
fn homes_lists_carry_each_rows_second_line_and_whats_gone() {
    use crate::home::{
        AnimalFields, ApplianceFields, KindFields, NewEntity, PersonFields, ProviderFields,
        VehicleFields,
    };
    let mut w = World::new(&[sam()]);
    let add = |w: &mut World, name: &str, fields: KindFields| {
        w.store(0)
            .add_entity(
                &sam(),
                &NewEntity {
                    name: name.into(),
                    picture: None,
                    fields,
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let nora = add(
        &mut w,
        "Nora",
        KindFields::Person(PersonFields {
            role: Field::Set("adult".into()),
            lives_here: Field::Set(false),
            ..Default::default()
        }),
    );
    let eli = add(
        &mut w,
        "Eli",
        KindFields::Person(PersonFields {
            role: Field::Set("child".into()),
            ..Default::default()
        }),
    );
    let biscuit = add(
        &mut w,
        "Biscuit",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("dog".into()),
            breed: Field::Set("Beagle".into()),
            ..Default::default()
        }),
    );
    let honda = add(
        &mut w,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            make: Field::Set("Honda".into()),
            model: Field::Set("CR-V".into()),
            year: Field::Set(2019),
            ..Default::default()
        }),
    );
    let sienna = add(
        &mut w,
        "The Sienna",
        KindFields::Vehicle(VehicleFields {
            make: Field::Set("Toyota".into()),
            ..Default::default()
        }),
    );
    let furnace = add(
        &mut w,
        "Furnace",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            make: Field::Set("Carrier".into()),
            location: Field::Set("basement".into()),
            ..Default::default()
        }),
    );
    let vet = add(
        &mut w,
        "Paws & Claws",
        KindFields::Provider(ProviderFields {
            does: Field::Set("vet".into()),
            ..Default::default()
        }),
    );
    let isp = add(
        &mut w,
        "Fiberly",
        KindFields::Provider(ProviderFields {
            does: Field::Set("internet".into()),
            ..Default::default()
        }),
    );
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &vet, "vet", &none())
        .unwrap();
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &vet, "groomer", &none())
        .unwrap();
    w.store(0)
        .add_use(&sam(), None, &isp, "internet", &none())
        .unwrap();
    w.store(0)
        .mark_gone(
            &sam(),
            &sienna,
            Some(homefellow_protocol::Date::parse("2022-06").unwrap()),
            Some("sold"),
            &none(),
        )
        .unwrap();
    let rex = add(
        &mut w,
        "Rex",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("dog".into()),
            ..Default::default()
        }),
    );
    w.store(0)
        .mark_gone(&sam(), &rex, None, Some("went to live on a farm"), &none())
        .unwrap();

    let lists = w.devices[0].store.home_lists().unwrap();
    assert_eq!(
        lists
            .people
            .iter()
            .map(|p| (p.id.clone(), p.kind.as_deref(), p.lives_here))
            .collect::<Vec<_>>(),
        vec![
            (eli, Some("child"), None),
            (nora, Some("adult"), Some(false))
        ]
    );
    let dog = &lists.animals[0];
    assert_eq!(
        (
            dog.id.clone(),
            dog.breed.as_deref(),
            dog.kind_label.as_deref(),
            lists.animals.len()
        ),
        (biscuit.clone(), Some("Beagle"), Some("Dog"), 1)
    );
    let car = &lists.vehicles[0];
    assert_eq!(
        (
            car.id.clone(),
            car.year,
            car.make.as_deref(),
            car.model.as_deref(),
            lists.vehicles.len()
        ),
        (honda, Some(2019), Some("Honda"), Some("CR-V"), 1)
    );
    let f = &lists.appliances[0];
    assert_eq!(
        (f.id.clone(), f.make.as_deref(), f.location.as_deref()),
        (furnace, Some("Carrier"), Some("basement"))
    );
    let p = lists.providers.iter().find(|p| p.id == vet).unwrap();
    assert_eq!(
        p.jobs
            .iter()
            .map(|j| (
                j.other.clone(),
                j.other_name.as_str(),
                j.job.as_deref(),
                j.job_label.as_deref()
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                Some(biscuit.clone()),
                "Biscuit",
                Some("groomer"),
                Some("Groomer")
            ),
            (Some(biscuit.clone()), "Biscuit", Some("vet"), Some("Vet")),
        ]
    );
    // The same jobs as the provider's page shows.
    let page = super::home::page_of(&w, &vet, day("2026-12-01"));
    assert_eq!(p.jobs, page.looks_after);
    let p = lists.providers.iter().find(|p| p.id == isp).unwrap();
    assert_eq!(
        (p.jobs[0].other.clone(), p.jobs[0].other_name.as_str()),
        (None, "the household")
    );
    // What's gone, by name, with when and why: a reason offered for its type by its label, anything else as typed.
    assert_eq!(
        lists
            .gone
            .iter()
            .map(|g| (g.id.clone(), g.entity_type))
            .collect::<Vec<_>>(),
        vec![
            (rex.clone(), crate::EntityType::Animal),
            (sienna.clone(), crate::EntityType::Vehicle)
        ]
    );
    let left = |id: &RowId| {
        lists
            .gone
            .iter()
            .find(|g| g.id == *id)
            .unwrap()
            .left
            .clone()
            .unwrap()
    };
    assert_eq!(
        (
            left(&sienna).on.as_deref(),
            left(&sienna).why.as_deref(),
            left(&sienna).why_label.as_deref()
        ),
        (Some("2022-06"), Some("sold"), Some("Sold"))
    );
    assert_eq!(
        (left(&rex).why.as_deref(), left(&rex).why_label),
        (Some("went to live on a farm"), None)
    );
    // The page says the same.
    let page = super::home::page_of(&w, &sienna, day("2026-12-01"));
    assert_eq!(page.left.unwrap().why_label.as_deref(), Some("Sold"));
    assert!(lists
        .people
        .iter()
        .chain(&lists.animals)
        .chain(&lists.vehicles)
        .all(|e| e.left.is_none()));
}

#[test]
fn homes_lists_take_the_same_number_of_queries_however_big_the_household() {
    let mut small = home_of(2);
    let mut big = home_of(30);
    let (few, s) = statements(small.store(0), |st| st.home_lists().unwrap());
    let (many, b) = statements(big.store(0), |st| st.home_lists().unwrap());
    assert_eq!(
        (
            s.providers.len(),
            b.providers.len(),
            b.providers[29].jobs.len()
        ),
        (2, 30, 1)
    );
    assert_eq!(
        few, many,
        "Home's lists ran {few} statements for 10 entities and {many} for 150"
    );
    assert!(many <= 12, "{many}");
}

#[test]
fn the_reasons_offered_for_leaving_fit_each_type() {
    use crate::labels::{gone_reason_label, gone_reasons};
    use crate::EntityType::*;
    let ids = |t| {
        gone_reasons(t)
            .into_iter()
            .map(|c| c.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(Person), vec!["moved_out", "passed_away"]);
    assert_eq!(ids(Animal), vec!["passed_away", "given_away"]);
    assert!(
        ids(Vehicle).contains(&"sold".to_owned())
            && !ids(Vehicle).contains(&"passed_away".to_owned())
    );
    assert_eq!(
        gone_reason_label(Provider, "stopped_using").as_deref(),
        Some("Stopped using them")
    );
    assert_eq!(
        gone_reason_label(Appliance, "stopped_using").as_deref(),
        Some("Stopped using it")
    );
    // A word offered for another type is shown as typed.
    assert_eq!(gone_reason_label(Person, "sold"), None);
    for t in crate::EntityType::ALL {
        assert!(!gone_reasons(t).is_empty());
    }
}

#[test]
fn who_set_a_line_is_the_change_that_stands_and_how_it_came() {
    use crate::home::{KindFields, NewEntity, VehicleFields};
    let (mut w, dentist, _) = household();
    let honda = w
        .store(SAM)
        .add_entity(
            &sam(),
            &NewEntity {
                name: "The Honda".into(),
                picture: None,
                fields: KindFields::Vehicle(VehicleFields {
                    make: Field::Set("Honda".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    w.sync();
    w.store(JO)
        .set_detail(&jo(), &honda, "inspection_due", &t("2027-04-01"), &none())
        .unwrap();
    w.store(JO)
        .mark_gone(&jo(), &honda, None, Some("sold"), &none())
        .unwrap();
    w.sync();
    let store = &w.devices[SAM].store;
    let set = store.who_set("vehicle", &honda, "make").unwrap().unwrap();
    assert_eq!(
        (
            set.by.as_ref().map(|b| b.entity.clone()),
            set.how,
            set.actor.as_deref()
        ),
        (Some(sam()), crate::SetHow::Person, None)
    );
    assert!(set.on.is_some());
    let detail = store
        .who_set("entity", &honda, "details/inspection_due")
        .unwrap()
        .unwrap();
    assert_eq!(
        (detail.by.as_ref().and_then(|b| b.name.clone()), detail.how),
        (Some("Jo".into()), crate::SetHow::Person)
    );
    // A group, by its name or a member.
    let by_group = store.who_set("entity", &honda, "left").unwrap().unwrap();
    assert_eq!(
        store
            .who_set("entity", &honda, "gone_why")
            .unwrap()
            .unwrap(),
        by_group
    );
    assert_eq!(by_group.by.as_ref().map(|b| b.entity.clone()), Some(jo()));
    // A calendar's line: read from a phone's calendar, by no one.
    let title = store.who_set("event", &dentist, "title").unwrap().unwrap();
    assert_eq!(
        (title.by.clone(), title.how),
        (None, crate::SetHow::Calendar)
    );
    assert_eq!(
        store
            .who_set("event", &dentist, "time")
            .unwrap()
            .unwrap()
            .how,
        crate::SetHow::Calendar
    );
    // Never set; not a line.
    assert_eq!(store.who_set("vehicle", &honda, "plate").unwrap(), None);
    assert!(matches!(
        store.who_set("vehicle", &honda, "colour"),
        Err(CoreError::UnknownColumn { .. })
    ));
    assert!(matches!(
        store.who_set("vehicle", &honda, "entity"),
        Err(CoreError::UnknownColumn { .. })
    ));
    assert!(matches!(
        store.who_set("vehicle", &honda, "details/filter_size"),
        Err(CoreError::UnknownColumn { .. })
    ));
    assert!(matches!(
        store.who_set("rocket", &honda, "make"),
        Err(CoreError::UnknownTable(_))
    ));
}

#[test]
fn a_birthdays_event_was_set_by_a_rule() {
    use crate::home::{KindFields, NewEntity, PersonFields};
    let mut w = World::new(&[sam()]);
    w.save(
        0,
        Kind::Add,
        vec![Write::add(
            "household",
            [
                ("name", t("The Riveras")),
                ("time_zone", t("America/Chicago")),
            ],
        )],
    );
    let birthday = homefellow_protocol::Date::parse("2018-05-09").unwrap();
    let eli = w
        .store(0)
        .add_entity(
            &sam(),
            &NewEntity {
                name: "Eli".into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    birthday: Field::Set(birthday),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(0).apply_birthday_rule().unwrap();
    let event = crate::birthdays::birthday_event(&eli);
    let set = w.devices[0]
        .store
        .who_set("event", &event, "time")
        .unwrap()
        .unwrap();
    assert_eq!(
        (set.how, set.actor.as_deref(), set.by),
        (
            crate::SetHow::Rule,
            Some("rule:person.birthday_event"),
            None
        )
    );
    assert!(w.devices[0]
        .store
        .event_view(&event, None)
        .unwrap()
        .added_by
        .is_none());
}

/// Today asks for a year of the agenda after every change. A busy household: four calendars, 1,500 events in
/// the year of which 60 repeat weekly, each for someone, and 200 to-dos. Rows go straight into the tables, so
/// this measures the agenda alone. Run in a release build:
/// `cargo test --release -p homefellow-core --lib year_of_the_agenda -- --ignored --nocapture`.
#[test]
#[ignore]
fn a_year_of_the_agenda_for_a_busy_household() {
    use homefellow_protocol::Moment;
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
    let people: Vec<RowId> = (0..5u8)
        .map(|i| RowId::from_bytes([0x50 + i; 16]))
        .collect();
    for (i, p) in people.iter().enumerate() {
        w.save(
            SAM,
            Kind::Add,
            vec![Write::add_with_id(
                "entity",
                p.clone(),
                [("type", t("person")), ("name", t(&format!("Person {i}")))],
            )],
        );
    }
    let conn = &mut w.store(SAM).conn;
    let tx = conn.transaction().unwrap();
    let calendars: Vec<String> = (0..4).map(|_| RowId::random().to_text()).collect();
    for (i, c) in calendars.iter().enumerate() {
        tx.execute(r#"INSERT INTO "calendar" ("id", "name", "colour", "shown_as", "gone") VALUES (?1, ?2, '#3A7BD5', 'everything', 0)"#, rusqlite::params![c, format!("Calendar {i}")]).unwrap();
    }
    let day = |n: i64| {
        Moment::from_millis(
            Moment::parse("2026-01-01T12:00:00.000Z")
                .unwrap()
                .as_millis()
                + n * 86_400_000,
        )
        .unwrap()
        .to_text()[..10]
            .to_owned()
    };
    for i in 0..1500i64 {
        let d = day((i * 7919) % 365);
        let hour = 6 + i % 14;
        let repeats = (i < 60).then_some("FREQ=WEEKLY");
        let id = RowId::random().to_text();
        tx.execute(
            r#"INSERT INTO "event" ("id", "title", "starts", "ends", "all_day", "time_zone", "repeats", "status", "calendar", "gone") VALUES (?1, ?2, ?3, ?4, 0, 'America/Chicago', ?5, 'confirmed', ?6, 0)"#,
            rusqlite::params![id, format!("Event {i}"), format!("{d}T{hour:02}:00"), format!("{d}T{hour:02}:45"), repeats, calendars[(i % 4) as usize]],
        )
        .unwrap();
        let who = &people[(i % 5) as usize];
        tx.execute(
            r#"INSERT INTO "event_for" ("id", "event", "entity", "gone") VALUES (?1, ?2, ?3, 0)"#,
            rusqlite::params![
                RowId::event_for(&RowId::parse(&id).unwrap(), who).to_text(),
                id,
                who.to_text()
            ],
        )
        .unwrap();
    }
    for i in 0..200 {
        tx.execute(r#"INSERT INTO "todo" ("id", "title", "due", "status", "gone") VALUES (?1, ?2, ?3, 'open', 0)"#, rusqlite::params![RowId::random().to_text(), format!("To-do {i}"), day(i % 365)]).unwrap();
    }
    tx.commit().unwrap();
    let store = &w.devices[SAM].store;
    let (from, to) = (
        Moment::parse("2026-01-01T06:00:00.000Z").unwrap(),
        Moment::parse("2027-01-01T06:00:00.000Z").unwrap(),
    );
    let mut times = Vec::new();
    let mut items = 0;
    for _ in 0..7 {
        let started = std::time::Instant::now();
        items = store
            .agenda(from, to, &crate::AgendaOptions::default())
            .unwrap()
            .items
            .len();
        times.push(started.elapsed());
    }
    times.sort();
    eprintln!(
        "a year of the agenda: {items} items; fastest {:?}, median {:?}, slowest {:?}",
        times[0], times[3], times[6]
    );
    assert!(items > 1500, "{items}");
}

#[test]
fn a_shown_detail_says_what_sort_of_value_it_takes() {
    use crate::home::{details_for, AnimalFields, KindFields, NewEntity, PersonFields, ValueKind};
    let mut w = World::new(&[sam()]);
    let add = |w: &mut World, name: &str, fields: KindFields| {
        w.store(0)
            .add_entity(
                &sam(),
                &NewEntity {
                    name: name.into(),
                    picture: None,
                    fields,
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let eli = add(&mut w, "Eli", KindFields::Person(PersonFields::default()));
    let biscuit = add(
        &mut w,
        "Biscuit",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("dog".into()),
            ..Default::default()
        }),
    );
    let page = super::home::page_of(&w, &eli, day("2026-12-01"));
    let kind = |p: &crate::EntityPage, id: &str| {
        p.columns
            .iter()
            .chain(&p.typed)
            .chain(&p.typed_unfilled)
            .find(|c| c.id == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        kind(&page, "birthday").value_kind,
        ValueKind::DayYearOptional
    );
    assert_eq!(kind(&page, "lives_here").value_kind, ValueKind::YesNo);
    assert_eq!(kind(&page, "phone").value_kind, ValueKind::Text);
    let role = kind(&page, "role");
    assert_eq!(
        (
            role.value_kind,
            role.choices
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>()
        ),
        (ValueKind::Choice, vec!["adult", "child", "other"])
    );
    let page = super::home::page_of(&w, &biscuit, day("2026-12-01"));
    assert_eq!(kind(&page, "born").value_kind, ValueKind::DayOptional);
    assert_eq!(kind(&page, "rabies_shot_due").value_kind, ValueKind::Day);
    assert!(kind(&page, "breed").choices.is_empty());
    let car = details_for(crate::EntityType::Vehicle, Some("car"));
    assert_eq!(
        car.iter()
            .map(|d| (d.id.as_str(), d.value_kind))
            .collect::<Vec<_>>(),
        vec![
            ("inspection_due", ValueKind::Day),
            ("oil_change_every", ValueKind::Length),
            ("powertrain", ValueKind::Choice),
            ("tire_size", ValueKind::Text),
            ("oil_grade", ValueKind::Text),
            ("cabin_filter_model", ValueKind::Text),
            ("engine_filter_model", ValueKind::Text),
            ("battery_size", ValueKind::Text)
        ]
    );
    let furnace = details_for(crate::EntityType::Appliance, Some("furnace"));
    let fuel = furnace.iter().find(|d| d.id == "fuel").unwrap();
    assert_eq!(
        (fuel.value_kind, fuel.choices.len()),
        (ValueKind::Choice, 4)
    );
}

#[test]
fn a_gone_things_todos_stop_showing_and_come_back_with_it() {
    use crate::home::{KindFields, NewEntity, VehicleFields};
    let mut w = World::new(&[sam()]);
    w.save(
        0,
        Kind::Add,
        vec![Write::add(
            "household",
            [
                ("name", t("The Riveras")),
                ("time_zone", t("America/Chicago")),
            ],
        )],
    );
    let add = |w: &mut World, name: &str| {
        w.store(0)
            .add_entity(
                &sam(),
                &NewEntity {
                    name: name.into(),
                    picture: None,
                    fields: KindFields::Vehicle(VehicleFields::default()),
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let (sienna, honda) = (add(&mut w, "The Sienna"), add(&mut w, "The Honda"));
    let todo = |w: &mut World, title: &str, about: Vec<RowId>| {
        w.store(0)
            .add_todo(
                &sam(),
                &NewTodo {
                    title: title.into(),
                    about,
                    timing: Timing::On {
                        due: day("2026-12-05"),
                    },
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let renew = todo(
        &mut w,
        "Renew the Sienna's registration",
        vec![sienna.clone()],
    );
    let both = todo(
        &mut w,
        "Wash both cars",
        vec![sienna.clone(), honda.clone()],
    );
    let stamps = todo(&mut w, "Buy stamps", vec![]);
    w.store(0)
        .mark_gone(&sam(), &sienna, None, Some("sold"), &none())
        .unwrap();

    let store = &w.devices[0].store;
    let events = store.calendar_events();
    let due = store.due_on(day("2026-12-10"), &events).unwrap();
    let r = &due[&renew];
    assert_eq!(
        (r.about_gone, r.showing, r.overdue, r.due),
        (true, false, false, Some(day("2026-12-05"))),
        "it stays listed, not showing"
    );
    assert!(
        !due[&both].about_gone && due[&both].overdue,
        "one of several still here keeps it"
    );
    assert!(!due[&stamps].about_gone);
    let today: Vec<RowId> = store
        .today_for_household(day("2026-12-10"), &events)
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert!(!today.contains(&renew) && today.contains(&both) && today.contains(&stamps));
    let page = store
        .entity_page(&sienna, day("2026-12-01"), &events)
        .unwrap()
        .unwrap();
    assert_eq!(
        page.todos.iter().map(|d| d.id.clone()).collect::<Vec<_>>(),
        vec![both.clone()],
        "the Sienna's own to-do leaves Coming up; one about both cars stays"
    );
    let settings = crate::notify::NotifySettings {
        person: None,
        adult: true,
        hour: 8,
        minute: 0,
    };
    let plan = store
        .notification_plan(
            &settings,
            homefellow_protocol::WallDateTime::parse("2026-12-01T07:00").unwrap(),
            &events,
        )
        .unwrap();
    assert!(
        plan.schedule.iter().all(|n| n.todo != renew)
            && plan.schedule.iter().any(|n| n.todo == both)
    );

    // Ask's to-dos leave it out too, with and without naming the car; when it was last done stays history.
    for args in [
        serde_json::json!({}),
        serde_json::json!({"about": "The Sienna"}),
    ] {
        let text = store
            .lookup("todos", &args, day("2026-12-10"), &events)
            .unwrap()
            .to_text();
        assert!(!text.contains("Renew the Sienna"), "{args}: {text}");
    }
    assert!(store
        .lookup("todos", &serde_json::json!({}), day("2026-12-10"), &events)
        .unwrap()
        .to_text()
        .contains("Wash both cars"));
    // Brought back, it shows again.
    w.store(0).bring_back(&sam(), &sienna, &none()).unwrap();
    let store = &w.devices[0].store;
    let events = store.calendar_events();
    assert!(store
        .today_for_household(day("2026-12-10"), &events)
        .unwrap()
        .iter()
        .any(|d| d.id == renew));
}

/// "Take Biscuit to the groomer", every 8 weeks, last done October 3, tied to an appointment; and "Book
/// Biscuit's grooming" 14 days before it.
fn groomer(appointment: &str) -> (World, RowId, RowId, RowId) {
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
    let time = EventTime {
        starts: Some(s(&format!("{appointment}T10:00"))),
        ends: Some(s(&format!("{appointment}T11:00"))),
        all_day: Some(false),
        time_zone: None,
        repeats: None,
    };
    let event = w
        .store(SAM)
        .add_event_with(
            Who::person(sam()),
            &NewEvent {
                title: "Grooming".into(),
                time,
                place: None,
            },
            &EventFamily::default(),
            &none(),
        )
        .unwrap()
        .event;
    let every = homefellow_protocol::Length::parse("P8W").unwrap();
    let todo = w
        .store(SAM)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Take Biscuit to the groomer".into(),
                timing: Timing::Repeats {
                    every,
                    first_due: None,
                },
                last_done: Some(day("2026-10-03")),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let book = w
        .store(SAM)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Book Biscuit's grooming".into(),
                timing: Timing::BeforeTodo {
                    todo: todo.clone(),
                    days_before: 14,
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(SAM)
        .tie_appointment(&sam(), &todo, Some(&event), &none())
        .unwrap();
    w.sync();
    (w, todo, book, event)
}

fn due_on(w: &World, d: usize, todo: &RowId, today: &str) -> crate::DueTodo {
    let store = &w.devices[d].store;
    store
        .due_on(day(today), &store.calendar_events())
        .unwrap()
        .remove(todo)
        .unwrap()
}

fn appointment(w: &World, d: usize, todo: &RowId) -> Option<String> {
    w.devices[d]
        .store
        .row("todo", todo)
        .unwrap()
        .unwrap()
        .get("appointment")
        .as_text()
        .map(str::to_owned)
}

#[test]
fn skipping_before_the_appointment_unties_it_and_counts_from_the_skip() {
    let (mut w, todo, book, event) = groomer("2026-11-24");
    assert_eq!(
        due_on(&w, SAM, &todo, "2026-11-20").due,
        Some(day("2026-11-24"))
    );
    let skip = w
        .store(SAM)
        .skip(&sam(), &todo, day("2026-11-20"), &none())
        .unwrap();
    // One entry: the skip, and the timing whole with its appointment cleared.
    let entry = w.store(SAM).entry(&skip.entry.unwrap()).unwrap().unwrap();
    assert_eq!(
        entry
            .changes
            .iter()
            .filter(|c| c.line.table() == "todo" && c.line.column().to_text() == "timing")
            .count(),
        1
    );
    let d = due_on(&w, SAM, &todo, "2026-11-20");
    assert_eq!(
        (d.due, d.target, d.last_done),
        (Some(day("2027-01-15")), true, Some(day("2026-10-03")))
    );
    assert_eq!(appointment(&w, SAM, &todo), None);
    assert!(
        w.devices[SAM]
            .store
            .event_view(&event, None)
            .is_ok_and(|v| !v.item.gone),
        "the event itself isn't touched"
    );
    // The booking to-do follows the new round.
    assert_eq!(
        due_on(&w, SAM, &book, "2026-11-20").due,
        Some(day("2027-01-01"))
    );
    // Undone, the round and the appointment are both back.
    w.store(SAM).undo(skip.entry.unwrap(), sam()).unwrap();
    assert_eq!(
        (
            due_on(&w, SAM, &todo, "2026-11-20").due,
            appointment(&w, SAM, &todo)
        ),
        (Some(day("2026-11-24")), Some(event.to_text()))
    );
}

#[test]
fn done_before_the_appointment_unties_it_and_counts_from_the_tick() {
    let (mut w, todo, _, event) = groomer("2026-11-24");
    let tick = w
        .store(SAM)
        .tick(&sam(), &todo, day("2026-11-21"), None, &none())
        .unwrap();
    let d = due_on(&w, SAM, &todo, "2026-11-21");
    assert_eq!(
        (d.due, d.last_done),
        (Some(day("2027-01-16")), Some(day("2026-11-21")))
    );
    assert_eq!(appointment(&w, SAM, &todo), None);
    w.store(SAM).undo(tick.entry.unwrap(), sam()).unwrap();
    assert_eq!(
        (
            due_on(&w, SAM, &todo, "2026-11-21").due,
            appointment(&w, SAM, &todo)
        ),
        (Some(day("2026-11-24")), Some(event.to_text()))
    );
}

#[test]
fn a_tick_or_skip_on_or_after_the_appointments_day_clears_nothing() {
    for (on, skipped) in [
        ("2026-11-24", false),
        ("2026-11-24", true),
        ("2026-11-26", false),
        ("2026-11-26", true),
    ] {
        let (mut w, todo, _, event) = groomer("2026-11-24");
        let done = if skipped {
            w.store(SAM).skip(&sam(), &todo, day(on), &none())
        } else {
            w.store(SAM).tick(&sam(), &todo, day(on), None, &none())
        }
        .unwrap();
        let entry = w.store(SAM).entry(&done.entry.unwrap()).unwrap().unwrap();
        assert_eq!(
            entry
                .changes
                .iter()
                .filter(|c| c.line.table() == "todo")
                .count(),
            0,
            "{on} {skipped}"
        );
        assert_eq!(appointment(&w, SAM, &todo), Some(event.to_text()));
        // The appointment is no longer after "moved on from": the gap counts from the tick, as before.
        assert_eq!(
            due_on(&w, SAM, &todo, on).due,
            crate::rounds::add_days(day(on), 56),
            "{on} {skipped}"
        );
    }
}

#[test]
fn a_skip_and_a_new_appointment_at_once_end_the_same_on_both_phones() {
    let (mut w, todo, _, _) = groomer("2026-11-24");
    let time = EventTime {
        starts: Some(s("2026-11-27T09:00")),
        ends: Some(s("2026-11-27T10:00")),
        all_day: Some(false),
        time_zone: None,
        repeats: None,
    };
    let other = w
        .store(JO)
        .add_event_with(
            Who::person(jo()),
            &NewEvent {
                title: "Grooming, moved".into(),
                time,
                place: None,
            },
            &EventFamily::default(),
            &none(),
        )
        .unwrap()
        .event;
    w.sync();
    // Offline from each other: Sam skips, Jo ties another appointment.
    w.store(SAM)
        .skip(&sam(), &todo, day("2026-11-20"), &none())
        .unwrap();
    w.store(JO)
        .tie_appointment(&jo(), &todo, Some(&other), &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(
        due_on(&w, SAM, &todo, "2026-11-20"),
        due_on(&w, JO, &todo, "2026-11-20")
    );
}
