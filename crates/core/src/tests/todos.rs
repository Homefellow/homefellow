//! To-dos' typed functions and what is due: what each saves, refusals, undo, tokens, and known answers from
//! docs/data-model.md and formats section 13.

use homefellow_protocol::{EventStart, EventTime, Kind, Length, RowId, Value};

use super::harness::{jo, sam, World};
use super::home::{day, dog, none, person};
use crate::due::{today_list, DueTodo};
use crate::edits::{Field, Refusal};
use crate::todos::{NewTodo, Timing, TodoChange};
use crate::{CoreError, Done, SaveOptions, StoredEvents, TimingProblem, Write};

fn refused(r: crate::Result<Done>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn len(s: &str) -> Length {
    Length::parse(s).unwrap()
}

fn todo(w: &mut World, d: usize, new: NewTodo) -> RowId {
    let by = w.devices[d].person.clone();
    w.store(d).add_todo(&by, &new, &none()).unwrap().id
}

fn titled(title: &str) -> NewTodo {
    NewTodo {
        title: title.into(),
        ..Default::default()
    }
}

/// Homefellow's own event, on no calendar.
pub(super) fn event(w: &mut World, d: usize, title: &str, starts: &str, ends: &str) -> RowId {
    let time = EventTime {
        starts: Some(EventStart::parse(starts).unwrap()),
        ends: Some(EventStart::parse(ends).unwrap()),
        all_day: Some(!starts.contains('T')),
        time_zone: Some("America/Chicago".into()),
        repeats: None,
    };
    let s = w.save(
        d,
        Kind::Add,
        vec![Write::add(
            "event",
            [("title", Value::text(title)), ("time", time.to_value())],
        )],
    );
    s.ids[0].clone()
}

fn move_event(w: &mut World, d: usize, id: &RowId, starts: &str, ends: &str) {
    let time = EventTime {
        starts: Some(EventStart::parse(starts).unwrap()),
        ends: Some(EventStart::parse(ends).unwrap()),
        all_day: Some(false),
        time_zone: Some("America/Chicago".into()),
        repeats: None,
    };
    w.save(
        d,
        Kind::Edit,
        vec![Write::set("event", id.clone(), [("time", time.to_value())])],
    );
}

fn due(w: &World, d: usize, id: &RowId, today: &str) -> DueTodo {
    let store = &w.devices[d].store;
    store
        .due_on(day(today), &StoredEvents(store))
        .unwrap()
        .remove(id)
        .unwrap()
}

fn lines(w: &mut World, done: &Done) -> usize {
    let e = done.entry.expect("something changed");
    w.store(0).entry(&e).unwrap().unwrap().changes.len()
}

#[test]
fn adding_a_todo_is_one_entry_with_what_its_about_and_undo_takes_it_away() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let jo_p = person(&mut w, 0, "Jo");
    let new = NewTodo {
        title: "Take Biscuit to the groomer".into(),
        who: Some(jo_p.clone()),
        about: vec![biscuit.clone(), biscuit.clone()],
        timing: Timing::Repeats {
            every: len("P8W"),
            first_due: None,
        },
        shows_before: Some(len("P1W")),
        last_done: Some(day("2026-10-03")),
        ..Default::default()
    };
    let done = w.store(0).add_todo(&sam(), &new, &none()).unwrap();
    // title, status, who, shows_before, timing, gone; one todo_about (twice named, once added) with its three
    // lines; one tick with its five.
    assert_eq!(lines(&mut w, &done), 6 + 3 + 5);
    let d = due(&w, 0, &done.id, "2026-11-23");
    assert_eq!(
        (d.due, d.target, d.week_of, d.last_done),
        (
            Some(day("2026-11-28")),
            true,
            Some(day("2026-11-23")),
            Some(day("2026-10-03"))
        )
    );
    assert_eq!(d.about, vec![biscuit]);
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    assert!(w.store(0).todo_facts().unwrap().is_empty());
    // A token saves once.
    let t1 = w
        .store(0)
        .add_todo(&sam(), &titled("Buy stamps"), &SaveOptions::token("t"))
        .unwrap();
    let t2 = w
        .store(0)
        .add_todo(&sam(), &titled("Buy stamps"), &SaveOptions::token("t"))
        .unwrap();
    assert_eq!((t1.id, t1.entry), (t2.id, t2.entry));
    assert_eq!(w.store(0).todo_facts().unwrap().len(), 1);
}

#[test]
fn todo_refusals_are_typed() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    assert_eq!(
        refused(w.store(0).add_todo(&sam(), &titled(" "), &none())),
        Refusal::Blank { field: "title" }
    );
    let for_dog = NewTodo {
        who: Some(biscuit.clone()),
        ..titled("Walk")
    };
    assert_eq!(
        refused(w.store(0).add_todo(&sam(), &for_dog, &none())),
        Refusal::NotA {
            id: biscuit.to_text(),
            wanted: "person"
        }
    );
    let about_nothing = NewTodo {
        about: vec![RowId::random()],
        ..titled("Walk")
    };
    assert!(matches!(
        refused(w.store(0).add_todo(&sam(), &about_nothing, &none())),
        Refusal::NotThere {
            table: "entity",
            ..
        }
    ));
    let no_event = NewTodo {
        timing: Timing::BeforeEvent {
            event: RowId::random(),
            occurrence: None,
            days_before: 2,
        },
        ..titled("Gift")
    };
    assert!(matches!(
        refused(w.store(0).add_todo(&sam(), &no_event, &none())),
        Refusal::NotThere { table: "event", .. }
    ));
    let last_done_once = NewTodo {
        last_done: Some(day("2026-10-01")),
        ..titled("Once")
    };
    assert_eq!(
        refused(w.store(0).add_todo(&sam(), &last_done_once, &none())),
        Refusal::NotRepeating
    );
    let a = todo(&mut w, 0, titled("The grooming"));
    let x = todo(&mut w, 0, titled("Another"));
    let far = Timing::BeforeTodo {
        todo: x,
        days_before: 4000,
    };
    assert!(matches!(
        w.store(0).set_timing(&sam(), &a, &far, &none()),
        Err(CoreError::BadTiming(TimingProblem::DaysBefore))
    ));
    assert_eq!(
        refused(w.store(0).set_timing(
            &sam(),
            &a,
            &Timing::BeforeTodo {
                todo: a.clone(),
                days_before: 1
            },
            &none()
        )),
        Refusal::TimedFromItself
    );
    // Through another: the door refuses the loop.
    let b = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::BeforeTodo {
                todo: a.clone(),
                days_before: 14,
            },
            ..titled("Book it")
        },
    );
    assert!(matches!(
        w.store(0).set_timing(
            &sam(),
            &a,
            &Timing::BeforeTodo {
                todo: b.clone(),
                days_before: 1
            },
            &none()
        ),
        Err(CoreError::TimingLoop { .. })
    ));
    assert_eq!(
        refused(w.store(0).skip(&sam(), &a, day("2026-10-01"), &none())),
        Refusal::NotRepeating
    );
    assert_eq!(
        refused(w.store(0).tie_appointment(&sam(), &a, None, &none())),
        Refusal::NotRepeating
    );
    let blank = TodoChange {
        title: Field::Clear,
        ..Default::default()
    };
    assert_eq!(
        refused(w.store(0).change_todo(&sam(), &a, &blank, &none())),
        Refusal::Blank { field: "title" }
    );
    w.store(0).remove_todo(&sam(), &a, &none()).unwrap();
    assert!(matches!(
        refused(
            w.store(0)
                .tick(&sam(), &a, day("2026-10-01"), None, &none())
        ),
        Refusal::NotThere { table: "todo", .. }
    ));
}

#[test]
fn changes_save_only_what_differs() {
    let mut w = World::new(&[sam()]);
    let jo_p = person(&mut w, 0, "Jo");
    let biscuit = dog(&mut w, 0, "Biscuit");
    let a = todo(&mut w, 0, titled("Buy stamps"));
    let change = TodoChange {
        title: Field::Set("Buy stamps".into()),
        who: Field::Set(jo_p.clone()),
        note: Field::Set("first class".into()),
        ..Default::default()
    };
    let d = w
        .store(0)
        .change_todo(&sam(), &a, &change, &none())
        .unwrap();
    assert_eq!(lines(&mut w, &d), 2);
    assert_eq!(
        w.store(0)
            .change_todo(&sam(), &a, &change, &none())
            .unwrap()
            .entry,
        None
    );
    // About, as a set: one added, then swapped.
    let d = w
        .store(0)
        .set_todo_about(&sam(), &a, std::slice::from_ref(&biscuit), &none())
        .unwrap();
    assert_eq!(lines(&mut w, &d), 3);
    assert_eq!(
        w.store(0)
            .set_todo_about(&sam(), &a, std::slice::from_ref(&biscuit), &none())
            .unwrap()
            .entry,
        None
    );
    let d = w
        .store(0)
        .set_todo_about(&sam(), &a, std::slice::from_ref(&jo_p), &none())
        .unwrap();
    assert_eq!(lines(&mut w, &d), 4);
    assert_eq!(
        w.store(0).todo_facts().unwrap()[&a].about,
        vec![jo_p.clone()]
    );
    // Undoing the swap brings Biscuit back.
    w.store(0).undo(d.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(0).todo_facts().unwrap()[&a].about, vec![biscuit]);
    // Timing is one line, whichever way it's set.
    let d = w
        .store(0)
        .set_timing(
            &sam(),
            &a,
            &Timing::On {
                due: day("2027-03-31"),
            },
            &none(),
        )
        .unwrap();
    assert_eq!(lines(&mut w, &d), 1);
    assert_eq!(
        w.store(0)
            .set_timing(
                &sam(),
                &a,
                &Timing::On {
                    due: day("2027-03-31")
                },
                &none()
            )
            .unwrap()
            .entry,
        None
    );
    w.store(0)
        .set_timing(&sam(), &a, &Timing::None, &none())
        .unwrap();
    assert_eq!(due(&w, 0, &a, "2027-01-01").due, None);
}

#[test]
fn ticks_skips_and_not_needed_each_taken_back() {
    let mut w = World::new(&[sam(), jo()]);
    let stamps = todo(&mut w, 0, titled("Buy stamps"));
    let sam_tick = w
        .store(0)
        .tick(&sam(), &stamps, day("2026-12-02"), None, &none())
        .unwrap();
    assert!(due(&w, 0, &stamps, "2026-12-02").done);
    // Sam ticking the same day again saves nothing; Jo's tick is its own row.
    assert_eq!(
        w.store(0)
            .tick(&sam(), &stamps, day("2026-12-02"), None, &none())
            .unwrap()
            .entry,
        None
    );
    let jo_tick = w
        .store(0)
        .tick(&jo(), &stamps, day("2026-12-02"), None, &none())
        .unwrap();
    assert_ne!(jo_tick.id, sam_tick.id);
    // Taking Sam's back leaves Jo's standing.
    w.store(0)
        .take_back_tick(&sam(), &sam_tick.id, &none())
        .unwrap();
    assert!(due(&w, 0, &stamps, "2026-12-02").done);
    w.store(0).undo(jo_tick.entry.unwrap(), jo()).unwrap();
    assert!(!due(&w, 0, &stamps, "2026-12-02").done);
    // Not needed ends it, and reopening takes that back.
    w.store(0).not_needed(&sam(), &stamps, &none()).unwrap();
    assert!(!due(&w, 0, &stamps, "2026-12-02").open);
    assert_eq!(
        w.store(0)
            .not_needed(&sam(), &stamps, &none())
            .unwrap()
            .entry,
        None
    );
    w.store(0).reopen(&sam(), &stamps, &none()).unwrap();
    assert!(due(&w, 0, &stamps, "2026-12-02").open);
    // A tick with a token, delivered twice, is one tick.
    let t1 = w
        .store(0)
        .tick(
            &sam(),
            &stamps,
            day("2026-12-03"),
            None,
            &SaveOptions::token("tick"),
        )
        .unwrap();
    let t2 = w
        .store(0)
        .tick(
            &sam(),
            &stamps,
            day("2026-12-03"),
            None,
            &SaveOptions::token("tick"),
        )
        .unwrap();
    assert_eq!((t1.id, t1.entry), (t2.id, t2.entry));
    assert_eq!(w.store(0).todo_facts().unwrap()[&stamps].ticks.len(), 1);
}

#[test]
fn a_retried_noop_keeps_its_tick_id_even_after_correction() {
    let mut w = World::new(&[sam()]);
    let todo = todo(&mut w, 0, titled("Buy stamps"));
    let on = day("2026-12-02");
    let tick = w.store(0).tick(&sam(), &todo, on, None, &none()).unwrap();
    let token = SaveOptions::token("on-the-list-already");
    let duplicate = w.store(0).tick(&sam(), &todo, on, None, &token).unwrap();
    assert_eq!(duplicate.id, tick.id);
    assert!(duplicate.entry.is_none());
    w.store(0)
        .take_back_tick(&sam(), &tick.id, &none())
        .unwrap();
    let retry = w.store(0).tick(&sam(), &todo, on, None, &token).unwrap();
    assert_eq!(retry.id, tick.id);
    assert!(retry.entry.is_none() && retry.repeated);
    assert!(w.store(0).todo_ticks(&todo).unwrap().is_empty());
    // A personal copy never becomes an automation by calling its method.
    assert_eq!(
        refused(
            w.store(0)
                .tick_from_hub("Home hub", &todo, on, None, &token)
        ),
        Refusal::ChildsDevice
    );
}

#[test]
fn the_grooming_example_end_to_end() {
    // docs/data-model.md: groomed October 3, every eight weeks, booking two weeks before, an appointment on
    // December 2.
    let mut w = World::new(&[jo()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let groom = todo(
        &mut w,
        0,
        NewTodo {
            title: "Take Biscuit to the groomer".into(),
            about: vec![biscuit.clone()],
            timing: Timing::Repeats {
                every: len("P8W"),
                first_due: None,
            },
            shows_before: Some(len("P1W")),
            last_done: Some(day("2026-10-03")),
            ..Default::default()
        },
    );
    let book = todo(
        &mut w,
        0,
        NewTodo {
            title: "Book Biscuit's grooming".into(),
            timing: Timing::BeforeTodo {
                todo: groom.clone(),
                days_before: 14,
            },
            ..Default::default()
        },
    );
    // October 3: next grooming the week of November 23; booking due November 14.
    let g = due(&w, 0, &groom, "2026-10-04");
    assert_eq!(
        (g.due, g.target, g.week_of, g.showing),
        (
            Some(day("2026-11-28")),
            true,
            Some(day("2026-11-23")),
            false
        )
    );
    let b = due(&w, 0, &book, "2026-10-04");
    assert_eq!(
        (b.due, b.done, b.target, b.showing),
        (Some(day("2026-11-14")), false, false, false)
    );
    // November 14: booking shows; the grooming shows from November 21 (a week ahead).
    let store = &w.devices[0].store;
    let today: Vec<RowId> = store
        .today_for_household(day("2026-11-14"), &StoredEvents(store))
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(today, vec![book.clone()]);
    // Jo books December 2 at 10, ticks the booking and ties the grooming to the appointment.
    let appt = event(
        &mut w,
        0,
        "Grooming",
        "2026-12-02T10:00",
        "2026-12-02T11:00",
    );
    w.store(0)
        .tick(&jo(), &book, day("2026-11-14"), None, &none())
        .unwrap();
    w.store(0)
        .tie_appointment(&jo(), &groom, Some(&appt), &none())
        .unwrap();
    let g = due(&w, 0, &groom, "2026-11-15");
    assert_eq!(
        (g.due, g.target, g.week_of),
        (Some(day("2026-12-02")), false, None)
    );
    assert!(due(&w, 0, &book, "2026-11-15").done);
    // The groomer moves it to December 4: the to-do follows.
    move_event(&mut w, 0, &appt, "2026-12-04T10:00", "2026-12-04T11:00");
    assert_eq!(
        due(&w, 0, &groom, "2026-11-15").due,
        Some(day("2026-12-04"))
    );
    // December 4: Jo takes him and ticks it. Next is the week of January 25, counted from December 4 (January
    // 29); booking is due again on January 15 and isn't done for this round.
    w.store(0)
        .tick(&jo(), &groom, day("2026-12-04"), None, &none())
        .unwrap();
    let g = due(&w, 0, &groom, "2026-12-05");
    assert_eq!(
        (g.due, g.target, g.week_of, g.last_done),
        (
            Some(day("2027-01-29")),
            true,
            Some(day("2027-01-25")),
            Some(day("2026-12-04"))
        )
    );
    let b = due(&w, 0, &book, "2026-12-05");
    assert_eq!((b.due, b.done), (Some(day("2027-01-15")), false));
    // Setting the timing again (still repeating) keeps the appointment, which no longer counts anyway.
    w.store(0)
        .set_timing(
            &jo(),
            &groom,
            &Timing::Repeats {
                every: len("P6W"),
                first_due: None,
            },
            &none(),
        )
        .unwrap();
    assert_eq!(
        w.store(0).todo_facts().unwrap()[&groom].timing.appointment,
        Some(appt)
    );
    assert_eq!(
        due(&w, 0, &groom, "2026-12-05").due,
        Some(day("2027-01-15"))
    );
}

#[test]
fn month_ends_a_skipped_round_and_a_first_due_date() {
    let mut w = World::new(&[sam()]);
    let filter = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::Repeats {
                every: len("P1M"),
                first_due: None,
            },
            last_done: Some(day("2027-01-31")),
            ..titled("Replace the filter")
        },
    );
    assert_eq!(
        due(&w, 0, &filter, "2027-02-01").due,
        Some(day("2027-02-28"))
    );
    w.store(0)
        .tick(&sam(), &filter, day("2027-02-28"), None, &none())
        .unwrap();
    // A month after February 28 is March 28: the day of the month is kept from the latest tick.
    assert_eq!(
        due(&w, 0, &filter, "2027-03-01").due,
        Some(day("2027-03-28"))
    );
    // A skipped round: groomed October 3, skipped November 28. Next is eight weeks after the skip; last done
    // stays October 3.
    let groom = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::Repeats {
                every: len("P8W"),
                first_due: None,
            },
            last_done: Some(day("2026-10-03")),
            ..titled("Groom")
        },
    );
    w.store(0)
        .skip(&sam(), &groom, day("2026-11-28"), &none())
        .unwrap();
    let g = due(&w, 0, &groom, "2026-11-29");
    assert_eq!(
        (g.due, g.last_done),
        (Some(day("2027-01-23")), Some(day("2026-10-03")))
    );
    // Its gap goes with it, for a page's rhythm.
    assert_eq!(g.repeats_every, Some(len("P8W")));
    // Never done: the first due date; neither (only by turning a to-do with no ticks into a repeating one, or
    // from an older device, since adding one so is refused): undated, and showing.
    let new = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::Repeats {
                every: len("P3M"),
                first_due: Some(day("2027-02-01")),
            },
            ..titled("Check the alarm")
        },
    );
    assert_eq!(due(&w, 0, &new, "2026-12-01").due, Some(day("2027-02-01")));
    let descale = NewTodo {
        timing: Timing::Repeats {
            every: len("P3M"),
            first_due: None,
        },
        ..titled("Descale")
    };
    assert_eq!(
        refused(w.store(0).add_todo(&sam(), &descale, &none())),
        Refusal::RepeatsUndated
    );
    let undated = todo(&mut w, 0, titled("Descale"));
    w.store(0)
        .set_timing(&sam(), &undated, &descale.timing, &none())
        .unwrap();
    let u = due(&w, 0, &undated, "2026-12-01");
    assert_eq!((u.due, u.showing, u.target), (None, true, false));
}

#[test]
fn a_todo_timed_from_an_event_moves_with_it() {
    let mut w = World::new(&[jo()]);
    let party = event(
        &mut w,
        0,
        "Alex's birthday party",
        "2026-12-12T14:00",
        "2026-12-12T16:00",
    );
    let gift = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::BeforeEvent {
                event: party.clone(),
                occurrence: None,
                days_before: 2,
            },
            ..titled("Buy a gift")
        },
    );
    assert_eq!(due(&w, 0, &gift, "2026-12-01").due, Some(day("2026-12-10")));
    move_event(&mut w, 0, &party, "2026-12-19T14:00", "2026-12-19T16:00");
    let g = due(&w, 0, &gift, "2026-12-18");
    assert_eq!((g.due, g.overdue), (Some(day("2026-12-17")), true));
    // An event that's removed leaves the to-do undated.
    w.save(0, Kind::Edit, vec![Write::gone("event", party.clone())]);
    assert_eq!(due(&w, 0, &gift, "2026-12-18").due, None);
}

#[test]
fn todos_timed_from_each_other_on_two_devices_lose_the_later_link() {
    let mut w = World::new(&[sam(), jo()]);
    let a = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::On {
                due: day("2027-01-10"),
            },
            ..titled("A")
        },
    );
    let b = todo(&mut w, 0, titled("B"));
    w.sync();
    // Offline, Sam times A from B and, a moment later, Jo times B from A.
    w.store(0)
        .set_timing(
            &sam(),
            &a,
            &Timing::BeforeTodo {
                todo: b.clone(),
                days_before: 1,
            },
            &none(),
        )
        .unwrap();
    w.advance(10);
    w.store(1)
        .set_timing(
            &jo(),
            &b,
            &Timing::BeforeTodo {
                todo: a.clone(),
                days_before: 1,
            },
            &none(),
        )
        .unwrap();
    w.sync();
    w.assert_converged();
    // Jo's link is later and ignored: B has no date, so neither has A.
    for d in 0..2 {
        assert_eq!(due(&w, d, &b, "2027-01-01").due, None);
        assert_eq!(due(&w, d, &a, "2027-01-01").due, None);
    }
    // Giving B a date of its own dates A from it.
    w.store(1)
        .set_timing(
            &jo(),
            &b,
            &Timing::On {
                due: day("2027-01-20"),
            },
            &none(),
        )
        .unwrap();
    w.sync();
    assert_eq!(due(&w, 0, &a, "2027-01-01").due, Some(day("2027-01-19")));
}

#[test]
fn todays_list_is_what_needs_you_dated_first() {
    let mut w = World::new(&[sam()]);
    let sam_p = person(&mut w, 0, "Sam");
    let jo_p = person(&mut w, 0, "Jo");
    let mine = todo(
        &mut w,
        0,
        NewTodo {
            who: Some(sam_p.clone()),
            timing: Timing::On {
                due: day("2026-12-05"),
            },
            ..titled("Renew")
        },
    );
    let theirs = todo(
        &mut w,
        0,
        NewTodo {
            who: Some(jo_p.clone()),
            timing: Timing::On {
                due: day("2026-12-01"),
            },
            ..titled("Jo's")
        },
    );
    let anyone_late = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::On {
                due: day("2026-11-30"),
            },
            ..titled("Late")
        },
    );
    let undated = todo(&mut w, 0, titled("Buy stamps"));
    let later = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::On {
                due: day("2027-01-30"),
            },
            shows_before: Some(len("P2W")),
            ..titled("Later")
        },
    );
    let soon = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::On {
                due: day("2026-12-14"),
            },
            shows_before: Some(len("P2W")),
            ..titled("Soon")
        },
    );
    let store = &w.devices[0].store;
    let ev = StoredEvents(store);
    let mine_list: Vec<RowId> = store
        .today_for(&sam_p, day("2026-12-05"), &ev)
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(
        mine_list,
        vec![
            anyone_late.clone(),
            mine.clone(),
            soon.clone(),
            undated.clone()
        ]
    );
    let all: Vec<RowId> = store
        .today_for_household(day("2026-12-05"), &ev)
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(
        all,
        vec![anyone_late.clone(), theirs, mine.clone(), soon, undated]
    );
    let late = store.due_on(day("2026-12-05"), &ev).unwrap();
    assert!(late[&anyone_late].overdue && !late[&mine].overdue && !late[&later].showing);
    assert_eq!(late[&later].shows_from, Some(day("2027-01-16")));
    // The pure list from the same facts.
    assert_eq!(today_list(late.into_values(), Some(&jo_p)).len(), 4);
}

#[test]
fn a_late_failure_in_a_todo_edit_keeps_the_whole_private_plan() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let plan = NewTodo {
        private: true,
        ..titled("Book grooming")
    };
    let id = todo(&mut w, 0, plan);
    let before = w.store(0).todo_facts().unwrap();
    assert!(before[&id].private);
    let mut change = TodoChange {
        title: Field::Set("Grooming".into()),
        note: Field::Set("Ask about bath".into()),
        private: Some(false),
        timing: Some(Timing::On {
            due: day("2026-12-14"),
        }),
        about: Some(vec![biscuit.clone(), RowId::random()]),
        ..Default::default()
    };
    assert!(w
        .store(0)
        .change_todo(&sam(), &id, &change, &none())
        .is_err());
    assert_eq!(w.store(0).todo_facts().unwrap(), before);
    let token = SaveOptions::token("one-change");
    change.about = Some(vec![biscuit.clone(), biscuit.clone()]);
    let edited = w
        .store(0)
        .change_todo(&sam(), &id, &change, &token)
        .unwrap();
    assert_eq!(lines(&mut w, &edited), 4 + 3);
    let retry = w
        .store(0)
        .change_todo(&sam(), &id, &change, &token)
        .unwrap();
    assert!(retry.repeated);
    assert_eq!(retry.entry, edited.entry);
    let after = w.store(0).todo_facts().unwrap();
    assert_eq!(after[&id].about, [biscuit]);
    assert!(!after[&id].private);
    assert_eq!(after[&id].timing.due, Some(day("2026-12-14")));
    w.store(0).undo(edited.entry.unwrap(), sam()).unwrap();
    let restored = w.store(0).todo_facts().unwrap();
    assert!(restored[&id].private);
    assert_eq!(restored[&id].title, "Book grooming");
    assert!(restored[&id].about.is_empty());
    assert!(restored[&id].timing.due.is_none());
}

#[test]
fn keeping_a_completed_task_preserves_credit_and_checks_the_sheet_inside_the_save() {
    let mut w = World::new(&[sam()]);
    let by = person(&mut w, 0, "Jo");
    let id = todo(&mut w, 0, titled("Buy stamps"));
    let first = w.store(0).todo_revision(&id).unwrap();
    let done = day("2026-12-14");
    let tick = w
        .store(0)
        .tick(&sam(), &id, done, Some(&by), &none())
        .unwrap();
    let mut change = TodoChange {
        revision: Some(first.clone()),
        timing: Some(Timing::On {
            due: day("2026-12-21"),
        }),
        keep_done: true,
        ..Default::default()
    };
    assert_eq!(
        refused(w.store(0).change_todo(&sam(), &id, &change, &none())),
        Refusal::RecordChanged
    );
    assert_eq!(
        refused(w.store(0).remove_todo_if(&sam(), &id, &first, &none())),
        Refusal::RecordChanged
    );
    change.revision = Some(w.store(0).todo_revision(&id).unwrap());
    let token = SaveOptions::token("keep-done");
    let saved = w
        .store(0)
        .change_todo(&sam(), &id, &change, &token)
        .unwrap();
    assert!(
        w.store(0)
            .change_todo(&sam(), &id, &change, &token)
            .unwrap()
            .repeated
    );
    let ticks = w.store(0).rows("todo_done", false).unwrap();
    assert_eq!(ticks.len(), 1);
    assert_ne!(ticks[0].id, tick.id.to_text());
    assert_eq!(ticks[0].get("by").as_text(), Some(by.to_text().as_str()));
    assert_eq!(ticks[0].get("on").as_text(), Some("2026-12-14"));
    assert!(due(&w, 0, &id, "2026-12-21").done);
    w.store(0).undo(saved.entry.unwrap(), sam()).unwrap();
    assert_eq!(
        w.store(0).rows("todo_done", false).unwrap()[0].id,
        tick.id.to_text()
    );
    assert!(w.store(0).todo_facts().unwrap()[&id].timing.due.is_none());

    let repeat = TodoChange {
        revision: Some(w.store(0).todo_revision(&id).unwrap()),
        timing: Some(Timing::Repeats {
            every: len("P1W"),
            first_due: None,
        }),
        last_done: Some(done),
        ..Default::default()
    };
    let saved = w
        .store(0)
        .change_todo(&sam(), &id, &repeat, &none())
        .unwrap();
    assert_eq!(due(&w, 0, &id, "2026-12-20").due, Some(day("2026-12-21")));
    w.store(0).undo(saved.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(0).rows("todo_done", false).unwrap().len(), 1);
}

#[test]
fn a_reviewed_correction_restores_every_tick_but_takes_one_round_back_at_a_time() {
    let mut w = World::new(&[sam()]);
    let jo_p = person(&mut w, 0, "Jo");
    let biscuit = dog(&mut w, 0, "Biscuit");
    let one = todo(&mut w, 0, titled("Post cards"));
    let early = day("2026-12-02");
    let late = day("2026-12-04");
    w.store(0).tick(&sam(), &one, early, None, &none()).unwrap();
    w.store(0)
        .tick(&sam(), &one, late, Some(&jo_p), &none())
        .unwrap();
    let mut edit = TodoChange {
        done_by: Field::Set(biscuit),
        revision: Some(w.store(0).todo_revision(&one).unwrap()),
        ..Default::default()
    };
    let both = w.store(0).todo_ticks(&one).unwrap();
    assert!(w
        .store(0)
        .change_todo(&sam(), &one, &edit, &none())
        .is_err());
    assert_eq!(w.store(0).todo_ticks(&one).unwrap(), both);
    edit.done_by = Field::Set(sam());
    let token = SaveOptions::token("credit");
    let saved = w.store(0).change_todo(&sam(), &one, &edit, &token).unwrap();
    assert_eq!(
        saved.entry,
        w.store(0)
            .change_todo(&sam(), &one, &edit, &token)
            .unwrap()
            .entry
    );
    let after = w.store(0).todo_ticks(&one).unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!((after[0].on, &after[0].by), (late, &Some(sam())));
    edit.done_by = Field::Clear;
    assert_eq!(
        refused(w.store(0).change_todo(&sam(), &one, &edit, &none())),
        Refusal::RecordChanged
    );
    w.store(0).undo(saved.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(0).todo_ticks(&one).unwrap(), both);
    edit.timing = Some(Timing::None);
    assert_eq!(
        refused(w.store(0).change_todo(&sam(), &one, &edit, &none())),
        Refusal::OutOfRange { field: "done_by" }
    );
    assert_eq!(w.store(0).todo_ticks(&one).unwrap(), both);

    let repeat = todo(
        &mut w,
        0,
        NewTodo {
            timing: Timing::Repeats {
                every: len("P1W"),
                first_due: Some(early),
            },
            ..titled("Water the plants")
        },
    );
    w.store(0)
        .tick(&sam(), &repeat, early, None, &none())
        .unwrap();
    w.store(0).skip(&sam(), &repeat, late, &none()).unwrap();
    let mut edit = TodoChange {
        done_by: Field::Set(jo_p),
        revision: Some(w.store(0).todo_revision(&repeat).unwrap()),
        ..Default::default()
    };
    assert_eq!(
        refused(w.store(0).change_todo(&sam(), &repeat, &edit, &none())),
        Refusal::OutOfRange { field: "done_by" }
    );
    edit.done_by = Field::Clear;
    let history = w.store(0).todo_ticks(&repeat).unwrap();
    assert!(history[0].skipped);
    let saved = w
        .store(0)
        .change_todo(&sam(), &repeat, &edit, &none())
        .unwrap();
    assert_eq!(w.store(0).todo_ticks(&repeat).unwrap(), history[1..]);
    w.store(0).undo(saved.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(0).todo_ticks(&repeat).unwrap(), history);
}

#[test]
fn late_tasks_follow_confirmed_deletion_and_undo_in_either_order() {
    use crate::notify::{plan, NotifySettings};
    use homefellow_protocol::WallDateTime;
    use serde_json::json;
    let today = day("2026-12-01");
    for first in [0, 1] {
        let mut w = World::new(&[sam(), jo()]);
        let pet = dog(&mut w, 0, "Biscuit");
        let live = person(&mut w, 0, "Nora");
        w.sync();
        let deleted = w
            .store(0)
            .delete_entity(&sam(), &pet, &none())
            .unwrap()
            .entry
            .unwrap();
        let mut add = |title, about| {
            todo(
                &mut w,
                1,
                NewTodo {
                    about,
                    timing: Timing::On { due: today },
                    ..titled(title)
                },
            )
        };
        let own = add("Grooming", vec![pet.clone()]);
        let shared = add("Family walk", vec![pet.clone(), live.clone()]);
        let general = add("Buy milk", vec![]);
        let notifications = |st: &crate::Store| {
            let due = st.due_on(today, &StoredEvents(st)).unwrap();
            plan(
                due.values(),
                &NotifySettings {
                    person: Some(jo()),
                    adult: true,
                    hour: 9,
                    minute: 0,
                },
                WallDateTime::parse("2026-12-01T07:00").unwrap(),
                "America/Chicago",
                &[],
            )
            .unwrap()
        };
        assert!(notifications(w.store(1))
            .schedule
            .iter()
            .any(|a| a.todo == own));
        w.send(first);
        w.sync();
        w.restart(1, 1);
        w.assert_converged();
        for d in &w.devices {
            let st = &d.store;
            let ev = StoredEvents(st);
            let due = st.due_on(today, &ev).unwrap();
            assert!(due[&own].about_gone && due[&own].about.is_empty());
            assert!(due[&own].open && !due[&own].showing);
            assert_eq!(due[&shared].about, vec![live.clone()]);
            let shown = st.today_for_household(today, &ev).unwrap();
            assert!(!shown.iter().any(|t| t.id == own));
            assert!(shown.iter().any(|t| t.id == shared));
            assert!(shown.iter().any(|t| t.id == general));
            assert!(!notifications(st).schedule.iter().any(|a| a.todo == own));
            for (name, args) in [
                ("todos", json!({})),
                ("search", json!({"words":"grooming"})),
            ] {
                let answer = st.lookup(name, &args, today, &ev).unwrap();
                assert!(!answer.to_text().contains("Grooming"), "{answer:?}");
            }
        }
        w.store(0).undo(deleted, sam()).unwrap();
        w.sync();
        w.assert_converged();
        for d in &w.devices {
            let facts = d.store.todo_facts().unwrap();
            assert!(!facts[&own].about_gone);
            assert_eq!(facts[&own].about, vec![pet.clone()]);
            assert!(facts[&shared].about.contains(&pet));
            assert!(notifications(&d.store)
                .schedule
                .iter()
                .any(|a| a.todo == own));
        }
    }
}

#[test]
fn late_tasks_are_not_hidden_while_a_subject_is_in_transit() {
    let mut w = World::new(&[sam(), jo(), super::harness::eli()]);
    let pet = dog(&mut w, 0, "Biscuit");
    w.send(0);
    w.collect(1);
    let id = todo(
        &mut w,
        1,
        NewTodo {
            about: vec![pet.clone()],
            ..titled("Walk")
        },
    );
    w.send(1);
    let task = w.mailbox.last().unwrap().clone();
    super::harness::deliver(w.store(2), &[task]);
    let facts = w.store(2).todo_facts().unwrap();
    assert!(!facts[&id].about_gone);
    assert_eq!(facts[&id].about, vec![pet]);
    w.sync();
    w.assert_converged();
}
