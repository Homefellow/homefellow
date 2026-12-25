//! The fixes from the package's review, each as a test that fails without it, including the reviewer's own
//! cases ported here and the five breakages its mutation run found uncaught.

use homefellow_protocol::{EventStart, EventTime, FullDate, Kind, Length, RowId, Value};
use serde_json::json;

use super::harness::{jo, sam, World};
use super::home::{add, day, dog, none, person, provider};
use super::todos::event;
use crate::due::{EventState, Occurrence, Occurrences, Stopped};
use crate::edits::{Field, Refusal};
use crate::home::{
    AnimalFields, HouseholdChange, KindFields, PersonFields, ProviderFields, VehicleFields,
};
use crate::notify::{plan, NotifySettings, MAX_SCHEDULED};
use crate::todos::{NewTodo, Timing, TodoChange, MAX_CHAIN};
use crate::{CoreError, DueTodo, SaveOptions, StoredEvents, Write};

fn len(s: &str) -> Length {
    Length::parse(s).unwrap()
}

fn refused<T: std::fmt::Debug>(r: crate::Result<T>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn todo(w: &mut World, title: &str, timing: Timing) -> RowId {
    w.store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: title.into(),
                timing,
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id
}

fn due(w: &World, id: &RowId, today: &str) -> DueTodo {
    let s = &w.devices[0].store;
    s.due_on(day(today), &StoredEvents(s))
        .unwrap()
        .remove(id)
        .unwrap()
}

fn set_event(w: &mut World, id: &RowId, column: &str, value: Value) {
    w.save(
        0,
        Kind::Edit,
        vec![Write::set("event", id.clone(), [(column, value)])],
    );
}

// 1. last_done answers about the upkeep, every run.

#[test]
fn last_done_answers_about_the_grooming_not_booking_it_every_run() {
    for _ in 0..20 {
        let mut w = World::new(&[jo()]);
        let biscuit = dog(&mut w, 0, "Biscuit");
        let groom = w
            .store(0)
            .add_todo(
                &jo(),
                &NewTodo {
                    title: "Take Biscuit to the groomer".into(),
                    about: vec![biscuit.clone()],
                    timing: Timing::Repeats {
                        every: len("P8W"),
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
            .store(0)
            .add_todo(
                &jo(),
                &NewTodo {
                    title: "Book Biscuit's grooming".into(),
                    about: vec![biscuit.clone()],
                    timing: Timing::BeforeTodo {
                        todo: groom.clone(),
                        days_before: 14,
                    },
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .id;
        w.store(0)
            .tick(&jo(), &book, day("2026-11-14"), None, &none())
            .unwrap();
        w.store(0)
            .tick(&jo(), &groom, day("2026-12-02"), None, &none())
            .unwrap();
        let s = &w.devices[0].store;
        // Whole words: the to-do's own word ("groomer"), as the model passes it.
        for q in ["Biscuit groomer", "groomer Biscuit", "groomer"] {
            let a = s
                .lookup(
                    "last_done",
                    &json!({ "what": q }),
                    day("2026-12-10"),
                    &StoredEvents(s),
                )
                .unwrap();
            assert_eq!(
                a.matched.as_deref(),
                Some(format!("{q} → Take Biscuit to the groomer").as_str()),
                "{q}"
            );
            assert_eq!(a.result["last_done"], "2026-12-02");
            assert_eq!(a.result["before_it"]["title"], "Book Biscuit's grooming");
        }
    }
}

#[test]
fn two_close_answers_are_both_given() {
    let mut w = World::new(&[jo()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let whiskers = add(
        &mut w,
        0,
        "Whiskers",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("cat".into()),
            ..Default::default()
        }),
    );
    for (name, pet, last) in [
        ("Groom Biscuit", &biscuit, "2026-10-03"),
        ("Groom Whiskers", &whiskers, "2026-11-01"),
    ] {
        w.store(0)
            .add_todo(
                &jo(),
                &NewTodo {
                    title: name.into(),
                    about: vec![pet.clone()],
                    timing: Timing::Repeats {
                        every: len("P8W"),
                        first_due: None,
                    },
                    last_done: Some(day(last)),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
    }
    let s = &w.devices[0].store;
    let a = s
        .lookup(
            "last_done",
            &json!("groom"),
            day("2026-12-01"),
            &StoredEvents(s),
        )
        .unwrap();
    assert_eq!(
        a.matched.as_deref(),
        Some("groom → Groom Biscuit or Groom Whiskers")
    );
    let c = a.result["candidates"].as_array().unwrap();
    assert_eq!(
        (c[0]["last_done"].as_str(), c[1]["last_done"].as_str()),
        (Some("2026-10-03"), Some("2026-11-01"))
    );
    // Naming the pet settles it.
    let a = s
        .lookup(
            "last_done",
            &json!("grooming Whiskers"),
            day("2026-12-01"),
            &StoredEvents(s),
        )
        .unwrap();
    assert_eq!(a.result["todo"], "Groom Whiskers");
}

// 3. Names made of filler words or symbols, and the reviewer's search table.

#[test]
fn the_reviewers_search_table() {
    let mut w = World::new(&[sam()]);
    let p = |w: &mut World, n: &str, role: &str| {
        add(
            w,
            0,
            n,
            KindFields::Person(PersonFields {
                role: Field::Set(role.into()),
                ..Default::default()
            }),
        )
    };
    let animal = |w: &mut World, n: &str, kind: &str| {
        add(
            w,
            0,
            n,
            KindFields::Animal(AnimalFields {
                kind: Field::Set(kind.into()),
                ..Default::default()
            }),
        )
    };
    let vehicle = |w: &mut World, n: &str| {
        add(
            w,
            0,
            n,
            KindFields::Vehicle(VehicleFields {
                kind: Field::Set("car".into()),
                ..Default::default()
            }),
        )
    };
    let sam_e = p(&mut w, "Sam", "adult");
    let jo_e = p(&mut w, "Jo", "adult");
    let eli = p(&mut w, "Eli", "child");
    p(&mut w, "Nora", "child");
    let an = p(&mut w, "An", "other");
    let my = p(&mut w, "My", "other");
    let will = p(&mut w, "Will", "other");
    let biscuit = animal(&mut w, "Biscuit", "dog");
    let honda = vehicle(&mut w, "the Honda");
    let sienna = vehicle(&mut w, "the Sienna");
    w.store(0)
        .mark_gone(&sam(), &sienna, None, Some("sold"), &none())
        .unwrap();
    let paws = provider(&mut w, 0, "Paws & Claws", "vet");
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "groomer", &none())
        .unwrap();
    let lee = provider(&mut w, 0, "Dr. Lee", "dentist");
    let patel = provider(&mut w, 0, "Dr. Patel", "doctor");
    w.store(0)
        .add_use(&sam(), Some(&eli), &patel, "doctor", &none())
        .unwrap();
    let comcast = provider(&mut w, 0, "Comcast", "internet");
    w.store(0)
        .add_use(&sam(), None, &comcast, "internet", &none())
        .unwrap();
    let jose = p(&mut w, "José", "other");
    let fish = animal(&mut w, "🐟", "fish");
    let cjk = p(&mut w, "山田太郎", "other");
    w.store(0)
        .add_other_name(&sam(), &jo_e, "Mom", &none())
        .unwrap();
    w.store(0)
        .add_other_name(&sam(), &sam_e, "Dad", &none())
        .unwrap();
    let cases: Vec<(&str, &RowId)> = vec![
        ("dr lee", &lee),
        ("Dr. Lee", &lee),
        ("lee", &lee),
        ("DR LEE'S", &lee),
        ("drlee", &lee),
        ("Doctor Lee", &lee),
        ("paws and claws", &paws),
        ("paws", &paws),
        ("Paws&Claws", &paws),
        ("claws", &paws),
        ("paws claws vet", &paws),
        ("biscut", &biscuit),
        ("Biscuit the dog", &biscuit),
        ("the dog", &biscuit),
        ("our dog", &biscuit),
        ("dog", &biscuit),
        ("the pet", &biscuit),
        ("the vet", &paws),
        ("vet", &paws),
        ("Biscuit's vet", &paws),
        ("biscuits vet", &paws),
        ("the groomer", &paws),
        ("Biscuit's groomer", &paws),
        ("the car", &honda),
        ("honda", &honda),
        ("the honda", &honda),
        ("sienna", &sienna),
        ("the Sienna", &sienna),
        ("the pediatrician", &patel),
        ("Eli's doctor", &patel),
        ("eli's pediatrician", &patel),
        ("the doctor", &patel),
        ("the dentist", &lee),
        ("the internet company", &comcast),
        ("wifi", &comcast),
        ("internet", &comcast),
        ("our internet provider", &comcast),
        ("jose", &jose),
        ("JOSÉ", &jose),
        ("Jose\u{301}", &jose),
        ("mom", &jo_e),
        ("Mom's", &jo_e),
        ("dad", &sam_e),
        ("sam", &sam_e),
        ("Sam Rivera", &sam_e),
        ("An", &an),
        ("My", &my),
        ("will", &will),
        ("🐟", &fish),
        ("the fish", &fish),
        ("山田太郎", &cjk),
        ("山田", &cjk),
        ("eli", &eli),
        ("Elí", &eli),
    ];
    let mut misses = Vec::new();
    for (q, want) in &cases {
        let f = w.store(0).find(q, 5).unwrap();
        if f.first().map(|g| &g.id) != Some(*want) {
            misses.push(format!(
                "{q:?}: {:?}",
                f.iter()
                    .map(|x| (x.name.clone(), x.score))
                    .collect::<Vec<_>>()
            ));
        }
    }
    assert!(misses.is_empty(), "{misses:#?}");
}

#[test]
fn gone_entities_come_after_every_one_that_isnt_even_a_weaker_match() {
    let mut w = World::new(&[sam()]);
    let old = dog(&mut w, 0, "Biscuit");
    w.store(0)
        .mark_gone(&sam(), &old, None, Some("died"), &none())
        .unwrap();
    let new = dog(&mut w, 0, "Biscuit Two");
    let found = w.store(0).find("Biscuit", 5).unwrap();
    assert_eq!(
        found.iter().map(|f| f.id.clone()).collect::<Vec<_>>(),
        vec![new, old]
    );
    assert!(
        found[1].score > found[0].score,
        "the gone one matched better and still comes last"
    );
}

// 5. Done since the timing was last set.

#[test]
fn a_repeating_todo_changed_to_a_date_is_not_done_by_its_old_ticks() {
    let mut w = World::new(&[sam()]);
    let g = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Groom".into(),
                timing: Timing::Repeats {
                    every: len("P8W"),
                    first_due: None,
                },
                last_done: Some(day("2026-10-03")),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(0)
        .set_timing(
            &sam(),
            &g,
            &Timing::On {
                due: day("2027-02-02"),
            },
            &none(),
        )
        .unwrap();
    assert!(!due(&w, &g, "2026-12-01").done);
    let s = &w.devices[0].store;
    assert!(s
        .today_for_household(day("2027-02-02"), &StoredEvents(s))
        .unwrap()
        .iter()
        .any(|x| x.id == g));
    // Ticked now, it's done.
    w.advance(1000);
    w.store(0)
        .tick(&sam(), &g, day("2026-12-01"), None, &none())
        .unwrap();
    assert!(due(&w, &g, "2026-12-01").done);
    // Its date moved again: the tick was before, so it's open again.
    w.advance(1000);
    w.store(0)
        .set_timing(
            &sam(),
            &g,
            &Timing::On {
                due: day("2027-03-03"),
            },
            &none(),
        )
        .unwrap();
    assert!(!due(&w, &g, "2026-12-01").done);
    // Undoing that timing change makes the tick count again.
    let last = w
        .store(0)
        .set_timing(
            &sam(),
            &g,
            &Timing::On {
                due: day("2027-04-04"),
            },
            &none(),
        )
        .unwrap();
    w.store(0).undo(last.entry.unwrap(), sam()).unwrap();
    assert!(
        !due(&w, &g, "2026-12-01").done,
        "the March timing still stands, after the tick"
    );
}

// 6. Before a repeating event with no occurrence named: the next occurrence, each time round.

/// The stored events, with one event repeating every year on its start's month and day.
struct Yearly<'a> {
    stored: StoredEvents<'a>,
    event: RowId,
    month: u32,
    day: u32,
}

impl Occurrences for Yearly<'_> {
    fn day_of(&self, e: &RowId, o: Option<&EventStart>) -> crate::Result<Option<FullDate>> {
        self.stored.day_of(e, o)
    }
    fn between(&self, from: FullDate, to: FullDate) -> crate::Result<Vec<Occurrence>> {
        self.stored.between(from, to)
    }
    fn state(&self, e: &RowId) -> crate::Result<EventState> {
        self.stored.state(e)
    }
    fn repeats(&self, e: &RowId) -> crate::Result<bool> {
        Ok(*e == self.event || self.stored.repeats(e)?)
    }
    fn next_on_or_after(&self, e: &RowId, from: FullDate) -> crate::Result<Option<FullDate>> {
        if *e != self.event {
            return self.stored.next_on_or_after(e, from);
        }
        let this = FullDate::new(from.year(), self.month, self.day).ok();
        Ok(match this {
            Some(d) if d >= from => Some(d),
            _ => FullDate::new(from.year() + 1, self.month, self.day).ok(),
        })
    }
}

#[test]
fn a_week_before_elis_birthday_comes_round_every_year() {
    let mut w = World::new(&[sam()]);
    // The world's clock is December 2, 2026: that's when the timing is set.
    let birthday = event(&mut w, 0, "Eli's birthday", "2018-05-09", "2018-05-10");
    set_event(
        &mut w,
        &birthday,
        "time",
        EventTime {
            starts: Some(EventStart::parse("2018-05-09").unwrap()),
            ends: Some(EventStart::parse("2018-05-10").unwrap()),
            all_day: Some(true),
            time_zone: Some("America/Chicago".into()),
            repeats: Some("FREQ=YEARLY".into()),
        }
        .to_value(),
    );
    let present = todo(
        &mut w,
        "Buy Eli a present",
        Timing::BeforeEvent {
            event: birthday.clone(),
            occurrence: None,
            days_before: 7,
        },
    );
    let s = &w.devices[0].store;
    let ev = Yearly {
        stored: StoredEvents(s),
        event: birthday.clone(),
        month: 5,
        day: 9,
    };
    let d = s
        .due_on(day("2027-01-01"), &ev)
        .unwrap()
        .remove(&present)
        .unwrap();
    assert_eq!(
        (d.due, d.overdue, d.done),
        (Some(day("2027-05-02")), false, false)
    );
    // Ticked the day it's due: next year's.
    w.store(0)
        .tick(&sam(), &present, day("2027-05-02"), None, &none())
        .unwrap();
    let s = &w.devices[0].store;
    let ev = Yearly {
        stored: StoredEvents(s),
        event: birthday.clone(),
        month: 5,
        day: 9,
    };
    let d = s
        .due_on(day("2027-05-03"), &ev)
        .unwrap()
        .remove(&present)
        .unwrap();
    assert_eq!((d.due, d.done), (Some(day("2028-05-02")), false));
    // It can be skipped, like any to-do that comes round.
    assert!(w
        .store(0)
        .skip(&sam(), &present, day("2027-05-03"), &none())
        .is_ok());
    // A named occurrence stays a single date.
    let y2030 = todo(
        &mut w,
        "Party 2030",
        Timing::BeforeEvent {
            event: birthday.clone(),
            occurrence: Some(EventStart::parse("2030-05-09").unwrap()),
            days_before: 7,
        },
    );
    assert_eq!(due(&w, &y2030, "2026-12-02").due, Some(day("2030-05-02")));
}

// Stopped, with the reason.

#[test]
fn a_todo_timed_from_something_ended_stops_showing_and_says_why() {
    let mut w = World::new(&[sam()]);
    let party = event(
        &mut w,
        0,
        "Alex's party",
        "2026-12-12T14:00",
        "2026-12-12T16:00",
    );
    let gift = todo(
        &mut w,
        "Buy a gift",
        Timing::BeforeEvent {
            event: party.clone(),
            occurrence: None,
            days_before: 2,
        },
    );
    let a = todo(
        &mut w,
        "A",
        Timing::On {
            due: day("2026-12-20"),
        },
    );
    let b = todo(
        &mut w,
        "B",
        Timing::BeforeTodo {
            todo: a.clone(),
            days_before: 1,
        },
    );
    set_event(&mut w, &party, "status", Value::text("cancelled"));
    w.store(0).not_needed(&sam(), &a, &none()).unwrap();
    let g = due(&w, &gift, "2026-12-11");
    assert_eq!(
        (g.stopped, g.showing, g.overdue),
        (Some(Stopped::EventCancelled), false, false)
    );
    assert_eq!(due(&w, &b, "2026-12-30").stopped, Some(Stopped::TodoEnded));
    let s = &w.devices[0].store;
    let today: Vec<RowId> = s
        .today_for_household(day("2026-12-30"), &StoredEvents(s))
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert!(!today.contains(&gift) && !today.contains(&b));
    // Still listed with all to-dos.
    assert!(s
        .due_on(day("2026-12-30"), &StoredEvents(s))
        .unwrap()
        .contains_key(&gift));
    w.save(0, Kind::Edit, vec![Write::gone("event", party.clone())]);
    assert_eq!(
        due(&w, &gift, "2026-12-11").stopped,
        Some(Stopped::EventGone)
    );
}

// 7. The first due date is a day; weeks start on the household's day.

#[test]
fn a_first_due_date_is_a_day_and_the_week_starts_on_the_households_day() {
    let mut w = World::new(&[sam()]);
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                name: Field::Set("R".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let first = todo(
        &mut w,
        "Check the alarm",
        Timing::Repeats {
            every: len("P3M"),
            first_due: Some(day("2027-01-31")),
        },
    );
    let d = due(&w, &first, "2027-01-01");
    assert_eq!(
        (d.due, d.target, d.week_of),
        (Some(day("2027-01-31")), false, None)
    );
    let groom = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Groom".into(),
                timing: Timing::Repeats {
                    every: len("P8W"),
                    first_due: None,
                },
                last_done: Some(day("2026-10-03")),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    // November 28, 2026 is a Saturday: the week of Monday the 23rd, or of Sunday the 22nd.
    assert_eq!(
        due(&w, &groom, "2026-11-01").week_of,
        Some(day("2026-11-23"))
    );
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                week_starts: Field::Set("sunday".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    assert_eq!(
        due(&w, &groom, "2026-11-01").week_of,
        Some(day("2026-11-22"))
    );
    assert!(matches!(
        w.store(0).set_household(
            &sam(),
            &HouseholdChange {
                week_starts: Field::Set("friday".into()),
                ..Default::default()
            },
            &none()
        ),
        Err(CoreError::UnknownWord { .. })
    ));
}

// 8. Chains: at most eight deep when made; any chain that exists dated in full.

#[test]
fn a_chain_longer_than_eight_is_refused_and_any_chain_is_dated_in_full() {
    let mut w = World::new(&[sam()]);
    let mut ids = vec![todo(
        &mut w,
        "t0",
        Timing::On {
            due: day("2027-06-30"),
        },
    )];
    for i in 1..=MAX_CHAIN {
        let prev = ids[i - 1].clone();
        ids.push(todo(
            &mut w,
            &format!("t{i}"),
            Timing::BeforeTodo {
                todo: prev,
                days_before: 1,
            },
        ));
    }
    let count = w.store(0).clock_state().unwrap().1;
    let last = ids.last().unwrap().clone();
    assert_eq!(
        refused(w.store(0).add_todo(
            &sam(),
            &NewTodo {
                title: "t9".into(),
                timing: Timing::BeforeTodo {
                    todo: last,
                    days_before: 1
                },
                ..Default::default()
            },
            &none()
        )),
        Refusal::ChainTooLong { max: MAX_CHAIN }
    );
    // Joining two chains into one too long is refused too: t0 timed from the end of another chain of one.
    let other = todo(
        &mut w,
        "x",
        Timing::On {
            due: day("2027-07-30"),
        },
    );
    let count2 = w.store(0).clock_state().unwrap().1;
    assert_eq!(
        refused(w.store(0).set_timing(
            &sam(),
            &ids[0],
            &Timing::BeforeTodo {
                todo: other,
                days_before: 1
            },
            &none()
        )),
        Refusal::ChainTooLong { max: MAX_CHAIN }
    );
    assert_eq!(w.store(0).clock_state().unwrap().1, count2);
    assert!(count < count2);
    // A chain of 80 made through the bare door (as another device could): every link dated.
    let mut chain = vec![todo(
        &mut w,
        "c0",
        Timing::On {
            due: day("2027-06-30"),
        },
    )];
    for i in 1..80 {
        let prev = chain[i - 1].clone();
        let id = todo(&mut w, &format!("c{i}"), Timing::None);
        let t = homefellow_protocol::TodoTiming {
            before_todo: Some(prev),
            days_before: Some(1),
            ..Default::default()
        };
        w.save(
            0,
            Kind::Edit,
            vec![Write::set("todo", id.clone(), [("timing", t.to_value())])],
        );
        chain.push(id);
    }
    let s = &w.devices[0].store;
    let all = s.due_on(day("2026-11-23"), &StoredEvents(s)).unwrap();
    for (i, id) in chain.iter().enumerate() {
        assert_eq!(
            all[id].due,
            crate::rounds::add_days(day("2027-06-30"), -(i as i64)),
            "link {i}"
        );
    }
}

// 9. Every saving function hands back its first save when its token comes again.

#[test]
fn every_saving_function_repeats_with_its_first_entry() {
    let mut w = World::new(&[sam()]);
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                name: Field::Set("R".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let biscuit = dog(&mut w, 0, "Biscuit");
    let paws = provider(&mut w, 0, "Paws", "vet");
    let walk = todo(&mut w, "Walk", Timing::None);
    let groom = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Groom".into(),
                timing: Timing::Repeats {
                    every: len("P8W"),
                    first_due: Some(day("2026-12-20")),
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let appt = event(
        &mut w,
        0,
        "Grooming",
        "2026-12-12T10:00",
        "2026-12-12T11:00",
    );
    let note = w
        .store(0)
        .add_note(&sam(), &biscuit, day("2026-11-01"), "x", &none())
        .unwrap()
        .id;
    let mut n = 0;
    let mut twice =
        |w: &mut World,
         f: &dyn Fn(&mut crate::Store, &SaveOptions) -> crate::Result<crate::Done>| {
            n += 1;
            let opts = SaveOptions::token(&format!("tok-{n}"));
            let a = f(w.store(0), &opts).unwrap();
            let b = f(w.store(0), &opts).unwrap();
            assert!(a.entry.is_some(), "call {n} saved nothing");
            assert_eq!(
                (a.entry, b.entry, b.repeated),
                (a.entry, a.entry, true),
                "call {n}"
            );
        };
    twice(&mut w, &|s, o| {
        s.set_todo_about(&sam(), &walk, std::slice::from_ref(&biscuit), o)
    });
    twice(&mut w, &|s, o| {
        s.change_todo(
            &sam(),
            &walk,
            &TodoChange {
                title: Field::Set("Walk him".into()),
                ..Default::default()
            },
            o,
        )
    });
    twice(&mut w, &|s, o| {
        s.set_timing(
            &sam(),
            &walk,
            &Timing::On {
                due: day("2027-01-01"),
            },
            o,
        )
    });
    twice(&mut w, &|s, o| {
        s.tie_appointment(&sam(), &groom, Some(&appt), o)
    });
    twice(&mut w, &|s, o| s.not_needed(&sam(), &walk, o));
    twice(&mut w, &|s, o| s.reopen(&sam(), &walk, o));
    twice(&mut w, &|s, o| {
        s.tick(&sam(), &walk, day("2026-12-01"), None, o)
    });
    twice(&mut w, &|s, o| s.skip(&sam(), &groom, day("2026-12-01"), o));
    twice(&mut w, &|s, o| {
        s.set_detail(&sam(), &biscuit, "microchip", &Value::text("1"), o)
    });
    twice(&mut w, &|s, o| {
        s.set_free_detail(&sam(), &biscuit, "Toy", "ball", o)
    });
    twice(&mut w, &|s, o| {
        s.remove_detail(&sam(), &biscuit, "free:Toy", o)
    });
    twice(&mut w, &|s, o| {
        s.add_use(&sam(), Some(&biscuit), &paws, "vet", o)
    });
    twice(&mut w, &|s, o| {
        s.change_note(&sam(), &note, None, Some("y"), o)
    });
    twice(&mut w, &|s, o| s.remove_note(&sam(), &note, o));
    twice(&mut w, &|s, o| s.mark_gone(&sam(), &paws, None, None, o));
    twice(&mut w, &|s, o| s.bring_back(&sam(), &paws, o));
    twice(&mut w, &|s, o| {
        s.set_household(
            &sam(),
            &HouseholdChange {
                address: Field::Set("1 Elm".into()),
                ..Default::default()
            },
            o,
        )
    });
    twice(&mut w, &|s, o| {
        s.change_entity(
            &sam(),
            &biscuit,
            &crate::EntityChange {
                name: Field::Set("Biscy".into()),
                ..Default::default()
            },
            o,
        )
    });
    twice(&mut w, &|s, o| s.remove_todo(&sam(), &walk, o));
}

// 10. Smaller fixes.

#[test]
fn timings_and_appointments_refuse_events_that_have_ended() {
    let mut w = World::new(&[sam()]);
    let cancelled = event(&mut w, 0, "Off", "2026-12-12T14:00", "2026-12-12T16:00");
    set_event(&mut w, &cancelled, "status", Value::text("cancelled"));
    let removed = event(&mut w, 0, "Trip", "2026-12-20", "2026-12-21");
    w.save(0, Kind::Edit, vec![Write::gone("event", removed.clone())]);
    let single = event(&mut w, 0, "Dentist", "2026-12-14T09:00", "2026-12-14T10:00");
    for e in [&cancelled, &removed] {
        let t = NewTodo {
            title: "x".into(),
            timing: Timing::BeforeEvent {
                event: e.clone(),
                occurrence: None,
                days_before: 0,
            },
            ..Default::default()
        };
        assert_eq!(
            refused(w.store(0).add_todo(&sam(), &t, &none())),
            Refusal::EventEnded
        );
    }
    let occ = NewTodo {
        title: "x".into(),
        timing: Timing::BeforeEvent {
            event: single,
            occurrence: Some(EventStart::parse("2031-01-01T10:00").unwrap()),
            days_before: 0,
        },
        ..Default::default()
    };
    assert_eq!(
        refused(w.store(0).add_todo(&sam(), &occ, &none())),
        Refusal::NotARepeatingEvent
    );
    let groom = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Groom".into(),
                timing: Timing::Repeats {
                    every: len("P8W"),
                    first_due: Some(day("2026-12-20")),
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    assert_eq!(
        refused(
            w.store(0)
                .tie_appointment(&sam(), &groom, Some(&cancelled), &none())
        ),
        Refusal::EventEnded
    );
}

#[test]
fn a_cancelled_appointment_no_longer_counts() {
    let mut w = World::new(&[sam()]);
    let groom = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Groom".into(),
                timing: Timing::Repeats {
                    every: len("P8W"),
                    first_due: None,
                },
                last_done: Some(day("2026-10-03")),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let appt = event(
        &mut w,
        0,
        "Grooming",
        "2026-12-02T10:00",
        "2026-12-02T11:00",
    );
    w.store(0)
        .tie_appointment(&sam(), &groom, Some(&appt), &none())
        .unwrap();
    assert_eq!(due(&w, &groom, "2026-11-15").due, Some(day("2026-12-02")));
    set_event(&mut w, &appt, "status", Value::text("cancelled"));
    let g = due(&w, &groom, "2026-11-15");
    assert_eq!((g.due, g.target), (Some(day("2026-11-28")), true));
}

#[test]
fn the_same_job_said_by_two_people_shows_once() {
    let mut w = World::new(&[sam(), jo()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let paws = provider(&mut w, 0, "Paws & Claws", "vet");
    w.sync();
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    w.store(1)
        .add_use(&jo(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    for d in 0..2 {
        let s = &w.devices[d].store;
        let page = s
            .entity_page(&biscuit, day("2026-12-01"), &StoredEvents(s))
            .unwrap()
            .unwrap();
        assert_eq!(page.providers.len(), 1);
        let paws_page = s
            .entity_page(&paws, day("2026-12-01"), &StoredEvents(s))
            .unwrap()
            .unwrap();
        assert_eq!(paws_page.looks_after.len(), 1);
    }
}

#[test]
fn short_accounts_are_masked_whole() {
    let mut w = World::new(&[sam()]);
    let water = add(
        &mut w,
        0,
        "Waterworks",
        KindFields::Provider(ProviderFields {
            does: Field::Set("water".into()),
            account: Field::Set("4471".into()),
            ..Default::default()
        }),
    );
    let _ = water;
    let s = &w.devices[0].store;
    for (name, args) in [
        ("entity_page", json!("Waterworks")),
        (
            "history",
            json!({ "name": "Waterworks", "field": "account" }),
        ),
    ] {
        let t = s
            .lookup(name, &args, day("2026-12-01"), &StoredEvents(s))
            .unwrap()
            .to_text();
        assert!(!t.contains("4471"), "{name}: {t}");
    }
}

#[test]
fn lookups_stay_fast_on_an_entity_with_very_large_details() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let big = "x".repeat(8000);
    let writes: Vec<(String, Value)> = (0..125)
        .map(|i| (format!("details/free:Fact {i}"), Value::text(&big)))
        .collect();
    w.save(
        0,
        Kind::Edit,
        vec![Write::Set {
            table: "entity".into(),
            row: biscuit.clone(),
            values: writes,
        }],
    );
    for i in 0..120 {
        w.store(0)
            .add_todo(
                &sam(),
                &NewTodo {
                    title: format!("Chore {i}"),
                    about: vec![biscuit.clone()],
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
        w.store(0)
            .add_note(
                &sam(),
                &biscuit,
                day("2026-11-01"),
                &format!("Note {i}"),
                &none(),
            )
            .unwrap();
    }
    let s = &w.devices[0].store;
    let start = std::time::Instant::now();
    for (name, args) in [
        ("last_done", json!("Biscuit chore 7")),
        ("last_done", json!("groomed")),
        ("todos", json!({ "about": "Biscuit" })),
        ("entity_page", json!("Biscuit")),
    ] {
        let a = s
            .lookup(name, &args, day("2026-12-01"), &StoredEvents(s))
            .unwrap();
        assert!(a.to_text().len() <= crate::lookups::MAX_ANSWER);
    }
    assert!(
        start.elapsed() < std::time::Duration::from_secs(1),
        "took {:?}",
        start.elapsed()
    );
}

// The breakages the mutation run found uncaught.

#[test]
fn notifications_are_capped_at_64_the_earliest() {
    let facts: Vec<DueTodo> = (0..300)
        .map(|i| DueTodo {
            id: RowId::random(),
            title: format!("{i}"),
            who: None,
            due: crate::rounds::add_days(day("2026-12-03"), i % 30),
            target: false,
            week_of: None,
            shows_from: None,
            showing: false,
            overdue: false,
            done: false,
            repeats: false,
            last_done: None,
            repeats_every: None,
            open: true,
            stopped: None,
            about_gone: false,
            private: false,
            about: vec![],
        })
        .collect();
    let s = NotifySettings {
        person: None,
        adult: true,
        hour: 8,
        minute: 0,
    };
    let p = plan(
        &facts,
        &s,
        homefellow_protocol::WallDateTime::parse("2026-12-02T09:00").unwrap(),
        "UTC",
        &[],
    )
    .unwrap();
    assert_eq!(p.schedule.len(), MAX_SCHEDULED);
    let latest = p.schedule.iter().map(|n| n.due).max().unwrap();
    assert!(latest <= day("2026-12-09"), "the earliest are kept");
}

#[test]
fn the_todos_lookup_leaves_out_ones_not_needed() {
    let mut w = World::new(&[sam()]);
    let a = todo(&mut w, "Buy stamps", Timing::None);
    todo(&mut w, "Post the parcel", Timing::None);
    w.store(0).not_needed(&sam(), &a, &none()).unwrap();
    let s = &w.devices[0].store;
    let r = s
        .lookup("todos", &json!({}), day("2026-12-01"), &StoredEvents(s))
        .unwrap();
    let titles: Vec<&str> = r.result["todos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Post the parcel"]);
}

// A tick on someone's behalf.

#[test]
fn a_tick_can_be_recorded_for_someone_else() {
    let mut w = World::new(&[sam()]);
    let jo_e = person(&mut w, 0, "Jo");
    let biscuit = dog(&mut w, 0, "Biscuit");
    let t = todo(&mut w, "Walk", Timing::None);
    let d = w
        .store(0)
        .tick(&sam(), &t, day("2026-12-01"), Some(&jo_e), &none())
        .unwrap();
    assert_eq!(
        w.row(0, "todo_done", &d.id).unwrap().get("by"),
        &Value::from(&jo_e)
    );
    assert_eq!(
        refused(
            w.store(0)
                .tick(&sam(), &t, day("2026-12-02"), Some(&biscuit), &none())
        ),
        Refusal::NotA {
            id: biscuit.to_text(),
            wanted: "person"
        }
    );
    // Sam can undo the tick he recorded.
    w.store(0).undo(d.entry.unwrap(), sam()).unwrap();
    assert!(!due(&w, &t, "2026-12-01").done);
}

#[test]
fn the_stand_in_calendar_keeps_the_interfaces_promises() {
    let mut w = World::new(&[sam()]);
    let appt = event(
        &mut w,
        0,
        "Grooming",
        "2026-12-02T10:00",
        "2026-12-02T11:00",
    );
    let s = &w.devices[0].store;
    assert_eq!(
        StoredEvents(s).day_of(&appt, None).unwrap(),
        Some(day("2026-12-02"))
    );
    assert_eq!(StoredEvents(s).state(&appt).unwrap(), EventState::Happening);
    set_event(&mut w, &appt, "status", Value::text("cancelled"));
    let s = &w.devices[0].store;
    // A cancelled event has no day, and isn't listed between dates.
    assert_eq!(StoredEvents(s).day_of(&appt, None).unwrap(), None);
    assert_eq!(StoredEvents(s).state(&appt).unwrap(), EventState::Cancelled);
    assert!(StoredEvents(s)
        .between(day("2026-12-01"), day("2026-12-03"))
        .unwrap()
        .is_empty());
    assert_eq!(
        StoredEvents(s).state(&RowId::random()).unwrap(),
        EventState::Gone
    );
}

#[test]
fn a_moved_date_replaces_its_notification_and_marking_nothing_gone_is_refused() {
    let mut w = World::new(&[sam()]);
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                name: Field::Set("R".into()),
                time_zone: Field::Set("UTC".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let t = todo(
        &mut w,
        "Renew",
        Timing::On {
            due: day("2026-12-10"),
        },
    );
    let me = NotifySettings {
        person: None,
        adult: true,
        hour: 8,
        minute: 0,
    };
    let now = homefellow_protocol::WallDateTime::parse("2026-12-02T09:00").unwrap();
    let first = {
        let s = &w.devices[0].store;
        s.notification_plan(&me, now, &StoredEvents(s)).unwrap()
    };
    w.store(0).notifications_scheduled(&first).unwrap();
    w.store(0)
        .set_timing(
            &sam(),
            &t,
            &Timing::On {
                due: day("2026-12-12"),
            },
            &none(),
        )
        .unwrap();
    let moved = {
        let s = &w.devices[0].store;
        s.notification_plan(&me, now, &StoredEvents(s)).unwrap()
    };
    assert_eq!(moved.cancel, vec![first.schedule[0].id.clone()]);
    assert_ne!(moved.schedule[0].id, first.schedule[0].id);
    assert!(matches!(
        refused(
            w.store(0)
                .mark_gone(&sam(), &RowId::random(), None, None, &none())
        ),
        Refusal::NotThere {
            table: "entity",
            ..
        }
    ));
}
