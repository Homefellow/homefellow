//! The screens' newer commands through the JSON door, against the real mailbox's server on 127.0.0.1: one event,
//! its to-dos, Home's lists with what's gone, who set a line, the reasons for leaving, a zone the core refuses,
//! saying whose a phone is after joining, forgetting a household, and the devices in the order they joined.
//! Bad arguments are typed refusals.

mod common;

use common::{fails, ok, settle, World};
use homefellow_ffi::Session;
use serde_json::{json, Value as Json};

fn start(w: &World, sam: &mut Session) {
    ok(
        sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone", "time_zone": "America/Chicago", "week_starts": "sunday"}),
    );
}

fn add(s: &mut Session, entity: Json) -> String {
    ok(s, json!({"do": "add_entity", "entity": entity}))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A reading by Sam's phone of Family: the dentist and a weekly practice, in Chicago.
fn family(events: Json) -> Json {
    json!({"calendar": {"key": "EK-family", "name": "Family", "account": "iCloud"}, "from": "2026-12-01", "to": "2027-01-31",
        "from_at": "2026-12-01T06:00:00.000Z", "to_at": "2027-02-01T06:00:00.000Z", "permission": true, "finished": true, "events": events})
}

#[test]
fn an_unsupported_calendar_rule_keeps_its_diagnostic_in_the_agenda() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let events = json!([{
        "source_id":"swim","title":"Swim","all_day":false,"time_zone":"America/Chicago",
        "starts":"2026-12-02T07:00","ends":"2026-12-02T08:00",
        "starts_at":"2026-12-02T13:00:00.000Z","ends_at":"2026-12-02T14:00:00.000Z",
        "repeats":"FREQ=YEARLY;BYWEEKNO=49;BYDAY=WE"
    }]);
    let taken = ok(
        &mut sam,
        json!({"do":"take_calendar_reading","reading":family(events)}),
    );
    assert_eq!(taken["taken"], true);
    let request = json!({"do":"agenda","from":"2026-12-01T06:00:00.000Z",
        "to":"2027-01-01T06:00:00.000Z","for_display":true});
    let mut reply = ok(&mut sam, request.clone());
    let cases: Json = serde_json::from_str(include_str!("fixtures/exchanges.json")).unwrap();
    let items = &mut reply["agenda"]["items"];
    assert_eq!(items.as_array().unwrap().len(), 1);
    assert_eq!(items[0]["repeat_problem"], cases["agenda"]["unsupported"]);
    items[0]["repeat_problem"] = cases["agenda"]["missingPart"].clone();
    assert!(common::contract::validate("agenda", &request, &reply).is_err());
}

#[test]
fn one_event_its_todos_and_who_set_it_through_the_commands() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let events = json!([
        {"source_id": "EK-dentist", "title": "Dentist", "starts": "2026-12-09T09:00", "ends": "2026-12-09T10:00", "starts_at": "2026-12-09T15:00:00.000Z",
         "ends_at": "2026-12-09T16:00:00.000Z", "all_day": false, "time_zone": "America/Chicago"},
        {"source_id": "EK-soccer", "title": "Soccer", "starts": "2026-12-01T17:00", "ends": "2026-12-01T18:00", "starts_at": "2026-12-01T23:00:00.000Z",
         "ends_at": "2026-12-02T00:00:00.000Z", "all_day": false, "time_zone": "America/Chicago", "repeats": "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;COUNT=10"},
    ]);
    let r = ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": family(events)}),
    );
    let id = |sid: &str| {
        r["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["source_id"] == sid)
            .unwrap()["event"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (dentist, soccer) = (id("EK-dentist"), id("EK-soccer"));

    let v = ok(&mut sam, json!({"do": "event", "event": dentist}))["event"].clone();
    assert_eq!(
        (
            v["item"]["title"].clone(),
            v["item"]["starts"].clone(),
            v["own"].clone(),
            v["can_change"].clone()
        ),
        (
            json!("Dentist"),
            json!("2026-12-09T09:00"),
            json!(false),
            json!(true)
        )
    );
    assert_eq!(
        (
            v["source_id"].clone(),
            v["calendar_key"].clone(),
            v["added_by"].clone(),
            v["skipped"].clone()
        ),
        (
            json!("EK-dentist"),
            json!("EK-family"),
            Json::Null,
            json!(false)
        )
    );
    assert_eq!(v["item"]["repeat_rule"], Json::Null);
    let p = ok(
        &mut sam,
        json!({"do": "event", "event": soccer, "occurrence": "2026-12-03T17:00"}),
    )["event"]
        .clone();
    assert_eq!(
        p["item"]["repeat_rule"],
        json!({"frequency": "weekly", "interval": 2, "weekdays": ["tuesday", "thursday"], "position": null, "days_of_month": [], "months": [], "until": null, "count": 10, "complicated": false})
    );
    assert_eq!(p["item"]["occurrence"], "2026-12-03T17:00");
    assert_eq!(p.get("own_repeat"), Some(&Json::Null));
    fails(
        &mut sam,
        json!({"do": "event", "event": soccer, "occurrence": "2026-12-04T17:00"}),
        "not_there",
    );
    fails(
        &mut sam,
        json!({"do": "event", "event": soccer, "occurrence": "Thursday"}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "event", "event": dentist, "occurrence": "2026-12-10T09:00"}),
        "not_a_repeating_event",
    );
    fails(
        &mut sam,
        json!({"do": "event", "event": "nope"}),
        "bad_argument",
    );
    fails(&mut sam, json!({"do": "event"}), "bad_argument");

    // The agenda says how it repeats too.
    let a = ok(&mut sam, json!({"do": "agenda", "from": "2026-12-01T06:00:00.000Z", "to": "2027-01-01T06:00:00.000Z"}))["agenda"].clone();
    assert!(a["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["event"] == soccer.as_str())
        .all(|i| i["repeat_rule"]["interval"] == 2));

    ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Floss", "timing": {"way": "before_event", "event": dentist, "days_before": 7}}),
    );
    ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Shin guards", "timing": {"way": "before_event", "event": soccer, "occurrence": "2026-12-03T17:00", "days_before": 1}}),
    );
    let t = ok(
        &mut sam,
        json!({"do": "event_todos", "event": dentist, "today": "2026-12-01"}),
    )["todos"]
        .clone();
    assert_eq!(
        (
            t[0]["title"].clone(),
            t[0]["due"].clone(),
            t[0]["tie"].clone(),
            t[0]["days_before"].clone(),
            t.as_array().unwrap().len()
        ),
        (
            json!("Floss"),
            json!("2026-12-02"),
            json!("before"),
            json!(7),
            1
        )
    );
    let t = ok(&mut sam, json!({"do": "event_todos", "event": soccer, "occurrence": "2026-12-03T17:00", "today": "2026-12-01"}))["todos"].clone();
    assert_eq!(
        (t[0]["title"].clone(), t[0]["occurrence"].clone()),
        (json!("Shin guards"), json!("2026-12-03T17:00"))
    );
    assert_eq!(
        ok(
            &mut sam,
            json!({"do": "event_todos", "event": soccer, "occurrence": "2026-12-15T17:00", "today": "2026-12-01"})
        )["todos"],
        json!([])
    );
    fails(
        &mut sam,
        json!({"do": "event_todos", "event": dentist}),
        "bad_argument",
    );

    let set = ok(
        &mut sam,
        json!({"do": "who_set", "table": "event", "row": dentist, "column": "title"}),
    )["set_by"]
        .clone();
    assert_eq!(
        (set["how"].clone(), set["by"].clone()),
        (json!("calendar"), Json::Null)
    );
    ok(
        &mut sam,
        json!({"do": "set_event_note", "event": dentist, "note": "Bring the card"}),
    );
    let set = ok(
        &mut sam,
        json!({"do": "who_set", "table": "event", "row": dentist, "column": "note"}),
    )["set_by"]
        .clone();
    assert_eq!(
        (set["how"].clone(), set["by"]["name"].clone()),
        (json!("person"), json!("Sam"))
    );
    assert_eq!(
        ok(
            &mut sam,
            json!({"do": "who_set", "table": "event", "row": dentist, "column": "kind"})
        )["set_by"],
        Json::Null
    );
    fails(
        &mut sam,
        json!({"do": "who_set", "table": "event", "row": dentist, "column": "colour"}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "who_set", "table": "rocket", "row": dentist, "column": "title"}),
        "bad_argument",
    );
}

#[test]
fn homes_lists_whats_gone_and_why_and_a_zone_the_core_refuses() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let honda = add(
        &mut sam,
        json!({"name": "The Honda", "fields": {"type": "vehicle", "kind": "car", "make": "Honda", "model": "CR-V", "year": 2019}}),
    );
    let sienna = add(
        &mut sam,
        json!({"name": "The Sienna", "picture": "thing-vehicle-van", "fields": {"type": "vehicle", "make": "Toyota"}}),
    );
    let paws = add(
        &mut sam,
        json!({"name": "Paws & Claws", "fields": {"type": "provider", "does": "vet"}}),
    );
    let biscuit = add(
        &mut sam,
        json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog", "breed": "Beagle"}}),
    );
    ok(
        &mut sam,
        json!({"do": "add_use", "entity": biscuit, "provider": paws, "job": "vet"}),
    );
    ok(
        &mut sam,
        json!({"do": "mark_gone", "entity": sienna, "on": "2022-06", "why": "sold"}),
    );
    let l = ok(&mut sam, json!({"do": "home_lists"}))["lists"].clone();
    assert_eq!(
        (
            l["vehicles"][0]["id"].clone(),
            l["vehicles"][0]["year"].clone(),
            l["vehicles"][0]["model"].clone()
        ),
        (json!(honda), json!(2019), json!("CR-V"))
    );
    assert_eq!(l["animals"][0]["breed"], "Beagle");
    assert_eq!(
        (
            l["providers"][0]["jobs"][0]["other"].clone(),
            l["providers"][0]["jobs"][0]["job"].clone()
        ),
        (json!(biscuit), json!("vet"))
    );
    let gone = &l["gone"][0];
    assert_eq!(
        (
            gone["id"].clone(),
            gone["entity_type"].clone(),
            gone["picture"].clone()
        ),
        (json!(sienna), json!("vehicle"), json!("thing-vehicle-van"))
    );
    assert_eq!(
        gone["left"],
        json!({"on": "2022-06", "why": "sold", "why_label": "Sold"})
    );
    let page = ok(
        &mut sam,
        json!({"do": "entity_page", "entity": sienna, "today": "2026-12-01"}),
    )["page"]
        .clone();
    assert_eq!(page["left"]["why_label"], "Sold");
    let year = page["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "year")
        .unwrap()
        .clone();
    assert_eq!(
        (year["value_kind"].clone(), year["choices"].clone()),
        (json!("number"), json!([]))
    );
    let kind = page["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "kind")
        .unwrap()
        .clone();
    assert_eq!(
        (kind["value_kind"].clone(), kind["choices"][0]["id"].clone()),
        (json!("choice"), json!("car"))
    );
    let details = ok(
        &mut sam,
        json!({"do": "details_for", "type": "animal", "kind": "dog"}),
    )["details"]
        .clone();
    assert_eq!(details[0]["value_kind"], "text");
    assert!(details
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["value_kind"] == "day"));
    // A sold car's to-do stays listed, saying so, and leaves Today.
    let renew = ok(&mut sam, json!({"do": "add_todo", "title": "Renew the Sienna's registration", "about": [sienna], "timing": {"way": "on", "due": "2026-12-05"}}))["todo"].clone();
    let due = ok(&mut sam, json!({"do": "due", "today": "2026-12-10"}))["todos"].clone();
    let r = due
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == renew)
        .unwrap()
        .clone();
    assert_eq!(
        (
            r["about_gone"].clone(),
            r["showing"].clone(),
            r["overdue"].clone()
        ),
        (json!(true), json!(false), json!(false))
    );
    let today = ok(
        &mut sam,
        json!({"do": "today", "today": "2026-12-10", "everyone": true}),
    )["todos"]
        .clone();
    assert!(today.as_array().unwrap().iter().all(|d| d["id"] != renew));

    let reasons = ok(&mut sam, json!({"do": "gone_reasons", "type": "animal"}))["choices"].clone();
    assert_eq!(
        reasons,
        json!([{"id": "passed_away", "label": "Passed away"}, {"id": "given_away", "label": "Given away"}])
    );
    fails(
        &mut sam,
        json!({"do": "gone_reasons", "type": "dragon"}),
        "bad_argument",
    );
    fails(&mut sam, json!({"do": "gone_reasons"}), "bad_argument");

    fails(
        &mut sam,
        json!({"do": "set_household", "change": {"time_zone": "Mars/Olympus"}}),
        "bad_time_zone",
    );
    ok(
        &mut sam,
        json!({"do": "set_household", "change": {"time_zone": "Asia/Tokyo"}}),
    );
    fails(
        &mut sam,
        json!({"do": "add_event", "title": "Bad", "starts": "2026-11-25T10:00", "ends": "2026-11-25T11:00", "time_zone": "Mars/Olympus"}),
        "bad_time_zone",
    );
}

#[test]
fn a_phone_joins_first_and_says_whose_it_is_after() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let s = ok(&mut sam, json!({"do": "status"}));
    // The recovery key is made with the household: there is a code, and nobody is asked to write it down.
    assert_eq!(
        (
            s["recovery_waiting"].clone(),
            s["has_recovery_code"].clone(),
            s["person_needed"].clone()
        ),
        (json!(false), json!(true), json!(false))
    );
    let words = ok(&mut sam, json!({"do": "set_recovery", "keep": true}))["words"]
        .as_str()
        .unwrap()
        .to_owned();
    let s = ok(&mut sam, json!({"do": "status"}));
    assert_eq!(
        (
            s["recovery_waiting"].clone(),
            s["has_recovery_code"].clone()
        ),
        (json!(true), json!(true))
    );
    assert!(!s.to_string().contains(&words));
    ok(&mut sam, json!({"do": "recovery_shown"}));
    assert_eq!(
        ok(&mut sam, json!({"do": "status"}))["recovery_waiting"],
        false
    );
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut jo = w.device("jo");
    let r = ok(
        &mut jo,
        json!({"do": "join", "invite": invite, "person_later": true, "device_name": "Jo's iPhone"}),
    );
    assert_eq!(
        (
            r["state"].clone(),
            r["person"].clone(),
            r["person_needed"].clone()
        ),
        (json!("member"), Json::Null, json!(true))
    );
    fails(
        &mut jo,
        json!({"do": "add_todo", "title": "Buy milk"}),
        "no_person",
    );
    // The core refuses every other way of changing something too, the ones that never asked for an author.
    let reading = family(json!([]));
    fails(
        &mut jo,
        json!({"do": "take_calendar_reading", "reading": reading}),
        "no_person",
    );
    fails(&mut jo, json!({"do": "invite", "adult": true}), "no_person");
    fails(&mut jo, json!({"do": "set_recovery"}), "no_person");
    // It still reads and keeps in step.
    ok(&mut jo, json!({"do": "sync"}));
    ok(&mut jo, json!({"do": "home_lists"}));
    // Which one are you? Someone new; asked again with the same command id, answered from the record.
    let first = ok(
        &mut jo,
        json!({"do": "set_device_person", "name": "Jo", "id": "who-1"}),
    );
    assert_eq!(
        (
            first["status"]["person"].clone(),
            first["status"]["person_needed"].clone()
        ),
        (first["id"].clone(), json!(false))
    );
    assert_eq!(
        ok(
            &mut jo,
            json!({"do": "set_device_person", "name": "Jo", "id": "who-1"})
        )["repeated"],
        true
    );
    // Asked again without the id: no second Jo; the name is the Jo already here.
    let again = ok(&mut jo, json!({"do": "set_device_person", "name": "jo"}));
    assert_eq!(
        (
            again["entry"].clone(),
            again["existing"].clone(),
            again["id"].clone()
        ),
        (Json::Null, json!(true), first["id"].clone())
    );
    // Someone else needs `change`.
    let sam_id = ok(&mut sam, json!({"do": "status"}))["person"].clone();
    settle(&mut [&mut sam, &mut jo]);
    fails(
        &mut jo,
        json!({"do": "set_device_person", "person": sam_id}),
        "person_already_set",
    );
    fails(
        &mut jo,
        json!({"do": "set_device_person", "person": sam_id, "change": "yes"}),
        "bad_argument",
    );
    ok(
        &mut jo,
        json!({"do": "set_device_person", "person": sam_id, "change": true}),
    );
    ok(
        &mut jo,
        json!({"do": "set_device_person", "person": first["id"], "change": true}),
    );
    // A child's phone is a child: never Sam, a new name saved as a child.
    let invite = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut kid = w.device("kid");
    ok(
        &mut kid,
        json!({"do": "join", "invite": invite, "person_later": true, "device_name": "The kids' iPad"}),
    );
    fails(
        &mut kid,
        json!({"do": "set_device_person", "person": sam_id, "change": true}),
        "not_a",
    );
    let mia = ok(&mut kid, json!({"do": "set_device_person", "name": "Mia"}))["id"].clone();
    let page = ok(
        &mut kid,
        json!({"do": "entity_page", "entity": mia, "today": "2026-12-01"}),
    )["page"]
        .clone();
    assert_eq!(
        page["columns"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "role")
            .unwrap()["value"],
        "child"
    );
    ok(&mut jo, json!({"do": "add_todo", "title": "Buy milk"}));
    fails(&mut jo, json!({"do": "set_device_person"}), "bad_argument");
    fails(
        &mut jo,
        json!({"do": "set_device_person", "name": "Jo", "person": first["id"]}),
        "bad_argument",
    );
    fails(
        &mut jo,
        json!({"do": "set_device_person", "person": "0123456789abcdef0123456789abcdef"}),
        "not_there",
    );
    settle(&mut [&mut sam, &mut jo]);

    // Recovering: the people arrive, then "which one are you?" picks Sam; no second Sam.
    let sam_person = ok(&mut sam, json!({"do": "status"}))["person"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut found = w.device("found");
    let r = ok(
        &mut found,
        json!({"do": "recover", "mailbox": w.url, "words": words, "person_later": true, "device_name": "Sam's new iPhone"}),
    );
    assert_eq!(r["person_needed"], true);
    ok(
        &mut found,
        json!({"do": "set_device_person", "person": sam_person}),
    );
    let people: Vec<Json> = ok(&mut found, json!({"do": "home_lists"}))["lists"]["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].clone())
        .collect();
    assert_eq!(people, vec![json!("Jo"), json!("Sam")]);
    // A phone with no household can't say.
    let mut lone = w.device("lone");
    fails(
        &mut lone,
        json!({"do": "set_device_person", "name": "Eli"}),
        "not_set_up",
    );
}

#[test]
fn a_removed_phone_forgets_the_household_and_joins_again() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut jo = w.device("jo");
    ok(
        &mut jo,
        json!({"do": "join", "invite": invite, "name": "Jo Quixotic", "device_name": "Jo's iPhone", "id": "join-1"}),
    );
    ok(
        &mut jo,
        json!({"do": "add_todo", "title": "Feed the Zanzibar fish", "id": "todo-1"}),
    );
    fails(&mut jo, json!({"do": "forget_household"}), "still_belongs");
    fails(
        &mut jo,
        json!({"do": "forget_household", "asked": "yes"}),
        "bad_argument",
    );
    let jo_device = ok(&mut jo, json!({"do": "status"}))["device"].clone();
    settle(&mut [&mut sam, &mut jo]);
    ok(&mut sam, json!({"do": "remove", "device": jo_device}));
    ok(&mut jo, json!({"do": "sync"}));
    assert_eq!(ok(&mut jo, json!({"do": "status"}))["state"], "removed");
    let r = ok(&mut jo, json!({"do": "forget_household"}));
    assert_eq!(
        (
            r["state"].clone(),
            r["household"].clone(),
            r["person"].clone()
        ),
        (json!("not_set_up"), Json::Null, Json::Null)
    );
    assert_eq!(
        ok(&mut jo, json!({"do": "home_lists"}))["lists"]["people"],
        json!([])
    );
    assert_eq!(ok(&mut jo, json!({"do": "todos"}))["todos"], json!([]));
    drop(jo);
    for f in [
        "household.sqlite",
        "household.sqlite-wal",
        "commands.sqlite",
        "commands.sqlite-wal",
    ] {
        let bytes = std::fs::read(w.dir.path().join("jo").join(f)).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !text.contains("Zanzibar") && !text.contains("Quixotic"),
            "{f} still holds the household"
        );
    }
    let mut jo = w.device("jo");
    assert_eq!(ok(&mut jo, json!({"do": "status"}))["state"], "not_set_up");
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        ok(
            &mut jo,
            json!({"do": "join", "invite": invite, "name": "Jo", "device_name": "Jo's iPhone"})
        )["state"],
        "member"
    );
}

#[test]
fn devices_come_in_the_order_they_joined_by_number() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut eli = w.device("eli");
    ok(
        &mut eli,
        json!({"do": "join", "invite": invite, "name": "Eli"}),
    );
    // Bundles take numbers from the household's one count, so Jo joins past 10.
    for i in 0..10 {
        ok(
            &mut sam,
            json!({"do": "add_todo", "title": format!("To-do {i}")}),
        );
        ok(&mut sam, json!({"do": "sync"}));
    }
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut jo = w.device("jo");
    ok(
        &mut jo,
        json!({"do": "join", "invite": invite, "name": "Jo"}),
    );
    ok(&mut sam, json!({"do": "sync"}));
    let list = ok(&mut sam, json!({"do": "devices"}))["devices"].clone();
    let joined: Vec<u64> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["joined_at"].as_u64().unwrap())
        .collect();
    assert_eq!(joined.len(), 3);
    assert!(joined[2] >= 10 && joined[1] < 10, "{joined:?}");
    assert!(joined.windows(2).all(|p| p[0] < p[1]), "{joined:?}");
}

#[test]
fn skip_before_a_booked_appointment_answers_with_the_new_next_due() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let event = ok(&mut sam, json!({"do": "add_event", "title": "Grooming", "starts": "2026-11-24T10:00", "ends": "2026-11-24T11:00"}))["event"].clone();
    let todo = ok(&mut sam, json!({"do": "add_todo", "title": "Take Biscuit to the groomer", "timing": {"way": "repeats", "every": "P8W"}, "last_done": "2026-10-03"}))["todo"].clone();
    ok(
        &mut sam,
        json!({"do": "tie_appointment", "todo": todo, "event": event}),
    );
    let r = ok(
        &mut sam,
        json!({"do": "skip", "todo": todo, "on": "2026-11-20"}),
    );
    assert_eq!(
        (r["next"]["due"].clone(), r["next"]["target"].clone()),
        (json!("2027-01-15"), json!(true))
    );
    ok(&mut sam, json!({"do": "undo", "entry": r["entry"]}));
    let r = ok(
        &mut sam,
        json!({"do": "tick", "todo": todo, "on": "2026-11-21"}),
    );
    assert_eq!(r["next"]["due"], "2027-01-16");
}

#[test]
fn a_calendar_events_own_notes_come_through_the_commands() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let dentist = |notes: Json| {
        let mut e = json!({"source_id": "EK-dentist", "title": "Dentist", "starts": "2026-12-09T09:00", "ends": "2026-12-09T10:00",
            "starts_at": "2026-12-09T15:00:00.000Z", "ends_at": "2026-12-09T16:00:00.000Z", "all_day": false, "time_zone": "America/Chicago"});
        if !notes.is_null() {
            e["notes"] = notes;
        }
        json!([e])
    };
    let r = ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": family(dentist(json!("Bring insurance card. Ask about sealants.")))}),
    );
    let event = r["events"][0]["event"].clone();
    let v = ok(&mut sam, json!({"do": "event", "event": event}))["event"].clone();
    assert_eq!(
        (
            v["item"]["calendar_notes"].clone(),
            v["item"]["calendar_notes_cut"].clone()
        ),
        (
            json!("Bring insurance card. Ask about sealants."),
            json!(false)
        )
    );
    // An older app's reading, with no notes member: kept.
    let r = ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": family(dentist(Json::Null))}),
    );
    assert_eq!(r["entries"], json!([]));
    // Removed in the calendar: the app sends "".
    ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": family(dentist(json!("")))}),
    );
    assert_eq!(
        ok(&mut sam, json!({"do": "event", "event": event}))["event"]["item"]["calendar_notes"],
        Json::Null
    );
    fails(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": family(dentist(json!(7)))}),
        "bad_argument",
    );
}

#[test]
fn two_people_who_are_the_same_merge_through_the_command() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let jo = add(
        &mut sam,
        json!({"name": "Jo", "picture": "fox", "fields": {"type": "person"}}),
    );
    let jo2 = add(
        &mut sam,
        json!({"name": "Jo", "fields": {"type": "person"}}),
    );
    let todo = ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Buy running shoes", "who": jo2}),
    )["id"]
        .clone();
    fails(
        &mut sam,
        json!({"do": "merge_people", "from": jo, "into": jo}),
        "merge_with_itself",
    );
    let biscuit = add(
        &mut sam,
        json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}),
    );
    fails(
        &mut sam,
        json!({"do": "merge_people", "from": biscuit, "into": jo}),
        "not_a",
    );
    fails(
        &mut sam,
        json!({"do": "merge_people", "from": jo2}),
        "bad_argument",
    );
    let done = ok(
        &mut sam,
        json!({"do": "merge_people", "from": jo2, "into": jo}),
    );
    assert_eq!(done["id"], json!(jo));
    let people: Vec<Json> = ok(&mut sam, json!({"do": "home_lists"}))["lists"]["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].clone())
        .collect();
    assert_eq!(people, vec![json!("Jo"), json!("Sam")], "one Jo");
    assert_eq!(
        ok(
            &mut sam,
            json!({"do": "todo", "todo": todo, "today": "2026-12-01"})
        )["todo"]["who"],
        json!(jo)
    );
    ok(&mut sam, json!({"do": "undo", "entry": done["entry"]}));
    let people = ok(&mut sam, json!({"do": "home_lists"}))["lists"]["people"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(people, 3, "both Jos again");
    // The kept key says when and on which phone it was set.
    settle(&mut [&mut sam]);
    let kept = ok(&mut sam, json!({"do": "kept_households"}))["households"][0].clone();
    assert_eq!(
        (kept["name"].clone(), kept["set_by"].clone()),
        (json!("The Riveras"), json!("Sam's iPhone"))
    );
    assert!(kept["set_at"].is_string(), "{kept}");
}

#[test]
fn who_made_the_recovery_code_through_the_command_on_a_phone_that_joined_after() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let made = ok(&mut sam, json!({"do": "recovery_made"}))["made"].clone();
    assert_eq!(
        (
            made["device_name"].clone(),
            made["by"]["name"].clone(),
            made["device"].clone()
        ),
        (
            json!("Sam's iPhone"),
            json!("Sam"),
            ok(&mut sam, json!({"do": "status"}))["device"].clone()
        ),
        "{made}"
    );
    assert!(made["at"].is_string() && made["on"].is_string(), "{made}");
    // Jo's phone joins after the code was made, and says who she is: it knows Sam made it, and on what day.
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut jo = w.device("jo");
    ok(
        &mut jo,
        json!({"do": "join", "invite": invite, "name": "Jo", "device_name": "Jo's iPad"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let seen = ok(&mut jo, json!({"do": "recovery_made"}))["made"].clone();
    assert_eq!(
        (
            seen["by"]["name"].clone(),
            seen["on"].clone(),
            seen["at"].clone()
        ),
        (json!("Sam"), made["on"].clone(), made["at"].clone()),
        "{seen}"
    );
    // Jo makes a new code: both now say Jo.
    ok(&mut jo, json!({"do": "set_recovery"}));
    ok(&mut jo, json!({"do": "recovery_shown"}));
    settle(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        let m = ok(d, json!({"do": "recovery_made"}))["made"].clone();
        assert_eq!(
            (m["by"]["name"].clone(), m["device_name"].clone()),
            (json!("Jo"), json!("Jo's iPad")),
            "{m}"
        );
    }
}

#[test]
fn a_refused_recovery_request_must_not_rotate_the_key() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let backup = w.folder("sam").join("riveras.backup");
    ok(&mut sam, json!({"do":"write_backup", "path":backup}));
    let before = ok(&mut sam, json!({"do":"recovery_words"}));
    assert!(before["words"].is_string());
    fails(
        &mut sam,
        json!({"do":"set_recovery", "keep":"false", "id":"invalid-keep"}),
        "bad_argument",
    );
    assert_eq!(
        ok(&mut sam, json!({"do":"backup_info", "path":backup}))["current_key"],
        true
    );
    let after = ok(&mut sam, json!({"do":"recovery_words"}));
    assert!(before["words"] == after["words"]);
}

#[test]
fn linking_a_moved_appointment_checks_the_selected_start_and_round() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let add = |starts: &str, ends: &str| {
        json!({
            "do":"add_event","title":"Rose appointment","starts":starts,"ends":ends,"all_day":!starts.contains('T')
        })
    };
    let event = ok(&mut sam, add("2026-12-30T10:00", "2026-12-30T11:00"))["event"].clone();
    let other = ok(&mut sam, add("2027-01-06T12:00", "2027-01-06T13:00"))["event"].clone();
    let todo = ok(
        &mut sam,
        json!({
            "do":"add_todo","title":"Water the roses",
            "timing":{"way":"repeats","every":"P2W"},"last_done":"2026-12-15"
        }),
    )["todo"]
        .clone();
    let sheet = json!({"do":"todo","todo":todo,"today":"2026-12-22"});
    let initial = ok(&mut sam, sheet.clone())["todo"].clone();
    let mut pick = json!({"do":"tie_appointment","todo":todo,"event":event,
        "revision":initial["edit_revision"],"starts":"2026-12-30T10:00"});
    ok(
        &mut sam,
        json!({"do":"change_own_event","event":event,
        "change":{"time":{"starts":"2027-01-06T10:00","ends":"2027-01-06T11:00","all_day":false}}}),
    );
    let expired = ok(&mut sam, add("2026-12-15", "2026-12-16"))["event"].clone();
    let removed = ok(&mut sam, add("2027-01-06T14:00", "2027-01-06T15:00"))["event"].clone();
    ok(&mut sam, json!({"do":"remove_own_event","event":removed}));
    let events = ok(&mut sam, json!({"do":"events"}));
    for (target, time, reason) in [
        (expired, "2026-12-15", "record_changed"),
        (removed, "2027-01-06T14:00", "event_ended"),
    ] {
        let mut unavailable = pick.clone();
        unavailable["event"] = target;
        unavailable["starts"] = json!(time);
        fails(&mut sam, unavailable, reason);
    }
    for key in ["revision", "event"] {
        let mut broken = pick.clone();
        broken.as_object_mut().unwrap().remove(key);
        fails(&mut sam, broken, "bad_argument");
    }
    fails(&mut sam, pick.clone(), "record_changed");
    for bad in [Json::Null, json!(false), json!("2027-01-06T27:01")] {
        pick["starts"] = bad;
        fails(&mut sam, pick.clone(), "bad_argument");
    }
    assert_eq!(ok(&mut sam, sheet.clone())["todo"], initial);
    pick["starts"] = json!("2027-01-06T10:00");
    pick["id"] = json!("rose-booking");
    let result = ok(&mut sam, pick.clone());
    assert!(result["entry"].is_string());
    let retry = ok(&mut sam, pick.clone());
    assert_eq!(retry["entry"], result["entry"]);
    assert_eq!(retry["repeated"], true);
    pick["event"] = other;
    pick["starts"] = json!("2027-01-06T12:00");
    fails(&mut sam, pick.clone(), "id_reused");
    pick["id"] = json!("other-booking");
    fails(&mut sam, pick, "record_changed");
    let linked = ok(&mut sam, sheet)["todo"].clone();
    assert_eq!(linked["appointment"], event);
    assert_eq!(linked["due"]["due"], "2027-01-06");
    assert_eq!(linked["ticks"], initial["ticks"]);
    assert_eq!(ok(&mut sam, json!({"do":"events"})), events);
}

#[test]
fn ineffective_new_bookings_preserve_the_existing_round_and_calendar() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let read = ok(
        &mut sam,
        json!({"do":"take_calendar_reading","reading":family(json!([]))}),
    );
    ok(
        &mut sam,
        json!({"do":"set_new_events_calendar","calendar":read["calendar"]}),
    );
    let todo = ok(
        &mut sam,
        json!({
            "do":"add_todo","title":"Grooming","timing":{"way":"repeats","every":"P8W"},
            "last_done":"2026-12-14"
        }),
    )["todo"]
        .clone();
    let sheet = json!({"do":"todo","todo":todo,"today":"2026-12-14"});
    let book = |day: &str, revision: &Json| {
        json!({
            "do":"add_event","title":"Grooming","id":format!("groom-{day}"),
            "starts":format!("{day}T23:00"),"ends":format!("{day}T23:30"),
            "time_zone":"America/Chicago","booking":{"todo":todo,"revision":revision}
        })
    };
    let first = ok(&mut sam, sheet.clone());
    let booked = ok(
        &mut sam,
        book("2026-12-20", &first["todo"]["edit_revision"]),
    );
    let before = ok(&mut sam, sheet.clone());
    assert_eq!(before["todo"]["appointment"], booked["event"]);
    let events = ok(&mut sam, json!({"do":"events"}));
    let writes = ok(&mut sam, json!({"do":"calendar_writes"}));
    for day in ["2026-12-14", "2026-12-13"] {
        let stale = book(day, &before["todo"]["edit_revision"]);
        fails(&mut sam, stale.clone(), "record_changed");
        fails(&mut sam, stale, "record_changed");
        assert_eq!(ok(&mut sam, sheet.clone()), before);
        assert_eq!(ok(&mut sam, json!({"do":"events"})), events);
        assert_eq!(ok(&mut sam, json!({"do":"calendar_writes"})), writes);
    }
    let valid = book("2026-12-15", &before["todo"]["edit_revision"]);
    let next = ok(&mut sam, valid.clone());
    assert_eq!(ok(&mut sam, valid)["entry"], next["entry"]);
    assert_eq!(ok(&mut sam, sheet)["todo"]["appointment"], next["event"]);
}

#[test]
fn booking_a_reviewed_round_adds_the_event_and_appointment_together() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let read = ok(
        &mut sam,
        json!({"do":"take_calendar_reading","reading":family(json!([]))}),
    );
    ok(
        &mut sam,
        json!({"do":"set_new_events_calendar","calendar":read["calendar"]}),
    );
    let todo = ok(
        &mut sam,
        json!({"do":"add_todo","title":"Take Biscuit to the groomer",
        "timing":{"way":"repeats","every":"P8W"},"last_done":"2026-10-03"}),
    )["todo"]
        .clone();
    let sheet = json!({"do":"todo","todo":todo,"today":"2026-12-01"});
    let old = ok(&mut sam, sheet.clone())["todo"]["edit_revision"].clone();
    let mut request = json!({"do":"add_event","id":"grooming","title":"Grooming",
        "starts":"2026-12-11T09:00","ends":"2026-12-11T10:00",
        "booking":{"todo":todo,"revision":old}});
    ok(&mut sam, json!({"do":"tick","todo":todo,"on":"2026-12-01"}));
    let events = json!({"do":"events"});
    let writes = json!({"do":"calendar_writes"});
    let before = ok(&mut sam, events.clone());
    fails(&mut sam, request.clone(), "record_changed");
    assert_eq!(ok(&mut sam, events.clone()), before);
    assert_eq!(ok(&mut sam, writes.clone())["writes"], json!([]));
    let current = ok(&mut sam, sheet.clone())["todo"].clone();
    request["booking"]["revision"] = current["edit_revision"].clone();
    // Reviewing a later round is a new command, not a retry of the old one.
    fails(&mut sam, request.clone(), "id_reused");
    fails(
        &mut sam,
        json!({"do":"tie_appointment","todo":todo,"revision":null}),
        "bad_argument",
    );
    let mut malformed = request.clone();
    malformed["id"] = json!("grooming-malformed");
    malformed["booking"]["revision"] = Json::Null;
    fails(&mut sam, malformed, "unreadable");
    assert_eq!(ok(&mut sam, writes.clone())["writes"], json!([]));
    request["id"] = json!("grooming-current");
    let added = ok(&mut sam, request.clone());
    assert!(added["entry"].is_string());
    assert_eq!(added["write"]["event"], added["event"]);
    assert_eq!(
        ok(&mut sam, sheet.clone())["todo"]["appointment"],
        added["event"]
    );
    let again = ok(&mut sam, request);
    assert_eq!(again["repeated"], true);
    assert_eq!(again["entry"], added["entry"]);
    assert_eq!(again["event"], added["event"]);
    assert_eq!(
        ok(&mut sam, writes.clone())["writes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fails(
        &mut sam,
        json!({"do":"tie_appointment","todo":todo,"revision":old}),
        "record_changed",
    );
    ok(&mut sam, json!({"do":"undo","entry":added["entry"]}));
    let restored = ok(&mut sam, sheet)["todo"].clone();
    assert_eq!(restored["appointment"], current["appointment"]);
    assert_eq!(restored["ticks"], current["ticks"]);
    assert_eq!(ok(&mut sam, writes)["writes"], json!([]));
}

#[test]
fn a_reviewed_event_edit_keeps_its_people_and_note_with_the_title() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let van = add(
        &mut sam,
        json!({"name":"The Sienna","fields":{"type":"vehicle","make":"Toyota"}}),
    );
    let event = ok(
        &mut sam,
        json!({"do":"add_event","title":"Inspection",
        "starts":"2026-12-11T09:00","ends":"2026-12-11T10:00","note":"Bring papers"}),
    )["event"]
        .clone();
    let sheet = json!({"do":"event","event":event});
    let old = ok(&mut sam, sheet.clone())["event"]["edit_revision"].clone();
    ok(
        &mut sam,
        json!({"do":"set_event_whom","event":event,"for":[van]}),
    );
    for mut action in [
        json!({"do":"change_own_event","change":{"title":"Old draft"}}),
        json!({"do":"change_own_event","change":{}}),
        json!({"do":"set_event_whom","for":[]}),
        json!({"do":"set_event_note","note":null}),
        json!({"do":"set_event_kind","kind":"appointment"}),
        json!({"do":"remove_own_event"}),
    ] {
        action["event"] = event.clone();
        action["revision"] = old.clone();
        fails(&mut sam, action, "record_changed");
    }
    fails(
        &mut sam,
        json!({"do":"remove_own_event","event":event,"revision":null}),
        "bad_argument",
    );
    let before = ok(&mut sam, sheet.clone())["event"].clone();
    assert_ne!(before["edit_revision"], old);
    assert_eq!(before["item"]["for_whom"][0]["entity"], van);
    let edit = json!({"do":"change_own_event","id":"inspection-change","event":event,
        "revision":before["edit_revision"],"change":{"title":"At the shop","note":null},"for":[]});
    let receipt = ok(&mut sam, edit.clone());
    assert_eq!(receipt["entry"], ok(&mut sam, edit)["entry"]);
    let changed = ok(&mut sam, sheet.clone())["event"].clone();
    assert_eq!(changed["item"]["title"], "At the shop");
    assert_eq!(changed["item"]["note"], Json::Null);
    assert_eq!(changed["item"]["for_whom"], json!([]));
    ok(&mut sam, json!({"do":"undo","entry":receipt["entry"]}));
    assert_eq!(ok(&mut sam, sheet)["event"], before);
}

#[test]
fn a_delayed_reminder_cannot_complete_the_next_round() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let todo = ok(
        &mut sam,
        json!({"do":"add_todo","title":"Groom Biscuit",
        "timing":{"way":"repeats","every":"P8W"},"last_done":"2026-10-03"}),
    )["todo"]
        .clone();
    let sheet = json!({"do":"todo","todo":todo,"today":"2026-11-28"});
    let first = ok(&mut sam, sheet.clone())["todo"].clone();
    let plan = ok(
        &mut sam,
        json!({"do":"notification_plan","now":"2026-11-19T06:00","hour":8,"minute":0}),
    );
    let n = &plan["plan"]["schedule"][0];
    assert_eq!(n["todo"], todo);
    let reminder =
        json!({"revision":first["edit_revision"],"due":n["due"],"time_zone":n["time_zone"]});
    ok(&mut sam, json!({"do":"tick","todo":todo,"on":"2026-11-27"}));
    let next = ok(&mut sam, sheet.clone())["todo"].clone();
    assert_ne!(next["edit_revision"], first["edit_revision"]);
    for action in ["tick", "skip"] {
        fails(
            &mut sam,
            json!({"do":action,"todo":todo,"on":"2026-11-28","reminder":reminder}),
            "record_changed",
        );
        assert_eq!(ok(&mut sam, sheet.clone())["todo"], next);
    }
    fails(
        &mut sam,
        json!({"do":"todo","todo":todo,"today":"2026-11-28","reminder":reminder}),
        "record_changed",
    );
    assert_eq!(n["revision"], first["edit_revision"]);
    assert_eq!(n["repeats"], true);
}

#[test]
fn a_reminder_tracks_a_moved_appointment_and_retries_the_same_skip_once() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let event = ok(
        &mut sam,
        json!({"do":"add_event","title":"Appointment",
        "starts":"2026-11-24T10:00","ends":"2026-11-24T11:00"}),
    )["event"]
        .clone();
    let todo = ok(
        &mut sam,
        json!({"do":"add_todo","title":"Groom Biscuit",
        "timing":{"way":"repeats","every":"P8W"},"last_done":"2026-10-03"}),
    )["todo"]
        .clone();
    ok(
        &mut sam,
        json!({"do":"tie_appointment","todo":todo,"event":event}),
    );
    let target = |s: &mut Session| {
        let plan = ok(
            s,
            json!({"do":"notification_plan","now":"2026-11-19T06:00","hour":8,"minute":0}),
        );
        let n = &plan["plan"]["schedule"][0];
        json!({"revision":n["revision"],"due":n["due"],"time_zone":n["time_zone"]})
    };
    let before = target(&mut sam);
    assert_eq!(before["due"], "2026-11-24");
    let sheet = json!({"do":"todo","todo":todo,"today":"2026-11-24","reminder":before});
    ok(&mut sam, sheet.clone());
    ok(
        &mut sam,
        json!({"do":"change_own_event","event":event,"change":{
        "time":{"starts":"2026-11-25T10:00","ends":"2026-11-25T11:00","all_day":false}}}),
    );
    let current = target(&mut sam);
    assert_eq!(current["due"], "2026-11-25");
    assert_eq!(before["revision"], current["revision"]);
    fails(&mut sam, sheet, "record_changed");
    fails(
        &mut sam,
        json!({"do":"tick","todo":todo,"on":"2026-11-24","reminder":before}),
        "record_changed",
    );
    for damaged in [Json::Null, json!({}), json!("not a reminder")] {
        fails(
            &mut sam,
            json!({"do":"tick","todo":todo,"on":"2026-11-24","reminder":damaged}),
            "bad_argument",
        );
    }
    let skip =
        json!({"do":"skip","todo":todo,"on":"2026-11-24","reminder":current,"id":"reminder-skip"});
    let first = ok(&mut sam, skip.clone());
    assert_eq!(first["next"]["due"], "2027-01-19");
    assert_eq!(first["entry"], ok(&mut sam, skip)["entry"]);
    ok(&mut sam, json!({"do":"undo","entry":first["entry"]}));
    assert_eq!(target(&mut sam)["due"], current["due"]);
    assert_eq!(
        target(&mut sam),
        current,
        "undo restores the reviewed round"
    );
}

#[test]
fn late_tasks_do_not_leave_an_actionable_reminder_after_deletion() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    start(&w, &mut sam);
    let invite = ok(&mut sam, json!({"do":"invite","adult":true}))["invite"].clone();
    ok(&mut jo, json!({"do":"join","name":"Jo","invite":invite}));
    let pet = add(
        &mut sam,
        json!({"name":"Biscuit","fields":{"type":"animal","kind":"dog"}}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let deleted = ok(&mut sam, json!({"do":"delete_entity","entity":pet}));
    let task = ok(
        &mut jo,
        json!({"do":"add_todo","title":"Walk Biscuit","about":[pet],
        "timing":{"way":"on","due":"2026-11-28"}}),
    )["todo"]
        .clone();
    let schedule = json!({"do":"notification_plan","now":"2026-11-28T06:00","hour":8,"minute":0});
    let notice = ok(&mut jo, schedule.clone())["plan"]["schedule"][0].clone();
    assert_eq!(notice["todo"], task);
    let reminder =
        json!({"revision":notice["revision"],"due":notice["due"],"time_zone":notice["time_zone"]});
    settle(&mut [&mut sam, &mut jo]);
    for phone in [&mut sam, &mut jo] {
        let due = ok(phone, json!({"do":"due","today":"2026-11-28"}));
        assert_eq!(due["todos"][0]["about_gone"], true);
        assert_eq!(due["todos"][0]["about"], json!([]));
        assert_eq!(ok(phone, schedule.clone())["plan"]["schedule"], json!([]));
    }
    fails(
        &mut jo,
        json!({"do":"tick","todo":task,"on":"2026-11-28","reminder":reminder}),
        "record_changed",
    );
    ok(&mut sam, json!({"do":"undo","entry":deleted["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(ok(&mut jo, schedule)["plan"]["schedule"][0]["todo"], task);
}
