//! Shared Riveras examples driven through the real V1 transport, journal and mailbox.
mod common;

use common::{fails, ok, settle, World};
use homefellow_ffi::Session;
use serde_json::{json, Value as Json};

fn family() -> (World, Session, Session, Json) {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    ok(
        &mut sam,
        json!({"do":"start", "mailbox":w.url, "household":"The Riveras", "name":"Sam"}),
    );
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    let invite = ok(&mut sam, json!({"do":"invite","adult":true}));
    ok(
        &mut jo,
        json!({"do":"join", "invite":invite["invite"], "name":"Jo"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let cases = serde_json::from_str(include_str!("fixtures/maintenance.json")).unwrap();
    (w, sam, jo, cases)
}

fn car(sam: &mut Session) -> Json {
    ok(sam, json!({"do":"add_entity","entity":{"name":"The Honda","fields":{"type":"vehicle","kind":"car"}}}))["id"].clone()
}

fn page(s: &mut Session, entity: &Json) -> Json {
    ok(
        s,
        json!({"do":"entity_page", "entity":entity, "today":"2024-08-30"}),
    )["page"]
        .take()
}

// Only the database-assigned identity and opaque revision vary between runs.
#[track_caller]
fn check_record(actual: &Json, expected: &Json) {
    let mut copy = expected.clone();
    for key in ["id", "edit_revision"] {
        assert!(actual[key].as_str().is_some_and(|s| !s.is_empty()));
        copy[key] = actual[key].clone();
    }
    assert_eq!(*actual, copy);
}

#[test]
fn only_the_reviewed_correction_can_be_removed() {
    let (_w, mut sam, mut jo, cases) = family();
    let case = &cases["04"];
    let entity = car(&mut sam);
    let initial =
        json!({"work":["oil_change"], "on":"2024-06", "odometer":43000, "unit":"km", "note":"Oil"});
    let saved = ok(
        &mut sam,
        json!({"do":"save_service","entity":entity,"service":initial}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let old = page(&mut sam, &entity)["service"]["records"][0].take();
    check_record(&old, &case["old"]);
    assert_eq!(saved["id"], old["id"]);
    assert_eq!(saved["edit_revision"], old["edit_revision"]);
    let mut edit = case["change"].clone();
    edit["do"] = json!("save_service");
    edit["entity"] = entity.clone();
    edit["service"]["id"] = old["id"].clone();
    edit["revision"] = old["edit_revision"].clone();
    let corrected = ok(&mut jo, edit.clone());
    settle(&mut [&mut sam, &mut jo]);
    fails(&mut sam, edit, "record_changed");
    let mut remove =
        json!({"do":"remove_service","service":old["id"],"revision":old["edit_revision"]});
    fails(
        &mut sam,
        remove.clone(),
        case["staleRemoval"]["error"].as_str().unwrap(),
    );
    let current = page(&mut sam, &entity)["service"]["records"][0].take();
    check_record(&current, &case["new"]);
    assert_eq!(corrected["edit_revision"], current["edit_revision"]);
    assert_ne!(current["edit_revision"], old["edit_revision"]);
    assert_eq!(current["id"], old["id"]);
    let source = ok(
        &mut sam,
        json!({"do":"who_set","table":"service","row":old["id"],"column":"note"}),
    );
    assert_eq!(source["set_by"]["entry"], corrected["entry"]);
    assert_eq!(source["set_by"]["by"]["name"], "Jo");
    remove["revision"] = current["edit_revision"].clone();
    let removed = ok(&mut sam, remove);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo, &entity)["service"]["records"], json!([]));
    ok(&mut sam, json!({"do":"undo","entry":removed["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        page(&mut jo, &entity)["service"]["records"],
        json!([current])
    );
}

#[test]
fn one_visit_retries_after_restart_and_completes_only_the_selected_occurrence() {
    let (w, mut sam, mut jo, cases) = family();
    let case = &cases["05"];
    let entity = car(&mut sam);
    for task in case["before"]["reminders"].as_array().unwrap() {
        ok(
            &mut sam,
            json!({"do":"add_todo","title":task["title"],"about":[entity],
            "timing":{"way":"repeats","every":task["every"],"first_due":task["due"]}}),
        );
    }
    let original = page(&mut sam, &entity)["service"].take();
    let reminders = original["reminders"].as_array().unwrap();
    assert_eq!(reminders.len(), 2);
    let mut request = case["request"].clone();
    request["do"] = json!("save_service");
    request["entity"] = entity.clone();
    let choice = &mut request["service"]["complete"][0];
    choice["id"] = reminders
        .iter()
        .find(|r| r["title"] == choice["title"])
        .unwrap()["id"]
        .clone();
    for (name, fields) in [
        ("no_work", json!({"work":[]})),
        ("no_units", json!({"unit":null})),
        ("bad_units", json!({"unit":"yards"})),
        ("bad_date", json!({"on":"2024-02-30"})),
        (
            "missing_task",
            json!({"complete":[{"id":reminders[0]["id"]}]}),
        ),
        ("unknown", json!({"extra":true})),
    ] {
        let mut invalid = request.clone();
        invalid["service"]
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        fails(&mut sam, invalid, case["errors"][name].as_str().unwrap());
    }
    let mut stale = request.clone();
    stale["service"]["complete"][0]["due"] = json!("2024-08-15");
    fails(
        &mut sam,
        stale,
        case["errors"]["stale_task"].as_str().unwrap(),
    );
    assert_eq!(page(&mut sam, &entity)["service"], original);
    request["id"] = json!("visit-05");
    let saved = ok(&mut sam, request.clone());
    drop(sam);
    let mut sam = w.device("sam");
    let again = ok(&mut sam, request.clone());
    assert_eq!(again["repeated"], case["replay"]["repeated"]);
    for key in ["entry", "id", "edit_revision"] {
        assert!(saved[key].is_string());
        assert_eq!(saved[key], again[key]);
    }
    request["service"]["odometer"] = json!(1);
    fails(&mut sam, request, "id_reused");
    settle(&mut [&mut sam, &mut jo]);
    let after = page(&mut jo, &entity)["service"].take();
    let records = after["records"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    for want in case["after"]["records"].as_array().unwrap() {
        let row = records.iter().find(|r| r["work"] == want["work"]).unwrap();
        check_record(row, want);
        if want["id"] == case["result"]["id"] {
            assert_eq!(row["id"], saved["id"]);
            assert_eq!(row["edit_revision"], saved["edit_revision"]);
        }
    }
    let mut expected = case["after"]["reminders"].clone();
    for task in expected.as_array_mut().unwrap() {
        task["id"] = reminders
            .iter()
            .find(|r| r["title"] == task["title"])
            .unwrap()["id"]
            .clone();
    }
    assert_eq!(after["reminders"], expected);
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo, &entity)["service"], original);
}

#[test]
fn restocking_rechecks_the_original_size_before_an_item_reaches_the_list() {
    let (_w, mut sam, mut jo, cases) = family();
    let case = &cases["06"];
    let heater=ok(&mut sam,json!({"do":"add_entity","entity":{"name":"Furnace","fields":{"type":"appliance","kind":"furnace"}},"with":{"details":{"filter_size":"16x25x1"}}}))["id"].take();
    let list = ok(&mut sam, json!({"do":"add_list","name":"Hardware"}))["id"].take();
    let shopping = json!({"do":"list","list":list});
    let mut request = case["purchase"].clone();
    request["do"] = json!("restock_supply");
    request["entity"] = heater.clone();
    request["list"] = list;
    settle(&mut [&mut sam, &mut jo]);
    let supply = |s: &mut Session| {
        page(s, &heater)["supplies"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["detail"] == "filter_size")
            .unwrap()
            .clone()
    };
    assert_eq!(supply(&mut sam), case["old"]);
    ok(
        &mut jo,
        json!({"do":"set_detail","entity":heater,"key":"filter_size","value":"16x20x1"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    fails(
        &mut sam,
        request.clone(),
        case["refused"]["error"].as_str().unwrap(),
    );
    assert_eq!(ok(&mut sam, shopping.clone())["list"]["to_get"], json!([]));
    assert_eq!(supply(&mut sam), case["new"]);
    request["item"] = case["new"]["item"].clone();
    let added = ok(&mut sam, request.clone());
    let again = ok(&mut sam, request);
    assert_eq!(again["entry"], case["again"]["entry"]);
    assert_eq!(again["id"], added["id"]);
    settle(&mut [&mut sam, &mut jo]);
    let visible = ok(&mut jo, shopping);
    let items = visible["list"]["to_get"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["text"], case["new"]["item"]);
}

#[test]
fn an_omitted_v1_revision_is_distinct_from_a_broken_reviewed_edit() {
    let (_w, mut sam, mut jo, _) = family();
    let entity = car(&mut sam);
    let mut cmd = json!({"do":"save_service","entity":entity,"service":{"work":["oil_change"],"on":"2024","note":"Original"}});
    let id = ok(&mut sam, cmd.clone())["id"].take();
    cmd["service"]["id"] = id.clone();
    assert_eq!(ok(&mut sam, cmd.clone())["entry"], Json::Null);
    cmd["service"]["note"] = json!("Sam corrected this");
    let correction = ok(&mut sam, cmd.clone());
    fails(
        &mut sam,
        json!({"do":"remove_service","service":id,"revision":""}),
        "bad_argument",
    );
    let removed = ok(&mut sam, json!({"do":"remove_service","service":id}));
    ok(&mut sam, json!({"do":"undo","entry":removed["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    cmd["revision"] = page(&mut jo, &entity)["service"]["records"][0]["edit_revision"].take();
    cmd["service"]["note"] = json!("Jo corrected this");
    ok(&mut jo, cmd);
    settle(&mut [&mut sam, &mut jo]);
    ok(&mut sam, json!({"do":"undo","entry":correction["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        page(&mut jo, &entity)["service"]["records"][0]["note"],
        "Jo corrected this"
    );
}

#[test]
fn malformed_removal_and_page_requests_leave_the_reviewed_record_alone() {
    let (_w, mut sam, mut jo, _) = family();
    let entity = car(&mut sam);
    let id = ok(
        &mut sam,
        json!({"do":"save_service","entity":entity,"service":{"work":["oil_change"],"on":"2024-07"}}),
    )["id"]
        .take();
    settle(&mut [&mut sam, &mut jo]);
    let before = page(&mut jo, &entity);
    let revision = &before["service"]["records"][0]["edit_revision"];
    assert!(revision.is_string());
    for command in [
        json!({"do":"remove_service","revision":revision}),
        json!({"do":"remove_service","service":null,"revision":revision}),
        json!({"do":"remove_service","service":{},"revision":revision}),
        json!({"do":"remove_service","service":id,"revision":false}),
        json!({"do":"entity_page","entity":entity}),
        json!({"do":"entity_page","entity":entity,"today":"2025-02-29"}),
        json!({"do":"entity_page","entity":12,"today":"2025-03-01"}),
    ] {
        fails(&mut sam, command, "bad_argument");
        assert_eq!(page(&mut sam, &entity), before);
    }
    fails(
        &mut sam,
        json!({"do":"remove_servce","service":id,"revision":revision}),
        "unknown_command",
    );
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo, &entity), before);
    // Original V1 readers allow additional fields on outer requests.
    let extended = ok(
        &mut sam,
        json!({"do":"entity_page","entity":entity,"today":"2024-08-30","future_field":1}),
    );
    assert_eq!(extended["page"], before);
}

#[test]
fn a_visit_receipt_never_crosses_an_access_change_even_with_a_fresh_condition() {
    let (w, mut sam, mut jo, _) = family();
    let entity = car(&mut sam);
    let original = ok(&mut sam, json!({"do":"status"}));
    let other = ok(&mut jo, json!({"do":"status"}));
    let mut visit = json!({"do":"save_service","entity":entity,"id":"sam-visit",
        "if_access":original["access_revision"],"service":{"work":["oil_change"],"on":"2024-03"}});
    let result = ok(&mut sam, visit.clone());
    assert!(result["entry"].is_string());
    ok(
        &mut sam,
        json!({"do":"set_device_person","person":other["person"],"change":true}),
    );
    drop(sam);
    let mut changed = w.device("sam");
    fails(&mut changed, visit.clone(), "record_changed");
    visit["if_access"] = ok(&mut changed, json!({"do":"status"}))["access_revision"].clone();
    fails(&mut changed, visit.clone(), "id_reused");
    visit.as_object_mut().unwrap().remove("if_access");
    fails(&mut changed, visit.clone(), "id_reused");
    ok(
        &mut changed,
        json!({"do":"set_device_person","person":original["person"],"change":true}),
    );
    fails(&mut changed, visit.clone(), "id_reused");
    visit["id"] = json!("intentional-second-visit");
    let next = ok(&mut changed, visit);
    assert_ne!(result["entry"], next["entry"]);
    settle(&mut [&mut changed, &mut jo]);
    assert_eq!(
        page(&mut jo, &entity)["service"]["records"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn old_visit_retries_check_the_log_and_new_ones_survive_cache_eviction() {
    let (w, mut sam, mut jo, _) = family();
    let entity = car(&mut sam);
    let visit = json!({"do":"save_service","entity":entity,"id":"visit-original",
        "service":{"work":["oil_change"],"on":"2024"}});
    let saved = ok(&mut sam, visit.clone());
    let mut second = visit.clone();
    second["id"] = json!("visit-different");
    ok(&mut sam, second.clone());
    let mut third = visit.clone();
    third["id"] = json!("visit-pruned");
    ok(&mut sam, third.clone());
    drop(sam);
    let clear = |sql: &str| {
        let conn = rusqlite::Connection::open(w.folder("sam").join("commands.sqlite")).unwrap();
        conn.execute_batch(sql).unwrap();
    };
    clear("DROP TABLE command_owner; DELETE FROM command WHERE id='visit-pruned'");
    let mut sam = w.device("sam");
    assert_eq!(ok(&mut sam, visit.clone())["entry"], saved["entry"]);
    fails(&mut sam, third, "id_reused");
    clear("DELETE FROM command WHERE id='visit-original'");
    let mut wrong = visit.clone();
    wrong["service"]["on"] = json!("2025");
    fails(&mut sam, wrong, "id_reused");
    let retry = ok(&mut sam, visit);
    assert_eq!(retry["entry"], saved["entry"]);
    assert_eq!(retry["id"], saved["id"]);
    assert_eq!(retry["repeated"], true);
    assert!(retry.get("edit_revision").is_none());
    let jo_id = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    ok(
        &mut sam,
        json!({"do":"set_device_person","person":jo_id,"change":true}),
    );
    fails(&mut sam, second, "id_reused");
}

#[test]
fn reopening_a_visit_after_the_callback_is_lost_never_submits_a_new_id() {
    let (w, mut sam, mut jo, _) = family();
    let entity = car(&mut sam);
    let read = json!({"do":"service_delivery","entity":entity});
    let original = json!({"do":"save_service","id":"delivery-one","track_delivery":true,"entity":entity,
        "service":{"work":["oil_change"],"on":"2024-06","odometer":0,"unit":"km"}});
    let receipt = ok(&mut sam, original.clone());
    drop(sam);
    let mut sam = w.device("sam");
    let mut duplicate = original.clone();
    duplicate["id"] = json!("new-visit");
    fails(&mut sam, duplicate.clone(), "record_changed");
    let held = ok(&mut sam, read.clone())["pending"].take();
    assert_eq!(held["delivery"], "delivery-one");
    assert_eq!(held["state"], "committed");
    assert_eq!(held["service"]["on"], "2024-06");
    assert_eq!(held["service"]["odometer"], 0);
    assert_eq!(held["receipt"]["entry"], receipt["entry"]);
    assert_eq!(held["receipt"]["id"], receipt["id"]);
    let mut retry = original.clone();
    retry["service"] = held["service"].clone();
    assert_eq!(ok(&mut sam, retry)["entry"], receipt["entry"]);
    let mut invalid = original.clone();
    invalid["service"]["odometer"] = json!(1);
    fails(&mut sam, invalid, "id_reused");
    let ack = json!({"do":"acknowledge_service","entity":entity,"delivery":"delivery-one"});
    fails(
        &mut sam,
        json!({"do":"acknowledge_service","entity":entity,"delivery":"another"}),
        "record_changed",
    );
    assert_eq!(ok(&mut sam, ack.clone())["acknowledged"], true);
    assert!(ok(&mut sam, read.clone())["pending"].is_null());
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        page(&mut jo, &entity)["service"]["records"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    ok(&mut sam, json!({"do":"undo","entry":receipt["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo, &entity)["service"]["records"], json!([]));
    let next = ok(&mut sam, duplicate);
    assert_ne!(next["entry"], receipt["entry"]);
    fails(&mut sam, ack, "record_changed");
    assert_eq!(
        ok(&mut sam, read.clone())["pending"]["delivery"],
        "new-visit"
    );
    // No receipt in the journal after an interrupted write. Consult the
    // save token without writing again, even if that visit was later undone.
    let journal = rusqlite::Connection::open(w.folder("sam").join("commands.sqlite")).unwrap();
    journal
        .execute("UPDATE command SET reply=NULL WHERE id='new-visit'", [])
        .unwrap();
    let recovered = ok(&mut sam, read.clone())["pending"].take();
    assert_eq!(recovered["state"], "committed");
    assert_eq!(recovered["receipt"]["entry"], next["entry"]);
    let person = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    ok(
        &mut sam,
        json!({"do":"set_device_person","person":person,"change":true}),
    );
    assert!(ok(&mut sam, read)["pending"].is_null());
}

#[test]
fn an_interrupted_visit_is_neither_acknowledged_nor_duplicated() {
    let (w, mut sam, _jo, _) = family();
    let entity = car(&mut sam);
    let read = json!({"do":"service_delivery","entity":entity});
    let failed = json!({"do":"save_service","id":"review","track_delivery":true,"entity":entity,
        "service":{"work":["oil_change"],"on":"2024","unit":"yards","odometer":0}});
    fails(&mut sam, failed.clone(), "out_of_range");
    let pending = ok(&mut sam, read.clone())["pending"].take();
    assert_eq!(pending["state"], "refused");
    assert_eq!(pending["reason"], "out_of_range");
    // Simulate exit after recording intent, before the store call.
    let db = rusqlite::Connection::open(w.folder("sam").join("commands.sqlite")).unwrap();
    db.execute("UPDATE command SET reply=NULL WHERE id='review'", [])
        .unwrap();
    drop(sam);
    let mut sam = w.device("sam");
    assert_eq!(ok(&mut sam, read.clone())["pending"]["state"], "uncertain");
    let ack = json!({"do":"acknowledge_service","entity":entity,"delivery":"review"});
    fails(&mut sam, ack.clone(), "record_changed");
    fails(&mut sam, failed, "out_of_range");
    ok(&mut sam, ack);
    assert!(ok(&mut sam, read)["pending"].is_null());
    assert_eq!(page(&mut sam, &entity)["service"]["records"], json!([]));
}

#[test]
fn the_three_client_examples_use_real_planning_defaults_and_screen_access() {
    let (_w, mut sam, mut jo, _) = family();
    let cases: Json = serde_json::from_str(include_str!("fixtures/exchanges.json")).unwrap();
    let command = |name: &str, input: &str| {
        let mut request = cases[name][input].clone();
        request["do"] = json!(name);
        request
    };
    let plan = |key| command("plan_appliance", key);
    let personal = ok(&mut sam, plan("request"));
    assert_eq!(personal["tasks"], cases["plan_appliance"]["reply"]["tasks"]);
    assert_eq!(personal["state"], "planned");
    assert_eq!(ok(&mut jo, plan("browserRequest")), personal);
    let off = ok(&mut sam, plan("omitted"));
    assert_eq!(off["state"], "off");
    assert_eq!(ok(&mut jo, plan("explicitNull")), off);
    fails(&mut sam, plan("badRequest"), "unreadable");
    let mut unknown = plan("request");
    unknown["choices"]["months"] = json!(4);
    fails(&mut sam, unknown, "unknown_field");

    let device = ok(&mut jo, json!({"do":"status"}))["device"].clone();
    ok(
        &mut jo,
        json!({"do":"set_device_settings","device":device,"change":{"family_screen":true}}),
    );
    for name in ["plan_appliance", "save_service"] {
        let reason = cases[name]["denied"]["error"].as_str().unwrap();
        fails(&mut jo, command(name, "request"), reason);
    }
    let read = ok(&mut jo, command("agenda", "request"));
    assert_eq!(ok(&mut jo, command("agenda", "browserRequest")), read);
}

#[test]
fn appliance_plans_match_all_editor_examples_without_making_a_change() {
    let (_w, mut sam, mut jo, _) = family();
    let cases: Vec<Json> = serde_json::from_str(include_str!("fixtures/appliance.json")).unwrap();
    assert_eq!(cases.len(), 15);
    for case in cases {
        let entity = json!({"name":"Hall","fields":{"type":"appliance","kind":case["kind"]}});
        let command = json!({"do":"plan_appliance", "entity":entity,
            "with":{"details":case["details"]},"choices":case["choices"]});
        let plan = ok(&mut sam, command.clone());
        assert_eq!(plan["tasks"], case["tasks"], "{}", case["case"]);
        assert_eq!(plan["state"], case["state"], "{}", case["case"]);
        assert_eq!(plan["revision"].as_str().unwrap().len(), 64);
        assert_eq!(ok(&mut jo, command), plan);
    }
    let entity = json!({"name":"The furnace","fields":{"type":"appliance","kind":"furnace"}});
    fails(
        &mut sam,
        json!({"do":"plan_appliance","entity":entity,
        "choices":{"today":"2028-01-31","last":"sometimes"}}),
        "unreadable",
    );
    let plan = ok(
        &mut sam,
        json!({"do":"plan_appliance","entity":entity,
        "choices":{"today":"2028-01-31","last":"one_to_three"}}),
    );
    let mut save = json!({"do":"add_entity","entity":entity,"with":{
        "appliance":{"revision":plan["revision"],"choices":{"today":"2028-02-01","last":"one_to_three"}},
        "todos":[{"title":"Change the furnace’s filter","timing":{"way":"repeats","every":"P3M","first_due":"2028-02-29"}}]}});
    fails(&mut sam, save.clone(), "record_changed");
    assert_eq!(
        ok(&mut sam, json!({"do":"home_lists"}))["lists"]["appliances"],
        json!([])
    );
    save["with"]["appliance"]["choices"]["today"] = json!("2028-01-31");
    let saved = ok(&mut sam, save);
    settle(&mut [&mut sam, &mut jo]);
    let page = ok(
        &mut jo,
        json!({"do":"entity_page","entity":saved["id"],"today":"2028-02-28"}),
    );
    assert_eq!(page["page"]["todos"][0]["due"], "2028-02-29");
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        ok(&mut jo, json!({"do":"home_lists"}))["lists"]["appliances"],
        json!([])
    );
}

#[test]
fn renewal_preview_follows_the_same_registration_as_the_single_saved_rule() {
    let (_w, mut sam, mut jo, _) = family();
    let mut read = json!({"do":"plan_registration","today":"2026-11-25"});
    let empty = ok(&mut sam, read.clone());
    assert_eq!(empty["years"], json!([2026, 2027, 2028, 2029]));
    assert!(empty["due"].is_null());
    assert_eq!(empty["months"].as_array().unwrap().len(), 12);
    assert_eq!(empty["months"][2], json!({"month":3,"first_year":2027}));
    assert_eq!(empty["months"][10], json!({"month":11,"first_year":2026}));
    read["expires"] = json!("2021-03");
    let old = ok(&mut jo, read.clone());
    assert_eq!(old["years"], json!([2021, 2026, 2027, 2028, 2029]));
    assert_eq!(old["months"], empty["months"]);
    assert_eq!(old["due"], "2021-03-17");
    for (expires, due) in [
        ("2027", None),
        ("2028-02", Some("2028-02-15")),
        ("2028-02-02", Some("2028-01-19")),
        ("2026-12", Some("2026-12-17")),
    ] {
        read["expires"] = json!(expires);
        assert_eq!(ok(&mut sam, read.clone())["due"], json!(due));
    }
    read["expires"] = json!("2027-02-29");
    fails(&mut sam, read.clone(), "unreadable");
    read["expires"] = json!("--02-29");
    fails(&mut sam, read, "out_of_range");
    let entity = json!({"name":"The Pilot","fields":{"type":"vehicle","kind":"car","registration_expires":"2028-02"}});
    let saved = ok(&mut sam, json!({"do":"add_entity","entity":entity}));
    settle(&mut [&mut sam, &mut jo]);
    let page = page(&mut jo, &saved["id"]);
    assert_eq!(page["todos"].as_array().unwrap().len(), 1);
    assert_eq!(page["todos"][0]["due"], "2028-02-15");
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        ok(&mut jo, json!({"do":"home_lists"}))["lists"]["vehicles"],
        json!([])
    );
}

#[test]
fn an_older_pending_visit_needs_evidence_of_its_initiating_person() {
    for switched in [false, true] {
        let (w, mut sam, mut jo, _) = family();
        let entity = car(&mut sam);
        let original = ok(&mut sam, json!({"do":"status"}));
        let other = ok(&mut jo, json!({"do":"status"}));
        if switched {
            ok(
                &mut sam,
                json!({"do":"set_device_person","person":other["person"],"change":true}),
            );
        }
        let read = json!({"do":"service_delivery","entity":entity});
        let mut visit = json!({"do":"save_service","id":"earlier","track_delivery":true,"entity":entity,
            "service":{"work":["oil_change"],"note":"Private draft","unit":"yards","odometer":0}});
        fails(&mut sam, visit.clone(), "out_of_range");
        assert_eq!(ok(&mut sam, read.clone())["pending"]["state"], "refused");
        drop(sam);
        let db = rusqlite::Connection::open(w.folder("sam").join("commands.sqlite")).unwrap();
        // Older writers assigned the late access key without admission proof.
        // Both the earlier owner and the draft digest match that key.
        db.execute("DELETE FROM setting WHERE name LIKE 'visit.admitted.%'", [])
            .unwrap();
        let mut sam = w.device("sam");
        for uncertain in [false, true] {
            if uncertain {
                db.execute("UPDATE command SET reply=NULL WHERE id='earlier'", [])
                    .unwrap();
            }
            if switched {
                fails(&mut sam, read.clone(), "storage");
                fails(&mut sam, visit.clone(), "id_reused");
                fails(
                    &mut sam,
                    json!({"do":"acknowledge_service","entity":entity,"delivery":"earlier"}),
                    "storage",
                );
                assert_eq!(
                    db.query_row(
                        "SELECT count(*) FROM pending_visit WHERE draft LIKE '%Private draft%'",
                        [],
                        |r| r.get::<_, i32>(0)
                    )
                    .unwrap(),
                    1
                );
            } else {
                let pending = ok(&mut sam, read.clone())["pending"].take();
                assert_eq!(pending["service"]["note"], "Private draft");
                assert_eq!(
                    pending["state"],
                    if uncertain { "uncertain" } else { "refused" }
                );
            }
        }
        if switched {
            ok(
                &mut sam,
                json!({"do":"set_device_person","person":original["person"],"change":true}),
            );
            assert!(ok(&mut sam, read.clone())["pending"].is_null());
            visit["id"] = json!("fresh");
            visit["service"]["unit"] = json!("mi");
            let saved = ok(&mut sam, visit);
            db.execute("DELETE FROM setting WHERE name LIKE 'visit.admitted.%'", [])
                .unwrap();
            assert_eq!(
                ok(&mut sam, read)["pending"]["receipt"]["entry"],
                saved["entry"]
            );
        }
    }
}

#[test]
fn a_damaged_receipt_cannot_acknowledge_or_repeat_a_visit() {
    let (w, mut sam, mut jo, _) = family();
    let entity = car(&mut sam);
    let visit = json!({"do":"save_service","id":"receipt","track_delivery":true,"entity":entity,
        "service":{"work":["oil_change"],"note":"New filter"}});
    let saved = ok(&mut sam, visit.clone());
    drop(sam);
    let db = rusqlite::Connection::open(w.folder("sam").join("commands.sqlite")).unwrap();
    let replace = |raw: &str| {
        assert_eq!(
            db.execute("UPDATE command SET reply=? WHERE id='receipt'", [raw])
                .unwrap(),
            1
        )
    };
    for (key, value) in [
        ("repeated", json!("false")),
        ("repeated", Json::Null),
        ("entry", Json::Null),
        ("entry", json!("broken")),
        ("entry", entity.clone()),
        ("id", json!("broken")),
        ("id", entity.clone()),
        ("edit_revision", json!("invalid")),
        ("ok", json!("true")),
        ("missing", Json::Null),
        ("bytes", Json::Null),
    ] {
        let mut bad = saved.clone();
        bad[key] = value;
        if key == "missing" {
            bad.as_object_mut().unwrap().remove("entry");
        }
        let raw = if key == "bytes" {
            "{".to_owned()
        } else {
            bad.to_string()
        };
        replace(&raw);
        let mut sam = w.device("sam");
        let refused = fails(&mut sam, visit.clone(), "storage");
        assert!(refused.get("repeated").is_none());
        let pending =
            ok(&mut sam, json!({"do":"service_delivery","entity":entity}))["pending"].take();
        assert_eq!(
            pending["receipt"],
            json!({"id":saved["id"],"entry":saved["entry"]})
        );
        assert_eq!(
            db.query_row("SELECT reply FROM command WHERE id='receipt'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            raw
        );
    }
    let mut earlier = saved.clone();
    earlier.as_object_mut().unwrap().remove("edit_revision");
    let mut sam = w.device("sam");
    for flag in [None, Some(false), Some(true)] {
        if let Some(flag) = flag {
            earlier["repeated"] = json!(flag);
        }
        replace(&earlier.to_string());
        let retry = ok(&mut sam, visit.clone());
        assert_eq!(
            retry,
            json!({"ok":true,"repeated":true,"id":saved["id"],"entry":saved["entry"]})
        );
    }
    ok(
        &mut sam,
        json!({"do":"acknowledge_service","entity":entity,"delivery":"receipt"}),
    );
    let edit = json!({"do":"save_service","id":"no-op","entity":entity,
        "service":{"work":["oil_change"],"note":"New filter","id":saved["id"]}});
    let unchanged = ok(&mut sam, edit.clone());
    assert!(unchanged["entry"].is_null());
    assert_eq!(ok(&mut sam, edit)["repeated"], true);
    let correction = json!({"do":"save_service","id":"corrected","entity":entity,
        "service":{"work":["oil_change"],"note":"Checked filter","id":saved["id"]}});
    let corrected = ok(&mut sam, correction.clone());
    let remove = json!({"do":"remove_service","service":saved["id"],"id":"removed"});
    let removed = ok(&mut sam, remove.clone());
    ok(&mut sam, json!({"do":"undo","entry":removed["entry"]}));
    assert_eq!(ok(&mut sam, remove.clone())["entry"], removed["entry"]);
    assert_eq!(
        ok(&mut sam, correction.clone())["entry"],
        corrected["entry"]
    );
    db.execute(
        "UPDATE command SET reply=? WHERE id='corrected'",
        [removed.to_string()],
    )
    .unwrap();
    db.execute(
        "UPDATE command SET reply=? WHERE id='removed'",
        [corrected.to_string()],
    )
    .unwrap();
    fails(&mut sam, correction, "storage");
    fails(&mut sam, remove, "storage");
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        page(&mut jo, &entity)["service"]["records"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
