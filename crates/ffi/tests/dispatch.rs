//! The independent review's dispatch tests (package G), ported to assert the behaviour the review asked for.

mod common;

use std::path::{Path, PathBuf};

use common::{go, ok, settle, World};
use homefellow_ffi::Session;
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};

#[test]
fn a_known_device_shape_is_required_even_when_ok_is_true() {
    use common::contract::validate;
    let w = World::new();
    let mut sam = w.device("sam");
    let request = json!({"do":"status"});
    let status = ok(&mut sam, request.clone());
    assert!(status["person"].is_null());
    for (field, bad) in [
        ("role", json!("future")),
        ("copy_state", json!("other")),
        ("device", json!("unknown")),
        ("adult", json!("false")),
        ("ok", json!(1)),
    ] {
        let mut broken = status.clone();
        broken[field] = bad;
        assert!(validate("status", &request, &broken).is_err());
    }
    let mut broken = status;
    broken.as_object_mut().unwrap().remove("person");
    assert!(validate("status", &request, &broken).is_err());
    start(&w, &mut sam);
    let sync = json!({"do":"sync"});
    let mut reply = ok(&mut sam, sync.clone());
    reply["events"] = json!([{"type":"joined","adult":true,"number":2}]);
    assert!(validate("sync", &sync, &reply).is_err());
    reply["events"] = json!([{"type":"other","what":"future"}]);
    assert!(validate("sync", &sync, &reply).is_ok());
    reply["stopped"] = json!({"reason":"wait_until"});
    assert!(validate("sync", &sync, &reply).is_err());

    let invite = json!({"do":"invite","adult":false});
    let mut replay = json!({"ok":true,"repeated":true,"secret_withheld":true,
        "copy_left":false,"household":"b".repeat(32)});
    assert!(validate("invite", &invite, &replay).is_ok());
    replay["invite"] = json!("invented");
    assert!(validate("invite", &invite, &replay).is_err());
    assert!(validate("invite", &invite, &json!({"ok":false,"error":"new_reason"})).is_err());
}

#[test]
fn the_native_adapters_and_the_device_use_the_same_examples() {
    use common::contract::validate;
    assert!(validate("not_declared", &json!({}), &json!({"ok":true})).is_err());
    let cases: Json = serde_json::from_str(include_str!("fixtures/exchanges.json")).unwrap();
    for (name, case) in cases.as_object().unwrap() {
        let check = |input: &str, output: &str| validate(name, &case[input], &case[output]);
        assert_eq!(check("request", "reply"), Ok(()), "{name}");
        assert!(check("badRequest", "reply").is_err(), "{name} request");
        assert!(check("request", "badReply").is_err(), "{name} reply");
    }
}

#[test]
fn client_examples_keep_nested_request_names_and_refusals() {
    use common::contract::{validate, validate_sender};
    let cases: Json = serde_json::from_str(include_str!("fixtures/exchanges.json")).unwrap();
    for name in ["agenda", "plan_appliance", "save_service"] {
        let case = &cases[name];
        assert!(case["request"].is_object(), "{name}");
        for key in ["request", "browserRequest", "omitted", "explicitNull"] {
            if let Some(request) = case.get(key) {
                assert_eq!(validate_sender(name, request), Ok(()), "{name} {key}");
                assert_eq!(
                    validate(name, request, &case["reply"]),
                    Ok(()),
                    "{name} {key}"
                );
            }
        }
        if name != "agenda" {
            assert_eq!(validate(name, &case["request"], &case["denied"]), Ok(()));
        }
    }
    let departure = &cases["mark_gone"];
    assert_eq!(
        validate("mark_gone", &departure["reserved"], &departure["denied"]),
        Ok(())
    );
    let example = &cases["plan_appliance"];
    let mut stale = example["request"].clone();
    let fields = stale["choices"].as_object_mut().unwrap();
    let months = fields.remove("filter_months").unwrap();
    fields.insert("months".into(), months);
    // Compatibility on receive does not excuse a stale sender.
    assert_eq!(
        validate("plan_appliance", &stale, &example["reply"]),
        Ok(())
    );
    assert_eq!(
        validate_sender("plan_appliance", &stale),
        Err("PlanAppliance.choices ApplianceChoices.<undeclared>".into())
    );
}

fn todos(s: &mut Session) -> Vec<Json> {
    ok(s, json!({"do": "todos"}))["todos"]
        .as_array()
        .unwrap()
        .clone()
}
fn journal(folder: &Path) -> rusqlite::Connection {
    let c = rusqlite::Connection::open(folder.join("commands.sqlite")).unwrap();
    c.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
    c
}
fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn people(s: &mut Session) -> usize {
    // Rows of `entity` whose type is a person.
    ok(s, json!({"do": "snapshot"}))["tables"]["entity"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r.as_str().unwrap().contains("person"))
        .count()
}
fn start(w: &World, s: &mut Session) -> Json {
    ok(
        s,
        json!({"do": "start", "id": "s1", "mailbox": w.url, "household": "The Riveras", "name": "Sam"}),
    )
}
/// Every file under a folder, as bytes.
fn all_bytes(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(folder).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(all_bytes(&p));
        } else {
            out.push((p.clone(), std::fs::read(&p).unwrap()));
        }
    }
    out
}
fn holding(folder: &Path, needle: &str) -> Vec<String> {
    all_bytes(folder)
        .into_iter()
        .filter(|(_, b)| b.windows(needle.len()).any(|w| w == needle.as_bytes()))
        .map(|(p, _)| p.strip_prefix(folder).unwrap().display().to_string())
        .collect()
}

/// A command cut off after its save, delivered again, and that delivery cut off too, any number of times: each
/// delivery answers from the first save (the core knows the command's id as the save's token), one to-do.
#[test]
fn a_add_cut_off_twice() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let add = json!({"do": "add_todo", "id": "a1", "title": "Take Biscuit to the vet"});
    let first = ok(&mut sam, add.clone());
    let j = journal(&w.folder("sam"));
    j.execute("UPDATE command SET reply = NULL WHERE id = 'a1'", [])
        .unwrap();
    let second = ok(&mut sam, add.clone());
    assert_eq!(second["todo"], first["todo"]);
    assert_eq!(todos(&mut sam).len(), 1);
    // The second delivery killed before its reply was recorded.
    j.execute("UPDATE command SET reply = NULL WHERE id = 'a1'", [])
        .unwrap();
    for _ in 0..3 {
        let again = ok(&mut sam, add.clone());
        assert_eq!(
            (again["todo"].clone(), again["entry"].clone()),
            (first["todo"].clone(), first["entry"].clone())
        );
        assert_eq!(todos(&mut sam).len(), 1);
        j.execute("UPDATE command SET reply = NULL WHERE id = 'a1'", [])
            .unwrap();
    }
    // Even with this layer's record of the command gone altogether.
    j.execute("DELETE FROM command WHERE id = 'a1'", [])
        .unwrap();
    assert_eq!(ok(&mut sam, add)["entry"], first["entry"]);
    assert_eq!(todos(&mut sam).len(), 1);
}

/// The same command with its keys written in another order is the same command, not a reused id: the app
/// writes a command's keys in no fixed order.
#[test]
fn a_repeat_with_its_keys_in_another_order_is_a_repeat() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let first: Json =
        serde_json::from_str(&sam.run(r#"{"do":"add_todo","id":"k1","title":"Buy stamps"}"#))
            .unwrap();
    assert_eq!(first["ok"], true, "{first}");
    let again: Json =
        serde_json::from_str(&sam.run(r#"{"title":"Buy stamps","id":"k1","do":"add_todo"}"#))
            .unwrap();
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["todo"], first["todo"]);
    assert_eq!(todos(&mut sam).len(), 1);
}

/// `start` cut off twice: one person, the same one.
#[test]
fn b_start_cut_off_twice() {
    let w = World::new();
    let mut sam = w.device("sam");
    let first = start(&w, &mut sam);
    let j = journal(&w.folder("sam"));
    for _ in 0..2 {
        j.execute("UPDATE command SET reply = NULL WHERE id = 's1'", [])
            .unwrap();
        let again = start(&w, &mut sam);
        assert_eq!(again["person"], first["person"]);
        assert_eq!(people(&mut sam), 1);
    }
}

/// set_title cut off before its save (its record begun, nothing saved); another command saves to the same
/// to-do; the first, delivered again, saves its own title and answers with its own entry. And cut off after its
/// save, with another command on the row in between: delivered again, it answers with its own first entry.
#[test]
fn c_cut_off_save_answered_with_its_own_entry() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let todo = ok(&mut sam, json!({"do": "add_todo", "title": "Old title"}))["todo"]
        .as_str()
        .unwrap()
        .to_owned();
    let j = journal(&w.folder("sam"));
    let request = json!({"do": "set_title", "todo": todo, "title": "New title"});
    j.execute(
        "INSERT INTO command (id, request) VALUES ('t1', ?1)",
        [sha(
            &homefellow_protocol::canonical::sorted(&request).to_string()
        )],
    )
    .unwrap();
    let other = ok(
        &mut sam,
        json!({"do": "set_note", "id": "n1", "todo": todo, "note": "three"}),
    );
    let mut again = request.clone();
    again["id"] = json!("t1");
    let r = ok(&mut sam, again.clone());
    assert_eq!(todos(&mut sam)[0]["title"], "New title");
    assert_ne!(r["entry"], other["entry"]);
    // Now cut off after that save; another command writes the row; delivered again.
    j.execute("UPDATE command SET reply = NULL WHERE id = 't1'", [])
        .unwrap();
    let other2 = ok(
        &mut sam,
        json!({"do": "set_note", "id": "n2", "todo": todo, "note": "four"}),
    );
    let r2 = ok(&mut sam, again);
    assert_eq!(r2["entry"], r["entry"]);
    assert_ne!(r2["entry"], other2["entry"]);
    let t = &todos(&mut sam)[0];
    assert_eq!(
        (t["title"].clone(), t["note"].clone()),
        (json!("New title"), json!("four"))
    );
}

/// A refused start or join leaves the device on its own mailbox, now and after reopening.
#[test]
fn d_refused_start_or_join_repoints_nothing() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    ok(
        &mut sam,
        json!({"do":"set_device_type", "device_type":"phone"}),
    );
    let kind =
        |s: &mut Session| ok(s, json!({"do":"devices"}))["devices"][0]["device_type"].clone();
    assert_eq!(kind(&mut sam), "phone");
    let r = go(
        &mut sam,
        json!({"do": "start", "mailbox": "http://127.0.0.1:9", "household": "X", "name": "Y", "device_type": "tablet"}),
    );
    assert_eq!(r["error"], "already_set_up");
    assert_eq!(kind(&mut sam), "phone");
    assert_eq!(
        ok(&mut sam, json!({"do": "status"}))["mailbox"],
        json!(w.url)
    );
    ok(&mut sam, json!({"do": "add_todo", "title": "x"}));
    let s = ok(&mut sam, json!({"do": "sync"}));
    assert!(s["stopped"].is_null(), "{s}");
    let r = go(
        &mut sam,
        json!({"do": "join", "invite": "nonsense", "name": "Y", "device_type": "frame"}),
    );
    assert_eq!(r["error"], "bad_invite");
    assert_eq!(kind(&mut sam), "phone");
    assert_eq!(
        ok(&mut sam, json!({"do": "status"}))["mailbox"],
        json!(w.url)
    );
    drop(sam);
    let mut sam = w.device("sam");
    assert_eq!(kind(&mut sam), "phone");
    assert_eq!(
        ok(&mut sam, json!({"do": "status"}))["mailbox"],
        json!(w.url)
    );
    // A device with no household goes back to having no address.
    let mut lone = w.device("lone");
    let r = go(
        &mut lone,
        json!({"do": "start", "mailbox": "http://127.0.0.1:9", "household": "X", "name": "Y"}),
    );
    assert_eq!(r["error"], "no_answer");
    assert_eq!(
        ok(&mut lone, json!({"do": "status"}))["mailbox"],
        Json::Null
    );
}

/// Secrets stay out of every file, record and error; a device recovering alone has the household.
#[test]
fn e_secrets_and_recovering_alone() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    start(&w, &mut sam);
    let words = ok(&mut sam, json!({"do": "set_recovery", "id": "w1"}))["words"]
        .as_str()
        .unwrap()
        .to_owned();
    let invite = ok(&mut sam, json!({"do": "invite", "id": "i1", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let rep = ok(&mut sam, json!({"do": "invite", "id": "i1", "adult": true}));
    assert_eq!(
        (rep["repeated"].clone(), rep["secret_withheld"].clone()),
        (json!(true), json!(true))
    );
    assert!(rep.get("invite").is_none());
    // Not from the record: from the recovery key the core keeps on this adult's device, shown at any time.
    let rep = ok(&mut sam, json!({"do": "set_recovery", "id": "w1"}));
    assert_eq!(rep["words"], json!(words));
    let bad_words = words.replacen(words.split(' ').next().unwrap(), "zzzz", 1);
    let mut lost = w.device("lost");
    for cmd in [
        json!({"do": "recover", "id": "r0", "mailbox": w.url, "words": bad_words, "name": "S"}),
        json!({"do": "join", "id": "j0", "invite": format!("{invite}x"), "name": "S"}),
        json!({"do": "join", "id": "j01", "invite": invite, "name": 5}),
        json!({"do": "recover", "id": "r01", "mailbox": w.url, "words": words, "person": "nope"}),
    ] {
        let r = go(&mut lost, cmd.clone());
        assert_eq!(r["ok"], false, "{r}");
        let text = r.to_string();
        let leaked = text.contains(&invite)
            || text.contains(&words)
            || text.contains(&bad_words)
            || words.split(' ').filter(|x| text.contains(*x)).count() > 6;
        assert!(!leaked, "{} leaks a secret", r["error"]);
    }
    ok(
        &mut jo,
        json!({"do": "join", "id": "j1", "invite": invite, "name": "Jo"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let sam_person = ok(&mut sam, json!({"do": "status"}))["person"].clone();
    ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Take Biscuit to the vet"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    // Recovering with nobody else syncing afterwards.
    let r = ok(
        &mut lost,
        json!({"do": "recover", "id": "r1", "mailbox": w.url, "words": words, "person": sam_person}),
    );
    assert_eq!(r["state"], "member");
    assert!(r["sync_stopped"].is_null(), "{r}");
    let s = ok(&mut lost, json!({"do": "sync"}));
    assert!(s["stopped"].is_null());
    let titles: Vec<Json> = todos(&mut lost)
        .iter()
        .map(|t| t["title"].clone())
        .collect();
    assert_eq!(titles, vec![json!("Take Biscuit to the vet")]);
    drop((sam, jo, lost));
    for name in ["sam", "jo", "lost"] {
        let f = w.folder(name);
        let three = words.split(' ').take(3).collect::<Vec<_>>().join(" ");
        // Secure storage is the one place the recovery key is kept (on the phone, the Keychain): here the
        // simulator's key files, `keys/recovery_key`. Nowhere else.
        let outside = |found: Vec<String>| {
            found
                .into_iter()
                .filter(|p| p != "keys/recovery_key")
                .collect::<Vec<_>>()
        };
        assert!(
            holding(&f, &invite).is_empty()
                && outside(holding(&f, &words)).is_empty()
                && outside(holding(&f, &three)).is_empty(),
            "a secret in {name}'s files"
        );
    }
}

/// Nothing panics; ids behave.
#[test]
fn g_bad_input() {
    let w = World::new();
    let mut sam = w.device("sam");
    start(&w, &mut sam);
    let todo = ok(&mut sam, json!({"do": "add_todo", "title": "T"}))["todo"]
        .as_str()
        .unwrap()
        .to_owned();
    let deep = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
    let raw: Vec<String> = vec![
        "".into(),
        "null".into(),
        "[]".into(),
        "{".into(),
        deep,
        "{\"do\":5}".into(),
        "{\"do\":\"ping\",\"do\":\"status\"}".into(),
        "{\"do\":\"ping\",\"id\":\"../x\"}".into(),
        "{\"do\":\"ping\",\"id\":\"\"}".into(),
        "{\"do\":\"ping\",\"id\":7}".into(),
        format!("{{\"do\":\"ping\",\"id\":\"{}\"}}", "a".repeat(65)),
        "{\"do\":\"set_clock_offset\",\"seconds\":9223372036854775807}".into(),
        "{\"do\":\"set_clock_offset\",\"seconds\":1e30}".into(),
        "{\"do\":\"set_clock_offset\",\"seconds\":-316224000}".into(),
        "{\"do\":\"set_rules_version\",\"version\":0}".into(),
        "{\"do\":\"set_rules_version\",\"version\":4294967296}".into(),
        "{\"do\":\"try_open_bundle\",\"bundle\":{}}".into(),
        "{\"do\":\"try_open_bundle\"}".into(),
        "{\"do\":\"history\",\"row\":\"x\",\"column\":\"title\"}".into(),
        "{\"do\":\"undo\",\"entry\":\"zz\"}".into(),
        "{\"do\":\"remove\",\"device\":\"zz\"}".into(),
        "{\"do\":\"invite\",\"adult\":\"yes\"}".into(),
        "{\"do\":\"add_todo\",\"title\":\"\\u0000\"}".into(),
    ];
    for c in raw {
        let r: Json = serde_json::from_str(&sam.run(&c)).unwrap();
        let shown: String = c.chars().take(60).collect();
        assert_ne!(r["error"], "panicked", "{shown}");
    }
    let cmds = vec![
        json!({"do": "set_timing", "todo": todo, "timing": {"due": "not a date"}}),
        json!({"do": "set_timing", "todo": todo, "timing": {"due": "2027-01-15", "repeats_every": "P8W"}}),
        json!({"do": "set_timing", "todo": todo, "timing": {"days_before": 9007199254740993i64}}),
        json!({"do": "set_timing", "todo": todo, "timing": {"before_todo": todo}}),
        json!({"do": "set_timing", "todo": todo, "timing": []}),
        json!({"do": "tick", "todo": todo, "on": "soon"}),
        json!({"do": "tick", "todo": "00000000-0000-4000-8000-000000000000"}),
        json!({"do": "set_title", "todo": todo, "title": "x".repeat(5000)}),
        json!({"do": "history", "row": todo, "column": "nope"}),
        json!({"do": "history", "table": "sqlite_master", "row": todo, "column": "title"}),
        json!({"do": "history", "table": "to\"do", "row": todo, "column": "title"}),
        json!({"do": "make_needing", "todo": todo, "note": "n", "needs": 1000}),
        json!({"do": "set_clock_offset", "seconds": 316224000}),
        json!({"do": "tick", "todo": todo}),
        json!({"do": "set_title", "todo": todo, "title": "from ten years on"}),
        json!({"do": "sync"}),
        json!({"do": "set_clock_offset", "seconds": -316224000}),
        json!({"do": "tick", "todo": todo}),
        json!({"do": "sync"}),
        json!({"do": "set_clock_offset", "seconds": 0}),
        json!({"do": "set_rules_version", "version": 1002}),
        json!({"do": "set_rules_version", "version": 1}),
    ];
    for c in cmds {
        let r = go(&mut sam, c.clone());
        let shown: String = c.to_string().chars().take(90).collect();
        assert_ne!(r["error"], "panicked", "{shown}");
    }
    // ids
    let a = ok(
        &mut sam,
        json!({"do": "add_todo", "id": "x1", "title": "One"}),
    );
    let b = ok(
        &mut sam,
        json!({"title": "One", "id": "x1", "do": "add_todo"}),
    );
    assert_eq!(
        (b["repeated"].clone(), b["todo"].clone()),
        (json!(true), a["todo"].clone())
    );
    let c = go(
        &mut sam,
        json!({"do": "add_todo", "id": "x1", "title": "Two"}),
    );
    assert_eq!(c["error"], "id_reused");
    let d = go(&mut sam, json!({"do": "add_todo", "id": "x2", "title": ""}));
    let e = go(&mut sam, json!({"do": "add_todo", "id": "x2", "title": ""}));
    assert_eq!(
        (
            d["error"].clone(),
            e["error"].clone(),
            e["repeated"].clone()
        ),
        (json!("blank"), json!("blank"), json!(true))
    );
    drop(sam);
    let mut sam = w.device("sam");
    assert_eq!(ok(&mut sam, json!({"do": "status"}))["rules_version"], 1002);
}

/// `watch_auth` is a Read command that returns a `ws://` or `wss://` URL plus freshly signed headers with a
/// distinct nonce on every call, and refuses `http://` when `https_only` is enabled.
#[test]
fn watch_auth_round_trip() {
    let w = World::new();
    let mut sam = w.device("sam");
    // Before setup, watch_auth refuses.
    let before = go(&mut sam, json!({"do": "watch_auth"}));
    assert_eq!(before["ok"], false);

    start(&w, &mut sam);
    let first = ok(&mut sam, json!({"do": "watch_auth"}));
    let second = ok(&mut sam, json!({"do": "watch_auth"}));
    let url = first["url"].as_str().unwrap();
    assert!(
        url.starts_with("ws://") && url.ends_with("/v1/watch"),
        "{url}"
    );
    assert!(
        !url.contains("household"),
        "household must not be in URL: {url}"
    );
    let h1 = first["headers"].as_object().unwrap();
    let h2 = second["headers"].as_object().unwrap();
    let parsed = homefellow_protocol::mailbox::WatchAuth::from_headers(
        h1["Homefellow-Household"].as_str().unwrap(),
        h1["Homefellow-Device"].as_str().unwrap(),
        h1["Homefellow-At"].as_str().unwrap(),
        h1["Homefellow-Nonce"].as_str().unwrap(),
        h1["Homefellow-Signature"].as_str().unwrap(),
    )
    .unwrap();
    assert_ne!(
        h1["Homefellow-Nonce"].as_str().unwrap(),
        h2["Homefellow-Nonce"].as_str().unwrap(),
        "each watch_auth call must mint a fresh single-use nonce"
    );
    assert_eq!(
        parsed.household.to_text(),
        ok(&mut sam, json!({"do": "status"}))["household"]
            .as_str()
            .unwrap()
    );
}
