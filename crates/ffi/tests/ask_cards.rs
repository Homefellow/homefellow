//! A scripted answer over the ordinary local model interface. All card
//! actions, including refresh on the second device, use the V1 client API.
#![cfg(feature = "ask-agent")]

mod common;
use common::{fails, ok, settle, World};
use serde_json::{json, Value as Json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

fn scripted_model(tool: &str, args: Json, reply: &'static str) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let call = json!({
        "index": 0, "id": "change", "type": "function",
        "function": { "name": tool, "arguments": args.to_string() }
    });
    std::thread::spawn(move || {
        for (message, finish) in [
            (
                json!({"role":"assistant","tool_calls":[call]}),
                "tool_calls",
            ),
            (json!({"role":"assistant","content":reply}), "stop"),
        ] {
            let (mut stream, _) = server.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut len = 0;
            for line in reader.by_ref().lines() {
                let line = line.unwrap();
                if line.is_empty() {
                    break;
                }
                if let Some((key, value)) = line.split_once(':') {
                    if key.eq_ignore_ascii_case("content-length") {
                        len = value.trim().parse().unwrap();
                    }
                }
            }
            reader.read_exact(&mut vec![0; len]).unwrap();
            let chunk = |delta: Json, reason: Json| {
                json!({
                    "id":"answer", "object":"chat.completion.chunk","created":0,"model":"scripted",
                    "choices":[{"index":0,"delta":delta,"finish_reason":reason}]
                })
            };
            let body = format!(
                "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                chunk(message, Json::Null),
                chunk(json!({}), json!(finish))
            );
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    url
}

#[test]
fn reviewed_items_sync_once_and_undo_from_the_applied_card() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    let invite = ok(&mut sam, json!({"do":"invite","adult":true}));
    ok(
        &mut jo,
        json!({"do":"join","invite":invite["invite"],"name":"Jo"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let today = "2026-11-24";
    let (chat, line) = propose(&mut sam, today);
    let card = &line["proposals"][0];
    assert_eq!(card["op"], "add_items");
    assert_eq!(card["edit_fields"][0]["key"], "items");
    let mut action = json!({"do":"ask_confirm_proposal","chat":chat,"message":line["id"],"proposal":card["id"],"today":today});
    action["payload"] = json!({"items":["  "]});
    fails(&mut sam, action.clone(), "bad_argument");
    action["payload"] = json!({"items":["Apples","Pears"]});
    let reply = ok(&mut sam, action.clone());
    assert_eq!(
        reply["proposal"]["status"]["entry_id"],
        reply["done"]["entry"]
    );
    assert_eq!(reply["proposal"]["edit_fields"], json!([]));
    assert_eq!(reply["proposal"]["details"][1]["value"], "Apples, Pears");
    fails(&mut sam, action.clone(), "ask_proposal_already_handled");
    settle(&mut [&mut sam, &mut jo]);
    let list = ok(&mut jo, json!({"do":"list"}));
    let rows = list["list"]["to_get"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for name in ["Pears", "Apples"] {
        assert!(rows.iter().any(|r| r["text"] == name));
    }
    assert_eq!(ok(&mut jo, json!({"do":"ask_chats"}))["chats"], json!([]));
    let request = json!({"do":"ask_undo_proposal","id":"card-undo","chat":chat,
        "message":line["id"],"proposal":card["id"]});
    let undo = ok(&mut sam, request.clone());
    assert_eq!(undo["proposal"]["status"]["state"], "undone");
    drop(sam);
    let mut sam = w.device("sam");
    let replay = ok(&mut sam, request);
    assert_eq!(replay["repeated"], true);
    assert_eq!(replay["proposal"], undo["proposal"]);
    assert_eq!(replay["undoes"], undo["undoes"]);
    settle(&mut [&mut sam, &mut jo]);
    // V1's card receipt names the new Undo entry. Its log target is the
    // original Ask save. Both need the same author for it to take effect.
    for copy in ["sam", "jo"] {
        let db = rusqlite::Connection::open_with_flags(
            w.folder(copy).join("household.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let received: String = db
            .query_row(
                r#"SELECT group_concat(u.id) FROM log u JOIN log a ON u.undoes=a.id
                   WHERE a.id=? AND a.actor='ask' AND u."by"=a."by""#,
                [reply["done"]["entry"].as_str().unwrap()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(undo["undoes"], received);
        assert_ne!(undo["undoes"], reply["done"]["entry"]);
    }
    assert_eq!(
        ok(&mut sam, json!({"do":"list"}))["list"]["to_get"],
        json!([])
    );
    assert_eq!(
        ok(&mut jo, json!({"do":"list"}))["list"]["to_get"],
        json!([])
    );
}

fn propose(sam: &mut homefellow_ffi::Session, today: &str) -> (Json, Json) {
    let url = scripted_model(
        "list_write",
        json!({"op":"add_items", "list":"Groceries", "items":"Apples"}),
        "Review the list.",
    );
    ask(sam, today, "Please add apples to Groceries.", url)
}

fn ask(
    sam: &mut homefellow_ffi::Session,
    today: &str,
    question: &str,
    url: String,
) -> (Json, Json) {
    ok(
        sam,
        json!({"do":"set_ask_model","model":{"kind":"address","url":url,"model":"scripted"}}),
    );
    let chat = ok(sam, json!({"do":"ask","question":question}))["chat"].clone();
    let deadline = Instant::now() + Duration::from_secs(20);
    let line = loop {
        let reply = ok(sam, json!({"do":"ask_step","chat":chat,"today":today}));
        if reply["state"] == "done" {
            break reply["line"].clone();
        }
        assert!(Instant::now() < deadline, "local model did not finish");
        std::thread::sleep(Duration::from_millis(10));
    };
    (chat, line)
}

fn calendar_pair(w: &World) -> (homefellow_ffi::Session, homefellow_ffi::Session) {
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let mut jo = w.device("jo");
    let invite = ok(&mut sam, json!({"do":"invite","adult":true}));
    ok(
        &mut jo,
        json!({"do":"join","invite":invite["invite"],"name":"Jo"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    (sam, jo)
}

fn appointments(device: &mut homefellow_ffi::Session) -> Json {
    ok(
        device,
        json!({"do":"agenda","from":"2026-11-26T00:00:00.000Z","to":"2026-11-29T00:00:00.000Z"}),
    )["agenda"]["items"]
        .clone()
}

#[test]
fn auto_add_does_not_turn_an_invalid_time_into_an_all_day_event() {
    let w = World::new();
    let (mut sam, mut jo) = calendar_pair(&w);
    ok(
        &mut sam,
        json!({"do":"set_ask_changes_policy","mode":"auto_add"}),
    );
    assert_eq!(appointments(&mut sam), json!([]));
    let url = scripted_model(
        "calendar_write",
        json!({"op":"add","title":"Grooming","starts":"2026-11-27T25:00"}),
        "What time?",
    );
    let (_, line) = ask(&mut sam, "2026-11-24", "Add the grooming appointment.", url);
    assert_eq!(line["ending"], "answered");
    settle(&mut [&mut sam, &mut jo]);
    for device in [&mut jo, &mut sam] {
        let items = appointments(device);
        assert_eq!(
            items,
            json!([]),
            "Unexpected event from {:?}",
            line["proposals"]
        );
    }
    assert!(line["proposals"].is_null() || line["proposals"] == json!([]));
}

#[test]
fn even_a_valid_guessed_time_waits_for_review_and_can_be_dismissed() {
    let w = World::new();
    let (mut sam, mut jo) = calendar_pair(&w);
    ok(
        &mut sam,
        json!({"do":"set_ask_changes_policy","mode":"auto_add"}),
    );
    let url = scripted_model(
        "calendar_write",
        json!({"op":"add","title":"Grooming","starts":"2026-11-27T16:00","ends":"2026-11-27T17:00"}),
        "Review the appointment.",
    );
    let (chat, line) = ask(&mut sam, "2026-11-24", "Book the groomer for Friday.", url);
    let card = &line["proposals"][0];
    assert_eq!(card["status"]["state"], "pending");
    assert_eq!(card["details"][0]["value"], "Friday, 2026-11-27 at 4:00 pm");
    assert_eq!(card["details"][1]["value"], "Friday, 2026-11-27 at 5:00 pm");
    assert_eq!(ok(&mut sam, json!({"do":"status"}))["unsent"], 0);
    let mut action =
        json!({"do":"ask_dismiss_proposal","chat":chat,"message":line["id"],"proposal":card["id"]});
    assert_eq!(
        ok(&mut sam, action.clone())["proposal"]["status"]["state"],
        "dismissed"
    );
    action["do"] = json!("ask_confirm_proposal");
    action["today"] = json!("2026-11-24");
    fails(&mut sam, action, "ask_proposal_already_handled");
    settle(&mut [&mut sam, &mut jo]);
    for device in [&mut sam, &mut jo] {
        assert_eq!(appointments(device), json!([]));
    }
}

#[test]
fn a_calendar_override_waits_for_confirmation_on_timed_and_all_day_cards() {
    let w = World::new();
    let (mut sam, mut jo) = calendar_pair(&w);
    let policy =
        json!({"mode":"confirm_all","domain_overrides":{"calendar":"auto_add","list":"auto_add"}});
    ok(
        &mut sam,
        json!({"do":"set_ask_changes_policy","policy":policy}),
    );
    let today = "2026-11-24";
    for (name, question, starts, ends, when) in [
        (
            "Grooming",
            "Add grooming Friday from 1 to 2 pm.",
            "2026-11-27T13:00",
            "2026-11-27T14:00",
            "Friday, 2026-11-27 at 1:00 pm",
        ),
        (
            "School fair",
            "Add the school fair all day Friday.",
            "2026-11-27",
            "2026-11-28",
            "Friday, 2026-11-27 (all day)",
        ),
    ] {
        let url = scripted_model(
            "calendar_write",
            json!({"op":"add","title":name,"starts":starts,"ends":ends}),
            "Review your calendar.",
        );
        let (chat, line) = ask(&mut sam, today, question, url);
        let card = &line["proposals"][0];
        assert_eq!(card["status"]["state"], "pending");
        assert_eq!(card["details"][0]["value"], when);
        assert_eq!(card["is_additive"], true);
        assert_eq!(ok(&mut sam, json!({"do":"status"}))["unsent"], 0);
        drop(sam);
        sam = w.device("sam");
        assert_eq!(
            ok(&mut sam, json!({"do":"ask_changes_policy"}))["policy"],
            policy
        );
        settle(&mut [&mut sam, &mut jo]);
        assert_eq!(appointments(&mut sam), json!([]));
        assert_eq!(appointments(&mut jo), json!([]));
        assert_eq!(ok(&mut jo, json!({"do":"ask_chats"}))["chats"], json!([]));
        let mut confirm = json!({
            "do":"ask_confirm_proposal", "id":line["id"], "chat":chat,
            "message":line["id"], "proposal":card["id"], "today":today,
        });
        let until = if starts.contains('T') {
            assert!(card["edit_fields"][2].get("last_day").is_none());
            ends
        } else {
            assert_eq!(card["edit_fields"][2]["last_day"], starts);
            confirm["payload"] = json!({"last_day":"2026-11-29"});
            "2026-11-30"
        };
        let saved = ok(&mut sam, confirm.clone());
        assert_eq!(saved["proposal"]["status"]["auto"], false);
        let again = ok(&mut sam, confirm);
        assert_eq!(again["repeated"], true);
        assert_eq!(again["done"]["entry"], saved["done"]["entry"]);
        settle(&mut [&mut sam, &mut jo]);
        for device in [&mut jo, &mut sam] {
            let items = appointments(device);
            assert_eq!(items.as_array().unwrap().len(), 1);
            assert_eq!(items[0]["title"], name);
            assert_eq!(items[0]["starts"], starts);
            assert_eq!(items[0]["ends"], until);
            assert_eq!(items[0]["all_day"], !starts.contains('T'));
        }
        ok(
            &mut sam,
            json!({"do":"ask_undo_proposal","chat":chat,"message":line["id"],"proposal":card["id"]}),
        );
        settle(&mut [&mut sam, &mut jo]);
        for device in [&mut sam, &mut jo] {
            assert_eq!(appointments(device), json!([]));
        }
    }
}

#[test]
fn a_dismissed_card_and_a_runtime_check_cannot_create_a_household_save() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    let today = "2026-11-24";
    let folder = w.folder("models");
    std::fs::create_dir(&folder).unwrap();
    let warm = ok(
        &mut sam,
        json!({"do":"ask_warm","today":today,"models_folder":folder}),
    );
    assert_eq!(warm["warming"], false);
    let kept = ok(
        &mut sam,
        json!({"do":"ask_log_note","models_folder":folder,"note":{"memory":1024,"running":false}}),
    );
    assert_eq!(kept["kept"], true);
    let check = ok(
        &mut sam,
        json!({"do":"ask_speed_check","models_folder":folder,"files":[],"today":today}),
    );
    assert_eq!(check["started"], true);
    let (chat, line) = propose(&mut sam, today);
    let target = &line["proposals"][0]["id"];
    let dismissed = ok(
        &mut sam,
        json!({"do":"ask_dismiss_proposal","chat":chat,"message":line["id"],"proposal":target}),
    );
    assert_eq!(dismissed["proposal"]["status"]["state"], "dismissed");
    assert_eq!(dismissed["proposal"]["edit_fields"], json!([]));
    fails(
        &mut sam,
        json!({"do":"ask_confirm_proposal","chat":chat,"message":line["id"],"proposal":target,"today":today}),
        "ask_proposal_already_handled",
    );
    assert_eq!(
        ok(&mut sam, json!({"do":"list"}))["list"]["to_get"],
        json!([])
    );
}

#[test]
fn list_targets_cannot_change_between_draft_and_confirmation() {
    let w = World::new();
    let (mut sam, mut jo) = calendar_pair(&w);
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let today = "2026-11-24";
    let (chat, line) = propose(&mut sam, today);
    ok(&mut jo, json!({"do":"add_list","name":"Groceries"}));
    settle(&mut [&mut sam, &mut jo]);
    fails(
        &mut sam,
        json!({"do":"ask_confirm_proposal","chat":chat,"message":line["id"],
            "proposal":line["proposals"][0]["id"],"today":today}),
        "record_changed",
    );
    assert_eq!(
        ok(&mut sam, json!({"do":"list"}))["list"]["to_get"],
        json!([])
    );
}

#[test]
fn ask_checks_both_kinds_again_when_another_device_adds_a_chore() {
    let w = World::new();
    let (mut sam, mut jo) = calendar_pair(&w);
    let today = "2026-11-24";
    let child = ok(&mut sam,json!({"do":"add_entity","entity":{"name":"Nora","fields":{"type":"person","role":"child"}}}))["id"].clone();
    ok(&mut sam, json!({"do":"add_todo","title":"Feed Biscuit"}));
    settle(&mut [&mut sam, &mut jo]);
    let args = json!({"op":"complete","title":"Feed Biscuit","who":"Nora"});
    let (chat, line) = ask(
        &mut sam,
        today,
        "Nora fed Biscuit.",
        scripted_model("todo_write", args.clone(), "Please review."),
    );
    assert!(line["proposals"][0]["id"].is_string(), "{line}");
    ok(
        &mut jo,
        json!({"do":"add_chore","chore":{"title":"Feed Biscuit","days":127,"stars":2,"for_whom":[child]}}),
    );
    settle(&mut [&mut sam, &mut jo]);
    fails(
        &mut sam,
        json!({"do":"ask_confirm_proposal","chat":chat,"message":line["id"],
        "proposal":line["proposals"][0]["id"],"today":today}),
        "record_changed",
    );
    let (_, line) = ask(
        &mut sam,
        today,
        "Nora fed Biscuit.",
        scripted_model("todo_write", args.clone(), "Which one?"),
    );
    assert!(line["proposals"].is_null() || line["proposals"] == json!([]));
    let mut explicit = args;
    explicit["kind"] = json!("chore");
    let (_, line) = ask(
        &mut sam,
        today,
        "Tick Nora's chore.",
        scripted_model("todo_write", explicit, "Please review."),
    );
    assert_eq!(line["proposals"][0]["details"][2]["value"], "+2");
}
