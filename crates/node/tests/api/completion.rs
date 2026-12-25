//! A repeating to-do and a booked appointment, with real sync between devices.
use super::*;
use homefellow_core::{NewTodo, Timing};
use homefellow_protocol::{EntryId, EventStart, EventTime, FullDate, Length};

fn day(text: &str) -> FullDate {
    FullDate::parse(text).unwrap()
}

fn repeat(d: &mut Device, title: &str) -> (RowId, RowId) {
    let time = EventTime {
        starts: Some(EventStart::parse("2026-12-08T10:00").unwrap()),
        ends: Some(EventStart::parse("2026-12-08T11:00").unwrap()),
        all_day: Some(false),
        time_zone: Some("America/Chicago".into()),
        repeats: None,
    };
    let store = d.store_mut();
    let appt = store
        .save(
            Who::person(sam_id()),
            Kind::Add,
            vec![Write::add(
                "event",
                [("title", Value::text(title)), ("time", time.to_value())],
            )],
        )
        .unwrap()
        .ids
        .remove(0);
    let opts = SaveOptions::default();
    let todo = store
        .add_todo(
            &sam_id(),
            &NewTodo {
                title: title.into(),
                timing: Timing::Repeats {
                    every: Length::parse("P2W").unwrap(),
                    first_due: Some(day("2026-12-03")),
                },
                ..Default::default()
            },
            &opts,
        )
        .unwrap()
        .id;
    store
        .tie_appointment(&sam_id(), &todo, Some(&appt), &opts)
        .unwrap();
    (todo, appt)
}

pub(super) fn enabled(w: &World, sam: &mut Device) -> (RunningHub, Tokens) {
    sam.sync().unwrap();
    let (hub, tokens) = start(w, sam, "todos = true\nlists = true", "");
    sam_lets_the_hub(
        sam,
        &hub,
        NodeSettingsChange {
            write_todos: Some(true),
            write_lists: Some(true),
            ..Default::default()
        },
    );
    (hub, tokens)
}

fn due(d: &Device, todo: &RowId) -> Option<FullDate> {
    d.due_on(day("2026-11-28")).unwrap()[todo].due
}

fn entry_for(d: &Device, tick: &RowId) -> EntryId {
    let entries = d
        .store()
        .query(
            r#"SELECT DISTINCT "log" FROM "change" WHERE "table"='todo_done' AND "row"=?1"#,
            &[Value::from(tick)],
        )
        .unwrap();
    assert_eq!(entries.len(), 1);
    EntryId::parse(entries[0][0].as_text().unwrap()).unwrap()
}

#[test]
fn an_early_completion_has_one_entry_and_only_its_author_can_undo_it() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (phone, original) = repeat(&mut sam, "Water plants");
    let (shared, _) = repeat(&mut sam, "Trim hedges");
    let (unknown, booking) = repeat(&mut sam, "Mow grass");
    // Keep the ordinary booking in its due week. The hedges have an
    // appointment in a later week, as when an existing event moves.
    sam.store_mut()
        .set_timing(
            &sam_id(),
            &unknown,
            &Timing::Repeats {
                every: Length::parse("P2W").unwrap(),
                first_due: Some(day("2026-12-10")),
            },
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    let mut tablet = w.phone("tablet");
    tablet
        .join(
            &sam.invite(true).unwrap().to_text(),
            "Sam's tablet",
            homefellow_core::Person::Existing(sam_id()),
        )
        .unwrap();
    let on = day("2026-11-28");
    assert_eq!(due(&sam, &shared), Some(day("2026-12-08")));
    let normal = sam
        .store_mut()
        .tick(&sam_id(), &phone, on, None, &SaveOptions::default())
        .unwrap();
    assert!(normal.entry.is_some());
    assert_eq!(due(&sam, &phone), Some(day("2026-12-12")));
    let (hub, tokens) = enabled(&w, &mut sam);
    for (todo, person, key) in [
        (&shared, Some(sam_id()), "hedges"),
        (&unknown, None, "grass"),
    ] {
        let path = format!("/api/v1/todos/{todo}/done");
        let payload = if person.is_some() {
            json!({"by":"Sam"})
        } else {
            json!({})
        };
        let lost = post_keyed(&hub, &path, &tokens.writer, key, payload.clone());
        assert_eq!(lost.status, 200, "{}", body(&lost));
        let retry = post_keyed(&hub, &path, &tokens.writer, key, payload);
        assert_eq!(retry.status, 200);
        assert_eq!(body(&retry)["changed"], false);
        assert_eq!(body(&retry)["already_done"], true);
        assert_eq!(body(&retry)["by"], json!(person));
        sam_sees(&mut sam, "one completion", |d| {
            !d.store().todo_ticks(todo).unwrap().is_empty()
        });
        let ticks = sam.store().todo_ticks(todo).unwrap();
        assert_eq!(ticks.len(), 1);
        assert_eq!(ticks[0].on, on);
        assert_eq!(ticks[0].by, person);
        let tick = &ticks[0].id;
        assert_eq!(
            made_by(&sam, "todo_done", tick),
            (None, Some("Via Home Hub API (home-assistant)".to_owned()))
        );
        eprintln!(
            "next date on phone {:?}, via hub {:?}",
            due(&sam, &phone),
            due(&sam, todo)
        );
        assert_eq!(due(&sam, todo), due(&sam, &phone));
        assert!(sam.store().todo_facts().unwrap()[todo]
            .timing
            .appointment
            .is_none());
    }
    // Same person on a different device. Check the projection only
    // after the undo has actually arrived on both other copies.
    tablet.sync().unwrap();
    let undo = tablet
        .store_mut()
        .undo(normal.entry.unwrap(), sam_id())
        .unwrap();
    let tick = &sam.store().todo_ticks(&shared).unwrap()[0].id;
    let automated = entry_for(&sam, tick);
    let ignored = tablet.store_mut().undo(automated, sam_id()).unwrap();
    tablet.sync().unwrap();
    sam.sync().unwrap();
    eventually("both Undo entries reached hub", || {
        hub.ctx
            .read(|s| {
                Ok(s.entry(&undo.id).unwrap().is_some() && s.entry(&ignored.id).unwrap().is_some())
            })
            .unwrap()
    });
    let check = |s: &homefellow_core::Store| {
        assert!(s.entry(&undo.id).unwrap().is_some());
        assert!(s.entry(&ignored.id).unwrap().is_some());
        let facts = s.todo_facts().unwrap();
        assert!(s.todo_ticks(&phone).unwrap().is_empty());
        assert_eq!(facts[&phone].timing.appointment.as_ref(), Some(&original));
        assert_eq!(s.todo_ticks(&shared).unwrap().len(), 1);
        assert!(facts[&shared].timing.appointment.is_none());
        assert_eq!(s.entry(&automated).unwrap().unwrap().by, None);
        let next = s.due_on(on, &s.calendar_events()).unwrap();
        assert_eq!(next[&phone].due, Some(day("2026-12-08")));
        assert_eq!(next[&shared].due, Some(day("2026-12-12")));
    };
    check(tablet.store());
    check(sam.store());
    hub.ctx
        .read(|s| {
            check(s);
            Ok(())
        })
        .unwrap();

    // Test the two existing, revision-checked actions used by the editor.
    // The event has remained in the calendar throughout. A concurrent edit
    // must survive, and an old sheet cannot clear a newer tick or booking.
    let old_sheet = tablet.store().todo_revision(&unknown).unwrap();
    let opts = SaveOptions::default();
    let later = sam
        .store_mut()
        .change_todo(
            &sam_id(),
            &unknown,
            &homefellow_core::TodoChange {
                note: homefellow_core::Field::Set("Leave the gate closed".into()),
                ..Default::default()
            },
            &opts,
        )
        .unwrap();
    sam.sync().unwrap();
    tablet.sync().unwrap();
    assert!(tablet
        .store()
        .entry(&later.entry.unwrap())
        .unwrap()
        .is_some());
    let correct = |revision| homefellow_core::TodoChange {
        done_by: homefellow_core::Field::Clear,
        revision: Some(revision),
        ..Default::default()
    };
    assert!(matches!(
        tablet
            .store_mut()
            .change_todo(&sam_id(), &unknown, &correct(old_sheet), &opts),
        Err(homefellow_core::CoreError::Refused(
            homefellow_core::edits::Refusal::RecordChanged
        ))
    ));
    let current = tablet.store().todo_revision(&unknown).unwrap();
    let correction = tablet
        .store_mut()
        .change_todo(&sam_id(), &unknown, &correct(current.clone()), &opts)
        .unwrap();
    assert_eq!(due(&tablet, &unknown), Some(day("2026-12-10")));
    assert!(tablet.store().todo_ticks(&unknown).unwrap().is_empty());
    assert!(tablet.store().todo_facts().unwrap()[&unknown]
        .timing
        .appointment
        .is_none());
    assert!(matches!(
        tablet.store_mut().tie_appointment_if(
            &sam_id(),
            &unknown,
            Some(&booking),
            Some(&current),
            &opts
        ),
        Err(homefellow_core::CoreError::Refused(
            homefellow_core::edits::Refusal::RecordChanged
        ))
    ));
    let fresh = tablet.store().todo_revision(&unknown).unwrap();
    let link = tablet
        .store_mut()
        .tie_appointment_if(&sam_id(), &unknown, Some(&booking), Some(&fresh), &opts)
        .unwrap();
    let restore = link.entry.unwrap();
    assert_ne!(correction.entry.unwrap(), restore);
    tablet.sync().unwrap();
    sam.sync().unwrap();
    eventually("both corrections arrived", || {
        hub.ctx
            .read(|s| Ok(s.entry(&restore).unwrap().is_some()))
            .unwrap()
    });
    let retry = post_keyed(
        &hub,
        &format!("/api/v1/todos/{unknown}/done"),
        &tokens.writer,
        "grass",
        json!({}),
    );
    assert_eq!(retry.status, 200);
    assert_eq!(body(&retry)["changed"], false);
    assert_eq!(body(&retry)["already_done"], false);
    let recovered = |s: &homefellow_core::Store| {
        assert!(s.entry(&restore).unwrap().is_some());
        assert!(s.todo_ticks(&unknown).unwrap().is_empty());
        let facts = s.todo_facts().unwrap();
        assert_eq!(facts[&unknown].timing.appointment.as_ref(), Some(&booking));
        assert_eq!(
            s.row("event", &booking)
                .unwrap()
                .unwrap()
                .get("title")
                .as_text(),
            Some("Mow grass")
        );
        assert_eq!(
            s.row("todo", &unknown)
                .unwrap()
                .unwrap()
                .get("note")
                .as_text(),
            Some("Leave the gate closed")
        );
        assert_eq!(
            s.due_on(on, &s.calendar_events()).unwrap()[&unknown].due,
            Some(day("2026-12-08"))
        );
    };
    recovered(tablet.store());
    recovered(sam.store());
    hub.ctx
        .read(|s| {
            recovered(s);
            Ok(())
        })
        .unwrap();
    hub.stop();
}

/// Hold the device thread until the HTTP job is in its queue. A change
/// made on Sam's phone can then reach this copy before that job runs.
pub(super) fn while_queued(
    hub: &RunningHub,
    sam: &mut Device,
    token: &str,
    path: &str,
    payload: Json,
    change: impl FnOnce(&mut Device),
) -> Fetched {
    let (blocked, ready) = std::sync::mpsc::channel();
    let (resume, proceed) = std::sync::mpsc::channel();
    hub.control.submit(Box::new(move |d| {
        blocked.send(()).unwrap();
        proceed.recv_timeout(Duration::from_secs(15)).unwrap();
        d.sync().unwrap();
    }));
    ready.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(hub.control.queued_jobs(), 0);
    let address = format!("{}{path}", hub.url());
    let mut headers = bearer(token);
    headers.push(("Idempotency-Key", "queued".to_owned()));
    let response = std::thread::spawn(move || {
        call(
            "POST",
            &address,
            &headers,
            Some(serde_json::to_vec(&payload).unwrap()),
        )
    });
    eventually("request queued", || hub.control.queued_jobs() > 0);
    change(sam);
    sam.sync().unwrap();
    resume.send(()).unwrap();
    response.join().unwrap()
}

#[test]
fn a_task_that_went_private_in_the_queue_cannot_be_completed() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let id = add_todo(&mut sam, "Make appointment");
    let (hub, t) = enabled(&w, &mut sam);
    let path = format!("/api/v1/todos/{id}/done");
    let result = while_queued(&hub, &mut sam, &t.writer, &path, json!({"by":"Sam"}), |d| {
        d.store_mut()
            .save(
                Who::person(sam_id()),
                Kind::Edit,
                vec![Write::set(
                    "todo",
                    id.clone(),
                    [("private", Value::Bool(true))],
                )],
            )
            .unwrap();
    });
    let local = hub.stop();
    let private = local.store().row("todo", &id).unwrap().unwrap();
    assert!(matches!(
        private.get("private"),
        Value::Bool(true) | Value::Number(1)
    ));
    let ticks = local.store().todo_ticks(&id).unwrap();
    eprintln!(
        "private on the hub, status {}, ticks {}",
        result.status,
        ticks.len()
    );
    assert_eq!(result.status, 404);
    assert!(ticks.is_empty());
}

#[test]
fn a_person_removed_in_the_queue_cannot_be_credited_with_a_completion() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let id = add_todo(&mut sam, "Make appointment");
    let jo = sam
        .store_mut()
        .add_entity(
            &sam_id(),
            &homefellow_core::home::NewEntity {
                name: "Jo".into(),
                picture: None,
                fields: homefellow_core::home::KindFields::Person(Default::default()),
            },
            &SaveOptions::default(),
        )
        .unwrap()
        .id;
    let (hub, t) = enabled(&w, &mut sam);
    let path = format!("/api/v1/todos/{id}/done");
    let result = while_queued(&hub, &mut sam, &t.writer, &path, json!({"by":"Jo"}), |d| {
        d.store_mut()
            .mark_gone(&sam_id(), &jo, None, None, &SaveOptions::default())
            .unwrap();
    });
    let local = hub.stop();
    let ticks = local.store().todo_ticks(&id).unwrap();
    eprintln!(
        "person gone, status {}, ticks {}",
        result.status,
        ticks.len()
    );
    assert_eq!(result.status, 422);
    assert!(ticks.is_empty());
}

#[test]
fn revoked_writes_cannot_report_success_during_a_queued_retry() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let id = add_todo(&mut sam, "Make appointment");
    let (hub, t) = enabled(&w, &mut sam);
    let device = RowId::from_bytes(*hub.ctx.device_id().unwrap().as_bytes());
    let path = format!("/api/v1/todos/{id}/done");
    let first = post_keyed(&hub, &path, &t.writer, "queued", json!({}));
    assert_eq!(first.status, 200);
    let result = while_queued(&hub, &mut sam, &t.writer, &path, json!({}), |d| {
        d.store_mut()
            .set_node_settings(
                &Who::person(sam_id()),
                &device,
                &NodeSettingsChange {
                    write_todos: Some(false),
                    ..Default::default()
                },
                &SaveOptions::default(),
            )
            .unwrap();
    });
    let local = hub.stop();
    assert_eq!(local.store().todo_ticks(&id).unwrap().len(), 1);
    assert!(
        !local
            .store()
            .node_settings(&device)
            .unwrap()
            .node_writes
            .todos
    );
    assert_eq!(result.status, 403);
}
