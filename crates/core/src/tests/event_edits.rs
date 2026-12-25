//! Typed changes to events: an event added with who it's for in one entry; Homefellow's own events changed and
//! removed, a calendar's refused; the family's lines on any event; two devices colliding; and typed changes
//! that name a field they don't have.

use homefellow_protocol::{EventStart, EventTime, Kind, RowId};

use super::calendar::{cal, ev, full, take, JO, SAM};
use super::harness::{eli, jo, sam, t, World};
use crate::edits::{from_json, Field, Refusal};
use crate::events::{EventFamily, OwnEventChange, MAX_FOR};
use crate::home::HouseholdChange;
use crate::todos::{NewTodo, TodoChange};
use crate::{CoreError, NewEvent, SaveOptions, Who, Write};

fn nora() -> RowId {
    RowId::from_bytes([0x40; 16])
}

fn household() -> World {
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
    for (id, name) in [(eli(), "Eli"), (nora(), "Nora")] {
        w.save(
            SAM,
            Kind::Add,
            vec![Write::add_with_id(
                "entity",
                id,
                [("type", t("person")), ("name", t(name))],
            )],
        );
    }
    w.sync();
    w
}

fn time(starts: &str, ends: &str, repeats: Option<&str>) -> EventTime {
    EventTime {
        starts: Some(EventStart::parse(starts).unwrap()),
        ends: Some(EventStart::parse(ends).unwrap()),
        all_day: Some(false),
        time_zone: Some("America/Chicago".into()),
        repeats: repeats.map(str::to_owned),
    }
}

fn dentist() -> NewEvent {
    NewEvent {
        title: "Dentist".into(),
        time: time("2026-12-09T09:00", "2026-12-09T10:00", None),
        place: None,
    }
}

fn for_whom(w: &World, d: usize, event: &RowId) -> Vec<String> {
    let mut v: Vec<String> = w.devices[d]
        .store
        .rows("event_for", false)
        .unwrap()
        .iter()
        .filter(|r| r.get("event") == &t(&event.to_text()))
        .map(|r| r.get("entity").as_text().unwrap().to_owned())
        .collect();
    v.sort();
    v
}

fn refusal<T: std::fmt::Debug>(r: crate::Result<T>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn an_event_added_for_two_people_is_one_entry_and_one_undo() {
    let mut w = household();
    let family = EventFamily {
        for_whom: vec![eli(), nora(), eli()],
        kind: Some("appointment".into()),
        note: Some("Bring the forms".into()),
    };
    let added = w
        .store(SAM)
        .add_event_with(
            Who::person(sam()),
            &dentist(),
            &family,
            &SaveOptions::token("add-1"),
        )
        .unwrap();
    let entry = added.saved.entry.clone().unwrap();
    assert_eq!(
        entry
            .changes
            .iter()
            .filter(|c| c.line.table() == "event_for")
            .count(),
        6,
        "two rows (event, entity, gone each) in the event's entry"
    );
    let row = w.row(SAM, "event", &added.event).unwrap();
    assert_eq!(
        (row.get("kind"), row.get("note")),
        (&t("appointment"), &t("Bring the forms"))
    );
    assert_eq!(
        for_whom(&w, SAM, &added.event),
        [nora().to_text(), eli().to_text()]
    );
    // The same command again saves nothing more.
    assert!(
        w.store(SAM)
            .add_event_with(
                Who::person(sam()),
                &dentist(),
                &family,
                &SaveOptions::token("add-1")
            )
            .unwrap()
            .saved
            .repeated
    );
    w.sync();
    assert_eq!(for_whom(&w, JO, &added.event).len(), 2);
    // One undo takes back the event and who it's for.
    w.store(SAM).undo(entry.id, sam()).unwrap();
    w.sync();
    for d in [SAM, JO] {
        assert!(w.row(d, "event", &added.event).is_none());
        assert!(for_whom(&w, d, &added.event).is_empty());
    }
    w.assert_converged();
    // Refused: someone who isn't there, too many, a note too long, a kind not on the list.
    let ghost = EventFamily {
        for_whom: vec![RowId::random()],
        ..Default::default()
    };
    assert!(matches!(
        refusal(w.store(SAM).add_event_with(
            Who::person(sam()),
            &dentist(),
            &ghost,
            &SaveOptions::default()
        )),
        Refusal::NotThere { .. }
    ));
    let crowd = EventFamily {
        for_whom: (0..=MAX_FOR as u8)
            .map(|i| RowId::from_bytes([i; 16]))
            .collect(),
        ..Default::default()
    };
    assert!(matches!(
        refusal(w.store(SAM).add_event_with(
            Who::person(sam()),
            &dentist(),
            &crowd,
            &SaveOptions::default()
        )),
        Refusal::TooMany { .. }
    ));
    let long = EventFamily {
        note: Some("x".repeat(9000)),
        ..Default::default()
    };
    assert!(matches!(
        refusal(w.store(SAM).add_event_with(
            Who::person(sam()),
            &dentist(),
            &long,
            &SaveOptions::default()
        )),
        Refusal::TooLong { .. }
    ));
    let odd = EventFamily {
        kind: Some("party_time".into()),
        ..Default::default()
    };
    assert!(matches!(
        w.store(SAM).add_event_with(
            Who::person(sam()),
            &dentist(),
            &odd,
            &SaveOptions::default()
        ),
        Err(CoreError::UnknownWord { .. })
    ));
}

#[test]
fn homefellows_own_event_is_changed_and_removed_and_a_calendars_is_refused() {
    let mut w = household();
    let own = w
        .store(SAM)
        .add_event(Who::person(sam()), &dentist(), &SaveOptions::default())
        .unwrap()
        .event;
    let s = w.store(SAM);
    let renamed = s
        .change_own_event(
            &sam(),
            &own,
            &OwnEventChange {
                title: Field::Set("Dentist (Eli)".into()),
                place: Field::Set("Dr. Lee".into()),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    let moved = OwnEventChange {
        time: Some(time("2026-12-10T09:00", "2026-12-10T10:00", None)),
        repeats: Field::Set("FREQ=MONTHLY".into()),
        ..Default::default()
    };
    s.change_own_event(&sam(), &own, &moved, &SaveOptions::default())
        .unwrap();
    let row = w.row(SAM, "event", &own).unwrap();
    assert_eq!(
        (
            row.get("title"),
            row.get("place"),
            row.get("starts"),
            row.get("repeats")
        ),
        (
            &t("Dentist (Eli)"),
            &t("Dr. Lee"),
            &t("2026-12-10T09:00"),
            &t("FREQ=MONTHLY")
        )
    );
    // The repeat alone, and taking it away.
    let s = w.store(SAM);
    s.change_own_event(
        &sam(),
        &own,
        &OwnEventChange {
            repeats: Field::Clear,
            ..Default::default()
        },
        &SaveOptions::default(),
    )
    .unwrap();
    assert_eq!(
        w.row(SAM, "event", &own).unwrap().get("repeats"),
        &homefellow_protocol::Value::Null
    );
    // Refusals.
    let s = w.store(SAM);
    assert!(matches!(
        refusal(s.change_own_event(
            &sam(),
            &own,
            &OwnEventChange {
                title: Field::Clear,
                ..Default::default()
            },
            &SaveOptions::default()
        )),
        Refusal::Blank { .. }
    ));
    assert!(matches!(
        refusal(s.change_own_event(
            &sam(),
            &own,
            &OwnEventChange {
                repeats: Field::Set("FREQ=HOURLY".into()),
                ..Default::default()
            },
            &SaveOptions::default()
        )),
        Refusal::BadRepeat
    ));
    let backwards = OwnEventChange {
        time: Some(time("2026-12-10T10:00", "2026-12-10T09:00", None)),
        ..Default::default()
    };
    assert!(matches!(
        refusal(s.change_own_event(&sam(), &own, &backwards, &SaveOptions::default())),
        Refusal::BadEventTime
    ));
    assert!(matches!(
        refusal(s.change_own_event(
            &sam(),
            &RowId::random(),
            &OwnEventChange::default(),
            &SaveOptions::default()
        )),
        Refusal::NotThere { .. }
    ));
    // Undoing the rename puts the title back.
    w.store(SAM).undo(renamed.entry.unwrap(), sam()).unwrap();
    assert_eq!(
        w.row(SAM, "event", &own).unwrap().get("title"),
        &t("Dentist")
    );
    // Removed: gone; once more with the same token, nothing more.
    let gone = w
        .store(SAM)
        .remove_own_event(&sam(), &own, &SaveOptions::token("rm"))
        .unwrap();
    assert!(gone.entry.is_some());
    assert!(
        w.store(SAM)
            .remove_own_event(&sam(), &own, &SaveOptions::token("rm"))
            .unwrap()
            .repeated
    );
    assert_eq!(
        w.row(SAM, "event", &own).unwrap().get("gone"),
        &homefellow_protocol::Value::Bool(true)
    );
    // An event on a calendar: its lines are the calendar's.
    let on_cal = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![ev("EK-1", "Soccer", "2026-12-12T09:00", "2026-12-12T10:00")],
        ),
    )
    .events[0]
        .event
        .clone();
    let s = w.store(SAM);
    for change in [
        OwnEventChange {
            title: Field::Set("x".into()),
            ..Default::default()
        },
        OwnEventChange {
            place: Field::Set("x".into()),
            ..Default::default()
        },
        OwnEventChange {
            time: Some(time("2026-12-13T09:00", "2026-12-13T10:00", None)),
            ..Default::default()
        },
        OwnEventChange {
            repeats: Field::Set("FREQ=WEEKLY".into()),
            ..Default::default()
        },
    ] {
        assert!(
            matches!(
                s.change_own_event(&sam(), &on_cal, &change, &SaveOptions::default()),
                Err(CoreError::NotYoursToSet { .. })
            ),
            "{change:?}"
        );
    }
    assert!(matches!(
        s.remove_own_event(&sam(), &on_cal, &SaveOptions::default()),
        Err(CoreError::NotYoursToSet { .. })
    ));
    // The family's lines work on it.
    s.set_event_for(&sam(), &on_cal, &[eli()], &SaveOptions::default())
        .unwrap();
    s.set_event_kind(&sam(), &on_cal, Some("practice"), &SaveOptions::default())
        .unwrap();
    s.set_event_note(&sam(), &on_cal, Some("Shin pads"), &SaveOptions::default())
        .unwrap();
    assert!(matches!(
        s.set_event_kind(&sam(), &on_cal, Some("nap"), &SaveOptions::default()),
        Err(CoreError::UnknownWord { .. })
    ));
    let row = w.row(SAM, "event", &on_cal).unwrap();
    assert_eq!(
        (row.get("kind"), row.get("note")),
        (&t("practice"), &t("Shin pads"))
    );
    assert_eq!(for_whom(&w, SAM, &on_cal), [eli().to_text()]);
    // Saying again who it's for: Nora instead of Eli, in one entry.
    let done = w
        .store(SAM)
        .set_event_for(&sam(), &on_cal, &[nora()], &SaveOptions::default())
        .unwrap();
    assert_eq!(for_whom(&w, SAM, &on_cal), [nora().to_text()]);
    assert!(w
        .store(SAM)
        .set_event_for(&sam(), &on_cal, &[nora()], &SaveOptions::default())
        .unwrap()
        .entry
        .is_none());
    w.store(SAM).undo(done.entry.unwrap(), sam()).unwrap();
    assert_eq!(for_whom(&w, SAM, &on_cal), [eli().to_text()]);
}

#[test]
fn two_devices_changing_one_event_agree() {
    let mut w = household();
    let own = w
        .store(SAM)
        .add_event(Who::person(sam()), &dentist(), &SaveOptions::default())
        .unwrap()
        .event;
    w.sync();
    // Offline from each other: Sam renames it and says it's for Eli; Jo moves it and says it's for Eli and Nora.
    w.store(SAM)
        .change_own_event(
            &sam(),
            &own,
            &OwnEventChange {
                title: Field::Set("Dentist (Eli)".into()),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    w.store(SAM)
        .set_event_for(&sam(), &own, &[eli()], &SaveOptions::default())
        .unwrap();
    w.advance(1000);
    w.store(JO)
        .change_own_event(
            &jo(),
            &own,
            &OwnEventChange {
                time: Some(time("2026-12-11T09:00", "2026-12-11T10:00", None)),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    w.store(JO)
        .set_event_for(&jo(), &own, &[eli(), nora()], &SaveOptions::default())
        .unwrap();
    w.sync();
    let row = w.row(SAM, "event", &own).unwrap();
    assert_eq!(
        (row.get("title"), row.get("starts")),
        (&t("Dentist (Eli)"), &t("2026-12-11T09:00"))
    );
    assert_eq!(for_whom(&w, SAM, &own).len(), 2);
    // Both rename it: the later wins on both. Jo removes it while Sam changes its note: removed, note kept.
    w.store(SAM)
        .change_own_event(
            &sam(),
            &own,
            &OwnEventChange {
                title: Field::Set("A".into()),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    w.advance(1000);
    w.store(JO)
        .change_own_event(
            &jo(),
            &own,
            &OwnEventChange {
                title: Field::Set("B".into()),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    w.store(SAM)
        .set_event_note(&sam(), &own, Some("Forms"), &SaveOptions::default())
        .unwrap();
    w.store(JO)
        .remove_own_event(&jo(), &own, &SaveOptions::default())
        .unwrap();
    w.sync();
    let row = w.row(JO, "event", &own).unwrap();
    assert_eq!(
        (row.get("title"), row.get("note"), row.get("gone")),
        (
            &t("B"),
            &t("Forms"),
            &homefellow_protocol::Value::Bool(true)
        )
    );
    w.assert_converged();
}

#[test]
fn a_typed_change_naming_a_field_it_doesnt_have_is_refused() {
    let r = from_json::<HouseholdChange>(r#"{"name":"The Riveras","tiem_zone":"America/Chicago"}"#);
    assert_eq!(
        refusal(r),
        Refusal::UnknownField {
            field: "tiem_zone".into()
        }
    );
    let ok: HouseholdChange = from_json(r#"{"name":"The Riveras","time_zone":null}"#).unwrap();
    assert_eq!(
        (ok.name, ok.time_zone),
        (Field::Set("The Riveras".into()), Field::Clear)
    );
    assert!(matches!(
        refusal(from_json::<HouseholdChange>(r#"{"name":3}"#)),
        Refusal::Unreadable { .. }
    ));
    assert_eq!(
        refusal(from_json::<TodoChange>(r#"{"titel":"x"}"#)),
        Refusal::UnknownField {
            field: "titel".into()
        }
    );
    assert_eq!(
        refusal(from_json::<NewTodo>(
            r#"{"title":"x","timing":{"way":"on","due":"2027-01-01","dew":1}}"#
        )),
        Refusal::UnknownField {
            field: "dew".into()
        }
    );
    assert_eq!(
        refusal(from_json::<OwnEventChange>(r#"{"palce":"x"}"#)),
        Refusal::UnknownField {
            field: "palce".into()
        }
    );
    assert_eq!(
        refusal(from_json::<EventFamily>(r#"{"for":[]}"#)),
        Refusal::UnknownField {
            field: "for".into()
        }
    );
    assert_eq!(
        refusal(from_json::<crate::home::EntityChange>(r#"{"nmae":"Eli"}"#)),
        Refusal::UnknownField {
            field: "nmae".into()
        }
    );
    assert_eq!(
        refusal(from_json::<crate::home::NewEntity>(
            r#"{"name":"Eli","fields":{"type":"person","birthdy":"2018-05-09"}}"#
        )),
        Refusal::UnknownField {
            field: "birthdy".into()
        }
    );
    assert_eq!(
        refusal(from_json::<crate::notify::NotifySettings>(
            r#"{"person":null,"adult":true,"hour":7,"minute":0,"extra":1}"#
        )),
        Refusal::UnknownField {
            field: "extra".into()
        }
    );
}

#[test]
fn a_booking_rechecks_the_reviewed_round_and_undo_restores_the_prior_appointment() {
    use crate::todos::{Booking, Timing};
    use homefellow_protocol::{FullDate, Length};

    let mut w = household();
    let opts = SaveOptions::default();
    let todo = w
        .store(SAM)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Dental checkup".into(),
                timing: Timing::Repeats {
                    every: Length::parse("P6M").unwrap(),
                    first_due: None,
                },
                last_done: Some(FullDate::parse("2026-06-07").unwrap()),
                ..Default::default()
            },
            &opts,
        )
        .unwrap()
        .id;
    let mut booking = Booking {
        todo: todo.clone(),
        revision: w.store(SAM).todo_revision(&todo).unwrap(),
    };
    w.sync();
    let old = w
        .store(JO)
        .add_event(Who::person(jo()), &dentist(), &opts)
        .unwrap()
        .event;
    w.store(JO)
        .tie_appointment(&jo(), &todo, Some(&old), &opts)
        .unwrap();
    w.sync();
    let family = EventFamily {
        for_whom: vec![eli()],
        ..Default::default()
    };
    let mut visit = dentist();
    visit.time = time("2026-12-12T08:00", "2026-12-12T09:00", None);
    assert_eq!(
        refusal(
            w.store(SAM)
                .book_appointment(&sam(), &visit, &family, &booking, &opts)
        ),
        Refusal::RecordChanged,
    );
    assert_eq!(w.store(SAM).rows("event", false).unwrap().len(), 1);
    booking.revision = w.store(SAM).todo_revision(&todo).unwrap();
    // 23:30 in the event zone is already tomorrow in UTC. The due
    // list uses the event day and the new link must agree with it.
    let mut same_day = visit.clone();
    same_day.time = time("2026-06-07T23:30", "2026-06-08T00:30", None);
    same_day.time.time_zone = Some("America/Chicago".into());
    assert_eq!(
        refusal(
            w.store(SAM)
                .book_appointment(&sam(), &same_day, &family, &booking, &opts)
        ),
        Refusal::RecordChanged
    );
    assert_eq!(
        w.store(SAM).todo_facts().unwrap()[&todo].timing.appointment,
        Some(old.clone())
    );
    let delivery = SaveOptions::token("new-appointment");
    let added = w
        .store(SAM)
        .book_appointment(&sam(), &visit, &family, &booking, &delivery)
        .unwrap();
    let entry = added.saved.entry.unwrap();
    for table in ["event", "event_for", "todo"] {
        assert!(entry.changes.iter().any(|c| c.line.table() == table));
    }
    w.sync();
    assert_eq!(
        w.store(JO).todo_facts().unwrap()[&todo].timing.appointment,
        Some(added.event.clone())
    );
    w.store(SAM).undo(entry.id, sam()).unwrap();
    let retry = w
        .store(SAM)
        .book_appointment(&sam(), &visit, &family, &booking, &delivery)
        .unwrap();
    assert!(retry.saved.repeated);
    assert_eq!(retry.event, added.event);
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(
            w.store(d).todo_facts().unwrap()[&todo].timing.appointment,
            Some(old.clone())
        );
        assert!(w.row(d, "event", &added.event).is_none());
        assert!(for_whom(&w, d, &added.event).is_empty());
    }
    w.assert_converged();
}

#[test]
fn every_occurrence_of_an_own_event_carries_the_same_exact_repeat_and_revision() {
    let mut w = household();
    let pattern = "FREQ=WEEKLY;BYDAY=WE,FR;COUNT=8";
    let mut visit = dentist();
    visit.time.repeats = Some(pattern.to_owned());
    let event = w
        .store(SAM)
        .add_event(Who::person(sam()), &visit, &SaveOptions::default())
        .unwrap()
        .event;
    w.sync();
    let first = w.store(SAM).event_view(&event, None).unwrap();
    let later = w
        .store(JO)
        .event_view(&event, Some(EventStart::parse("2026-12-11T09:00").unwrap()))
        .unwrap();
    assert_eq!(first.own_repeat.as_deref(), Some(pattern));
    assert_eq!(later.own_repeat, first.own_repeat);
    assert_ne!(later.item.starts, first.item.starts);
    assert_eq!(later.edit_revision, first.edit_revision);
}

#[test]
fn a_reassigned_event_rechecks_the_sheet_after_sync_and_preserves_the_reassignment_on_undo() {
    use crate::events::EventEdit;
    let mut w = household();
    let opts = SaveOptions::default();
    let event = w
        .store(SAM)
        .add_event(Who::person(sam()), &dentist(), &opts)
        .unwrap()
        .event;
    w.sync();
    let opened = w.store(SAM).event_view(&event, None).unwrap();
    w.store(JO)
        .set_event_for(&jo(), &event, &[nora()], &opts)
        .unwrap();
    w.sync();
    let before = w.store(JO).event_view(&event, None).unwrap();
    let change = OwnEventChange {
        title: Field::Set("Eli at the dentist".into()),
        note: Field::Set("Bring the forms".into()),
        ..Default::default()
    };
    let edit = EventEdit::Change {
        change: &change,
        whom: Some(&[eli()]),
    };
    assert_eq!(
        refusal(
            w.store(SAM)
                .edit_event(&sam(), &event, edit, Some(&opened.edit_revision), &opts)
        ),
        Refusal::RecordChanged
    );
    assert_eq!(w.store(SAM).event_view(&event, None).unwrap(), before);
    let done = w
        .store(SAM)
        .edit_event(&sam(), &event, edit, Some(&before.edit_revision), &opts)
        .unwrap();
    w.sync();
    let seen = w.store(JO).event_view(&event, None).unwrap();
    assert_eq!(seen.item.note.as_deref(), Some("Bring the forms"));
    assert_eq!(seen.item.for_whom[0].entity, eli());
    w.store(SAM).undo(done.entry.unwrap(), sam()).unwrap();
    w.sync();
    assert_eq!(w.store(JO).event_view(&event, None).unwrap(), before);
    w.assert_converged();
}
