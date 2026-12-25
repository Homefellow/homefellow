//! The hub's REST API, MCP server and webhooks, end to end: Sam's phone starts the Riveras, the hub joins as the
//! household's home hub and runs with its API on loopback, and Home Assistant (played by these tests) reads the
//! day, adds to Groceries, adds and finishes to-dos, asks the MCP server, and receives signed webhooks — every
//! write needing both the hub's own `[writes]` and Sam letting the hub write it from his phone
//! (`device_settings.node_write_*`), and arriving on Sam's phone through the household's one door with the hub's
//! token named as what made it.

mod common;
#[path = "api/completion.rs"]
mod completion;
#[path = "api/requests.rs"]
mod requests;
#[path = "api/webhooks.rs"]
mod webhooks;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use homefellow_core::family_screen::NodeSettingsChange;
use homefellow_core::lookups::LOOKUPS;
use homefellow_core::{Device, NewContact, SaveOptions, Who, Write};
use homefellow_node::http::{Fetched, Response};
use homefellow_node::webhooks::signature;
use homefellow_protocol::{Kind, RowId, Value};
use serde_json::{json, Value as Json};

const ALL_READS: &str =
    r#"["read:today", "read:home", "read:lists", "read:todos", "read:contacts", "read:mcp"]"#;

struct Tokens {
    reader: String,
    writer: String,
    narrow: String,
    mcp_only: String,
}

/// Four tokens: one that reads everything, one that writes (and reads lists and to-dos), one that only reads
/// today, and one allowed only the MCP server (not the address book). Returns the tokens and their
/// `[[api_tokens]]` blocks.
fn tokens() -> (Tokens, String) {
    let (reader, reader_hash) = homefellow_node::api::new_token();
    let (writer, writer_hash) = homefellow_node::api::new_token();
    let (narrow, narrow_hash) = homefellow_node::api::new_token();
    let (mcp_only, mcp_only_hash) = homefellow_node::api::new_token();
    let toml = format!(
        r#"
[[api_tokens]]
name = "dashboard"
hash = "{reader_hash}"
scopes = {ALL_READS}

[[api_tokens]]
name = "home-assistant"
hash = "{writer_hash}"
scopes = ["read:lists", "read:todos", "write:lists", "write:todos"]

[[api_tokens]]
name = "kitchen"
hash = "{narrow_hash}"
scopes = ["read:today"]

[[api_tokens]]
name = "assistant"
hash = "{mcp_only_hash}"
scopes = ["read:mcp"]
"#
    );
    (
        Tokens {
            reader: reader.to_string(),
            writer: writer.to_string(),
            narrow: narrow.to_string(),
            mcp_only: mcp_only.to_string(),
        },
        toml,
    )
}

fn bearer(token: &str) -> Vec<(&'static str, String)> {
    vec![
        ("Authorization", format!("Bearer {token}")),
        ("Content-Type", "application/json".to_owned()),
    ]
}

fn get(hub: &RunningHub, path: &str, token: &str) -> Fetched {
    call("GET", &format!("{}{path}", hub.url()), &bearer(token), None)
}

fn post(hub: &RunningHub, path: &str, token: &str, body: Json) -> Fetched {
    call(
        "POST",
        &format!("{}{path}", hub.url()),
        &bearer(token),
        Some(serde_json::to_vec(&body).unwrap()),
    )
}

fn post_keyed(hub: &RunningHub, path: &str, token: &str, key: &str, body: Json) -> Fetched {
    let mut h = bearer(token);
    h.push(("Idempotency-Key", key.to_owned()));
    call(
        "POST",
        &format!("{}{path}", hub.url()),
        &h,
        Some(serde_json::to_vec(&body).unwrap()),
    )
}

fn body(f: &Fetched) -> Json {
    serde_json::from_slice(&f.body)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&f.body)))
}

fn titles(v: &Json, key: &str) -> Vec<String> {
    let mut t: Vec<String> = v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap().to_owned())
        .collect();
    t.sort();
    t
}

/// Waits up to ten seconds for `f`.
fn eventually(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("never: {what}");
}

/// Sam's phone keeps in step until `f` holds of it.
fn sam_sees(sam: &mut Device, what: &str, mut f: impl FnMut(&Device) -> bool) {
    eventually(what, || {
        sam.sync().unwrap();
        f(sam)
    });
}

/// What made the entry that set a row's line, as Sam's phone has it: (by, actor).
fn made_by(d: &Device, table: &str, row: &RowId) -> (Option<String>, Option<String>) {
    let rows = d
        .store()
        .query(
            r#"SELECT l."by", l."actor" FROM "log" l JOIN "change" c ON c."log" = l."id"
               WHERE c."table" = ?1 AND c."row" = ?2 ORDER BY l.rowid DESC LIMIT 1"#,
            &[Value::text(table), Value::Text(row.to_text())],
        )
        .unwrap();
    let r = &rows[0];
    (
        r[0].as_text().map(str::to_owned),
        r[1].as_text().map(str::to_owned),
    )
}

fn groceries_items(d: &Device) -> (Vec<String>, Vec<String>) {
    let id = homefellow_core::family_lists::groceries_id();
    match d.store().list(&id).unwrap() {
        Some(v) => (
            v.to_get.iter().map(|i| i.text.clone()).collect(),
            v.ticked.iter().map(|i| i.text.clone()).collect(),
        ),
        None => (Vec::new(), Vec::new()),
    }
}

fn start(w: &World, sam: &mut Device, writes: &str, extra: &str) -> (RunningHub, Tokens) {
    let hub = joined_hub(w, sam, "hub");
    let (t, toml) = tokens();
    let cfg = hub_config(
        &hub.data_dir,
        &format!("[api]\nenabled = true\n\n[writes]\n{writes}\n{toml}\n{extra}"),
    );
    (RunningHub::start(w, hub, &cfg), t)
}

#[test]
fn tokens_scopes_and_the_hubs_own_guardrail_decide_who_may_do_what() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (hub, t) = start(&w, &mut sam, "lists = false\ntodos = true", "");

    // No token, or one that isn't the hub's: 401, with how to authenticate.
    let none = call("GET", &format!("{}/api/v1/today", hub.url()), &[], None);
    assert_eq!(none.status, 401);
    assert_eq!(none.header("www-authenticate"), Some("Bearer"));
    assert_eq!(get(&hub, "/api/v1/today", "hfapi_not_one").status, 401);
    assert_eq!(get(&hub, "/api/v1/today", &t.narrow).status, 200);
    // A token without the scope: 403, saying which.
    let narrow = get(&hub, "/api/v1/lists", &t.narrow);
    assert_eq!(narrow.status, 403);
    assert!(body(&narrow)["error"]
        .as_str()
        .unwrap()
        .contains("read:lists"));
    assert_eq!(get(&hub, "/api/v1/contacts", &t.writer).status, 403);
    assert_eq!(
        post(
            &hub,
            "/api/v1/lists/groceries/items",
            &t.reader,
            json!({"text": "milk"})
        )
        .status,
        403,
        "reading isn't writing"
    );

    // The writer may write lists, but this hub's [writes] lists is off: 403 saying how to turn it on, and
    // nothing is written.
    let off = post(
        &hub,
        "/api/v1/lists/groceries/items",
        &t.writer,
        json!({"text": "milk"}),
    );
    assert_eq!(off.status, 403);
    assert!(body(&off)["error"]
        .as_str()
        .unwrap()
        .contains("[writes] lists = true"));

    // To-dos are on here, but no grown-up has let the hub write them yet: 403 saying so, and nothing is written.
    let waiting = post(
        &hub,
        "/api/v1/todos",
        &t.writer,
        json!({"title": "Fix the garden gate"}),
    );
    assert_eq!(waiting.status, 403);
    assert!(body(&waiting)["error"]
        .as_str()
        .unwrap()
        .contains("a grown-up hasn't let this hub write todos"));
    assert_eq!(
        hub.health.snapshot().connectors.writes.household,
        Default::default()
    );

    // Sam lets it, from his phone. To-dos: one is added and finished, by no person, with the token as what did
    // it.
    sam_lets_the_hub(
        &mut sam,
        &hub,
        NodeSettingsChange {
            write_todos: Some(true),
            ..Default::default()
        },
    );
    let added = post(
        &hub,
        "/api/v1/todos",
        &t.writer,
        json!({"title": "  Fix the garden gate ", "due": "2026-12-01", "note": "The latch sticks."}),
    );
    assert_eq!(
        added.status,
        201,
        "{}",
        String::from_utf8_lossy(&added.body)
    );
    let id = body(&added)["id"].as_str().unwrap().to_owned();
    let open = body(&get(&hub, "/api/v1/todos", &t.writer));
    let gate = open["todos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["title"] == "Fix the garden gate")
        .expect("the new to-do is open")
        .clone();
    assert_eq!(gate["due"], "2026-12-01");
    for bad in [
        json!({"title": "   "}),
        json!({"title": "x", "due": "December"}),
    ] {
        assert_eq!(post(&hub, "/api/v1/todos", &t.writer, bad).status, 422);
    }
    assert_eq!(
        post(
            &hub,
            &format!("/api/v1/todos/{id}/done"),
            &t.writer,
            json!({"by": "Nobody"})
        )
        .status,
        422,
        "a person who isn't in the household"
    );
    let done = post(
        &hub,
        &format!("/api/v1/todos/{id}/done"),
        &t.writer,
        json!({"by": "sam"}),
    );
    assert_eq!(done.status, 200, "{}", String::from_utf8_lossy(&done.body));
    assert_eq!(body(&done)["changed"], true);
    assert_eq!(body(&done)["by"], sam_id().to_text());
    let again = body(&post(
        &hub,
        &format!("/api/v1/todos/{id}/done"),
        &t.writer,
        json!({"by": "Sam"}),
    ));
    assert_eq!(again["already_done"], true);
    assert!(
        !titles(&body(&get(&hub, "/api/v1/todos", &t.writer)), "todos")
            .contains(&"Fix the garden gate".to_owned())
    );
    // A to-do marked done with nobody said: the tick's person stays unknown, never guessed.
    let stamps = body(&post(
        &hub,
        "/api/v1/todos",
        &t.writer,
        json!({"title": "Buy stamps"}),
    ));
    let stamps = stamps["id"].as_str().unwrap().to_owned();
    let nobody = body(&post(
        &hub,
        &format!("/api/v1/todos/{stamps}/done"),
        &t.writer,
        json!({}),
    ));
    assert_eq!(nobody["changed"], true);
    assert_eq!(nobody["by"], Json::Null);
    assert_eq!(
        post(&hub, "/api/v1/todos/not-an-id/done", &t.writer, json!({})).status,
        404
    );

    // Sam's phone has both, made by no person, with the token's name as what made them.
    let gate_id = RowId::parse(&id).unwrap();
    sam_sees(&mut sam, "the gate to-do and its tick", |d| {
        d.store().row("todo", &gate_id).unwrap().is_some()
            && !d
                .store()
                .query(
                    r#"SELECT "id" FROM "todo_done" WHERE "todo" = ?1"#,
                    &[Value::Text(id.clone())],
                )
                .unwrap()
                .is_empty()
    });
    assert_eq!(
        made_by(&sam, "todo", &gate_id),
        (None, Some("Via Home Hub API (home-assistant)".to_owned()))
    );
    let row = sam.store().row("todo", &gate_id).unwrap().unwrap();
    assert_eq!(row.get("title").as_text(), Some("Fix the garden gate"));
    assert_eq!(row.get("note").as_text(), Some("The latch sticks."));

    // Wrong methods and unknown paths.
    let wrong = call(
        "DELETE",
        &format!("{}/api/v1/today", hub.url()),
        &bearer(&t.reader),
        None,
    );
    assert_eq!(wrong.status, 405);
    assert_eq!(get(&hub, "/api/v1/nothing", &t.reader).status, 404);
    let h = hub.health.snapshot();
    let api = h.connectors.api.as_ref().unwrap();
    assert!(api.refused >= 5, "{api:?}");
    assert_eq!(api.tokens.len(), 4);
    assert!(!format!("{h:?}").contains(&t.writer), "never a token");
    hub.stop();
}

#[test]
fn reads_show_the_riveras_day_home_lists_todos_and_address_book_but_nothing_private() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let sam_who = Who::person(sam_id());
    // Something private, and something not, of each.
    let gifts = sam
        .store_mut()
        .add_list(&sam_who, "Gifts", None, &SaveOptions::default())
        .unwrap()
        .id;
    sam.store_mut()
        .save(
            sam_who.clone(),
            Kind::Edit,
            vec![Write::set(
                "list",
                gifts.clone(),
                [("private", Value::Bool(true))],
            )],
        )
        .unwrap();
    sam.store_mut()
        .add_list_items(
            &sam_who,
            &gifts,
            &["A bike for Nora".into()],
            &SaveOptions::default(),
        )
        .unwrap();
    let hardware = sam
        .store_mut()
        .add_list(&sam_who, "Hardware", None, &SaveOptions::default())
        .unwrap()
        .id;
    sam.store_mut()
        .add_list_items(
            &sam_who,
            &hardware,
            &["Hinges".into()],
            &SaveOptions::default(),
        )
        .unwrap();
    sam.store_mut()
        .save(
            sam_who.clone(),
            Kind::Add,
            vec![Write::add(
                "todo",
                [
                    ("title", Value::text("Call Dr. Osei about the results")),
                    ("status", Value::text("open")),
                    ("private", Value::Bool(true)),
                ],
            )],
        )
        .unwrap();
    sam.store_mut()
        .add_contact(
            &sam_id(),
            &NewContact {
                label: "The Okafors".into(),
                city: Some("Springfield".into()),
                ..NewContact::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    let (hub, t) = start(&w, &mut sam, "", "");

    let today = body(&get(&hub, "/api/v1/today", &t.reader));
    assert_eq!(today["today"], "2026-11-28");
    assert_eq!(
        titles(&today, "todos"),
        vec![
            "Book the dentist",
            "Buy dog food",
            "Renew the car's insurance"
        ],
        "showing today, the private one left out"
    );
    assert_eq!(today["counts"]["todos"], 3);
    assert_eq!(today["events"], json!([]));
    assert_eq!(today["chores"], json!([]));

    let home = body(&get(&hub, "/api/v1/home", &t.reader));
    assert_eq!(home["household"], "The Riveras");
    assert_eq!(home["animals"][0]["name"], "Biscuit");
    assert!(home["people"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "Sam"));

    let lists = body(&get(&hub, "/api/v1/lists", &t.reader));
    let names: Vec<&str> = lists["lists"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"Hardware") && names.contains(&"Groceries"),
        "{names:?}"
    );
    assert!(!names.contains(&"Gifts"), "a private list is never shown");
    let hw = lists["lists"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "Hardware")
        .unwrap();
    assert_eq!(hw["to_get"][0]["text"], "Hinges");
    assert_eq!(hw["to_get"][0]["added_by"], "Sam");

    let todos = body(&get(&hub, "/api/v1/todos", &t.reader));
    assert_eq!(todos["count"], 3);
    assert!(!todos.to_string().contains("Osei"));

    let contacts = body(&get(&hub, "/api/v1/contacts", &t.reader));
    assert_eq!(contacts["count"], 1);
    assert_eq!(contacts["contacts"][0]["label"], "The Okafors");

    // Writes can't reach a private list either.
    assert_eq!(
        post(
            &hub,
            "/api/v1/lists/Gifts/items",
            &t.writer,
            json!({"text": "x"})
        )
        .status,
        403,
        "[writes] lists is off here"
    );
    hub.stop();
}

#[test]
fn groceries_added_and_ticked_through_the_api_reach_sams_phone_with_the_token_named() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let sam_who = Who::person(sam_id());
    let gifts = sam
        .store_mut()
        .add_list(&sam_who, "Gifts", None, &SaveOptions::default())
        .unwrap()
        .id;
    sam.store_mut()
        .save(
            sam_who,
            Kind::Edit,
            vec![Write::set(
                "list",
                gifts.clone(),
                [("private", Value::Bool(true))],
            )],
        )
        .unwrap();
    sam.sync().unwrap();
    let (hub, t) = start(&w, &mut sam, "lists = true", "");
    sam_lets_the_hub(
        &mut sam,
        &hub,
        NodeSettingsChange {
            write_lists: Some(true),
            ..Default::default()
        },
    );
    // A private list can't be written to through the API: it isn't there, as far as the API is concerned.
    for name in ["Gifts", &gifts.to_text()] {
        let r = post(
            &hub,
            &format!("/api/v1/lists/{name}/items"),
            &t.writer,
            json!({"text": "A kite"}),
        );
        assert_eq!(r.status, 404, "{name}");
    }

    // Groceries isn't made yet: the first add makes it, on the home hub too.
    let added = post(
        &hub,
        "/api/v1/lists/groceries/items",
        &t.writer,
        json!({"items": ["Milk", "Eggs", "milk"]}),
    );
    assert_eq!(
        added.status,
        201,
        "{}",
        String::from_utf8_lossy(&added.body)
    );
    let a = body(&added);
    assert_eq!(a["items"].as_array().unwrap().len(), 2, "milk once");
    let milk = RowId::parse(a["items"][0].as_str().unwrap()).unwrap();

    sam_sees(&mut sam, "Milk and Eggs on Groceries", |d| {
        let (to_get, _) = groceries_items(d);
        to_get.contains(&"Milk".to_owned()) && to_get.contains(&"Eggs".to_owned())
    });
    assert_eq!(
        made_by(&sam, "list_item", &milk),
        (None, Some("Via Home Hub API (home-assistant)".to_owned()))
    );

    // The same request again with the same Idempotency-Key adds nothing more; without one, an item already to
    // get is left as it is.
    let first = post_keyed(
        &hub,
        "/api/v1/lists/Groceries/items",
        &t.writer,
        "assist-1",
        json!({"text": "Bread"}),
    );
    assert_eq!(first.status, 201);
    let repeat = post_keyed(
        &hub,
        "/api/v1/lists/Groceries/items",
        &t.writer,
        "assist-1",
        json!({"text": "Bread"}),
    );
    assert_eq!(repeat.status, 200);
    assert_eq!(body(&repeat)["repeated"], true);
    let same = post(
        &hub,
        "/api/v1/lists/groceries/items",
        &t.writer,
        json!({"text": "bread"}),
    );
    assert_eq!(same.status, 200);
    assert_eq!(body(&same)["changed"], false);
    for bad in [json!({}), json!({"text": "   "}), json!({"txt": "milk"})] {
        let r = post(
            &hub,
            "/api/v1/lists/groceries/items",
            &t.writer,
            bad.clone(),
        );
        assert!(matches!(r.status, 400 | 422), "{bad}: {}", r.status);
    }
    assert_eq!(
        post(
            &hub,
            "/api/v1/lists/Nowhere/items",
            &t.writer,
            json!({"text": "x"})
        )
        .status,
        404
    );

    // Ticked by its words, then put back by its id.
    let ticked = post(
        &hub,
        "/api/v1/lists/groceries/items/MILK/tick",
        &t.writer,
        json!({}),
    );
    assert_eq!(
        ticked.status,
        200,
        "{}",
        String::from_utf8_lossy(&ticked.body)
    );
    assert_eq!(body(&ticked)["changed"], true);
    let lists = body(&get(&hub, "/api/v1/lists", &t.writer));
    let g = &lists["lists"][0];
    assert_eq!(g["name"], "Groceries");
    assert_eq!(g["ticked"][0]["text"], "Milk");
    sam_sees(&mut sam, "Milk ticked", |d| {
        groceries_items(d).1.contains(&"Milk".to_owned())
    });
    let back = post(
        &hub,
        &format!("/api/v1/lists/groceries/items/{milk}/tick"),
        &t.writer,
        json!({"ticked": false}),
    );
    assert_eq!(back.status, 200);
    sam_sees(&mut sam, "Milk back on", |d| {
        groceries_items(d).0.contains(&"Milk".to_owned())
    });
    assert_eq!(
        post(
            &hub,
            "/api/v1/lists/groceries/items/caviar/tick",
            &t.writer,
            json!({})
        )
        .status,
        404
    );
    let (to_get, _) = groceries_items(&sam);
    let mut to_get = to_get;
    to_get.sort();
    assert_eq!(to_get, vec!["Bread", "Eggs", "Milk"]);
    hub.stop();
}

fn rpc(hub: &RunningHub, token: &str, message: Json) -> Fetched {
    call(
        "POST",
        &format!("{}/mcp", hub.url()),
        &bearer(token),
        Some(serde_json::to_vec(&message).unwrap()),
    )
}

#[test]
fn the_mcp_server_offers_every_lookup_as_a_tool_and_answers_from_the_household() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (hub, t) = start(&w, &mut sam, "", "");

    assert_eq!(
        rpc(
            &hub,
            "hfapi_wrong",
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})
        )
        .status,
        401
    );
    assert_eq!(
        rpc(
            &hub,
            &t.writer,
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})
        )
        .status,
        403,
        "read:mcp is needed"
    );

    let init = body(&rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "riveras-test", "version": "1"}
        }}),
    ));
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "homefellow-home-hub");
    assert!(init["result"]["capabilities"]["tools"].is_object());

    let note = rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );
    assert_eq!(note.status, 202);
    assert!(note.body.is_empty());
    let ping = body(&rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "id": "p", "method": "ping"}),
    ));
    assert_eq!(ping, json!({"jsonrpc": "2.0", "id": "p", "result": {}}));

    let list = body(&rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    ));
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    let lookups: Vec<&str> = LOOKUPS.iter().map(|l| l.name).collect();
    assert_eq!(names, lookups, "every lookup, nothing else");

    let todos = body(&rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "todos", "arguments": {}}}),
    ));
    assert_eq!(todos["result"]["isError"], false);
    let text = todos["result"]["content"][0]["text"].as_str().unwrap();
    for t in [
        "Book the dentist",
        "Buy dog food",
        "Renew the car's insurance",
    ] {
        assert!(text.contains(t), "{text}");
    }
    let biscuit = body(&rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "entity_page", "arguments": {"name": "Biscuit"}}}),
    ));
    assert!(biscuit["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Biscuit"));

    let unknown = body(&rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "delete_everything"}}),
    ));
    assert_eq!(unknown["error"]["code"], -32602);
    let method = body(&rpc(
        &hub,
        &t.reader,
        json!({"jsonrpc": "2.0", "id": 6, "method": "resources/list"}),
    ));
    assert_eq!(method["error"]["code"], -32601);
    let batch = body(&rpc(
        &hub,
        &t.reader,
        json!([{"jsonrpc": "2.0", "id": 7, "method": "ping"}]),
    ));
    assert_eq!(batch["error"]["code"], -32600);
    let garbled = call(
        "POST",
        &format!("{}/mcp", hub.url()),
        &bearer(&t.reader),
        Some(b"{not json".to_vec()),
    );
    assert_eq!(body(&garbled)["error"]["code"], -32700);
    let get = call(
        "GET",
        &format!("{}/mcp", hub.url()),
        &bearer(&t.reader),
        None,
    );
    assert_eq!(get.status, 405);
    hub.stop();
}

/// The names `tools/list` gives `token`.
fn tool_names(hub: &RunningHub, token: &str) -> Vec<String> {
    let list = body(&rpc(
        hub,
        token,
        json!({"jsonrpc": "2.0", "id": "l", "method": "tools/list"}),
    ));
    list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

/// A `tools/call` of `tool` with `arguments` by `token`: the whole JSON-RPC answer.
fn tool_call(hub: &RunningHub, token: &str, tool: &str, arguments: Json) -> Json {
    body(&rpc(
        hub,
        token,
        json!({"jsonrpc": "2.0", "id": "c", "method": "tools/call", "params": {"name": tool, "arguments": arguments}}),
    ))
}

/// The text a tool's answer carries.
fn tool_text(answer: &Json) -> String {
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn the_mcp_server_needs_read_contacts_for_the_address_book_and_never_shows_what_is_private() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let sam_who = Who::person(sam_id());
    let o = SaveOptions::default();
    let osei = sam
        .store_mut()
        .save(
            sam_who.clone(),
            Kind::Add,
            vec![Write::add(
                "todo",
                [("title", Value::text("Call Dr. Osei about the results"))],
            )],
        )
        .unwrap()
        .ids[0]
        .clone();
    let biscuit = sam.store().find("Biscuit", 1).unwrap()[0].id.clone();
    let today = homefellow_protocol::FullDate::parse("2026-11-27").unwrap();
    let drawer = sam
        .store_mut()
        .add_note(
            &sam_id(),
            &biscuit,
            today,
            "Biscuit's adoption papers are in the desk drawer",
            &o,
        )
        .unwrap()
        .id;
    sam.store_mut()
        .add_note(
            &sam_id(),
            &biscuit,
            today,
            "Biscuit's vaccinations are up to date",
            &o,
        )
        .unwrap();
    for (table, id) in [("todo", &osei), ("note", &drawer)] {
        sam.store_mut()
            .set_private(&sam_who, table, id, true, &o)
            .unwrap();
    }
    sam.store_mut()
        .add_contact(
            &sam_id(),
            &NewContact {
                label: "The Okafors".into(),
                city: Some("Springfield".into()),
                ..NewContact::default()
            },
            &o,
        )
        .unwrap();
    sam.sync().unwrap();
    let (hub, t) = start(&w, &mut sam, "", "");

    // A token allowed only read:mcp is neither shown the address book nor may call it.
    let names = tool_names(&hub, &t.mcp_only);
    let without: Vec<String> = LOOKUPS
        .iter()
        .map(|l| l.name.to_owned())
        .filter(|n| n != "address_book")
        .collect();
    assert_eq!(names, without);
    let refused = tool_call(
        &hub,
        &t.mcp_only,
        "address_book",
        json!({"query": "Okafors"}),
    );
    assert_eq!(refused["error"]["code"], -32602, "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("read:contacts"),
        "{refused}"
    );
    assert!(!refused.to_string().contains("Springfield"));
    let init = body(&rpc(
        &hub,
        &t.mcp_only,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
    ));
    assert!(!init["result"]["instructions"]
        .as_str()
        .unwrap()
        .contains("address_book"));

    // With read:contacts too, it is.
    assert!(tool_names(&hub, &t.reader).contains(&"address_book".to_owned()));
    let okafors = tool_text(&tool_call(
        &hub,
        &t.reader,
        "address_book",
        json!({"query": "Okafors"}),
    ));
    assert!(okafors.contains("Springfield"), "{okafors}");

    // Whatever the token, nothing private is in an answer: not the private to-do, not the private note.
    for token in [&t.mcp_only, &t.reader] {
        let todos = tool_text(&tool_call(&hub, token, "todos", json!({})));
        assert!(todos.contains("Book the dentist"), "{todos}");
        assert!(!todos.contains("Osei"), "{todos}");
        let page = tool_text(&tool_call(
            &hub,
            token,
            "entity_page",
            json!({"name": "Biscuit"}),
        ));
        assert!(
            page.contains("vaccinations"),
            "a note that isn't private: {page}"
        );
        assert!(!page.contains("drawer"), "{page}");
        let found = tool_text(&tool_call(&hub, token, "search", json!({"words": "Osei"})));
        assert!(!found.contains("Call Dr."), "{found}");
        let found = tool_text(&tool_call(
            &hub,
            token,
            "search",
            json!({"words": "adoption papers"}),
        ));
        assert!(!found.contains("drawer"), "{found}");
        let done = tool_text(&tool_call(
            &hub,
            token,
            "last_done",
            json!({"what": "adoption papers"}),
        ));
        assert!(!done.contains("drawer"), "{done}");
    }
    hub.stop();
}

/// A webhook receiver: keeps each delivery, answering with `status_for(n)` for the n-th (from 0).
fn receiver(status_for: impl Fn(usize) -> u16 + Send + Sync + 'static) -> MockHttp {
    let n = Arc::new(AtomicUsize::new(0));
    MockHttp::start(move |_| {
        let i = n.fetch_add(1, Ordering::SeqCst);
        let status = status_for(i);
        Response::text(status, if status == 200 { "ok" } else { "not now" })
    })
}

#[test]
fn webhooks_send_signed_events_for_what_happens_and_retry_until_delivered() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let ha = receiver(|_| 200);
    let flaky = receiver(|i| if i == 0 { 500 } else { 200 });
    let dir = tempfile::tempdir().unwrap();
    let secret = "riveras-webhook-secret";
    std::fs::write(dir.path().join("ha.secret"), format!("{secret}\n")).unwrap();
    std::fs::write(dir.path().join("flaky.secret"), "another-secret").unwrap();
    #[cfg(unix)]
    for f in ["ha.secret", "flaky.secret"] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.path().join(f), std::fs::Permissions::from_mode(0o600))
            .unwrap();
    }
    let extra = format!(
        r#"
[[webhooks]]
name = "home-assistant"
url = "{}/api/webhook/homefellow"
secret_file = "{}"
events = ["list.item_added", "list.item_ticked", "todo.completed"]

[[webhooks]]
name = "flaky"
url = "{}/hook"
secret_file = "{}"
events = ["list.item_added"]
"#,
        ha.url(),
        dir.path().join("ha.secret").display(),
        flaky.url(),
        dir.path().join("flaky.secret").display(),
    );
    let (hub, _t) = start(&w, &mut sam, "", &extra);
    // The first tick puts the cursor at the end of what's there: no history is sent.
    hub.wait_for(10, |h| h.syncs >= 2);
    assert!(ha.requests().is_empty(), "nothing old is sent");

    // Something added to a private list is never sent (the counts below would show it).
    let sam_who = Who::person(sam_id());
    let gifts = sam
        .store_mut()
        .add_list(&sam_who, "Gifts", None, &SaveOptions::default())
        .unwrap()
        .id;
    sam.store_mut()
        .save(
            sam_who.clone(),
            Kind::Edit,
            vec![Write::set(
                "list",
                gifts.clone(),
                [("private", Value::Bool(true))],
            )],
        )
        .unwrap();
    sam.store_mut()
        .add_list_items(
            &sam_who,
            &gifts,
            &["A bike for Nora".into()],
            &SaveOptions::default(),
        )
        .unwrap();
    let groceries = homefellow_core::family_lists::groceries_id();
    sam.store_mut()
        .add_list_items(
            &Who::person(sam_id()),
            &groceries,
            &["Dog treats".into()],
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    eventually("list.item_added delivered", || {
        ha.requests()
            .iter()
            .any(|r| r.header("x-homefellow-event") == Some("list.item_added"))
    });
    let item = homefellow_core::schema::made_from(
        "list_item",
        &[
            &groceries.to_text(),
            &homefellow_protocol::plain_name("Dog treats"),
        ],
    );
    sam.store_mut()
        .tick_list_item(&Who::person(sam_id()), &item, true, &SaveOptions::default())
        .unwrap();
    sam.sync().unwrap();
    eventually("list.item_ticked delivered", || {
        ha.requests()
            .iter()
            .any(|r| r.header("x-homefellow-event") == Some("list.item_ticked"))
    });

    for r in ha.requests() {
        assert_eq!(r.method, "POST");
        assert_eq!(r.path, "/api/webhook/homefellow");
        assert_eq!(r.header("content-type"), Some("application/json"));
        assert_eq!(
            r.header("x-homefellow-signature-256"),
            Some(signature(secret, &r.body).as_str()),
            "signed with the webhook's secret"
        );
        let v: Json = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(v["event"], r.header("x-homefellow-event").unwrap());
        assert_eq!(v["delivery"], r.header("x-homefellow-delivery").unwrap());
        assert_eq!(v["household"], "The Riveras");
        assert_eq!(v["by"]["name"], "Sam");
        assert_eq!(v["data"]["item"]["text"], "Dog treats");
        assert_eq!(v["data"]["list"]["name"], "Groceries");
    }
    let added = ha
        .requests()
        .iter()
        .filter(|r| r.header("x-homefellow-event") == Some("list.item_added"))
        .count();
    assert_eq!(added, 1, "once, and never the private list's");
    assert!(ha
        .requests()
        .iter()
        .all(|r| !String::from_utf8_lossy(&r.body).contains("A bike for Nora")));

    // The flaky receiver answered 500 first: tried again, and delivered.
    eventually("the flaky webhook delivered", || {
        hub.health
            .snapshot()
            .connectors
            .webhooks
            .as_ref()
            .is_some_and(|w| w.recent.iter().any(|d| d.webhook == "flaky" && d.ok))
    });
    assert_eq!(flaky.requests().len(), 2);
    let h = hub.health.snapshot();
    let hooks = h.connectors.webhooks.as_ref().unwrap();
    assert_eq!(hooks.hooks.len(), 2);
    assert_eq!(hooks.failed, 0);
    assert_eq!(hooks.delivered, 3);
    let flaky_delivery = hooks.recent.iter().find(|d| d.webhook == "flaky").unwrap();
    assert_eq!(flaky_delivery.attempts, 2);
    assert_eq!(flaky_delivery.status, Some(200));
    assert!(hooks
        .recent
        .iter()
        .any(|d| d.webhook == "home-assistant" && d.event == "list.item_ticked" && d.ok));
    let shown = serde_json::to_string(&h).unwrap();
    assert!(!shown.contains(secret), "never the secret");
    assert!(
        !shown.contains("/api/webhook/homefellow"),
        "never the address"
    );
    hub.stop();
}
