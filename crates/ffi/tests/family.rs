//! Lists, chores, shared devices and colours through the JSON door, against the real mailbox's server on
//! 127.0.0.1: a grown-up adds the household's kitchen iPad side by side (it shows the code, the phone scans it and
//! says it's the household's, shared), names it and sets its code; Nora's iPad joins as a child's; everyone adds and ticks; refusals are typed.

mod common;

use common::{fails, ok, settle, World};
use serde_json::{json, Value as Json};

const DAY: &str = "2026-12-02";

#[test]
fn a_shared_device_joins_side_by_side_and_everyone_adds_and_ticks() {
    let w = World::new();
    let (mut sam, mut nora, mut screen) = (w.device("sam"), w.device("nora"), w.device("screen"));
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone", "time_zone": "America/Chicago", "week_starts": "sunday"}),
    );
    let nora_id = ok(&mut sam, json!({"do": "add_entity", "entity": {"name": "Nora", "fields": {"type": "person", "role": "child", "birthday": "2017-04-02"}}}))["id"].as_str().unwrap().to_owned();
    // Nora's iPad joins as a child's, by invite.
    let invite = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"].clone();
    ok(
        &mut nora,
        json!({"do": "join", "invite": invite, "person": nora_id, "device_name": "Nora's iPad"}),
    );
    // An attachment outside the screen's visible photos still needs to be
    // carried with the device copy. It must stay unavailable to the display.
    let picture = w.folder("porch.jpg");
    std::fs::write(&picture, b"Riveras' porch").unwrap();
    let file = ok(&mut sam, json!({"do":"add_file", "path":picture}))["id"].clone();

    // Put the file row in the saved household before making the copy.
    // Only Sam holds the bytes.
    settle(&mut [&mut sam, &mut nora]);

    // The screen shows a code; Sam's phone scans it and admits it as a device that isn't a grown-up's.
    let secret = "c2VjcmV0IGZyb20gdGhlIHNjcmVlbg==";
    let hello = ok(
        &mut screen,
        json!({"do": "near_hello", "name": "iPad", "secret": secret}),
    )["hello"]
        .clone();
    let check = ok(
        &mut sam,
        json!({"do": "near_check", "hello": hello, "secret": secret}),
    );
    let screen_id = check["device"].as_str().unwrap().to_owned();
    let out = w.dir.path().join("for-screen.copy");
    let admitted = ok(
        &mut sam,
        json!({"do": "admit_near", "hello": hello, "secret": secret, "adult": false, "path": out}),
    );
    // "Whose is this?": the household's, shared. Named, and its family screen set, before it has even joined.
    ok(
        &mut sam,
        json!({"do": "set_device_settings", "device": screen_id, "change": {"shared": true, "name": "The kitchen screen", "night_from": 1290}}),
    );
    ok(
        &mut sam,
        json!({"do": "set_screen_code", "device": screen_id, "code": "2468"}),
    );
    let into = w.dir.path().join("from-sam.copy");
    std::fs::copy(&out, &into).unwrap();
    let joined = ok(
        &mut screen,
        json!({"do": "join_near", "invite_sealed": admitted["invite_sealed"], "path": into, "shared": true}),
    );
    assert_eq!(
        (
            joined["state"].clone(),
            joined["role"].clone(),
            joined["person_needed"].clone()
        ),
        (json!("member"), json!("shared"), json!(false))
    );
    // Admission changed the role before the two devices exchanged their
    // file lists. The receiver must finish even though the screen is active.
    let owed = json!({"do":"files_owed"});
    let files = ok(&mut screen, owed.clone())["files"].clone();
    assert_eq!(files, json!([file]));
    let dir = w.folder("transfer");
    std::fs::create_dir_all(&dir).unwrap();
    let offered = ok(
        &mut sam,
        json!({"do":"near_files", "files":files, "dir":dir}),
    );
    let path = &offered["files"][0]["path"];
    let receipt = ok(&mut screen, json!({"do":"take_near_file", "path":path}));
    assert_eq!(receipt["file"], file);
    assert_eq!(receipt["files_owed"], 0);
    assert_eq!(ok(&mut screen, owed)["files"], json!([]));
    for cmd in [
        json!({"do":"tie_appointment","todo":screen_id,"event":file,
            "starts":DAY,"revision":"0".repeat(64)}),
        json!({"do":"plan_registration","today":DAY}),
        json!({"do":"plan_appliance","choices":{"today":DAY,"last":"never"},
            "entity":{"name":"The furnace","fields":{"type":"appliance","kind":"furnace"}}}),
        json!({"do":"file_path", "file":file}),
        json!({"do":"fetch_file", "file":file}),
        json!({"do":"near_files", "files":files, "dir":dir}),
    ] {
        fails(&mut screen, cmd, "not_on_a_screen");
    }
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(ok(&mut nora, json!({"do": "status"}))["role"], "child");
    let devices = ok(&mut sam, json!({"do": "devices"}))["devices"].clone();
    let shared: Vec<(bool, bool)> = devices
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["shared"].as_bool().unwrap(),
                d["family_screen"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(shared, [(false, false), (false, false), (true, true)]);
    assert_eq!(
        ok(&mut screen, json!({"do":"check_screen_code","code":"2468"}))["right"],
        true
    );
    let s = ok(&mut screen, json!({"do": "device_settings"}))["settings"].clone();
    assert_eq!(
        (
            s["name"].clone(),
            s["night_from"].clone(),
            s["code_set"].clone(),
            s["family_screen"].clone()
        ),
        (
            json!("The kitchen screen"),
            json!(1290),
            json!(true),
            json!(true)
        )
    );
    // Nora turns her own iPad's family-screen layout on; it stays hers.
    let mine = ok(&mut nora, json!({"do": "status"}))["device"].clone();
    ok(
        &mut nora,
        json!({"do": "set_device_settings", "device": mine, "change": {"family_screen": true}}),
    );
    fails(
        &mut nora,
        json!({"do": "set_device_settings", "device": screen_id, "change": {"family_screen": false}}),
        "childs_device",
    );

    // Lists: everyone adds; the screen and Nora tick; only Sam removes.
    ok(
        &mut sam,
        json!({"do": "add_list_items", "texts": ["Milk", "Bread"]}),
    );
    ok(
        &mut screen,
        json!({"do": "add_list_items", "text": "Apples"}),
    );
    let bananas = ok(
        &mut nora,
        json!({"do": "add_list_items", "text": "Bananas"}),
    )["id"]
        .clone();
    ok(
        &mut nora,
        json!({"do": "tick_list_item", "item": bananas, "ticked": true}),
    );
    fails(
        &mut nora,
        json!({"do": "remove_list_item", "item": bananas}),
        "childs_device",
    );
    fails(
        &mut screen,
        json!({"do": "add_list", "name": "Costco"}),
        "not_on_a_screen",
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    let list = ok(&mut sam, json!({"do": "list"}))["list"].clone();
    assert_eq!(list["to_get"].as_array().unwrap().len(), 3);
    assert_eq!(list["chips"], json!(["Bananas"]));
    assert_eq!(list["suggestions"], json!([]));
    ok(&mut sam, json!({"do":"clear_ticked","list":list["id"]}));
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    for copy in [&mut sam, &mut nora, &mut screen] {
        let current = ok(copy, json!({"do":"list"}));
        assert_eq!(current["list"]["suggestions"], json!(["Bananas"]));
    }
    let apples = list["to_get"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["text"] == "Apples")
        .unwrap()
        .clone();
    assert_eq!(apples["added"]["screen"], "The kitchen screen");
    let lists = ok(&mut sam, json!({"do": "lists"}))["lists"].clone();
    assert_eq!(
        (lists[0]["name"].clone(), lists[0]["to_get"].clone()),
        (json!("Groceries"), json!(3))
    );

    // Chores: Sam sets one; Nora ticks hers on the screen; taking it back needs the code there.
    let chore = ok(&mut sam, json!({"do": "add_chore", "chore": {"title": "Feed Biscuit", "icon": "bowl", "days": 127, "stars": 2, "for_whom": [nora_id]}}))["id"].clone();
    let reward = ok(&mut sam, json!({"do": "add_reward", "reward": {"title": "Movie night", "icon": "film", "stars": 2, "child": nora_id}}))["id"].clone();
    fails(
        &mut nora,
        json!({"do": "add_chore", "chore": {"title": "Sneaky", "days": 127, "stars": 3, "for_whom": [nora_id]}}),
        "childs_device",
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    let tick = ok(
        &mut screen,
        json!({"do": "tick_chore", "chore": chore, "child": nora_id, "on": DAY, "by": nora_id}),
    );
    fails(
        &mut screen,
        json!({"do": "take_back_star", "tick": tick["id"]}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "take_back_star", "tick": tick["id"], "code": "1111"}),
        "wrong_code",
    );
    let chart = ok(&mut screen, json!({"do": "chores", "on": DAY}))["chores"].clone();
    assert_eq!(
        (
            chart["children"][0]["stars"].clone(),
            chart["children"][0]["goal"]["reached"].clone()
        ),
        (json!(2), json!(true))
    );
    let revision = &chart["children"][0]["goal"]["edit_revision"];
    let reviewed = json!({"do":"give_reward","reward":reward,"on":DAY,"revision":revision});
    // Nora hasn't seen the screen tick yet. A matching reading still needs an adult.
    fails(&mut nora, reviewed.clone(), "record_changed");
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    fails(&mut nora, reviewed.clone(), "childs_device");
    fails(&mut screen, reviewed.clone(), "not_on_a_screen");
    let mut with_code = reviewed.clone();
    with_code["code"] = json!("1111");
    fails(&mut screen, with_code, "wrong_code");
    assert_eq!(
        ok(&mut screen, json!({"do":"chores","on":DAY}))["chores"],
        chart
    );
    ok(
        &mut screen,
        json!({"do": "give_reward", "reward": reward, "on": DAY, "code": "2468"}),
    );
    let mut delayed = reviewed;
    delayed["code"] = json!("2468");
    fails(&mut screen, delayed, "record_changed");
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    let chart = ok(&mut sam, json!({"do": "chores", "on": DAY}))["chores"].clone();
    assert_eq!(chart["children"][0]["stars"], 0);
    assert_eq!(
        chart["children"][0]["chores"][0]["done"]["screen"],
        "The kitchen screen"
    );

    // A screen undoes what it did a moment ago; never Ask, history or the home's pages.
    let added = ok(
        &mut screen,
        json!({"do": "add_list_items", "text": "Peanut butter"}),
    );
    ok(
        &mut screen,
        json!({"do": "undo_on_screen", "entry": added["entry"]}),
    );
    fails(&mut screen, json!({"do": "ask_chats"}), "not_on_a_screen");
    fails(
        &mut screen,
        json!({"do": "notes", "entity": nora_id}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "set_device_person", "person": nora_id}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "add_todo", "title": "Sneaky"}),
        "not_on_a_screen",
    );
    let names: Vec<Json> = ok(&mut sam, json!({"do": "devices"}))["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].clone())
        .collect();
    assert_eq!(names[2], "The kitchen screen");

    // Colours: everyone has one; a grown-up picks Nora's.
    let colours = ok(&mut sam, json!({"do": "colours"}));
    assert_eq!(colours["choices"].as_array().unwrap().len(), 10);
    ok(
        &mut sam,
        json!({"do": "set_colour", "entity": nora_id, "colour": "rose"}),
    );
    fails(
        &mut sam,
        json!({"do": "set_colour", "entity": nora_id, "colour": "chartreuse"}),
        "unknown_word",
    );
    fails(
        &mut screen,
        json!({"do": "set_colour", "entity": nora_id, "colour": "teal"}),
        "not_on_a_screen",
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(
        ok(&mut screen, json!({"do": "colours"}))["colours"][&nora_id]["colour"],
        "rose"
    );
}

#[test]
fn shared_guards_private_lists_and_family_screen_visibility_through_ffi() {
    let w = World::new();
    let (mut sam, mut jo, mut screen) = (w.device("sam"), w.device("jo"), w.device("screen"));
    let sam_start = ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone", "time_zone": "America/Chicago", "week_starts": "sunday"}),
    );
    let sam_id = sam_start["person"].as_str().unwrap().to_owned();
    let jo_id = ok(&mut sam, json!({"do": "add_entity", "entity": {"name": "Jo", "fields": {"type": "person", "role": "adult"}}}))["id"].as_str().unwrap().to_owned();
    let jo_inv = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"].clone();
    let jo_joined = ok(
        &mut jo,
        json!({"do": "join", "invite": jo_inv, "person": jo_id, "device_name": "Jo's iPhone"}),
    );
    let jo_dev = jo_joined["device"].as_str().unwrap().to_owned();
    let screen_inv = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"].clone();
    let screen_joined = ok(
        &mut screen,
        json!({"do": "join", "invite": screen_inv, "shared": true, "device_name": "Kitchen screen"}),
    );
    let screen_dev = screen_joined["device"].as_str().unwrap().to_owned();
    ok(
        &mut sam,
        json!({"do": "set_device_settings", "device": screen_dev, "change": {"shared": true, "name": "Kitchen screen"}}),
    );

    // Create private list, private to-do, public to-do, private note, public note.
    let gifts = ok(
        &mut sam,
        json!({"do": "add_list", "name": "Gifts", "icon": "gift"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut sam,
        json!({"do": "add_list_items", "list": gifts, "text": "Bike"}),
    );
    ok(&mut sam, json!({"do": "add_list_items", "text": "Milk"}));
    // Groceries cannot be marked private.
    let groc_id = ok(&mut sam, json!({"do": "list"}))["list"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    fails(
        &mut sam,
        json!({"do": "set_private", "table": "list", "row": groc_id, "private": true}),
        "not_a",
    );
    ok(
        &mut sam,
        json!({"do": "set_private", "table": "list", "row": gifts, "private": true}),
    );

    let priv_todo = ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Buy surprise", "timing": {"way": "on", "due": DAY}}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut sam,
        json!({"do": "set_private", "table": "todo", "row": priv_todo, "private": true}),
    );
    let pub_todo = ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Take bins out", "timing": {"way": "on", "due": DAY}}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let priv_note = ok(
        &mut sam,
        json!({"do": "add_note", "entity": sam_id, "on": DAY, "text": "PIN 4321"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut sam,
        json!({"do": "set_private", "table": "note", "row": priv_note, "private": true}),
    );
    ok(
        &mut sam,
        json!({"do": "add_note", "entity": sam_id, "on": DAY, "text": "Likes coffee"}),
    );

    // Calendar events with screen_calendar overrides (busy_only and off).
    let read_busy = ok(
        &mut sam,
        json!({
            "do": "take_calendar_reading",
            "reading": {
                "calendar": {"key": "work", "name": "Work"},
                "from": "2026-12-01", "to": "2026-12-31", "from_at": "2026-12-01T00:00:00.000Z", "to_at": "2026-12-31T23:59:59.000Z", "permission": true, "finished": true,
                "events": [{"source_id": "w1", "title": "Secret meeting", "place": "Boardroom", "starts": "2026-12-02T10:00", "ends": "2026-12-02T11:00", "starts_at": "2026-12-02T16:00:00.000Z", "ends_at": "2026-12-02T17:00:00.000Z", "all_day": false, "notes": "Confidential"}]
            }
        }),
    );
    let cal_busy = read_busy["calendar"].as_str().unwrap().to_owned();
    let ev_busy = read_busy["events"][0]["event"].as_str().unwrap().to_owned();
    ok(
        &mut sam,
        json!({"do": "set_event_note", "event": ev_busy, "note": "Family secret note"}),
    );
    let read_off = ok(
        &mut sam,
        json!({
            "do": "take_calendar_reading",
            "reading": {
                "calendar": {"key": "priv", "name": "Private cal"},
                "from": "2026-12-01", "to": "2026-12-31", "from_at": "2026-12-01T00:00:00.000Z", "to_at": "2026-12-31T23:59:59.000Z", "permission": true, "finished": true,
                "events": [{"source_id": "p1", "title": "Hidden appt", "starts": "2026-12-02T12:00", "ends": "2026-12-02T13:00", "starts_at": "2026-12-02T18:00:00.000Z", "ends_at": "2026-12-02T19:00:00.000Z", "all_day": false}]
            }
        }),
    );
    let cal_off = read_off["calendar"].as_str().unwrap().to_owned();
    for d in [&screen_dev, &jo_dev] {
        ok(
            &mut sam,
            json!({"do": "set_screen_calendar", "device": d, "calendar": cal_busy, "shown_as": "busy_only"}),
        );
        ok(
            &mut sam,
            json!({"do": "set_screen_calendar", "device": d, "calendar": cal_off, "shown_as": "off"}),
        );
    }
    settle(&mut [&mut sam, &mut jo, &mut screen]);

    // 1) Shared device command guards: lookup, who_set, set_ask_model, test_ask_model, test_ask_model_result, history, ask.
    fails(
        &mut screen,
        json!({"do": "lookup", "name": "todos", "today": DAY, "args": {}}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "who_set", "table": "todo", "row": pub_todo, "column": "title"}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "set_ask_model", "model": null}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "test_ask_model"}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "test_ask_model_result", "test": "t1"}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "history", "table": "todo", "row": pub_todo, "column": "title"}),
        "not_on_a_screen",
    );
    fails(
        &mut screen,
        json!({"do": "check_screen_code", "code": "0000"}),
        "no_screen_code",
    );

    // 2) Shared device hides private items in todos, todo, today, lists, list, events; omits added_by in todo.
    assert_eq!(
        ok(&mut screen, json!({"do": "todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fails(
        &mut screen,
        json!({"do": "todo", "todo": priv_todo, "today": DAY}),
        "not_there",
    );
    let sc_pub = ok(
        &mut screen,
        json!({"do": "todo", "todo": pub_todo, "today": DAY}),
    )["todo"]
        .clone();
    assert_eq!(sc_pub["added_by"], Json::Null);
    assert_eq!(
        ok(&mut screen, json!({"do": "lists"}))["lists"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fails(
        &mut screen,
        json!({"do": "list", "list": gifts}),
        "not_there",
    );
    let sc_ev = ok(&mut screen, json!({"do": "events"}));
    assert_eq!(sc_ev["events"].as_array().unwrap().len(), 1);
    assert_eq!(sc_ev["events"][0]["title"], Json::Null);
    assert_eq!(sc_ev["events"][0]["place"], Json::Null);
    assert_eq!(sc_ev["events"][0]["note"], Json::Null);
    assert_eq!(sc_ev["events"][0]["calendar_notes"], Json::Null);
    assert_eq!(sc_ev["events"][0]["sources"], json!([]));
    assert_eq!(sc_ev["calendars"][0]["key"], Json::Null);
    assert_eq!(sc_ev["calendars"][0]["account"], Json::Null);
    for private in [
        "Private cal",
        "Hidden appt",
        "Boardroom",
        "Confidential",
        "Family secret note",
    ] {
        assert!(!sc_ev.to_string().contains(private));
    }
    // Shared device tick refuses invalid person & private to-do.
    fails(
        &mut screen,
        json!({"do": "tick", "todo": pub_todo, "on": DAY, "done_by": "00000000000000000000000000000099"}),
        "not_there",
    );
    fails(
        &mut screen,
        json!({"do": "tick", "todo": priv_todo, "on": DAY, "done_by": jo_id}),
        "not_there",
    );

    // 3) Personal device (Jo) with family_screen OFF sees private flags cleanly.
    let jo_todos = ok(&mut jo, json!({"do": "todos"}))["todos"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(jo_todos.len(), 2);
    assert!(jo_todos
        .iter()
        .any(|t| t["id"] == priv_todo && t["private"] == true));
    assert_eq!(
        ok(
            &mut jo,
            json!({"do": "todo", "todo": priv_todo, "today": DAY})
        )["todo"]["private"],
        true
    );
    let jo_today = ok(
        &mut jo,
        json!({"do": "today", "today": DAY, "everyone": true}),
    )["todos"]
        .as_array()
        .unwrap()
        .clone();
    assert!(jo_today
        .iter()
        .any(|t| t["id"] == priv_todo && t["private"] == true));
    assert_eq!(
        ok(&mut jo, json!({"do": "list", "list": gifts}))["list"]["private"],
        true
    );
    assert_eq!(
        ok(&mut jo, json!({"do": "notes", "entity": sam_id}))["notes"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // 4) Personal device (Jo) turns family_screen ON: hides private lists/todos/notes and applies screen_calendar,
    // while keeping entity_page / notes / lookup accessible.
    ok(
        &mut jo,
        json!({"do": "set_device_settings", "device": jo_dev, "change": {"family_screen": true}}),
    );
    assert_eq!(
        ok(&mut jo, json!({"do": "todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fails(
        &mut jo,
        json!({"do": "todo", "todo": priv_todo, "today": DAY}),
        "not_there",
    );
    assert_eq!(
        ok(&mut jo, json!({"do": "lists"}))["lists"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fails(&mut jo, json!({"do": "list", "list": gifts}), "not_there");
    assert_eq!(
        ok(&mut jo, json!({"do": "notes", "entity": sam_id}))["notes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    ok(
        &mut jo,
        json!({"do": "entity_page", "entity": sam_id, "today": DAY}),
    );
    ok(
        &mut jo,
        json!({"do": "lookup", "name": "todos", "today": DAY, "args": {}}),
    );
    let jo_ev = ok(&mut jo, json!({"do": "events"}));
    assert_eq!(jo_ev["events"].as_array().unwrap().len(), 1);
    assert_eq!(jo_ev["events"][0]["title"], Json::Null);
    assert_eq!(jo_ev["events"][0]["note"], Json::Null);
}

/// The household's today, yesterday and tomorrow in UTC (the household below keeps UTC), by this machine's clock.
fn days_around_now() -> (String, String, String) {
    use homefellow_protocol::Moment;
    let now = Moment::now().as_millis();
    let day = |ms: i64| Moment::from_millis(ms).unwrap().to_text()[..10].to_owned();
    (day(now), day(now - 86_400_000), day(now + 86_400_000))
}

#[test]
fn a_childs_device_ticks_only_today_and_changes_no_ones_role_or_home() {
    let w = World::new();
    let (mut sam, mut nora) = (w.device("sam"), w.device("nora"));
    let start = ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone", "time_zone": "UTC", "week_starts": "sunday"}),
    );
    let sam_id = start["person"].as_str().unwrap().to_owned();
    // The one who started it is a grown-up who lives here, as the core records it.
    let lists = ok(&mut sam, json!({"do": "home_lists"}))["lists"].clone();
    let me = lists["people"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == sam_id.as_str())
        .unwrap()
        .clone();
    assert_eq!(
        (me["kind"].clone(), me["lives_here"].clone()),
        (json!("adult"), json!(true))
    );
    let nora_id = ok(&mut sam, json!({"do": "add_entity", "entity": {"name": "Nora", "fields": {"type": "person", "role": "child"}}}))["id"].as_str().unwrap().to_owned();
    let eli_id = ok(&mut sam, json!({"do": "add_entity", "entity": {"name": "Eli", "fields": {"type": "person", "role": "child"}}}))["id"].as_str().unwrap().to_owned();
    let invite = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"].clone();
    ok(
        &mut nora,
        json!({"do": "join", "invite": invite, "person": nora_id, "device_name": "Nora's iPad"}),
    );
    let chore = ok(&mut sam, json!({"do": "add_chore", "chore": {"title": "Feed Biscuit", "days": 127, "stars": 1, "for_whom": [nora_id]}}))["id"].clone();
    settle(&mut [&mut sam, &mut nora]);

    let (today, yesterday, tomorrow) = days_around_now();
    for other in [&yesterday, &tomorrow] {
        fails(
            &mut nora,
            json!({"do": "tick_chore", "chore": chore, "child": nora_id, "on": other}),
            "childs_device",
        );
    }
    ok(
        &mut nora,
        json!({"do": "tick_chore", "chore": chore, "child": nora_id, "on": today}),
    );
    // A grown-up's phone may still record another day.
    ok(
        &mut sam,
        json!({"do": "tick_chore", "chore": chore, "child": nora_id, "on": yesterday}),
    );

    // Role and Lives here are a grown-up's to change; Moving out too.
    for change in [
        json!({"type": "person", "role": "adult"}),
        json!({"type": "person", "lives_here": false}),
    ] {
        fails(
            &mut nora,
            json!({"do": "change_entity", "entity": eli_id, "change": {"fields": change}}),
            "childs_device",
        );
    }
    fails(
        &mut nora,
        json!({"do": "mark_gone", "entity": sam_id, "why": "Moved out"}),
        "childs_device",
    );
    // Her other edits pass, and a person she adds keeps the role she gives them.
    ok(
        &mut nora,
        json!({"do": "change_entity", "entity": eli_id, "change": {"name": "Elias", "fields": {"type": "person", "birthday": "2020-06-11"}}}),
    );
    ok(
        &mut nora,
        json!({"do": "add_entity", "entity": {"name": "Gran", "fields": {"type": "person", "role": "adult", "lives_here": false}}}),
    );
}

#[test]
fn initial_roster_selects_apps_only_when_starting() {
    for children in [false, true] {
        let w = World::new();
        let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
        let request = json!({"do":"start","id":"start-first","mailbox":w.url,
            "household":"The Riveras","name":"Sam","time_zone":"America/Chicago",
            "setup_children":children});
        let first = ok(&mut sam, request.clone());
        let apps = |client: &mut homefellow_ffi::Session| {
            ok(client, json!({"do":"household"}))["household"]["apps"].clone()
        };
        assert_eq!(
            apps(&mut sam),
            json!({"lists":true,"chores":children,"contacts":false,"photos":false})
        );
        ok(
            &mut sam,
            json!({"do":"set_household_app","app":"lists","enabled":false}),
        );
        ok(
            &mut sam,
            json!({"do":"set_household_app","app":"chores","enabled":false}),
        );
        let invite = ok(&mut sam, json!({"do":"invite","adult":true}));
        ok(
            &mut jo,
            json!({"do":"join","invite":invite["invite"],"name":"Jo"}),
        );
        ok(
            &mut sam,
            json!({"do":"add_entity","entity":{"name":"Eli","fields":{"type":"person","role":"child"}}}),
        );
        assert_eq!(ok(&mut sam, request)["device"], first["device"]);
        settle(&mut [&mut sam, &mut jo]);
        for client in [&mut sam, &mut jo] {
            let choices = apps(client);
            assert_eq!(choices["lists"], false);
            assert_eq!(choices["chores"], false);
        }
    }
}

#[test]
fn invalid_starting_roster_never_reaches_the_mailbox_and_omission_keeps_v1() {
    let w = World::new();
    let mut sam = w.device("sam");
    for bad in [json!("false"), json!(null), json!(1)] {
        fails(
            &mut sam,
            json!({"do":"start","mailbox":w.url,"household":"The Riveras",
            "name":"Sam","time_zone":"UTC","setup_children":bad}),
            "bad_argument",
        );
        assert_eq!(ok(&mut sam, json!({"do":"status"}))["state"], "not_set_up");
    }
    fails(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras",
            "name":"Sam","setup_children":false}),
        "bad_argument",
    );
    assert_eq!(ok(&mut sam, json!({"do":"status"}))["state"], "not_set_up");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras",
            "name":"Sam","time_zone":"UTC"}),
    );
    let household = ok(&mut sam, json!({"do":"household"}));
    assert_eq!(household["household"]["apps"]["lists"], false);
    assert_eq!(household["household"]["apps"]["chores"], false);
}

#[test]
fn app_disable_closes_a_personal_detail_and_a_replay_without_deleting_it() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    // Start like a V1 household, with data but no explicit app choice.
    ok(&mut sam, json!({"do":"add_list_items","text":"Apples"}));
    let read = json!({"do":"list","id":"open-groceries"});
    let before = ok(&mut sam, read.clone())["list"].clone();
    assert_eq!(before["to_get"].as_array().unwrap().len(), 1);
    let find = json!({"do":"lookup","id":"search","name":"search",
        "args":{"words":"Apples"},"today":"2026-11-25"});
    let found = ok(&mut sam, find.clone())["answer"]["result"]["list_items"].clone();
    assert_eq!(found[0]["item"], "Apples");
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":false}),
    );
    let invite = ok(&mut sam, json!({"do":"invite","adult":true}));
    ok(
        &mut jo,
        json!({"do":"join","invite":invite["invite"],"name":"Jo"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    for client in [&mut sam, &mut jo] {
        assert!(ok(client, find.clone())["answer"]["result"]
            .get("list_items")
            .is_none());
        fails(client, read.clone(), "not_there");
        fails(client, json!({"do":"lists"}), "not_there");
        fails(client, json!({"do":"lookup","name":"lists"}), "not_there");
        fails(
            client,
            json!({"do":"set_private","table":"list"}),
            "not_there",
        );
        ok(client, json!({"do":"status"}));
        fails(
            client,
            json!({"do":"add_list_items","text":"Bread"}),
            "not_there",
        );
        assert_eq!(
            ok(client, json!({"do":"household"}))["household"]["apps"]["lists"],
            false
        );
    }
    ok(
        &mut jo,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    settle(&mut [&mut sam, &mut jo]);
    for client in [&mut sam, &mut jo] {
        assert_eq!(
            ok(client, find.clone())["answer"]["result"]["list_items"],
            found
        );
        let restored = ok(client, json!({"do":"list"}))["list"].clone();
        assert_eq!(restored["to_get"], before["to_get"]);
    }
}

#[test]
fn app_access_follows_the_current_device_and_not_the_household_switch() {
    let w = World::new();
    let (mut sam, mut eli) = (w.device("sam"), w.device("eli"));
    let start = ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam",
            "device_type":"tablet","time_zone":"UTC","setup_children":true}),
    );
    let household =
        |c: &mut homefellow_ffi::Session| ok(c, json!({"do":"household"}))["household"].clone();
    let personal = household(&mut sam);
    assert_eq!(personal["apps"]["contacts"], false);
    assert_eq!(personal["app_access"]["contacts"], "personal");
    assert_eq!(personal["can_manage_apps"], true);
    assert_eq!(personal["app_access"].as_object().unwrap().len(), 4);
    assert!(personal["app_access"].get("unknown").is_none());
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}));
    ok(
        &mut eli,
        json!({"do":"join","invite":invite["invite"],"name":"Eli"}),
    );
    settle(&mut [&mut sam, &mut eli]);
    let child = household(&mut eli);
    assert_eq!(child["app_access"], personal["app_access"]);
    assert_eq!(child["can_manage_apps"], false);
    ok(
        &mut sam,
        json!({"do":"set_device_settings","device":start["device"],
            "change":{"family_screen":true,"lists":false,"chores":true}}),
    );
    let screen = household(&mut sam);
    assert_eq!(screen["apps"], personal["apps"]);
    assert_eq!(
        screen["app_access"],
        json!({"lists":"hidden","chores":"board",
        "contacts":"hidden","photos":"frame"})
    );
    assert_eq!(screen["can_manage_apps"], false);
}

#[test]
fn a_private_list_form_is_one_checked_save_even_on_retry() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let before = ok(&mut sam, json!({"do":"lists"}));
    fails(&mut sam, json!({"do":"save_list"}), "bad_argument");
    fails(
        &mut sam,
        json!({"do":"save_list","form":{"action":"create","name":"Incomplete","private":true,"list":"bad"}}),
        "unknown_field",
    );
    for form in [
        json!({"action":"create","name":"Incomplete"}),
        json!({"action":"create","name":"Incomplete","private":null}),
        json!({"action":"create","name":"Incomplete","private":"true"}),
        json!({"action":"change","name":"Missing target","private":true}),
        json!({"action":"future","name":"Unknown","private":true}),
    ] {
        fails(
            &mut sam,
            json!({"do":"save_list","form":form}),
            "unreadable",
        );
    }
    assert_eq!(ok(&mut sam, json!({"do":"lists"})), before);
    let create = json!({"do":"save_list", "id":"gifts", "form":{
        "action":"create","name":"Birthday gifts","icon":"gift","private":true}});
    let saved = ok(&mut sam, create.clone());
    assert!(saved["entry"].is_string());
    let retry = ok(&mut sam, create.clone());
    assert_eq!(retry["id"], saved["id"]);
    assert_eq!(retry["entry"], saved["entry"]);
    let read = json!({"do":"list","list":saved["id"]});
    assert_eq!(ok(&mut sam, read.clone())["list"]["private"], true);
    fails(
        &mut sam,
        json!({"do":"save_list","form":{"action":"change","list":saved["id"],
            "name":"Should not appear","icon":"book","private":false}}),
        "unknown_word",
    );
    let unchanged = ok(&mut sam, read.clone());
    assert_eq!(unchanged["list"]["name"], "Birthday gifts");
    assert_eq!(unchanged["list"]["private"], true);
    let renamed = ok(
        &mut sam,
        json!({"do":"save_list", "id":"edit-name", "form":{
        "action":"change","list":saved["id"],"name":"Packing","private":false}}),
    );
    let public = ok(&mut sam, read.clone());
    assert_eq!(public["list"]["name"], "Packing");
    assert_eq!(public["list"]["private"], false);
    ok(&mut sam, json!({"do":"undo","entry":renamed["entry"]}));
    let restored = ok(&mut sam, read);
    assert_eq!(restored["list"]["name"], "Birthday gifts");
    assert_eq!(restored["list"]["private"], true);
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    assert_eq!(ok(&mut sam, json!({"do":"lists"})), before);
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":false}),
    );
    fails(&mut sam, create, "not_there");
}

#[test]
fn a_private_todo_is_one_edit_with_timing_about_and_visibility() {
    let w = World::new();
    let mut sam = w.device("sam");
    let by = ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    )["person"]
        .clone();
    let create = json!({"do":"add_todo","title":"Wrap presents","private":true,"id":"wrap"});
    let saved = ok(&mut sam, create.clone());
    let todo = &saved["todo"];
    assert_eq!(saved["id"], *todo);
    assert_eq!(ok(&mut sam, create)["entry"], saved["entry"]);
    let read = json!({"do":"todo","todo":todo,"today":"2026-12-18"});
    let before = ok(&mut sam, read.clone())["todo"].clone();
    assert_eq!(before["private"], true);
    for bad in [json!("false"), json!(null), json!(0)] {
        fails(
            &mut sam,
            json!({"do":"add_todo","title":"Hidden","private":bad}),
            "unreadable",
        );
    }
    for change in [
        json!({"private":null}),
        json!({"private":"true"}),
        json!({"about":null}),
        json!({"timing":null}),
        json!({"title":"Also hidden","private":false,"timing":{"way":"on","due":"2026-02-30"}}),
    ] {
        fails(
            &mut sam,
            json!({"do":"change_todo","todo":todo,"change":change}),
            "unreadable",
        );
    }
    assert_eq!(ok(&mut sam, read.clone())["todo"], before);
    let edit = json!({"do":"change_todo","id":"plan","todo":todo,"change":{
        "title":"Family dinner","private":false,"note":"Bring oranges",
        "timing":{"way":"on","due":"2026-12-19"},"about":[by,by]}});
    let result = ok(&mut sam, edit.clone());
    assert!(result["entry"].is_string());
    assert_eq!(ok(&mut sam, edit)["entry"], result["entry"]);
    let after = ok(&mut sam, read.clone());
    assert_eq!(after["todo"]["title"], "Family dinner");
    assert_eq!(after["todo"]["private"], false);
    assert_eq!(after["todo"]["timing"]["due"], "2026-12-19");
    assert_eq!(after["todo"]["about"].as_array().unwrap().len(), 1);
    let clear = ok(
        &mut sam,
        json!({"do":"change_todo","todo":todo,"change":{
        "timing":{"way":"none"},"note":null,"about":[]}}),
    );
    let cleared = ok(&mut sam, read.clone());
    assert_eq!(cleared["todo"]["timing"], json!({"way":"none"}));
    assert_eq!(cleared["todo"]["about"], json!([]));
    assert_eq!(cleared["todo"]["note"], json!(null));
    ok(&mut sam, json!({"do":"undo","entry":clear["entry"]}));
    assert_eq!(ok(&mut sam, read.clone())["todo"], after["todo"]);
    ok(&mut sam, json!({"do":"undo","entry":result["entry"]}));
    assert_eq!(ok(&mut sam, read)["todo"], before);
}

#[test]
fn todo_changes_recheck_ticks_and_relationships_before_removing_or_retiming() {
    let w = World::new();
    let mut sam = w.device("sam");
    let person = ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    )["person"]
        .clone();
    let todo = ok(&mut sam, json!({"do":"add_todo","title":"Buy stamps"}))["todo"].clone();
    let day = "2026-12-14";
    let read = json!({"do":"todo","todo":todo,"today":day});
    let first = ok(&mut sam, read.clone())["todo"]["edit_revision"].clone();
    assert!(first.is_string());
    ok(
        &mut sam,
        json!({"do":"set_todo_about","todo":todo,"about":[person]}),
    );
    fails(
        &mut sam,
        json!({"do":"remove_todo","todo":todo,"revision":first}),
        "record_changed",
    );
    let mut change = json!({"timing":{"way":"on","due":"2026-12-19"},"keep_done":true});
    fails(
        &mut sam,
        json!({"do":"change_todo","todo":todo,"change":change}),
        "record_changed",
    );
    change["revision"] = ok(&mut sam, read.clone())["todo"]["edit_revision"].clone();
    ok(&mut sam, json!({"do":"tick","todo":todo,"on":day}));
    fails(
        &mut sam,
        json!({"do":"change_todo","todo":todo,"change":change}),
        "record_changed",
    );
    let ticked = ok(&mut sam, read.clone())["todo"].clone();
    assert_eq!(ticked["timing"]["way"], "none");
    change["revision"] = ticked["edit_revision"].clone();
    let action = json!({"do":"change_todo","todo":todo,"change":change,"id":"keep"});
    let saved = ok(&mut sam, action.clone());
    assert_eq!(ok(&mut sam, action)["entry"], saved["entry"]);
    let after = ok(&mut sam, read.clone());
    assert_eq!(after["todo"]["due"]["done"], true);
    assert_eq!(after["todo"]["ticks"].as_array().unwrap().len(), 1);
    assert_eq!(after["todo"]["ticks"][0]["by"], person);
    assert_eq!(after["todo"]["ticks"][0]["on"], day);
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    assert_eq!(ok(&mut sam, read.clone())["todo"], ticked);
    fails(
        &mut sam,
        json!({"do":"remove_todo","todo":todo,"revision":null}),
        "bad_argument",
    );
    ok(
        &mut sam,
        json!({"do":"remove_todo","todo":todo,"revision":ticked["edit_revision"]}),
    );
    assert_eq!(ok(&mut sam, read)["todo"]["gone"], true);
}

#[test]
fn a_screen_reviews_the_series_before_the_code_and_never_retimes_on_a_rename() {
    let w = World::new();
    let (mut sam, mut screen) = (w.device("sam"), w.device("screen"));
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras",
        "name":"Sam","device_name":"Phone","time_zone":"America/Chicago","week_starts":"sunday"}),
    );
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}))["invite"].clone();
    let id = ok(
        &mut screen,
        json!({"do":"join","invite":invite,"shared":true,"device_name":"Kitchen"}),
    )["device"]
        .clone();
    ok(
        &mut sam,
        json!({"do":"set_device_settings","device":id,
        "change":{"shared":true,"events_edit":"code"}}),
    );
    ok(
        &mut sam,
        json!({"do":"set_screen_code","device":id,"code":"2468"}),
    );
    let pattern = "FREQ=WEEKLY;BYDAY=WE,FR;COUNT=8";
    let event = ok(
        &mut sam,
        json!({"do":"add_event","title":"Late trip","starts":"2026-12-02T23:51",
        "ends":"2026-12-03T09:07","repeats":pattern}),
    )["event"]
        .clone();
    settle(&mut [&mut sam, &mut screen]);
    let read = json!({"do":"event","event":event});
    let first = ok(&mut screen, read.clone())["event"].clone();
    assert_eq!(first["item"]["starts"], "2026-12-02T23:51");
    assert_eq!(first["own_repeat"], pattern);
    let mut request = json!({"do":"change_own_event","event":event,
        "revision":first["edit_revision"],"change":{"title":"Family trip"}});
    fails(&mut screen, request.clone(), "needs_code");
    ok(
        &mut sam,
        json!({"do":"change_own_event","event":event,"change":{"place":"East station"}}),
    );
    settle(&mut [&mut sam, &mut screen]);
    request["code"] = json!("2468");
    fails(&mut screen, request.clone(), "record_changed");
    fails(
        &mut screen,
        json!({"do":"remove_own_event","event":event,"revision":first["edit_revision"],"code":"2468"}),
        "record_changed",
    );
    let updated = ok(&mut screen, read.clone())["event"].clone();
    request["revision"] = updated["edit_revision"].clone();
    ok(&mut screen, request);
    settle(&mut [&mut sam, &mut screen]);
    let after = ok(&mut sam, read)["event"].clone();
    assert_eq!(after["item"]["title"], "Family trip");
    assert_eq!(after["item"]["place"], "East station");
    assert_eq!(after["own_repeat"], pattern);
    assert_eq!(after["item"]["starts"], first["item"]["starts"]);
    assert_eq!(after["item"]["ends"], first["item"]["ends"]);
}

#[test]
fn changing_credit_or_taking_it_back_is_one_reviewed_edit_even_with_two_completions() {
    let w = World::new();
    let mut sam = w.device("sam");
    let person = ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    )["person"]
        .clone();
    let jo = ok(
        &mut sam,
        json!({"do":"add_entity","entity":{"name":"Jo","fields":{"type":"person","role":"adult"}}}),
    )["id"]
        .clone();
    let task = ok(
        &mut sam,
        json!({"do":"add_todo","title":"Return the books"}),
    )["todo"]
        .clone();
    let read = json!({"do":"todo","todo":task,"today":"2026-12-03"});
    ok(&mut sam, json!({"do":"tick","todo":task,"on":"2026-12-01"}));
    let first = ok(&mut sam, read.clone())["todo"].clone();
    ok(
        &mut sam,
        json!({"do":"tick","todo":task,"on":"2026-12-02","done_by":jo}),
    );
    let both = ok(&mut sam, read.clone())["todo"].clone();
    assert_eq!(both["ticks"].as_array().unwrap().len(), 2);
    let revision = &both["edit_revision"];
    let edit = |change: Json| json!({"do":"change_todo","todo":task,"change":change});
    fails(
        &mut sam,
        edit(json!({"done_by":person,"revision":first["edit_revision"]})),
        "record_changed",
    );
    fails(&mut sam, edit(json!({"done_by":null})), "record_changed");
    fails(
        &mut sam,
        edit(json!({"done_by":true,"revision":revision})),
        "unreadable",
    );
    assert_eq!(ok(&mut sam, read.clone())["todo"], both);
    for (token, credit) in [("credit", person), ("untick", Json::Null)] {
        let mut action = edit(json!({"revision":revision,"done_by":credit}));
        action["id"] = json!(token);
        let saved = ok(&mut sam, action.clone());
        assert_eq!(ok(&mut sam, action)["entry"], saved["entry"]);
        let after = ok(&mut sam, read.clone())["todo"].clone();
        assert_eq!(after["due"]["done"], !credit.is_null());
        let ticks = after["ticks"].as_array().unwrap();
        assert_eq!(ticks.len(), usize::from(!credit.is_null()));
        if !credit.is_null() {
            assert_eq!(ticks[0]["by"], credit);
            assert_eq!(ticks[0]["on"], "2026-12-02");
        }
        ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
        assert_eq!(ok(&mut sam, read.clone())["todo"], both);
    }
}

#[test]
fn a_parent_can_still_finish_edits_started_in_v1() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras",
        "name":"Sam","time_zone":"America/Chicago","setup_children":true}),
    );
    let list = ok(&mut sam, json!({"do":"add_list","name":"Weekend"}))["id"].clone();
    ok(
        &mut sam,
        json!({"do":"change_list","list":list,"name":"Picnic"}),
    );
    let item = ok(
        &mut sam,
        json!({"do":"add_list_items","list":list,"text":"Pears"}),
    )["id"]
        .clone();
    fails(
        &mut sam,
        json!({"do":"add_list_items","list":list,"text":"Pears","texts":["Pears"]}),
        "bad_argument",
    );
    ok(&mut sam, json!({"do":"remove_list_item","item":item}));
    assert_eq!(
        ok(&mut sam, json!({"do":"list","list":list}))["list"]["to_get"],
        json!([])
    );
    ok(&mut sam, json!({"do":"remove_list","list":list}));
    fails(&mut sam, json!({"do":"list","list":list}), "not_there");
    let nora = ok(
        &mut sam,
        json!({"do":"add_entity","entity":{"name":"Nora",
        "fields":{"type":"person","role":"child"}}}),
    )["id"]
        .clone();
    let chore = ok(
        &mut sam,
        json!({"do":"add_chore","chore":{
        "title":"Feed Biscuit","stars":2,"days":127,"for_whom":[nora]}}),
    )["id"]
        .clone();
    let reward = ok(
        &mut sam,
        json!({"do":"add_reward","reward":{
        "title":"Movie night","stars":2,"child":nora}}),
    )["id"]
        .clone();
    ok(
        &mut sam,
        json!({"do":"change_reward","reward":reward,"title":"Trip to the park","stars":3}),
    );
    let chart = |s: &mut _| ok(s, json!({"do":"chores","on":DAY}))["chores"]["children"][0].clone();
    assert_eq!(chart(&mut sam)["goal"]["title"], "Trip to the park");
    ok(&mut sam, json!({"do":"remove_reward","reward":reward}));
    ok(&mut sam, json!({"do":"remove_chore","chore":chore}));
    let after = chart(&mut sam);
    assert!(after["goal"].is_null());
    assert_eq!(after["chores"], json!([]));
}

#[test]
fn the_chart_keeps_the_reviewed_child_stars_and_the_specific_tick() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras",
        "name":"Sam","time_zone":"America/Chicago","setup_children":true}),
    );
    let nora = ok(
        &mut sam,
        json!({"do":"add_entity","entity":{"name":"Nora",
        "fields":{"type":"person","role":"child"}}}),
    )["id"]
        .clone();
    let chore = ok(
        &mut sam,
        json!({"do":"add_chore","chore":{
        "title":"Feed Biscuit","stars":2,"days":127,"for_whom":[nora]}}),
    )["id"]
        .clone();
    let make_goal = json!({"do":"add_reward","previous":null,"reward":{
        "title":"Movie night","stars":2,"child":nora}});
    let reward = ok(&mut sam, make_goal.clone())["id"].clone();
    let chart = |s: &mut _| ok(s, json!({"do":"chores","on":DAY}))["chores"]["children"][0].clone();
    let first = chart(&mut sam);
    let rev = first["chores"][0]["edit_revision"].clone();
    let tick =
        |key: Json| json!({"do":"tick_chore","chore":chore,"child":nora,"on":DAY,"revision":key});
    ok(
        &mut sam,
        json!({"do":"change_chore","chore":chore,"change":{"stars":3}}),
    );
    fails(&mut sam, tick(rev.clone()), "record_changed");
    assert_eq!(chart(&mut sam)["stars"], 0);
    fails(&mut sam, make_goal, "record_changed");
    fails(
        &mut sam,
        json!({"do":"remove_chore","chore":chore,"revision":rev}),
        "record_changed",
    );
    fails(&mut sam, tick(Json::Null), "bad_argument");
    let edited = chart(&mut sam);
    let current = tick(edited["chores"][0]["edit_revision"].clone());
    let star = ok(&mut sam, current.clone());
    let reached = chart(&mut sam);
    assert_eq!(reached["stars"], 3);
    assert_eq!(reached["chores"][0]["done"]["entry"], star["entry"]);
    let back = json!({"do":"take_back_star","tick":star["id"],"entry":star["entry"]});
    ok(&mut sam, back.clone());
    let again = ok(&mut sam, current);
    assert_eq!(again["id"], star["id"]);
    assert_ne!(again["entry"], star["entry"]);
    fails(&mut sam, back, "record_changed");
    let give = |goal: &Json| {
        json!({"do":"give_reward","reward":reward,
        "revision":goal["edit_revision"],"on":DAY,"id":"movie-for-nora"})
    };
    fails(&mut sam, give(&edited["goal"]), "record_changed");
    let mut gift = give(&chart(&mut sam)["goal"]);
    fails(&mut sam, gift.clone(), "id_reused");
    gift["id"] = json!("reviewed-movie");
    let given = ok(&mut sam, gift.clone());
    assert_eq!(chart(&mut sam)["stars"], 0);
    let repeated = ok(&mut sam, gift);
    assert_eq!(repeated["entry"], given["entry"]);
    assert_eq!(repeated["id"], given["id"]);
    assert_eq!(repeated["repeated"], true);
    ok(
        &mut sam,
        json!({"do":"tick_chore","chore":chore,"child":nora,"on":"2026-12-03"}),
    );
    let next = chart(&mut sam);
    assert_eq!(next["stars"], 3);
    let mut late = give(&reached["goal"]);
    late["id"] = json!("late");
    fails(&mut sam, late, "record_changed");
    assert_eq!(chart(&mut sam)["stars"], 3);
}

#[test]
fn retrying_a_list_command_preserves_its_first_result_and_other_taps() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let groceries = ok(&mut sam, json!({"do":"list"}))["list"]["id"].clone();
    let add = json!({"do":"add_list_items","id":"get-milk","list":groceries,"texts":["Milk"]});
    let first = ok(&mut sam, add.clone());
    assert_ne!(first["id"], groceries);
    assert_eq!(ok(&mut sam, add)["id"], first["id"]);
    let other =
        json!({"do":"add_list_items","id":"already-on-list","list":groceries,"text":"Milk"});
    assert!(ok(&mut sam, other.clone())["entry"].is_null());
    let clear = json!({"do":"clear_ticked","id":"clear-before-shop","list":groceries});
    assert!(ok(&mut sam, clear.clone())["entry"].is_null());
    let tick = ok(&mut sam, json!({"do":"tick_list_item","item":first["id"]}));
    assert!(ok(&mut sam, other)["entry"].is_null());
    assert!(ok(&mut sam, clear)["entry"].is_null());
    let after = ok(&mut sam, json!({"do":"list"}));
    assert_eq!(after["list"]["ticked"][0]["id"], first["id"]);
    ok(&mut sam, json!({"do":"undo","entry":tick["entry"]}));
    let change =
        json!({"do":"edit_list_item","id":"milk-instead","item":first["id"],"text":"Oat milk"});
    let edited = ok(&mut sam, change.clone());
    let retry = ok(&mut sam, change);
    assert_eq!(retry["id"], edited["id"]);
    assert_eq!(retry["entry"], edited["entry"]);
    ok(&mut sam, json!({"do":"undo","entry":edited["entry"]}));
    assert_eq!(
        ok(&mut sam, json!({"do":"list"}))["list"]["to_get"][0]["id"],
        first["id"]
    );
}

#[test]
fn unknown_or_browser_only_names_cannot_claim_a_native_delivery_id() {
    let w = World::new();
    let mut sam = w.device("sam");
    for name in ["another_command", "apply_edits", "example_event"] {
        fails(&mut sam, json!({"id":"one","do":name}), "unknown_command");
    }
    assert_eq!(ok(&mut sam, json!({"id":"one","do":"ping"}))["pong"], true);
}

#[test]
fn merge_moves_contact_links_even_while_the_address_book_is_off() {
    let w = World::new();
    let (mut sam, mut nora) = (w.device("sam"), w.device("nora"));
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let mut person = |name: &str| {
        ok(&mut sam, json!({"do":"add_entity","entity":{"name":name,"fields":{"type":"person","role":"child"}}}))["id"].clone()
    };
    let into = person("Nora");
    let from = person("Nora Rivera");
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}))["invite"].clone();
    ok(
        &mut nora,
        json!({"do":"join","invite":invite,"person":into,"device_name":"Nora's iPad"}),
    );
    let contacts =
        |enabled: bool| json!({"do":"set_household_app","app":"contacts","enabled":enabled});
    ok(&mut sam, contacts(true));
    let id = ok(
        &mut sam,
        json!({"do":"add_contact","contact":{"label":"Riveras","person":from}}),
    )["contact"]
        .clone();
    let get = json!({"do":"contact_get","contact":id});
    let merge = json!({"do":"merge_people","id":"merge-nora","from":from,"into":into});
    settle(&mut [&mut sam, &mut nora]);
    fails(&mut nora, merge.clone(), "childs_device");
    assert_eq!(ok(&mut nora, get.clone())["contact"]["person"], from);
    ok(&mut sam, contacts(false));
    let saved = ok(&mut sam, merge.clone());
    assert_eq!(saved["id"], into);
    assert!(saved["entry"].is_string());
    assert_eq!(ok(&mut sam, merge.clone())["entry"], saved["entry"]);
    fails(
        &mut sam,
        json!({"do":"merge_people","id":"merge-nora","from":into,"into":from}),
        "id_reused",
    );
    fails(&mut sam, get.clone(), "not_there");
    ok(&mut sam, contacts(true));
    settle(&mut [&mut sam, &mut nora]);
    for client in [&mut sam, &mut nora] {
        let after = ok(client, get.clone());
        assert_eq!(after["contact"]["person"], into);
        assert_eq!(after["contact"]["label"], "Riveras");
    }
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    assert_eq!(ok(&mut sam, merge)["entry"], saved["entry"]);
    settle(&mut [&mut sam, &mut nora]);
    for client in [&mut sam, &mut nora] {
        assert_eq!(ok(client, get.clone())["contact"]["person"], from);
    }
}

#[test]
fn moving_a_spent_star_keeps_the_reset_and_requires_a_proven_earning() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras",
        "name":"Sam","time_zone":"America/Chicago","setup_children":true}),
    );
    let [first, second, third] = std::array::from_fn(|_| {
        ok(&mut sam,
        json!({"do":"add_entity","entity":{"name":"Nora","fields":{"type":"person","role":"child"}}}))["id"].clone()
    });
    let chore = ok(
        &mut sam,
        json!({"do":"add_chore","chore":{
        "title":"Dishes","stars":3,"days":127,"for_whom":[first]}}),
    )["id"]
        .clone();
    let goal = ok(
        &mut sam,
        json!({"do":"add_reward","reward":{
        "title":"Movie night","stars":3,"child":first}}),
    )["id"]
        .clone();
    let star = ok(
        &mut sam,
        json!({"do":"tick_chore","chore":chore,"child":first,"on":DAY}),
    );
    let chart = |s: &mut _| ok(s, json!({"do":"chores","on":DAY}))["chores"].clone();
    let child = |s: &mut _, id: &Json| {
        chart(s)["children"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["child"] == *id)
            .unwrap()
            .clone()
    };
    let reviewed = child(&mut sam, &first)["goal"]["edit_revision"].clone();
    let give = json!({"do":"give_reward","reward":goal,"revision":reviewed,"on":DAY});
    ok(&mut sam, give.clone());
    let merge = json!({"do":"merge_people","from":first,"into":second,"id":"move-nora"});
    let saved = ok(&mut sam, merge.clone());
    drop(sam);
    let mut sam = w.device("sam");
    let retry = ok(&mut sam, merge);
    assert_eq!(retry["entry"], saved["entry"]);
    assert_eq!(retry["repeated"], true);
    let current = child(&mut sam, &second);
    assert_eq!(current["stars"], 0);
    assert_eq!(current["chores"][0]["done"]["entry"], saved["entry"]);
    fails(&mut sam, give, "record_changed");
    // The original earning can be undone separately. A further move
    // cannot copy its still-visible tick, or commit any other changes.
    ok(&mut sam, json!({"do":"undo","entry":star["entry"]}));
    let before = chart(&mut sam);
    let history = ok(&mut sam, json!({"do":"snapshot"}));
    let blocked = json!({"do":"merge_people","from":second,"into":third,"id":"move-again"});
    for attempt in 0..2 {
        let r = common::go(&mut sam, blocked.clone());
        assert_eq!(r["error"], "chore_origin_unknown", "{r}");
        if attempt > 0 {
            assert_eq!(r["repeated"], true);
        }
    }
    assert_eq!(chart(&mut sam), before);
    assert_eq!(ok(&mut sam, json!({"do":"snapshot"})), history);
    let done = &current["chores"][0]["done"];
    ok(
        &mut sam,
        json!({"do":"take_back_star","tick":done["id"],"entry":saved["entry"]}),
    );
    ok(
        &mut sam,
        json!({"do":"merge_people","from":second,"into":third,"id":"reviewed"}),
    );
    assert_eq!(child(&mut sam, &third)["stars"], 0);
}
