//! A personal tablet can change layout remotely while a sheet is open.
use super::{agree, fails, ok, settle, Session, World};
use serde_json::{json, Value as Json};

fn tablets(w: &World) -> (Session, Session, Json) {
    let (mut tablet, mut phone) = (w.device("tablet"), w.device("phone"));
    let id = ok(
        &mut tablet,
        json!({"do":"start", "mailbox":w.url, "household":"The Riveras",
        "device_name":"Sam’s tablet","device_type":"tablet","name":"Sam"}),
    )["device"]
        .clone();
    ok(
        &mut tablet,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    let invite = ok(&mut tablet, json!({"do":"invite","adult":true}))["invite"].clone();
    ok(
        &mut phone,
        json!({"do":"join","invite":invite,"name":"Jo","device_name":"Jo’s phone","device_type":"phone"}),
    );
    settle(&mut [&mut phone, &mut tablet]);
    (tablet, phone, id)
}

fn switch(phone: &mut Session, tablet: &mut Session, device: &Json, change: Json) {
    ok(
        phone,
        json!({"do":"set_device_settings","device":device,"change":change}),
    );
    settle(&mut [phone, tablet]);
}

#[test]
fn switching_layout_rechecks_reads_before_journal_replay_and_reopen() {
    let w = World::new();
    let (mut tablet, mut phone, id) = tablets(&w);
    let private = ok(
        &mut tablet,
        json!({"do":"add_list","name":"Surprises","icon":"box"}),
    )["id"]
        .clone();
    ok(
        &mut tablet,
        json!({"do":"set_private","table":"list","row":private,"private":true}),
    );
    let old = ok(
        &mut tablet,
        json!({"do":"add_list_items","list":private,"text":"Gift wrap"}),
    );
    let view = json!({"do":"list","id":"open-personal","list":private});
    assert_eq!(
        ok(&mut tablet, view.clone())["list"]["to_get"][0]["id"],
        old["id"]
    );
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":true}));
    for _ in 0..2 {
        fails(&mut tablet, view.clone(), "not_there");
        fails(
            &mut tablet,
            json!({"do":"add_list_items","list":private,"text":"Stale"}),
            "not_on_a_screen",
        );
        fails(
            &mut tablet,
            json!({"do":"tick_list_item","item":old["id"]}),
            "not_on_a_screen",
        );
        fails(
            &mut tablet,
            json!({"do":"undo","entry":old["entry"]}),
            "too_late_to_undo",
        );
        drop(tablet);
        tablet = w.device("tablet");
    }
    ok(
        &mut tablet,
        json!({"do":"set_device_settings","device":id,"change":{"family_screen":false}}),
    );
    let rows = ok(&mut tablet, json!({"do":"list","list":private}))["list"]["to_get"].clone();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["id"], old["id"]);
    settle(&mut [&mut phone, &mut tablet]);
    agree(&mut [&mut phone, &mut tablet]);
}

#[test]
fn a_tablet_drops_retired_hubs_even_on_a_repeated_settings_read() {
    let w = World::new();
    let (mut tablet, mut phone, id) = tablets(&w);
    let mut hub = w.device("hub");
    let invite = ok(&mut phone, json!({"do":"invite","adult":false}))["invite"].clone();
    let node = ok(
        &mut hub,
        json!({"do":"join","invite":invite,"name":"Nora","device_name":"Kitchen"}),
    )["device"]
        .clone();
    settle(&mut [&mut phone, &mut tablet, &mut hub]);
    ok(
        &mut phone,
        json!({"do":"set_node_settings","device":node,"change":{"node":true}}),
    );
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":true}));
    let request = json!({"do":"device_settings","id":"read-tablet"});
    let current = ok(&mut tablet, request.clone())["settings"].clone();
    assert_eq!(current["hub_device"], node);
    assert_eq!(current["hub_devices"], json!([node]));
    ok(&mut phone, json!({"do":"remove","device":node}));
    settle(&mut [&mut phone, &mut tablet]);
    let after = ok(&mut tablet, request)["settings"].clone();
    assert!(after.get("hub_device").is_none());
    assert!(after.get("hub_devices").is_none());
}

#[test]
fn a_screen_only_gets_family_faces_and_current_settings() {
    let w = World::new();
    let (mut tablet, mut phone, id) = tablets(&w);
    ok(
        &mut tablet,
        json!({"do":"set_household","change":{"address":"Maple Street"}}),
    );
    let car=ok(&mut tablet,json!({"do":"add_entity","entity":{"name":"The Honda","fields":{"type":"vehicle","kind":"car"}}}))["id"].clone();
    let home = json!({"do":"home_lists","id":"cached-home"});
    let settings = json!({"do":"household","id":"cached-settings"});
    let personal = ok(&mut tablet, home.clone());
    assert_eq!(personal["lists"]["vehicles"][0]["id"], car);
    assert_eq!(
        personal["lists"]["guide"]["areas"]["vehicles"]["rows"][0],
        car
    );
    assert_eq!(
        ok(&mut tablet, settings.clone())["household"]["address"],
        "Maple Street"
    );
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":true}));
    let fresh = ok(&mut tablet, json!({"do":"home_lists"}));
    assert!(fresh["lists"].get("guide").is_none());
    let masked = ok(&mut tablet, home);
    assert!(masked["lists"].get("guide").is_none());
    assert!(!masked.to_string().contains(car.as_str().unwrap()));
    for group in ["vehicles", "appliances", "providers", "gone"] {
        assert_eq!(masked["lists"][group], json!([]));
    }
    assert_eq!(masked["lists"]["people"].as_array().unwrap().len(), 2);
    assert!(ok(&mut tablet, settings)["household"]
        .get("address")
        .is_none());
    for cmd in [
        json!({"do":"devices"}),
        json!({"do":"ask_chats"}),
        json!({"do":"history"}),
        json!({"do":"recovery_words"}),
        json!({"do":"invite","adult":true}),
        json!({"do":"device_settings","device":ok(&mut phone,json!({"do":"status"}))["device"]}),
        json!({"do":"set_device_settings","device":id,"change":{"family_screen":false,"lists":false}}),
        json!({"do":"set_household_app","app":"photos","enabled":true}),
        json!({"do":"save_service","entity":car,"service":{"work":["oil_change"],"on":"2024"}}),
    ] {
        fails(&mut tablet, cmd, "not_on_a_screen");
    }
    assert_eq!(
        ok(&mut tablet, json!({"do":"device_settings"}))["settings"]["family_screen"],
        true
    );
}

#[test]
fn screen_undo_is_scoped_to_current_visible_edits_and_cannot_be_reissued_by_retry() {
    let w = World::new();
    let (mut tablet, mut phone, id) = tablets(&w);
    let before = json!({"do":"add_list_items","text":"Oranges","id":"before"});
    let oranges = ok(&mut tablet, before.clone());
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":true}));
    assert_eq!(ok(&mut tablet, before)["repeated"], true);
    fails(
        &mut tablet,
        json!({"do":"undo","entry":oranges["entry"]}),
        "too_late_to_undo",
    );
    let tick = json!({"do":"tick_list_item","item":oranges["id"],"id":"tick"});
    let added = ok(&mut tablet, tick.clone());
    settle(&mut [&mut tablet, &mut phone]);
    assert_eq!(
        ok(&mut phone, json!({"do":"list"}))["list"]["ticked"][0]["id"],
        oranges["id"]
    );
    let undo = json!({"do":"undo","entry":added["entry"]});
    let mut attempt = undo.clone();
    attempt["id"] = json!("undo-tick");
    let reverted = ok(&mut tablet, attempt.clone());
    let receipt = ok(&mut tablet, attempt);
    assert_eq!(receipt["entry"], reverted["entry"]);
    assert_eq!(receipt["repeated"], true);
    assert_eq!(ok(&mut tablet, tick)["repeated"], true);
    fails(&mut tablet, undo, "too_late_to_undo");
    let pears = ok(&mut tablet, json!({"do":"add_list_items","text":"Pears"}));
    switch(&mut phone, &mut tablet, &id, json!({"lists":false}));
    fails(
        &mut tablet,
        json!({"do":"undo","entry":pears["entry"]}),
        "not_on_a_screen",
    );
    fails(&mut tablet, json!({"do":"list"}), "not_on_a_screen");
    switch(&mut phone, &mut tablet, &id, json!({"lists":true}));
    let plums = ok(&mut tablet, json!({"do":"add_list_items","text":"Plums"}));
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":false}));
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":true}));
    fails(
        &mut tablet,
        json!({"do":"undo","entry":plums["entry"]}),
        "too_late_to_undo",
    );
    assert_eq!(
        ok(&mut phone, json!({"do":"list"}))["list"]["to_get"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    // Both switch changes can arrive in the same download.
    let apples = ok(&mut tablet, json!({"do":"add_list_items","text":"Apples"}));
    for on in [false, true] {
        ok(
            &mut phone,
            json!({"do":"set_device_settings","device":id,"change":{"family_screen":on}}),
        );
    }
    settle(&mut [&mut phone, &mut tablet]);
    fails(
        &mut tablet,
        json!({"do":"undo","entry":apples["entry"]}),
        "too_late_to_undo",
    );
    agree(&mut [&mut phone, &mut tablet]);
}

#[test]
fn pending_actions_cannot_inherit_a_new_layout_even_if_the_switch_was_turned_back() {
    let w = World::new();
    let (mut tablet, mut phone, id) = tablets(&w);
    let list = ok(&mut tablet, json!({"do":"add_list","name":"Shopping"}))["id"].clone();
    let before = ok(&mut tablet, json!({"do":"status"}))["access_revision"].clone();
    let add = |token: &str, revision: &Json| {
        json!({
            "do":"add_list_items", "id":token, "if_access":revision, "list":list, "text":"Pears"
        })
    };
    let saved = add("sam-personal", &before);
    ok(&mut tablet, saved.clone());
    let pending = add("waiting", &before);
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":true}));
    fails(&mut tablet, pending.clone(), "record_changed");
    fails(&mut tablet, saved, "record_changed");
    let screen = ok(&mut tablet, json!({"do":"status"}))["access_revision"].clone();
    assert_ne!(screen, before);
    assert!(screen.is_string());
    fails(&mut tablet, add("empty", &Json::Null), "bad_argument");
    fails(&mut tablet, add("flag", &json!(false)), "bad_argument");
    let fresh = add("waiting", &screen);
    ok(&mut tablet, fresh.clone());
    assert_eq!(ok(&mut tablet, fresh)["repeated"], true);
    switch(&mut phone, &mut tablet, &id, json!({"family_screen":false}));
    let current = ok(&mut tablet, json!({"do":"status"}))["access_revision"].clone();
    assert_ne!(current, before);
    fails(&mut tablet, pending, "record_changed");
    fails(&mut tablet, add("shared", &screen), "record_changed");
    let other = ok(&mut phone, json!({"do":"status"}))["access_revision"].clone();
    fails(&mut tablet, add("sibling", &other), "record_changed");
    drop(tablet);
    tablet = w.device("tablet");
    assert_eq!(
        ok(&mut tablet, json!({"do":"status"}))["access_revision"],
        current
    );
    ok(&mut tablet, add("back", &current));
    settle(&mut [&mut phone, &mut tablet]);
    agree(&mut [&mut phone, &mut tablet]);
}

#[test]
fn legacy_reads_filter_personal_fields_and_first_groceries_respect_both_switches() {
    let w = World::new();
    let mut tablet = w.device("tablet");
    let start = ok(
        &mut tablet,
        json!({"do":"start","mailbox":w.url,
        "household":"The Riveras","name":"Sam","device_type":"tablet"}),
    );
    let id = &start["device"];
    let sam = &start["person"];
    let hidden = ok(
        &mut tablet,
        json!({"do":"add_note","entity":sam,"on":"2026-12-14","text":"Gift budget"}),
    )["id"]
        .clone();
    ok(
        &mut tablet,
        json!({"do":"set_private","table":"note","row":hidden,"private":true}),
    );
    ok(
        &mut tablet,
        json!({"do":"add_note","entity":sam,"on":"2026-12-14","text":"Likes coffee"}),
    );
    let todo = ok(&mut tablet, json!({"do":"add_todo","title":"Wrap gifts"}))["id"].clone();
    ok(
        &mut tablet,
        json!({"do":"set_private","table":"todo","row":todo,"private":true}),
    );
    let page =
        json!({"do":"entity_page","entity":sam,"today":"2026-12-14","id":"earlier-personal-page"});
    assert!(ok(&mut tablet, page.clone())
        .to_string()
        .contains("Gift budget"));
    let screen = |tablet: &mut Session, change: Json| {
        ok(
            tablet,
            json!({"do":"set_device_settings","device":id,"change":change}),
        );
    };
    screen(&mut tablet, json!({"family_screen":true,"lists":false}));
    let filtered = ok(&mut tablet, page.clone());
    assert!(!filtered.to_string().contains("Gift budget"));
    assert_eq!(filtered["page"]["notes"][0]["text"], "Likes coffee");
    let mut invalid = filtered.clone();
    invalid["page"]["notes"][0]["private"] = json!(true);
    assert!(crate::wire_tests::validate("entity_page", &page, &invalid).is_err());
    assert_eq!(filtered["page"]["columns"], json!([]));
    assert_eq!(filtered["page"]["todos"], json!([]));
    let public = ok(
        &mut tablet,
        json!({"do":"lookup","name":"todos","today":"2026-12-14","args":{}}),
    );
    assert!(!public.to_string().contains("Wrap gifts"));
    fails(
        &mut tablet,
        json!({"do":"lookup","name":"entity_page","today":"2026-12-14","args":{}}),
        "not_on_a_screen",
    );
    let add = json!({"do":"add_list_items","text":"Pears"});
    fails(&mut tablet, add.clone(), "not_on_a_screen");
    screen(&mut tablet, json!({"family_screen":false}));
    ok(
        &mut tablet,
        json!({"do":"set_household_app","app":"lists","enabled":false}),
    );
    screen(
        &mut tablet,
        json!({"family_screen":true,"lists":true,"todos":false}),
    );
    fails(&mut tablet, add, "not_on_a_screen");
    fails(&mut tablet, json!({"do":"todos"}), "not_on_a_screen");
    fails(
        &mut tablet,
        json!({"do":"lookup","name":"todos","today":"2026-12-14","args":{}}),
        "not_on_a_screen",
    );
    screen(&mut tablet, json!({"family_screen":false}));
    assert!(ok(&mut tablet, page).to_string().contains("Gift budget"));
    fails(&mut tablet, json!({"do":"list"}), "not_there");
    ok(
        &mut tablet,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    assert!(ok(&mut tablet, json!({"do":"list"}))["list"]["to_get"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn remote_layout_undo_retires_the_old_view_even_when_both_arrive_in_one_sync() {
    let w = World::new();
    let (mut tablet, mut phone, id) = tablets(&w);
    let revision = |s: &mut Session| ok(s, json!({"do":"status"}))["access_revision"].clone();
    let before = revision(&mut tablet);
    let jo = revision(&mut phone);
    let add =
        |access: &Json| json!({"do":"add_list","name":"Shopping","id":"queued","if_access":access});
    let settings = |change: Json| json!({"do":"set_device_settings","device":id,"change":change});
    let undo = |phone: &mut Session, saved: &Json| {
        ok(phone, json!({"do":"undo","entry":saved["entry"]}));
    };
    // A display preference for one widget does not retire personal work.
    let widgets = ok(&mut phone, settings(json!({"lists":false})));
    undo(&mut phone, &widgets);
    settle(&mut [&mut phone, &mut tablet]);
    assert_eq!(revision(&mut tablet), before);

    let layout = ok(&mut phone, settings(json!({"family_screen":true})));
    undo(&mut phone, &layout);
    settle(&mut [&mut phone, &mut tablet]);
    assert_eq!(
        ok(&mut tablet, json!({"do":"device_settings"}))["settings"]["family_screen"],
        false
    );
    let current = revision(&mut tablet);
    assert_ne!(current, before);
    assert_eq!(revision(&mut phone), jo);
    fails(&mut tablet, add(&before), "record_changed");
    drop(tablet);
    tablet = w.device("tablet");
    assert_eq!(revision(&mut tablet), current);
    ok(&mut tablet, add(&current));
    settle(&mut [&mut phone, &mut tablet]);
    agree(&mut [&mut phone, &mut tablet]);
}

#[test]
fn merging_my_own_page_gives_only_the_new_person_the_undo_offer() {
    let w = World::new();
    let (mut tablet, mut phone, _) = tablets(&w);
    let before = ok(&mut tablet, json!({"do":"status"}));
    let from = before["person"].clone();
    let into = ok(
        &mut tablet,
        json!({"do":"add_entity","entity":{"name":"Sam","fields":{"type":"person","role":"adult"}}}),
    )["id"].clone();
    let merge = json!({"do":"merge_people", "id":"same-sam", "from":from,"into":into,
        "if_access":before["access_revision"]});
    let saved = ok(&mut tablet, merge.clone());
    let after = ok(&mut tablet, json!({"do":"status"}));
    assert_eq!(after["person"], into);
    assert_eq!(saved["id"], into);
    assert_ne!(after["access_revision"], before["access_revision"]);
    assert_eq!(saved["merged_access"], after["access_revision"]);
    fails(&mut tablet, merge.clone(), "record_changed");
    let undo = |access: &Json| json!({"do":"undo","entry":saved["entry"],"if_access":access});
    fails(
        &mut tablet,
        undo(&before["access_revision"]),
        "record_changed",
    );
    settle(&mut [&mut tablet, &mut phone]);
    fails(&mut phone, undo(&saved["merged_access"]), "record_changed");
    ok(&mut tablet, undo(&saved["merged_access"]));
    settle(&mut [&mut tablet, &mut phone]);
    let restored = ok(&mut tablet, json!({"do":"status"}));
    assert_eq!(restored["person"], from);
    assert_ne!(restored["access_revision"], saved["merged_access"]);
    assert_ne!(restored["access_revision"], before["access_revision"]);
    fails(&mut tablet, merge, "record_changed");
    fails(&mut tablet, undo(&saved["merged_access"]), "record_changed");
    let other = ok(
        &mut tablet,
        json!({"do":"merge_people","from":into,"into":from,
            "if_access":restored["access_revision"]}),
    );
    assert!(other.get("merged_access").is_none());
    assert!(other["entry"].is_string());
}
