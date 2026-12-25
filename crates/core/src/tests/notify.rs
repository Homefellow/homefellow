//! What to notify: the morning a to-do starts showing and the day it's due, to its person or every adult, with
//! stable ids and what to cancel.

use homefellow_protocol::{Length, RowId, WallDateTime};

use super::harness::{sam, World};
use super::home::{day, none, person};
use crate::edits::{Field, Refusal};
use crate::home::HouseholdChange;
use crate::notify::{plan, NotifySettings, Why, HORIZON_DAYS};
use crate::todos::{NewTodo, Timing};
use crate::{CoreError, StoredEvents};

fn wall(s: &str) -> WallDateTime {
    WallDateTime::parse(s).unwrap()
}

#[test]
fn notifications_for_my_todos_and_nobodys_if_im_an_adult() {
    let mut w = World::new(&[sam()]);
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                name: Field::Set("The Riveras".into()),
                time_zone: Field::Set("America/Chicago".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let sam_p = person(&mut w, 0, "Sam");
    let jo_p = person(&mut w, 0, "Jo");
    let add = |w: &mut World, t: NewTodo| w.store(0).add_todo(&sam(), &t, &none()).unwrap().id;
    let renew = add(
        &mut w,
        NewTodo {
            title: "Renew".into(),
            who: Some(sam_p.clone()),
            timing: Timing::On {
                due: day("2026-12-31"),
            },
            shows_before: Some(Length::parse("P30D").unwrap()),
            ..Default::default()
        },
    );
    let jos = add(
        &mut w,
        NewTodo {
            title: "Jo's".into(),
            who: Some(jo_p.clone()),
            timing: Timing::On {
                due: day("2026-12-10"),
            },
            ..Default::default()
        },
    );
    let anyone = add(
        &mut w,
        NewTodo {
            title: "Anyone".into(),
            timing: Timing::On {
                due: day("2026-12-05"),
            },
            ..Default::default()
        },
    );
    let far = add(
        &mut w,
        NewTodo {
            title: "Far".into(),
            timing: Timing::On {
                due: day("2027-06-01"),
            },
            ..Default::default()
        },
    );
    let _undated = add(
        &mut w,
        NewTodo {
            title: "Stamps".into(),
            ..Default::default()
        },
    );
    let earlier_today = add(
        &mut w,
        NewTodo {
            title: "Today".into(),
            timing: Timing::On {
                due: day("2026-12-02"),
            },
            ..Default::default()
        },
    );

    let me = NotifySettings {
        person: Some(sam_p.clone()),
        adult: true,
        hour: 8,
        minute: 30,
    };
    let ev = StoredEvents(&w.devices[0].store);
    let store = &w.devices[0].store;
    // It's 9:00 on December 2: today's 8:30 has passed.
    let p = store
        .notification_plan(&me, wall("2026-12-02T09:00"), &ev)
        .unwrap();
    let got: Vec<(RowId, Why, String)> = p
        .schedule
        .iter()
        .map(|n| (n.todo.clone(), n.why, n.at.to_text()))
        .collect();
    assert_eq!(
        got,
        vec![
            (anyone.clone(), Why::Due, "2026-12-05T08:30".into()),
            (renew.clone(), Why::Due, "2026-12-31T08:30".into()),
        ],
        "renew started showing December 1, before now; Jo's and the far one aren't Sam's"
    );
    assert!(p.schedule.iter().all(|n| n.time_zone == "America/Chicago"));
    assert!(!p
        .schedule
        .iter()
        .any(|n| n.todo == far || n.todo == jos || n.todo == earlier_today));
    let renew_alert = &p.schedule[1];
    assert!(!renew_alert.repeats);
    let mut reminder = crate::notify::Reminder {
        revision: renew_alert.revision.clone().unwrap(),
        due: renew_alert.due,
        time_zone: renew_alert.time_zone.clone(),
    };
    let later = day("2026-12-03");
    store
        .check_reminder(&sam_p, &renew, later, &reminder)
        .unwrap();
    assert!(matches!(
        store.check_reminder(&jo_p, &renew, later, &reminder),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    reminder.time_zone = "America/New_York".into();
    assert!(matches!(
        store.check_reminder(&sam_p, &renew, later, &reminder),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    // Earlier, on November 20, the renewal's first showing is scheduled too.
    let p = store
        .notification_plan(&me, wall("2026-11-20T07:00"), &ev)
        .unwrap();
    assert!(p.schedule.iter().any(|n| n.todo == renew
        && n.why == Why::StartsShowing
        && n.at.to_text() == "2026-12-01T08:30"));
    // A child's device hears nothing about nobody's to-dos; Jo's device hears about Jo's.
    let child = NotifySettings {
        person: Some(RowId::random()),
        adult: false,
        hour: 8,
        minute: 0,
    };
    assert!(store
        .notification_plan(&child, wall("2026-12-02T09:00"), &ev)
        .unwrap()
        .schedule
        .is_empty());
    let jo_dev = NotifySettings {
        person: Some(jo_p.clone()),
        adult: true,
        hour: 7,
        minute: 0,
    };
    assert!(store
        .notification_plan(&jo_dev, wall("2026-12-02T09:00"), &ev)
        .unwrap()
        .schedule
        .iter()
        .any(|n| n.todo == jos));

    // Scheduled; then the to-do nobody named is done on another device: its notification is cancelled.
    let first = store
        .notification_plan(&me, wall("2026-12-02T09:00"), &ev)
        .unwrap();
    w.store(0).notifications_scheduled(&first).unwrap();
    let again = w.devices[0]
        .store
        .notification_plan(
            &me,
            wall("2026-12-02T09:00"),
            &StoredEvents(&w.devices[0].store),
        )
        .unwrap();
    assert_eq!(
        again,
        crate::notify::NotifyPlan {
            schedule: first.schedule.clone(),
            cancel: vec![]
        }
    );
    w.store(0)
        .tick(&sam(), &anyone, day("2026-12-02"), None, &none())
        .unwrap();
    let after = w.devices[0]
        .store
        .notification_plan(
            &me,
            wall("2026-12-02T09:00"),
            &StoredEvents(&w.devices[0].store),
        )
        .unwrap();
    assert_eq!(after.cancel, vec![first.schedule[0].id.clone()]);
    assert_eq!(after.schedule.len(), 1);
    // Ids are stable: the same to-do, reason and day give the same id.
    assert_eq!(after.schedule[0].id, first.schedule[1].id);
}

#[test]
fn bounds_and_refusals() {
    let s = NotifySettings {
        person: None,
        adult: true,
        hour: 24,
        minute: 0,
    };
    assert!(matches!(
        plan([], &s, wall("2026-12-02T09:00"), "UTC", &[]),
        Err(CoreError::Refused(Refusal::BadTimeOfDay))
    ));
    let s = NotifySettings {
        person: None,
        adult: true,
        hour: 8,
        minute: 60,
    };
    assert!(matches!(
        plan([], &s, wall("2026-12-02T09:00"), "UTC", &[]),
        Err(CoreError::Refused(Refusal::BadTimeOfDay))
    ));
    // Many to-dos: at most 64, the earliest; nothing past the horizon.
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
    let store = &w.devices[0].store;
    let s = NotifySettings {
        person: None,
        adult: true,
        hour: 8,
        minute: 0,
    };
    // No zone recorded: refused.
    assert!(matches!(
        store.notification_plan(&s, wall("2026-12-02T09:00"), &StoredEvents(store)),
        Err(CoreError::Refused(Refusal::BadTimeZone))
    ));
    let facts: Vec<crate::DueTodo> = (0..100)
        .map(|i| crate::DueTodo {
            id: RowId::random(),
            title: format!("{i}"),
            who: None,
            due: crate::rounds::add_days(day("2026-12-03"), i),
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
    let p = plan(&facts, &s, wall("2026-12-02T09:00"), "UTC", &["old".into()]).unwrap();
    assert_eq!(p.schedule.len(), (HORIZON_DAYS as usize).min(64));
    assert!(p.schedule.iter().all(|n| n.due <= day("2027-01-31")));
    assert_eq!(p.cancel, vec!["old".to_owned()]);
}
