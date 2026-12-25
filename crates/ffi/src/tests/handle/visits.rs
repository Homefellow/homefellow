//! Real handles on one copy. The second finishes its change synchronously
//! at the specified boundary, so neither the scheduler nor sleeps choose it.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Switch {
    ToJo,
    BeforeInterruption,
    Back,
    Shared,
    AfterReservation,
}

fn interrupted_visit(switch: Switch) {
    let w = World::new();
    let (mut sam, mut peer) = (w.device("sam"), w.device("jo"));
    if matches!(switch, Switch::Shared) {
        ok(
            &mut peer,
            json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Jo"}),
        );
        let invite = ok(&mut peer, json!({"do":"invite","adult":false}));
        ok(
            &mut sam,
            json!({"do":"join","invite":invite["invite"],"name":"Sam","device_type":"tablet"}),
        );
        settle(&mut [&mut sam, &mut peer]);
    } else {
        riveras(&w, &mut sam, &mut peer);
    }
    let entity = ok(&mut peer, json!({"do":"add_entity","entity":{"name":"The Honda","fields":{"type":"vehicle","kind":"car"}}}))["id"].clone();
    settle(&mut [&mut sam, &mut peer]);
    let original = ok(&mut sam, json!({"do":"status"}));
    let before = original["access_revision"].clone();
    let jo = ok(&mut peer, json!({"do":"status"}))["person"].clone();
    if matches!(switch, Switch::Shared) {
        ok(
            &mut peer,
            json!({"do":"set_device_settings","device":original["device"],"change":{"shared":true}}),
        );
        ok(&mut peer, json!({"do":"sync"}));
    }
    drop(sam);
    let path = w.dir.path().join("sam");
    let open = || crate::open(path.to_string_lossy().into_owned()).unwrap();
    let first = open();
    let second = open();
    let change = Box::new(move || {
        if matches!(switch, Switch::Shared) {
            accepted(&second, json!({"do":"sync"}));
            assert_eq!(accepted(&second, json!({"do":"status"}))["role"], "shared");
        } else {
            accepted(
                &second,
                json!({"do":"set_device_person","person":jo,"change":true}),
            );
            if matches!(switch, Switch::Back) {
                accepted(
                    &second,
                    json!({"do":"set_device_person","person":original["person"],"change":true}),
                );
            }
        }
    });
    if matches!(switch, Switch::AfterReservation) {
        first.session.lock().unwrap().before_dispatch = Some(Box::new(move || {
            change();
            panic!("interrupted after reservation");
        }));
    } else {
        first.session.lock().unwrap().before_receive = Some(change);
        if matches!(switch, Switch::BeforeInterruption) {
            first.session.lock().unwrap().before_dispatch =
                Some(Box::new(|| panic!("interrupted")));
        }
    }
    let mut visit = json!({"entity":entity,"track_delivery":true,
        "service":{"work":["oil_change"],"on":"2026-11","note":"Sam's private draft"}});
    // A stale writer must not make the access test pass by failing to decode.
    assert_eq!(
        crate::wire_tests::validate_sender("save_service", &visit),
        Ok(())
    );
    visit["do"] = json!("save_service");
    visit["id"] = json!("sam-oil");
    visit["if_access"] = before.clone();
    let result = run(&first, visit.clone());
    drop(first);
    let current = open();
    let now = accepted(&current, json!({"do":"status"}));
    assert_ne!(before, now["access_revision"]);
    let recovered = run(&current, json!({"do":"service_delivery","entity":entity}));
    let journal = rusqlite::Connection::open(path.join("commands.sqlite")).unwrap();
    let rows: Vec<(String,String,String)> = journal.prepare(
        "SELECT p.access,o.access,p.draft FROM pending_visit p JOIN command_owner o USING(id) WHERE p.id='sam-oil'"
    ).unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().collect::<Result<_,_>>().unwrap();
    drop(current);
    let mut sam = w.device("sam");
    settle(&mut [&mut sam, &mut peer]);
    agree(&mut [&mut sam, &mut peer]);
    let page = ok(
        &mut peer,
        json!({"do":"entity_page","entity":entity,"today":"2026-12-22"}),
    );
    assert_eq!(page["page"]["service"]["records"], json!([]));
    assert_eq!(
        sam.ops
            .device
            .store()
            .saved_by("sam-oil", &sam.ops.person().unwrap())
            .unwrap(),
        None
    );
    assert!(!recovered.to_string().contains("Sam's private draft"));
    if matches!(switch, Switch::Shared) {
        assert_eq!(recovered["error"], "not_on_a_screen");
    } else {
        assert_eq!(recovered, json!({"ok":true,"pending":null}));
    }
    if matches!(switch, Switch::AfterReservation) {
        assert_eq!(result["error"], "panicked");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, before);
        assert_eq!(rows[0].1, before);
        assert!(rows[0].2.contains("Sam's private draft"));
        visit["if_access"] = now["access_revision"].clone();
        fails(&mut sam, visit, "id_reused");
    } else {
        assert_eq!(result["error"], "record_changed");
        assert!(rows.is_empty());
        assert!(sam.ops.journal.lookup("sam-oil").unwrap().is_none());
    }
}

#[test]
fn reservation_cannot_follow_sam_to_jo() {
    interrupted_visit(Switch::ToJo);
}

#[test]
fn interruption_cannot_expose_an_unfinished_reservation_to_jo() {
    interrupted_visit(Switch::BeforeInterruption);
}

#[test]
fn reservation_cannot_follow_sam_away_and_back() {
    interrupted_visit(Switch::Back);
}

#[test]
fn reservation_cannot_follow_a_change_to_shared_role() {
    interrupted_visit(Switch::Shared);
}

#[test]
fn interruption_after_reservation_keeps_the_initiating_owner() {
    interrupted_visit(Switch::AfterReservation);
}

#[test]
fn a_question_cannot_reserve_an_id_under_another_person() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let next = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    let second = crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
    sam.before_receive = Some(Box::new(move || {
        accepted(
            &second,
            json!({"do":"set_device_person","person":next,"change":true}),
        );
    }));
    fails(
        &mut sam,
        json!({"do":"ask","question":"Where is my note?","id":"sam-turn"}),
        "record_changed",
    );
    assert!(sam.ops.journal.lookup("sam-turn").unwrap().is_none());
    assert_eq!(ok(&mut sam, json!({"do":"ask_chats"}))["chats"], json!([]));
}
