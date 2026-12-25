//! Every request runs in a new process against the same disposable device.
#[path = "../../ffi/tests/common/mod.rs"]
mod common;

use serde_json::{json, Value as Json};
use std::process::Command;

fn run(world: &common::World, device: &str, request: Json) -> Json {
    let out = Command::new(env!("CARGO_BIN_EXE_homefellow-cli"))
        .arg(world.folder(device))
        .arg(request.to_string())
        .output()
        .unwrap();
    let reply: Json = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(reply["ok"], out.status.success());
    common::contract::check(&request, &reply);
    reply
}

#[test]
fn the_cli_can_reopen_a_visit_before_acknowledging_it() {
    let world = common::World::new();
    let call = |request| run(&world, "Sam", request);
    let cases: Json =
        serde_json::from_str(include_str!("../../ffi/tests/fixtures/maintenance.json")).unwrap();
    let case = &cases["05"];
    assert_eq!(
        call(json!({"do":"start","mailbox":world.url,"household":"The Riveras","name":"Sam"}))
            ["ok"],
        true
    );
    let entity = call(json!({"do":"add_entity","entity":{"name":"The Honda","fields":{"type":"vehicle","kind":"car"}}}))["id"].take();
    let mut request = case["request"].clone();
    request["do"] = json!("save_service");
    request["id"] = json!("visit-one");
    request["track_delivery"] = json!(true);
    request["entity"] = entity.clone();
    let task = &request["service"]["complete"][0];
    let add = call(
        json!({"do":"add_todo","title":task["title"],"about":[entity],
        "timing":{"way":"repeats","every":task["every"],"first_due":task["due"]}}),
    );
    request["service"]["complete"][0]["id"] = add["id"].clone();
    let nora = call(
        json!({"do":"add_entity","entity":{"name":"Nora","fields":{"type":"person","role":"child"}}}),
    );
    let invite = call(json!({"do":"invite","adult":false}));
    let joined = run(
        &world,
        "Nora",
        json!({"do":"join","invite":invite["invite"],"person":nora["id"],"device_name":"Nora’s iPad"}),
    );
    assert_eq!(joined["ok"], true);
    common::settle(&mut [&mut world.device("Sam"), &mut world.device("Nora")]);
    assert_eq!(
        run(&world, "Nora", request.clone())["error"],
        cases["wire"]["denied"]["error"]
    );
    let read = json!({"do":"service_delivery","entity":entity});
    let before = call(read.clone());
    assert_eq!(before.get("pending"), Some(&Json::Null));
    let first = call(request.clone());
    assert_eq!(first["ok"], true, "{}", first["error"]);
    let pending = call(read.clone())["pending"].take();
    assert_eq!(pending["state"], "committed");
    assert_eq!(pending["receipt"]["entry"], first["entry"]);
    assert_eq!(pending["delivery"], request["id"]);
    request["service"] = pending["service"].clone();
    let retry = call(request.clone());
    assert_eq!(retry["id"], first["id"]);
    assert_eq!(retry["entry"], first["entry"]);
    assert_eq!(retry["repeated"], true);
    request["service"]["odometer"] = json!(1);
    assert_eq!(call(request)["error"], "id_reused");
    let ack =
        call(json!({"do":"acknowledge_service","entity":entity,"delivery":pending["delivery"]}));
    assert_eq!(ack["acknowledged"], true);
    assert_eq!(call(read).get("pending"), Some(&Json::Null));
    assert_eq!(
        call(json!({"do":"undo","entry":first["entry"]}))["ok"],
        true
    );
}

#[test]
fn the_cli_distinguishes_a_cleared_reading_from_a_stale_edit() {
    let world = common::World::new();
    let call = |request| run(&world, "Sam", request);
    let cases: Json =
        serde_json::from_str(include_str!("../../ffi/tests/fixtures/maintenance.json")).unwrap();
    let wire = &cases["wire"];
    let case = &cases["04"];
    let start =
        call(json!({"do":"start", "mailbox":world.url, "household":"The Riveras", "name":"Sam"}));
    assert_eq!(start["ok"], true);
    let entity = call(json!({"do":"add_entity","entity":{"name":"The Honda","fields":{"type":"vehicle","kind":"car"}}}))["id"].take();
    let mut invalid = wire["unknownUnit"].clone();
    invalid["do"] = json!("save_service");
    invalid["entity"] = entity.clone();
    assert_eq!(call(invalid)["error"], cases["05"]["errors"]["bad_units"]);
    let old = &case["old"];
    let saved = call(json!({"do":"save_service","entity":entity,"service":{
        "work":[old["work"]], "on":old["on"], "note":old["note"],
        "unit":old["unit"],"odometer":old["odometer"]
    }}));
    assert!(saved["edit_revision"].is_string());
    let mut edit = case["change"].clone();
    edit["do"] = json!("save_service");
    edit["entity"] = entity.clone();
    edit["service"]["id"] = saved["id"].clone();
    edit["revision"] = saved["edit_revision"].clone();
    let changed = call(edit.clone());
    assert_eq!(changed["id"], saved["id"]);
    assert_ne!(changed["edit_revision"], saved["edit_revision"]);
    assert_eq!(call(edit.clone())["error"], wire["stale"]["error"]);
    let page = call(json!({"do":"entity_page", "entity":entity, "today":"2024-08-30"}));
    let mut expected = case["new"].clone();
    expected["id"] = saved["id"].clone();
    expected["edit_revision"] = changed["edit_revision"].clone();
    assert_eq!(page["page"]["service"]["records"], json!([expected]));
    // The CLI emits current producer values. An unknown refusal from a newer
    // peer is handled by the readers but must never escape our own producer.
    let accepts = |reply: &Json| common::contract::validate("save_service", &edit, reply).is_ok();
    for valid in ["present", "denied", "stale", "unchanged"] {
        assert!(accepts(&wire[valid]), "{valid}");
    }
    assert!(accepts(&case["result"])); // before edit_revision
    for broken in ["missingEntry", "badFlag", "badRevision", "badId", "unknown"] {
        assert!(!accepts(&wire[broken]), "{broken}");
    }
}
