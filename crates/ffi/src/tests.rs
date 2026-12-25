//! The commands, driven as Swift and the command-line device drive them, against the real mailbox's server on
//! 127.0.0.1. No other network.

mod backups;
mod contacts;
mod family_screen;
mod handle;
mod household_areas;
mod photos;

use std::net::TcpListener;
use std::sync::Arc;

use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
use serde_json::{json, Value as Json};

use crate::Session;

/// A mailbox on 127.0.0.1 and a folder for the devices.
struct World {
    _server: Server,
    url: String,
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> World {
        let service = Arc::new(MailboxService::new(
            MemoryStorage::new(),
            Arc::new(SystemClock),
            Config::default(),
        ));
        let server = Server::start(
            TcpListener::bind("127.0.0.1:0").unwrap(),
            service,
            Logging::Off,
        )
        .unwrap();
        let url = format!("http://{}", server.addr());
        // Every save is fully synced; memory-backed files keep the tests fast where the machine has them.
        let shm = std::path::Path::new("/dev/shm");
        let dir = if shm.is_dir() {
            tempfile::tempdir_in(shm).unwrap()
        } else {
            tempfile::tempdir().unwrap()
        };
        World {
            _server: server,
            url,
            dir,
        }
    }

    fn device(&self, name: &str) -> Session {
        Session::open(&self.dir.path().join(name)).unwrap()
    }
}

/// Runs a command and returns the reply.
fn go(s: &mut Session, cmd: Json) -> Json {
    serde_json::from_str(&s.run(&cmd.to_string())).unwrap()
}

/// Runs a command that must succeed.
#[track_caller]
fn ok(s: &mut Session, cmd: Json) -> Json {
    let r = go(s, cmd.clone());
    assert_eq!(r["ok"], true, "{cmd} gave {r}");
    r
}

/// Runs a command that must fail with `code`.
#[track_caller]
fn fails(s: &mut Session, cmd: Json, code: &str) -> Json {
    let r = go(s, cmd.clone());
    assert_eq!(r["ok"], false, "{cmd} gave {r}");
    assert_eq!(r["error"], code, "{cmd} gave {r}");
    assert!(r["message"].is_string());
    r
}

fn hash(s: &mut Session) -> String {
    ok(s, json!({"do": "snapshot"}))["hash"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn sync_can_omit_only_the_diagnostic_and_checks_its_option_before_sending() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let save = ok(
        &mut sam,
        json!({"do":"add_todo","id":"coffee","title":"Coffee"}),
    );
    for invalid in [Json::Null, json!(0), json!("false")] {
        fails(
            &mut sam,
            json!({"do":"sync","include_hash":invalid}),
            "bad_argument",
        );
        assert_eq!(ok(&mut sam, json!({"do":"status"}))["unsent"], 1);
    }

    let sent = ok(&mut sam, json!({"do":"sync","include_hash":false}));
    assert!(sent.get("hash").is_none());
    assert_eq!(sent["sent"], json!([save["entry"]]));
    let received = ok(&mut jo, json!({"do":"sync","include_hash":false}));
    assert_eq!(received["received"], sent["sent"]);
    assert!(received.get("hash").is_none());
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for offline in [false, true] {
        ok(&mut sam, json!({"do":"set_offline","offline":offline}));
        let mut legacy = ok(&mut sam, json!({"do":"sync"}));
        assert_eq!(legacy["hash"], hash(&mut sam));
        assert_eq!(legacy["offline"], offline);
        assert_eq!(
            legacy,
            ok(&mut sam, json!({"do":"sync","include_hash":true}))
        );
        legacy.as_object_mut().unwrap().remove("hash");
        assert_eq!(
            legacy,
            ok(&mut sam, json!({"do":"sync","include_hash":false}))
        );
    }
}

#[test]
fn clients_can_receive_a_membership_change_before_a_pause() {
    use homefellow_commands::args;
    use homefellow_core::{Event, Stop};

    let example: Json = serde_json::from_str(include_str!("../tests/fixtures/sync.json")).unwrap();
    let change = args::event(&Event::RecoveryChanged { number: 2 });
    assert_eq!(example["events"], json!([change]));
    let pause = |retry_after_secs| args::stop(&Stop::Maintenance { retry_after_secs });
    assert_eq!(example["stopped"], pause(Some(42)));
    assert_eq!(pause(Some(0))["retry_after_secs"], 0);
    assert_eq!(
        pause(None),
        json!({"reason":"maintenance", "retry_after_secs":null})
    );
}

/// Everyone syncs until a round in which nobody sends or receives anything.
fn settle(devices: &mut [&mut Session]) {
    for _ in 0..8 {
        let mut quiet = true;
        for d in devices.iter_mut() {
            let r = ok(d, json!({"do": "sync"}));
            assert!(r["stopped"].is_null(), "{r}");
            quiet &= r["sent"].as_array().unwrap().is_empty()
                && r["received"].as_array().unwrap().is_empty();
        }
        if quiet {
            return;
        }
    }
    panic!("never settled");
}

#[track_caller]
fn agree(devices: &mut [&mut Session]) {
    let first = hash(devices[0]);
    for d in devices.iter_mut().skip(1) {
        assert_eq!(hash(d), first);
    }
}

fn todos(s: &mut Session) -> Vec<Json> {
    ok(s, json!({"do": "todos"}))["todos"]
        .as_array()
        .unwrap()
        .clone()
}

/// Sam starts, sets the recovery code and invites Jo; both settled. Returns the words.
fn riveras(w: &World, sam: &mut Session, jo: &mut Session) -> String {
    let r = ok(
        sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone"}),
    );
    assert_eq!(r["state"], "member");
    assert_eq!(r["adult"], true);
    let words = ok(sam, json!({"do": "set_recovery", "id": "words-1"}))["words"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(words.split(' ').count(), 24);
    let invite = ok(sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = ok(
        jo,
        json!({"do": "join", "invite": invite, "name": "Jo", "device_name": "Jo's iPhone"}),
    );
    assert_eq!(r["state"], "member");
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    words
}

#[test]
fn three_devices_keep_in_step_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);

    // A to-do, a tick and a rename made offline, then agreed.
    let todo = ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Take Biscuit to the vet"}),
    )["todo"]
        .as_str()
        .unwrap()
        .to_owned();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(todos(&mut jo)[0]["title"], "Take Biscuit to the vet");
    ok(&mut sam, json!({"do": "set_offline", "offline": true}));
    ok(&mut jo, json!({"do": "set_offline", "offline": true}));
    let tick = ok(
        &mut sam,
        json!({"do": "tick", "todo": todo, "on": "2026-12-02"}),
    )["entry"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut jo,
        json!({"do": "set_title", "todo": todo, "title": "Take Biscuit to the vet, Tuesday"}),
    );
    let r = ok(&mut sam, json!({"do": "sync"}));
    assert_eq!(r["offline"], true, "offline, sync does nothing and says so");
    assert_eq!(r["stopped"], json!({"reason":"offline"}));
    for list in ["sent", "received", "events"] {
        assert_eq!(r[list], json!([]));
    }
    assert_eq!(ok(&mut sam, json!({"do": "status"}))["unsent"], 1);
    ok(&mut sam, json!({"do": "set_offline", "offline": false}));
    ok(&mut jo, json!({"do": "set_offline", "offline": false}));
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let t = &todos(&mut sam)[0];
    assert_eq!(t["title"], "Take Biscuit to the vet, Tuesday");
    assert_eq!(t["done"], true);

    // One whole timing, the undo of the tick, and the history of the title.
    ok(
        &mut sam,
        json!({"do": "set_timing", "todo": todo, "timing": {"due": "2027-01-15"}}),
    );
    ok(
        &mut jo,
        json!({"do": "set_timing", "todo": todo, "timing": {"repeats_every": "P8W", "first_due": "2027-02-01"}}),
    );
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let timing = &todos(&mut jo)[0]["timing"];
    assert!(
        timing == &json!({"due": "2027-01-15"})
            || timing == &json!({"repeats_every": "P8W", "first_due": "2027-02-01"}),
        "{timing}"
    );
    ok(&mut sam, json!({"do": "undo", "entry": tick}));
    settle(&mut [&mut sam, &mut jo]);
    assert!(todos(&mut jo)[0]["ticks"].as_array().unwrap().is_empty());
    let history = ok(
        &mut jo,
        json!({"do": "history", "row": todo, "column": "title"}),
    )["history"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(history.len(), 2);
    assert_eq!(history[1]["standing"], "winning");

    // A third device, Sam's new phone, removes Sam's old one while Jo is offline with an unsent change.
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let sam_person = ok(&mut sam, json!({"do": "status"}))["person"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut new = w.device("sam-new");
    ok(
        &mut new,
        json!({"do": "join", "invite": invite, "person": sam_person, "device_name": "Sam's new phone"}),
    );
    settle(&mut [&mut sam, &mut jo, &mut new]);
    agree(&mut [&mut sam, &mut jo, &mut new]);
    ok(&mut jo, json!({"do": "set_offline"}));
    ok(
        &mut jo,
        json!({"do": "set_note", "todo": todo, "note": "Bring the vaccination card"}),
    );
    let old = ok(&mut sam, json!({"do": "status"}))["device"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = hash(&mut sam);
    let r = ok(&mut new, json!({"do": "remove", "device": old}));
    assert_eq!(r["key_number"], 2);
    ok(&mut jo, json!({"do": "set_offline", "offline": false}));
    settle(&mut [&mut jo, &mut new]);
    agree(&mut [&mut jo, &mut new]);
    assert_eq!(todos(&mut new)[0]["note"], "Bring the vaccination card");
    let r = ok(&mut sam, json!({"do": "sync"}));
    assert!(
        r["received"].as_array().unwrap().is_empty() && !r["stopped"].is_null(),
        "{r}"
    );
    assert_eq!(
        hash(&mut sam),
        before,
        "the removed device holds what it had and gets nothing new"
    );
    assert_eq!(ok(&mut sam, json!({"do": "status"}))["state"], "removed");

    // An entry needing newer rules is held by a device that knows older ones, then applied once it's updated.
    ok(&mut jo, json!({"do": "set_rules_version", "version": 1002}));
    ok(
        &mut jo,
        json!({"do": "make_needing", "todo": todo, "note": "Ask about the booster", "needs": 1002}),
    );
    settle(&mut [&mut jo, &mut new]);
    assert_eq!(ok(&mut new, json!({"do": "status"}))["held"], 1);
    assert_eq!(todos(&mut new)[0]["note"], "Bring the vaccination card");
    assert_eq!(
        ok(
            &mut new,
            json!({"do": "set_rules_version", "version": 1002})
        )["held"],
        0
    );
    agree(&mut [&mut jo, &mut new]);

    // A device opened again keeps its settings; then a new one recovers the household from the words.
    drop(jo);
    let mut jo = w.device("jo");
    let s = ok(&mut jo, json!({"do": "status"}));
    assert_eq!(
        (
            s["rules_version"].clone(),
            s["state"].clone(),
            s["mailbox"].clone()
        ),
        (json!(1002), json!("member"), json!(w.url))
    );
    // Removing Sam's old phone (an adult's) replaced the recovery code: the words are now those any adult's
    // device shows.
    let words = ok(&mut jo, json!({"do": "recovery_words"}))["words"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut found = w.device("found");
    ok(
        &mut found,
        json!({"do": "set_rules_version", "version": 1002}),
    );
    let r = ok(
        &mut found,
        json!({"do": "recover", "mailbox": w.url, "words": words, "person": sam_person, "device_name": "Sam's replacement"}),
    );
    assert_eq!(r["adult"], true);
    settle(&mut [&mut found, &mut jo]);
    agree(&mut [&mut found, &mut jo]);
}

#[test]
fn replayed_projection_follows_current_access_even_when_the_device_is_personal() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let read = json!({"do":"status","id":"current-phone"});
    let original = ok(&mut sam, read.clone());
    let next = ok(&mut jo, json!({"do":"status"}))["person"].take();
    assert_ne!(original["person"], next);
    ok(
        &mut sam,
        json!({"do":"set_device_person","person":next,"change":true}),
    );
    drop(sam);
    let mut switched = w.device("sam");
    assert_eq!(ok(&mut switched, read)["person"], next);
}

#[test]
fn replayed_additions_require_the_original_person_and_delivery_input() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let first = ok(&mut sam, json!({"do":"status"}))["person"].take();
    let next = ok(&mut jo, json!({"do":"status"}))["person"].take();
    let add = json!({"do":"add_todo","title":"Visit the vet","id":"add-once"});
    let saved = ok(&mut sam, add.clone());
    assert_eq!(ok(&mut sam, add.clone())["entry"], saved["entry"]);
    // Reply eviction must not release ownership or let the same token
    // attest a different payload. The original Store entry is sufficient.
    let journal = rusqlite::Connection::open(w.dir.path().join("sam/commands.sqlite")).unwrap();
    journal
        .execute("DELETE FROM command WHERE id='add-once'", [])
        .unwrap();
    let changed = json!({"do":"add_todo","title":"Walk Biscuit","id":"add-once"});
    fails(&mut sam, changed, "id_reused");
    assert_eq!(ok(&mut sam, add.clone())["entry"], saved["entry"]);
    for person in [next, first] {
        ok(
            &mut sam,
            json!({"do":"set_device_person","person":person,"change":true}),
        );
        fails(&mut sam, add.clone(), "id_reused");
    }
    assert_eq!(todos(&mut sam).len(), 1);
}

#[test]
fn a_repeated_command_id_is_answered_from_the_record_without_running_again() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let add = json!({"do": "add_todo", "title": "Fill the bird feeder", "id": "cmd-1"});
    let first = ok(&mut sam, add.clone());
    let again = ok(&mut sam, add);
    assert_eq!(again["repeated"], true);
    assert_eq!(
        (again["todo"].clone(), again["entry"].clone()),
        (first["todo"].clone(), first["entry"].clone())
    );
    assert_eq!(todos(&mut sam).len(), 1);
    // An id is one command: the same id for something else is refused, and runs nothing.
    fails(
        &mut sam,
        json!({"do": "add_todo", "title": "Something else", "id": "cmd-1"}),
        "id_reused",
    );
    assert_eq!(todos(&mut sam).len(), 1);
    // A failure is a reply too, and is answered again the same way.
    fails(
        &mut sam,
        json!({"do": "set_title", "todo": "0000000000000000000000000a", "title": "x", "id": "cmd-2"}),
        "bad_argument",
    );
    let r = fails(
        &mut sam,
        json!({"do": "set_title", "todo": "0000000000000000000000000a", "title": "x", "id": "cmd-2"}),
        "bad_argument",
    );
    assert_eq!(r["repeated"], true);
    // The recovery words aren't kept in the journal; asked again, they come back from the recovery key the core
    // keeps on an adult's device (they can be shown at any time), not from the record.
    let r = ok(&mut sam, json!({"do": "set_recovery", "id": "words-1"}));
    assert_eq!(r["repeated"], true);
    assert!(r.get("secret_withheld").is_none());
    assert_eq!(
        r["words"],
        ok(&mut sam, json!({"do": "recovery_words"}))["words"]
    );
}

#[test]
fn a_command_cut_off_after_its_save_is_not_run_again_after_a_restart() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    for (n, cmd) in [
        json!({"do": "add_todo", "title": "Buy dog food"}),
        json!({"do": "tick", "todo": "TODO", "on": "2026-12-03"}),
        json!({"do": "set_title", "todo": "TODO", "title": "Buy dog food, the big bag"}),
    ]
    .into_iter()
    .enumerate()
    {
        let todo = todos(&mut sam)
            .first()
            .map(|t| t["id"].clone())
            .unwrap_or(Json::Null);
        let mut cmd = cmd;
        if cmd.get("todo").is_some() {
            cmd["todo"] = todo;
        }
        cmd["id"] = json!(format!("cut-{n}"));
        // The app is killed after the save and before the reply is recorded.
        sam.crash_after_effect = true;
        let r = go(&mut sam, cmd.clone());
        assert_eq!(r["error"], "crashed_for_the_test");
        sam.crash_after_effect = false;
        let entries_after_save = ok(&mut sam, json!({"do": "status"}))["unsent"].clone();
        drop(sam);
        sam = w.device("sam");
        let r = ok(&mut sam, cmd.clone());
        assert!(r["entry"].is_string(), "{r}");
        assert_eq!(
            ok(&mut sam, json!({"do": "status"}))["unsent"],
            entries_after_save,
            "{cmd} ran again"
        );
        // And the rebuilt reply is recorded: a third delivery is a plain repeat.
        assert_eq!(ok(&mut sam, cmd)["repeated"], true);
    }
    let t = todos(&mut sam);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0]["ticks"].as_array().unwrap().len(), 1);
    assert_eq!(t[0]["title"], "Buy dog food, the big bag");
}

#[test]
fn a_command_cut_off_before_its_save_saves_when_delivered_again() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam"}),
    );
    // Begun and planned, then killed before the save: delivered again, it saves once.
    sam.ops
        .journal
        .begin(
            "cmd-9",
            &crate::session::hash(&json!({"do": "add_todo", "title": "Walk Biscuit"}).to_string()),
        )
        .unwrap();
    let r = ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Walk Biscuit", "id": "cmd-9"}),
    );
    assert!(r["entry"].is_string());
    assert_eq!(todos(&mut sam).len(), 1);
}

#[test]
fn bad_input_gets_a_typed_error_never_a_panic() {
    let w = World::new();
    let mut d = w.device("d");
    for (bad, code) in [
        ("", "bad_json"),
        ("nope", "bad_json"),
        ("[]", "not_a_command"),
        ("{}", "not_a_command"),
        (r#"{"do": 3}"#, "not_a_command"),
        (r#"{"do": "fly"}"#, "unknown_command"),
        (r#"{"do": "ping", "id": "has space"}"#, "bad_command_id"),
        (r#"{"do": "ping", "id": 7}"#, "bad_command_id"),
        (
            r#"{"do": "start", "mailbox": "ftp://x", "household": "H", "name": "Sam"}"#,
            "bad_argument",
        ),
        (
            r#"{"do": "start", "household": "H", "name": "Sam"}"#,
            "bad_argument",
        ),
        (
            r#"{"do": "set_clock_offset", "seconds": 999999999999}"#,
            "bad_argument",
        ),
        (
            r#"{"do": "set_rules_version", "version": 0}"#,
            "bad_argument",
        ),
        (
            r#"{"do": "try_open_bundle", "bundle": {"version": 1}}"#,
            "bad_argument",
        ),
    ] {
        let r: Json = serde_json::from_str(&d.run(bad)).unwrap();
        assert_eq!(
            (r["ok"].clone(), r["error"].clone()),
            (json!(false), json!(code)),
            "{bad}"
        );
    }
    let huge = format!(
        r#"{{"do": "ping", "pad": "{}"}}"#,
        "x".repeat(crate::MAX_COMMAND_BYTES)
    );
    assert_eq!(
        serde_json::from_str::<Json>(&d.run(&huge)).unwrap()["error"],
        "bad_argument"
    );
    let long = "x".repeat(crate::args::MAX_TEXT + 1);
    fails(
        &mut d,
        json!({"do": "start", "mailbox": w.url, "household": long, "name": "Sam"}),
        "bad_argument",
    );
    fails(
        &mut d,
        json!({"do": "start", "mailbox": w.url, "household": " ", "name": "Sam"}),
        "bad_argument",
    );
    assert_eq!(ok(&mut d, json!({"do": "ping"}))["pong"], true);
}

#[test]
fn household_settings_and_questions_observe_the_childs_role() {
    let w = World::new();
    let (mut sam, mut eli) = (w.device("sam"), w.device("eli"));
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"name":"Sam",
        "household":"The Riveras","time_zone":"America/Chicago"}),
    );
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}))["invite"].clone();
    ok(&mut eli, json!({"do":"join","invite":invite,"name":"Eli"}));
    settle(&mut [&mut sam, &mut eli]);
    let before = ok(&mut eli, json!({"do":"household"}));
    for change in [
        json!({"week_starts":"monday","vehicles_list":"complete"}),
        json!({"name":"The Riveras at home"}),
        json!({"address":null}),
        json!({"weather_place":"Chicago, IL","weather_unit":"f"}),
    ] {
        fails(
            &mut eli,
            json!({"do":"set_household","change":change}),
            "childs_device",
        );
        assert_eq!(ok(&mut eli, json!({"do":"household"})), before);
    }
    let choice = json!({"do":"set_household","id":"answered","change":{"animals_list":"none"}});
    let first = ok(&mut eli, choice.clone());
    assert_eq!(first["id"], "household");
    assert!(first["entry"].is_string());
    let repeated = ok(&mut eli, choice);
    assert_eq!(repeated["entry"], first["entry"]);
    assert_eq!(repeated["repeated"], true);
    settle(&mut [&mut sam, &mut eli]);
    assert_eq!(
        ok(&mut sam, json!({"do":"household"}))["household"]["animals_list"],
        "none"
    );
    ok(&mut eli, json!({"do":"undo","entry":first["entry"]}));
    settle(&mut [&mut sam, &mut eli]);
    assert_eq!(
        ok(&mut sam, json!({"do":"household"}))["household"]["animals_list"],
        "unknown"
    );
}

#[test]
fn each_refusal_has_its_own_code() {
    let w = World::new();
    let mut lone = w.device("lone");
    fails(&mut lone, json!({"do": "sync"}), "not_set_up");
    fails(
        &mut lone,
        json!({"do": "invite", "adult": true}),
        "not_set_up",
    );
    fails(
        &mut lone,
        json!({"do": "add_todo", "title": "x"}),
        "not_set_up",
    );
    fails(
        &mut lone,
        json!({"do": "join", "invite": "not an invite", "name": "Eli"}),
        "bad_invite",
    );
    fails(
        &mut lone,
        json!({"do": "recover", "mailbox": w.url, "words": "not the words", "name": "Eli"}),
        "bad_recovery_code",
    );
    fails(
        &mut lone,
        json!({"do": "start", "mailbox": "http://127.0.0.1:1", "household": "H", "name": "Sam"}),
        "no_answer",
    );

    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    fails(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "Again", "name": "Sam"}),
        "already_set_up",
    );
    let todo = ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Oil change for the Honda"}),
    )["todo"]
        .clone();
    fails(
        &mut sam,
        json!({"do": "set_title", "todo": "01234567890123456789012345", "title": "x"}),
        "bad_argument",
    );
    let missing = homefellow_protocol::RowId::random().to_text();
    fails(
        &mut sam,
        json!({"do": "set_title", "todo": missing, "title": "x"}),
        "row_not_there",
    );
    fails(
        &mut sam,
        json!({"do": "tick", "todo": todo, "on": "the second"}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "set_timing", "todo": todo, "timing": {"due": "2027-01-15", "repeats_every": "P8W"}}),
        "bad_timing",
    );
    fails(
        &mut sam,
        json!({"do": "set_timing", "todo": todo, "timing": {"when": "soon"}}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "make_needing", "todo": todo, "note": "x", "needs": 2}),
        "needs_unknown_rules",
    );
    ok(
        &mut sam,
        json!({"do": "set_rules_version", "version": 1002}),
    );
    fails(
        &mut sam,
        json!({"do": "set_rules_version", "version": 1}),
        "rules_version_lower",
    );
    fails(
        &mut sam,
        json!({"do": "remove", "device": homefellow_protocol::DeviceId::random().to_text()}),
        "not_a_member",
    );

    // A used invite is the mailbox's refusal, passed on with the mailbox's own words.
    let invite = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut eli = w.device("eli");
    ok(
        &mut eli,
        json!({"do": "join", "invite": invite, "name": "Eli"}),
    );
    let mut nora = w.device("nora");
    let r = fails(
        &mut nora,
        json!({"do": "join", "invite": invite, "name": "Nora"}),
        "refused",
    );
    assert_eq!(r["detail"]["error"], "ticket_used");
    // A child's device can't invite.
    settle(&mut [&mut sam, &mut eli]);
    fails(
        &mut eli,
        json!({"do": "invite", "adult": true}),
        "not_adult",
    );

    // Offline is told apart from no answer.
    ok(&mut sam, json!({"do": "set_offline"}));
    fails(&mut sam, json!({"do": "invite", "adult": true}), "offline");
    ok(&mut sam, json!({"do": "set_offline", "offline": false}));

    // A removed device is told so.
    let jo_id = ok(&mut jo, json!({"do": "status"}))["device"].clone();
    ok(&mut sam, json!({"do": "remove", "device": jo_id}));
    ok(&mut jo, json!({"do": "sync"}));
    fails(&mut jo, json!({"do": "invite", "adult": true}), "removed");
}

#[test]
fn the_removed_device_opens_nothing_sealed_after_and_secrets_stay_out_of_the_journal() {
    // The mailbox keeps its items in SQLite here, so the test can read the bundles as the harness does.
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("mailbox.sqlite");
    let storage = homefellow_mailbox::SqliteStorage::open(&db).unwrap();
    let service = Arc::new(MailboxService::new(
        storage,
        Arc::new(SystemClock),
        Config::default(),
    ));
    let server = Server::start(
        TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        Logging::Off,
    )
    .unwrap();
    let w = World {
        url: format!("http://{}", server.addr()),
        _server: server,
        dir: tempfile::tempdir().unwrap(),
    };
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    let words = riveras(&w, &mut sam, &mut jo);
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut new = w.device("new");
    ok(
        &mut new,
        json!({"do": "join", "invite": invite, "name": "Sam's new phone"}),
    );
    settle(&mut [&mut sam, &mut jo, &mut new]);
    let sam_id = ok(&mut sam, json!({"do": "status"}))["device"].clone();
    ok(&mut new, json!({"do": "remove", "device": sam_id}));
    ok(
        &mut jo,
        json!({"do": "add_todo", "title": "Change the locks"}),
    );
    settle(&mut [&mut jo, &mut new]);

    let bundles: Vec<Json> = {
        let conn = rusqlite::Connection::open(&db).unwrap();
        let mut stmt = conn
            .prepare("SELECT delivery FROM item ORDER BY number")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
        rows.map(|d| serde_json::from_str::<Json>(&d.unwrap()).unwrap())
            .filter(|d| d["item"]["type"] == "bundle")
            .map(|d| d["item"]["bundle"].clone())
            .collect()
    };
    let (old, after): (Vec<_>, Vec<_>) = bundles.iter().partition(|b| b["key_number"] == 1);
    assert!(!old.is_empty() && !after.is_empty());
    for b in &old {
        assert_eq!(
            ok(&mut sam, json!({"do": "try_open_bundle", "bundle": b}))["opened"],
            true
        );
    }
    for b in &after {
        assert_eq!(
            ok(&mut sam, json!({"do": "try_open_bundle", "bundle": b}))["opened"],
            false,
            "the removed device opened {b}"
        );
        assert_eq!(
            ok(&mut jo, json!({"do": "try_open_bundle", "bundle": b}))["opened"],
            true
        );
    }

    // Neither the words nor an invite's code are kept in this layer's journal, even in its write-ahead log.
    for f in ["commands.sqlite", "commands.sqlite-wal"] {
        let bytes = std::fs::read(w.dir.path().join("sam").join(f)).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(&words), "the words are in {f}");
        assert!(!text.contains(&invite), "the invite is in {f}");
    }
}

#[test]
fn a_refused_recovery_shows_in_status_and_can_be_abandoned() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    let words = riveras(&w, &mut sam, &mut jo);
    let sam_person = ok(&mut sam, json!({"do": "status"}))["person"].clone();
    // Admitted (looking up the household, then using recovery), and then the line drops.
    let mut found = w.device("found");
    *found.link.budget.lock().unwrap() = Some(2);
    let r = go(
        &mut found,
        json!({"do": "recover", "id": "r1", "mailbox": w.url, "words": words, "person": sam_person}),
    );
    assert_eq!(r["ok"], false, "{r}");
    *found.link.budget.lock().unwrap() = None;
    let s = ok(&mut found, json!({"do": "status"}));
    assert_eq!(
        (
            s["state"].clone(),
            s["recovering"].clone(),
            s["mailbox"].clone()
        ),
        (json!("recovering"), json!(true), json!(w.url))
    );
    // Before it collects, Jo changes the code: what the mailbox holds no longer checks out with the old words.
    let new_words = ok(&mut jo, json!({"do": "set_recovery"}))["words"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = ok(&mut found, json!({"do": "sync"}));
    assert_eq!(r["stopped"]["reason"], "recovery_refused", "{r}");
    // Delivered again as if cut off before its reply was recorded, the recover reports the refusal rather than
    // a finished recovery.
    let j = rusqlite::Connection::open(w.dir.path().join("found").join("commands.sqlite")).unwrap();
    j.execute("UPDATE command SET reply = NULL WHERE id = 'r1'", [])
        .unwrap();
    fails(
        &mut found,
        json!({"do": "recover", "id": "r1", "mailbox": w.url, "words": words, "person": sam_person}),
        "recovery_refused",
    );
    fails(
        &mut found,
        json!({"do": "recover", "mailbox": w.url, "words": new_words, "person": sam_person}),
        "recovery_in_progress",
    );
    let a = ok(&mut found, json!({"do": "abandon_recovery"}));
    assert_eq!(
        (
            a["state"].clone(),
            a["mailbox"].clone(),
            a["person"].clone()
        ),
        (json!("not_set_up"), Json::Null, Json::Null)
    );
    assert!(a["still_listed"].is_string());
    fails(
        &mut found,
        json!({"do": "abandon_recovery"}),
        "not_recovering",
    );
    // As new, it recovers with the new words.
    let r = ok(
        &mut found,
        json!({"do": "recover", "mailbox": w.url, "words": new_words, "person": sam_person}),
    );
    assert_eq!(
        (r["state"].clone(), r["recovering"].clone()),
        (json!("member"), json!(false))
    );
    settle(&mut [&mut found, &mut jo]);
    agree(&mut [&mut found, &mut jo]);
}

#[test]
fn the_hash_covers_who_belongs() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let s = ok(&mut sam, json!({"do": "snapshot"}));
    assert_eq!(s["members"]["devices"].as_array().unwrap().len(), 2);
    assert_eq!(s["members"]["key_number"], 1);
    // Jo is removed: the list and the key number move, and so does the hash.
    let before = s["hash"].clone();
    let jo_id = ok(&mut jo, json!({"do": "status"}))["device"].clone();
    ok(&mut sam, json!({"do": "remove", "device": jo_id}));
    let after = ok(&mut sam, json!({"do": "snapshot"}));
    assert_ne!(after["hash"], before);
    assert_eq!(after["members"]["key_number"], 2);
}

fn reading(events: Json, from: &str) -> Json {
    // A phone in UTC, for simplicity: midnight on the first day to midnight after the last.
    json!({"calendar": {"key": "EK-family", "name": "Family", "account": "iCloud"}, "from": from, "to": "2027-01-31",
        "from_at": format!("{from}T00:00:00.000Z"), "to_at": "2027-02-01T00:00:00.000Z", "permission": true, "finished": true, "events": events})
}

/// An event's exact moments, in UTC, from its wall times.
fn moments(mut e: Json) -> Json {
    for (wall, at) in [("starts", "starts_at"), ("ends", "ends_at")] {
        let w = e[wall].as_str().unwrap().to_owned();
        e[at] = json!(format!("{w}:00.000Z"));
    }
    e["time_zone"] = json!("UTC");
    e
}

fn events_of(s: &mut Session) -> Vec<Json> {
    ok(s, json!({"do": "events"}))["events"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn both_devices_display_one_birthday_without_changing_the_v1_agenda() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let ann = ok(
        &mut sam,
        json!({"do": "add_entity", "entity": {
            "name": "Ann", "fields": {"type": "person", "role": "child","birthday": "--12-09"}
        }}),
    );
    let source = json!({
        "source_id": "ann-day", "title": "Ann turns 9!", "all_day": true,
        "starts": "2026-12-09", "ends": "2026-12-10",
        "starts_at": "2026-12-09T00:00:00.000Z", "ends_at": "2026-12-10T00:00:00.000Z"
    });
    let taken = ok(
        &mut sam,
        json!({"do": "take_calendar_reading",
        "reading":reading(json!([source]), "2026-12-01")}),
    );
    let imported = &taken["events"][0]["event"];
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let page = json!({"do":"entity_page","entity":ann["id"],"today":"2026-12-10"});
    let next = ok(&mut sam, page.clone())["page"]["next_birthday"].clone();
    assert_eq!(next["day"], "2027-12-09");
    assert_eq!(next.get("turns"), Some(&json!(null)));
    assert_eq!(ok(&mut jo, page)["page"]["next_birthday"], next);
    let raw =
        json!({"do":"agenda","from":"2026-12-08T00:00:00.000Z","to":"2026-12-11T00:00:00.000Z"});
    let mut display = raw.clone();
    display["for_display"] = json!(true);
    for device in [&mut sam, &mut jo] {
        let all = ok(device, raw.clone());
        assert_eq!(all["agenda"]["items"].as_array().unwrap().len(), 2, "{all}");
        let generated = all["agenda"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["made_by"] == "person.birthday_event")
            .unwrap();
        assert_eq!(next["event"], generated["event"]);
        let shown = ok(device, display.clone());
        let rows = shown["agenda"]["items"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["event"], *imported);
        assert_eq!(ok(device, raw.clone()), all);
    }
    let mut invalid = raw.clone();
    invalid["for_display"] = json!("yes");
    fails(&mut sam, invalid, "bad_argument");

    // A hidden title cannot suppress the birthday or leak what the busy entry was called.
    ok(
        &mut sam,
        json!({"do":"set_shown_as", "key":"EK-family", "shown_as":"busy_only"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let shown = ok(&mut jo, display);
    let rows = shown["agenda"]["items"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .any(|r| r["event"] == *imported && r["title"].is_null()));
    assert!(rows.iter().any(|r| r["made_by"] == "person.birthday_event"));
}

#[test]
fn calendar_projection_distinguishes_a_moved_occurrence_from_an_incomplete_read() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let lesson = moments(json!({"source_id":"piano","title":"Piano",
        "starts":"2026-12-01T09:00","ends":"2026-12-01T10:00","all_day":false,
        "repeats":"FREQ=WEEKLY;COUNT=3",
        "occurrences":[{"original_start":"2026-12-08T09:00",
            "starts":"2026-12-08T10:00","ends":"2026-12-08T11:00"}]}));
    let first = ok(
        &mut sam,
        json!({"do":"take_calendar_reading","reading":reading(json!([lesson]),"2026-12-01")}),
    );
    assert_eq!(first["judged"], true);
    let mut cut = reading(json!([]), "2026-12-01");
    cut["finished"] = json!(false);
    let partial = ok(
        &mut sam,
        json!({"do":"take_calendar_reading","reading":cut}),
    );
    assert_eq!(partial["judged"], false);
    assert_eq!(partial["gone"], json!([]));
    settle(&mut [&mut sam, &mut jo]);
    let events = events_of(&mut jo);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["gone"], false);
    assert_eq!(events[0]["changes"][0]["what"], "moved");
    assert_eq!(events[0]["changes"][0]["starts"], "2026-12-08T10:00");
    let added = ok(
        &mut sam,
        json!({"do":"add_event","title":"Picnic",
        "starts":"2026-12-12","ends":"2026-12-13","all_day":true,"time_zone":"UTC"}),
    );
    ok(
        &mut sam,
        json!({"do":"remove_event","event":added["event"]}),
    );
    assert_eq!(
        ok(&mut sam, json!({"do":"event","event":added["event"]}))["event"]["item"]["gone"],
        true
    );
}

#[test]
fn a_calendar_event_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let dentist = |day: &str| {
        json!([moments(
            json!({"source_id": "EK-1", "title": "Dentist", "starts": format!("2026-12-{day}T09:00"), "ends": format!("2026-12-{day}T10:00"), "all_day": false})
        )])
    };
    let r = ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "id": "read-1", "reading": reading(dentist("09"), "2026-12-01")}),
    );
    assert_eq!(
        (r["new_calendar"].clone(), r["events"][0]["by"].clone()),
        (json!(true), json!("new"))
    );
    let (event, calendar) = (
        r["events"][0]["event"].as_str().unwrap().to_owned(),
        r["calendar"].as_str().unwrap().to_owned(),
    );
    // Delivered again, the same command takes nothing more.
    let again = ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "id": "read-1", "reading": reading(dentist("09"), "2026-12-01")}),
    );
    assert_eq!(again["repeated"], true);
    // Nothing changed: no entry.
    assert_eq!(
        ok(
            &mut sam,
            json!({"do": "take_calendar_reading", "reading": reading(dentist("09"), "2026-12-01")})
        )["entries"],
        json!([])
    );
    settle(&mut [&mut sam, &mut jo]);
    let eli = ok(&mut jo, json!({"do": "add_person", "name": "Eli"}))["person"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut jo,
        json!({"do": "set_event_for", "event": event, "entity": eli}),
    );
    settle(&mut [&mut sam, &mut jo]);
    ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": reading(dentist("10"), "2026-12-01")}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let list = events_of(&mut jo);
    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0]["id"].as_str(), list[0]["starts"].as_str()),
        (Some(event.as_str()), Some("2026-12-10T09:00"))
    );
    assert_eq!(list[0]["for"], json!([eli]));
    assert_eq!(list[0]["sources"][0]["source_id"], "EK-1");
    agree(&mut [&mut sam, &mut jo]);

    // An event added in Homefellow: written, recorded, read back by its link.
    ok(
        &mut sam,
        json!({"do": "set_new_events_calendar", "calendar": calendar}),
    );
    let added = ok(
        &mut sam,
        json!({"do": "add_event", "id": "add-1", "title": "Piano recital", "starts": "2026-12-18T18:30", "ends": "2026-12-18T19:30", "time_zone": "UTC"}),
    );
    let recital = added["event"].as_str().unwrap().to_owned();
    assert_eq!(added["write"]["calendar_key"], "EK-family");
    assert_eq!(
        added["write"]["link"],
        format!("homefellow://event/{recital}")
    );
    assert_eq!(
        ok(&mut sam, json!({"do": "calendar_writes"}))["writes"][0]["event"],
        recital
    );
    ok(
        &mut sam,
        json!({"do": "event_written", "event": recital, "source_id": "EK-2"}),
    );
    assert_eq!(
        ok(&mut sam, json!({"do": "calendar_writes"}))["writes"],
        json!([])
    );
    // Confirming the local write also records a calendar-authored source
    // in the household log. A second confirmation must not add another.
    ok(
        &mut sam,
        json!({"do":"event_written","event":recital,"source_id":"EK-2"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let copied = events_of(&mut jo)
        .into_iter()
        .find(|v| v["id"] == recital)
        .unwrap();
    assert_eq!(copied["sources"].as_array().unwrap().len(), 1);
    assert_eq!(copied["sources"][0]["source_id"], "EK-2");
    assert_eq!(
        homefellow_commands::native_policy("event_written")
            .unwrap()
            .effect,
        homefellow_commands::Effect::Household
    );
    assert_eq!(
        homefellow_commands::command_kind("event_written"),
        Some(homefellow_commands::CommandKind::Write)
    );
    let mut both = dentist("10");
    both.as_array_mut().unwrap().push(moments(json!({"source_id": "EK-2", "link": format!("homefellow://event/{recital}"), "title": "Piano recital", "starts": "2026-12-18T18:30", "ends": "2026-12-18T19:30", "all_day": false})));
    let r = ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": reading(both, "2026-12-01")}),
    );
    // Written and recorded, then read back: nothing changes.
    assert_eq!(r["entries"], json!([]));
    assert_eq!(
        (
            r["events"][1]["event"].as_str(),
            r["events"][1]["by"].as_str()
        ),
        (Some(recital.as_str()), Some("link"))
    );
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(events_of(&mut jo).len(), 2);
    agree(&mut [&mut sam, &mut jo]);

    // Refusals, each with its own code.
    let mut theirs = reading(json!([]), "2026-12-01");
    theirs["calendar"]["id"] = json!(calendar);
    fails(
        &mut jo,
        json!({"do": "take_calendar_reading", "reading": theirs}),
        "calendar_sent_by_another",
    );
    let r = fails(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": reading(json!([]), "2027-02-01")}),
        "bad_reading",
    );
    assert_eq!(r["detail"]["problem"], "RangeBackwards");
    fails(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": {"calendar": {}}}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "event_written", "event": event, "source_id": "EK-1"}),
        "no_write_intent",
    );
    fails(
        &mut sam,
        json!({"do": "add_event", "title": "Backwards", "starts": "2026-12-18T19:30", "ends": "2026-12-18T18:30"}),
        "bad_new_event",
    );
    fails(
        &mut sam,
        json!({"do": "add_event", "title": "Not a time", "starts": "tomorrow", "ends": "2026-12-18T18:30"}),
        "bad_argument",
    );
}

fn commands_recorded(w: &World, name: &str) -> i64 {
    let j = rusqlite::Connection::open(w.dir.path().join(name).join("commands.sqlite")).unwrap();
    j.query_row("SELECT count(*) FROM command", [], |r| r.get(0))
        .unwrap()
}

/// A removed phone, with commands recorded by id.
fn removed_jo(w: &World) -> (Session, Session) {
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(w, &mut sam, &mut jo);
    ok(
        &mut jo,
        json!({"do": "add_todo", "title": "Feed the Zanzibar fish", "id": "todo-1"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let jo_id = ok(&mut jo, json!({"do": "status"}))["device"].clone();
    ok(&mut sam, json!({"do": "remove", "device": jo_id}));
    ok(&mut jo, json!({"do": "sync"}));
    (sam, jo)
}

#[test]
fn forgetting_stopped_after_this_layers_record_goes_can_be_asked_again() {
    let w = World::new();
    let (_sam, mut jo) = removed_jo(&w);
    assert!(commands_recorded(&w, "jo") > 0);
    // The command record goes first; then the app is killed.
    jo.ops.journal.forget_commands().unwrap();
    drop(jo);
    let mut jo = w.device("jo");
    assert_eq!(
        ok(&mut jo, json!({"do": "status"}))["state"],
        "removed",
        "it still shows the household"
    );
    assert_eq!(
        ok(&mut jo, json!({"do": "forget_household"}))["state"],
        "not_set_up"
    );
    assert_eq!(commands_recorded(&w, "jo"), 0);
}

#[test]
fn opening_with_no_household_clears_replies_left_from_one() {
    let w = World::new();
    let (_sam, mut jo) = removed_jo(&w);
    // The core forgot, and this layer's record was left (an older order, or a stop): opening clears it.
    jo.ops.device.forget_household(false).unwrap();
    assert!(commands_recorded(&w, "jo") > 0);
    drop(jo);
    let mut jo = w.device("jo");
    assert_eq!(commands_recorded(&w, "jo"), 0);
    assert_eq!(ok(&mut jo, json!({"do": "status"}))["state"], "not_set_up");
    // The same command id runs afresh on the new household, not answered from the old one's record.
    ok(
        &mut jo,
        json!({"do": "start", "mailbox": w.url, "household": "Jo's place", "name": "Jo"}),
    );
    let r = ok(
        &mut jo,
        json!({"do": "add_todo", "title": "Water the plants", "id": "todo-1"}),
    );
    assert!(r.get("repeated").is_none());
}

#[test]
fn a_phone_joined_first_is_named_for_the_person_it_says_it_is() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone"}),
    );
    let jo_id = ok(&mut sam, json!({"do": "add_entity", "id": "add-jo", "entity": {"name": "Jo", "fields": {"type": "person", "role": "adult"}}}))["id"].as_str().unwrap().to_owned();
    settle(&mut [&mut sam]);
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = ok(
        &mut jo,
        json!({"do": "join", "invite": invite, "device_name": "iPhone", "person_later": true}),
    );
    assert_eq!(r["person_needed"], true);
    let named = |s: &mut Session| -> Vec<String> {
        ok(s, json!({"do": "devices"}))["devices"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|d| d["name"].as_str().map(str::to_owned))
            .collect()
    };
    assert!(
        named(&mut jo).contains(&"iPhone".to_owned()),
        "joined with the app's word for it"
    );
    let r = ok(
        &mut jo,
        json!({"do": "set_device_person", "id": "who-1", "person": jo_id, "device_kind": "iPhone"}),
    );
    assert_eq!(r["status"]["person_needed"], false);
    assert!(
        named(&mut jo).contains(&"Jo's iPhone".to_owned()),
        "{:?}",
        named(&mut jo)
    );
    // Without a kind it's a device.
    let mut gran = w.device("gran");
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut gran,
        json!({"do": "join", "invite": invite, "device_name": "Gran's phone", "person_later": true}),
    );
    ok(
        &mut gran,
        json!({"do": "set_device_person", "id": "who-2", "name": "Agnes"}),
    );
    assert!(
        named(&mut gran).contains(&"Agnes' device".to_owned()),
        "{:?}",
        named(&mut gran)
    );
    settle(&mut [&mut sam, &mut jo, &mut gran]);
    let all = named(&mut sam);
    assert!(
        all.contains(&"Jo's iPhone".to_owned()) && all.contains(&"Agnes' device".to_owned()),
        "{all:?}"
    );
}

#[test]
fn a_thing_added_with_its_jobs_details_and_to_dos_is_one_undo() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam"}),
    );
    let biscuit = ok(&mut sam, json!({"do": "add_entity", "entity": {"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}}))["id"].clone();
    let paws = ok(
        &mut sam,
        json!({"do": "add_entity", "entity": {"name": "Paws & Claws", "fields": {"type": "provider", "does": "vet", "phone": "555-0123"}},
        "with": {"looks_after": [{"entity": biscuit, "job": "vet"}, {"job": "vet"}]}}),
    );
    let page = ok(
        &mut sam,
        json!({"do": "entity_page", "entity": paws["id"], "today": "2026-12-01"}),
    );
    assert_eq!(page["page"]["looks_after"].as_array().unwrap().len(), 2);
    assert!(page["page"]["looks_after"][0].get("phone").is_none());
    let pet = ok(
        &mut sam,
        json!({"do": "entity_page", "entity": biscuit, "today": "2026-12-01"}),
    );
    assert_eq!(pet["page"]["providers"][0]["phone"], "555-0123");
    let furnace = ok(
        &mut sam,
        json!({"do": "add_entity", "entity": {"name": "The furnace", "fields": {"type": "appliance", "kind": "furnace"}},
        "with": {"details": {"filter_size": "16 × 25 × 1"}, "todos": [{"title": "Change the furnace filter", "timing": {"way": "repeats", "every": "P3M"}, "last_done": "2026-10-01"}]}}),
    );
    let page = ok(
        &mut sam,
        json!({"do": "entity_page", "entity": furnace["id"], "today": "2026-12-01"}),
    );
    assert_eq!(page["page"]["todos"].as_array().unwrap().len(), 1);
    ok(&mut sam, json!({"do": "undo", "entry": furnace["entry"]}));
    let page = go(
        &mut sam,
        json!({"do": "entity_page", "entity": furnace["id"], "today": "2026-12-01"}),
    );
    assert!(page["page"].is_null(), "{page}");
    // Several at once for a provider already here; a field the call doesn't have is refused by name.
    let pepper = ok(&mut sam, json!({"do": "add_entity", "entity": {"name": "Pepper", "fields": {"type": "animal", "kind": "dog"}}}))["id"].clone();
    ok(
        &mut sam,
        json!({"do": "add_uses", "provider": paws["id"], "entities": [pepper, null], "job": "vet"}),
    );
    fails(
        &mut sam,
        json!({"do": "add_entity", "entity": {"name": "X", "fields": {"type": "provider"}}, "with": {"colour": "red"}}),
        "unknown_field",
    );
}

#[test]
fn shared_screen_events_ffi_round_trip() {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut screen = w.device("screen");
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "time_zone": "America/Chicago"}),
    );
    let eli = ok(
        &mut sam,
        json!({"do": "add_entity", "id": "eli", "entity": {"name": "Eli", "fields": {"type": "person", "role": "child"}}}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    settle(&mut [&mut sam]);

    let invite = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let admission = json!({"do": "join", "id":"join-screen", "invite": invite, "device_name": "Kitchen screen", "shared": true});
    let joined = ok(&mut screen, admission.clone());
    let retried = ok(&mut screen, admission);
    assert_eq!(retried["repeated"], true);
    assert_eq!(retried["device"], joined["device"]);
    settle(&mut [&mut sam, &mut screen]);

    let screen_id = ok(&mut screen, json!({"do": "status"}))["device"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        ok(&mut screen, json!({"do": "device_settings"}))["settings"]["events_edit"],
        "code"
    );

    // Set code on Sam's phone, sync, then add -> edit -> remove an event on the shared screen.
    ok(
        &mut sam,
        json!({"do": "set_screen_code", "id": "code-1", "device": screen_id, "code": "2468"}),
    );
    settle(&mut [&mut sam, &mut screen]);

    fails(
        &mut screen,
        json!({"do": "add_event", "id": "ev-no-code", "title": "Soccer", "starts": "2026-12-15T16:00", "ends": "2026-12-15T17:00", "all_day": false, "for": [eli]}),
        "needs_code",
    );
    let added = ok(
        &mut screen,
        json!({"do": "add_event", "id": "ev-1", "code": "2468", "title": "Soccer", "starts": "2026-12-15T16:00", "ends": "2026-12-15T17:00", "all_day": false, "place": "Park", "for": [eli]}),
    );
    let ev_id = added["event"].as_str().unwrap().to_owned();
    assert!(added["write"].is_null());

    // The old individual setter stays personal even with a screen code.
    fails(
        &mut screen,
        json!({"do":"set_event_whom","event":ev_id,"for":[eli],"code":"2468"}),
        "not_on_a_screen",
    );
    // Edit title + place + for with code in one command.
    ok(
        &mut screen,
        json!({"do": "change_own_event", "id": "ev-edit", "code": "2468", "event": ev_id, "change": {"title": "Soccer game", "place": "Field 3"}, "for": [eli]}),
    );
    settle(&mut [&mut sam, &mut screen]);
    let view = ok(&mut sam, json!({"do": "event", "event": ev_id}));
    assert_eq!(view["event"]["item"]["title"], "Soccer game");
    assert_eq!(view["event"]["item"]["place"], "Field 3");

    // Switch to "anyone" -> add without code -> undo_on_screen removes it.
    ok(
        &mut sam,
        json!({"do": "set_device_settings", "id": "set-any", "device": screen_id, "change": {"events_edit": "anyone"}}),
    );
    settle(&mut [&mut sam, &mut screen]);
    let free = ok(
        &mut screen,
        json!({"do": "add_event", "id": "ev-2", "title": "Picnic", "starts": "2026-12-16", "ends": "2026-12-16", "all_day": true}),
    );
    ok(
        &mut screen,
        json!({"do": "undo_on_screen", "id": "undo-ev-2", "entry": free["entry"]}),
    );
    // Remove first event with code.
    ok(
        &mut screen,
        json!({"do": "remove_own_event", "id": "ev-rm", "code": "2468", "event": ev_id}),
    );
    settle(&mut [&mut sam, &mut screen]);
    assert_eq!(
        ok(&mut sam, json!({"do": "snapshot"}))["hash"],
        ok(&mut screen, json!({"do": "snapshot"}))["hash"]
    );

    // Coarse household weather location syncs to the kitchen screen and rounds coordinates to 0.01°.
    ok(
        &mut sam,
        json!({
            "do": "set_household",
            "id": "weather-1",
            "change": {
                "weather_place": "Chicago, IL",
                "weather_lat": "41.8781136",
                "weather_lon": "-87.6297982",
                "weather_unit": "f"
            }
        }),
    );
    settle(&mut [&mut sam, &mut screen]);
    let hh = ok(&mut screen, json!({"do": "household"}))["household"].clone();
    assert_eq!(hh["weather_place"], "Chicago, IL");
    assert_eq!(hh["weather_lat"], "41.88");
    assert_eq!(hh["weather_lon"], "-87.63");
    assert_eq!(hh["weather_unit"], "f");
    assert_eq!(hh["apps"]["lists"], false);
    assert_eq!(hh["apps"]["chores"], false);

    // Turning optional household apps on syncs to the kitchen screen; the shared screen cannot toggle them.
    ok(
        &mut sam,
        json!({"do": "set_household_app", "id": "app-lists-on", "app": "lists", "enabled": true}),
    );
    ok(
        &mut sam,
        json!({"do": "set_household_app", "id": "app-chores-on", "app": "chores", "enabled": true}),
    );
    fails(
        &mut screen,
        json!({"do": "set_household_app", "id": "app-screen-no", "app": "lists", "enabled": false}),
        "not_on_a_screen",
    );
    settle(&mut [&mut sam, &mut screen]);
    let hh_after = ok(&mut screen, json!({"do": "household"}))["household"].clone();
    assert_eq!(hh_after["apps"]["lists"], true);
    assert_eq!(hh_after["apps"]["chores"], true);
    for enabled in [false, true] {
        ok(
            &mut sam,
            json!({"do": "set_household_app", "id": format!("toggle-{enabled}"), "app": "lists", "enabled": enabled}),
        );
        settle(&mut [&mut sam, &mut screen]);
        let household = ok(&mut screen, json!({"do": "household"}));
        assert_eq!(household["household"]["apps"]["lists"], enabled);
    }
}

#[test]
fn a_grown_up_says_which_device_is_the_home_hub_and_what_it_may_write() {
    let w = World::new();
    let (mut sam, mut jo, mut nora) = (w.device("sam"), w.device("jo"), w.device("nora"));
    riveras(&w, &mut sam, &mut jo);
    let invite = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut nora,
        json!({"do": "join", "invite": invite, "name": "Nora", "device_name": "Nora's iPad"}),
    );
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    let id_of = |s: &mut Session| {
        ok(s, json!({"do": "status"}))["device"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (jo_id, nora_id) = (id_of(&mut jo), id_of(&mut nora));
    let entry = |s: &mut Session, id: &str| {
        ok(s, json!({"do": "devices"}))["devices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["device"] == id)
            .unwrap()
            .clone()
    };
    let before = entry(&mut sam, &nora_id);
    assert_eq!(before["node"], false);
    assert_eq!(
        before["node_writes"],
        json!({"lists": false, "calendars": false, "todos": false, "home": false})
    );

    // A grown-up's device is never made the home hub; a child's phone says nothing about it.
    fails(
        &mut sam,
        json!({"do": "set_node_settings", "id": "hub-jo", "device": jo_id, "change": {"node": true}}),
        "not_a",
    );
    fails(
        &mut nora,
        json!({"do": "set_node_settings", "id": "hub-self", "device": nora_id, "change": {"node": true}}),
        "childs_device",
    );
    fails(
        &mut sam,
        json!({"do": "set_node_settings", "id": "hub-typo", "device": nora_id, "change": {"lists": true}}),
        "unknown_field",
    );

    // Sam says Nora's iPad is the home hub and may write lists: every device sees it, and its door writes lists.
    ok(
        &mut sam,
        json!({"do": "set_node_settings", "id": "hub-on", "device": nora_id, "change": {"node": true, "write_lists": true}}),
    );
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    let on = entry(&mut jo, &nora_id);
    assert_eq!(on["node"], true);
    assert_eq!(on["node_writes"]["lists"], true);
    assert_eq!(on["node_writes"]["todos"], false);
    let settings =
        ok(&mut jo, json!({"do": "device_settings", "device": nora_id}))["settings"].clone();
    assert_eq!(settings["node"], true);
    assert_eq!(settings["node_writes"]["lists"], true);
    assert_eq!(ok(&mut nora, json!({"do": "status"}))["role"], "node");
    ok(
        &mut nora,
        json!({"do": "add_list_items", "id": "milk", "texts": ["Milk"]}),
    );
    fails(
        &mut nora,
        json!({"do": "add_todo", "id": "todo-1", "title": "Fix the gate"}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "set_node_settings", "id": "hub-more", "device": nora_id, "change": {"write_todos": true}}),
        "childs_device",
    );

    // Sam says it isn't: it's a child's device again.
    ok(
        &mut sam,
        json!({"do": "set_node_settings", "id": "hub-off", "device": nora_id, "change": {"node": false}}),
    );
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    assert_eq!(ok(&mut nora, json!({"do": "status"}))["role"], "child");
    assert_eq!(entry(&mut sam, &nora_id)["node"], false);
}

/// A stand-in home hub on 127.0.0.1: checks each request's signature against Sam's key, as the hub does, and
/// seals its answer under the household's newest key. Answers albums, one album's feed and one photo, the people
/// Immich knows, and two searches (one refused, as a family screen's would be).
fn fake_hub(
    sam_dir: &std::path::Path,
    hub: homefellow_protocol::DeviceId,
) -> (String, std::thread::JoinHandle<()>) {
    use std::io::{BufRead, BufReader, Write};
    let store = homefellow_core::FileKeyStore::open(sam_dir.join("keys")).unwrap();
    let keys = homefellow_core::keys::key_ring(&store).unwrap();
    let (sam, key) = homefellow_core::keys::device_signing_key(&store)
        .unwrap()
        .unwrap();
    let verifying = key.verifying_key();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let thread = std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let target = line.split(' ').nth(1).unwrap_or("").to_owned();
            if target == "/stop" {
                return;
            }
            let mut headers = std::collections::HashMap::new();
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some((n, v)) = h.split_once(':') {
                    headers.insert(n.trim().to_ascii_lowercase(), v.trim().to_owned());
                }
            }
            let at = homefellow_protocol::Moment::parse(&headers["homefellow-at"]).unwrap();
            let mut nonce = [0u8; 16];
            hex_decode(&headers["homefellow-nonce"], &mut nonce);
            let sig: [u8; 64] = base64_decode(&headers["homefellow-signature"])
                .try_into()
                .unwrap();
            let signed = headers["homefellow-device"] == sam.to_text()
                && homefellow_protocol::hub::verify_hub_signature(
                    &verifying, "GET", &target, &hub, at, &nonce, b"", &sig,
                )
                .is_ok();
            let (status, kind, body): (u16, &str, Vec<u8>) = match target.as_str() {
                _ if !signed => (401, "application/json", br#"{"error":"bad signature"}"#.to_vec()),
                "/api/v1/photos/albums" => (
                    200,
                    "application/json",
                    br#"{"albums":[{"id":"a1","name":"Summer at the lake","asset_count":1,"feed_url":"/api/v1/photos/feed?album=a1"}]}"#.to_vec(),
                ),
                "/api/v1/photos/feed?album=a1" => (
                    200,
                    "application/json",
                    br#"{"album":"a1","assets":[{"asset_id":"p1","source_ref":"immich:p1","taken_at":null,"width":640,"height":480,"entity_ids":[],"album_ids":["a1"],"thumb_url":"/api/v1/photos/asset/p1?size=thumb","display_url":"/api/v1/photos/asset/p1?size=display","original_url":"/api/v1/photos/asset/p1?size=original"}]}"#.to_vec(),
                ),
                "/api/v1/photos/asset/p1?size=thumb" => (200, "image/webp", b"a small lake".to_vec()),
                "/api/v1/photos/people" => (
                    200,
                    "application/json",
                    br#"{"people":[{"id":"1b2c3d4e-0000-4000-8000-00000000000b","name":"Nora","entity_id":"5a1e0000000000000000000000000004","is_favorite":false},{"id":"3d4e5f60-0000-4000-8000-00000000000d","name":"Grandma","entity_id":null,"is_favorite":true}],"library_search_enabled":true}"#.to_vec(),
                ),
                "/api/v1/photos/search?people=1b2c3d4e-0000-4000-8000-00000000000b,5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a&year=2026&favorites=true&query=the%20beach&page=1&limit=60" => (
                    200,
                    "application/json",
                    br#"{"assets":[{"asset_id":"p2","source_ref":"immich:p2","taken_at":"2026-07-14T18:22:00Z","width":4032,"height":3024,"entity_ids":["5a1e0000000000000000000000000004"],"album_ids":[],"is_favorite":true,"thumb_url":"/api/v1/photos/asset/p2?size=thumb","display_url":"/api/v1/photos/asset/p2?size=display","original_url":"/api/v1/photos/asset/p2?size=original"}],"page":1,"has_more":false,"library_search_enabled":true}"#.to_vec(),
                ),
                "/api/v1/photos/search" | "/api/v1/photos/search?year=2025&page=3&limit=100" => (
                    200,
                    "application/json",
                    br#"{"assets":[],"page":3,"has_more":false,"library_search_enabled":false}"#.to_vec(),
                ),
                "/api/v1/photos/search?favorites=true" => (
                    403,
                    "application/json",
                    br#"{"error":"a family screen shows the albums; searching photos is for the household's phones"}"#.to_vec(),
                ),
                _ => (404, "application/json", br#"{"error":"that isn't one of the photos this hub shows"}"#.to_vec()),
            };
            let (kind, body, key) = if status == 200 {
                let sealed = homefellow_protocol::hub::seal_hub_response(
                    &keys,
                    &hub,
                    homefellow_protocol::hub::AnswerTo {
                        device: &sam,
                        method: "GET",
                        target: &target,
                        nonce: &nonce,
                    },
                    kind,
                    &body,
                )
                .unwrap();
                (
                    homefellow_protocol::hub::SEALED_CONTENT_TYPE,
                    sealed.body,
                    format!("Homefellow-Key: {}\r\n", sealed.key_number),
                )
            } else {
                (kind, body, String::new())
            };
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\n{key}Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (url, thread)
}

fn hex_decode(text: &str, out: &mut [u8]) {
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap();
    }
}

fn base64_decode(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut count = 0;
    let mut out = Vec::new();
    for c in text.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | ALPHABET.iter().position(|a| *a == c).unwrap() as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    out
}

#[test]
fn the_home_hubs_photos_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let hub = homefellow_protocol::DeviceId::random();
    let (url, thread) = fake_hub(&w.dir.path().join("sam"), hub);
    let hub_text = hub.to_text();

    let albums = ok(
        &mut sam,
        json!({"do": "hub_photo_albums", "hub_url": url, "hub_device_id": hub_text}),
    );
    assert_eq!(albums["albums"][0]["id"], "a1");
    assert_eq!(albums["albums"][0]["name"], "Summer at the lake");
    let feed = ok(
        &mut sam,
        json!({"do": "hub_photo_feed", "hub_url": url, "hub_device_id": hub_text, "album_id": "a1"}),
    );
    assert_eq!(feed["album"], "a1");
    assert_eq!(feed["assets"][0]["source_ref"], "immich:p1");
    let path = w.dir.path().join("p1-thumb.webp");
    let got = ok(
        &mut sam,
        json!({"do": "hub_photo_asset", "hub_url": url, "hub_device_id": hub_text, "asset_id": "p1", "size": "thumb", "path": path}),
    );
    assert_eq!(got["content_type"], "image/webp");
    assert_eq!(got["bytes"], 12);
    assert_eq!(std::fs::read(&path).unwrap(), b"a small lake");

    // The thumbnail is the proof of an `immich:` pick.
    let card = ok(
        &mut sam,
        json!({"do": "add_photo_collection", "id": "card", "collection": {"title": "2026 holiday card picks", "kind": "holiday_card"}}),
    )["collection"]
        .clone();
    ok(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pick-p1", "collection": card, "path": path, "ref_key": "immich:p1"}),
    );
    let page = ok(
        &mut sam,
        json!({"do": "photo_collection", "collection": card}),
    );
    assert_eq!(page["picks"][0]["ref_key"], "immich:p1");
    assert_eq!(page["picks"][0]["source"], "immich");

    // What goes wrong, each by its own code: a photo it doesn't show (its words in `detail`), the size, the
    // address, no path, Jo's phone (whose signature the stand-in doesn't take), and a hub that isn't there.
    let r = fails(
        &mut sam,
        json!({"do": "hub_photo_asset", "hub_url": url, "hub_device_id": hub_text, "asset_id": "nope", "path": path}),
        "refused",
    );
    assert_eq!(r["detail"]["from"], "hub");
    assert_eq!(r["detail"]["status"], 404);
    assert_eq!(
        r["detail"]["error"],
        "that isn't one of the photos this hub shows"
    );
    fails(
        &mut sam,
        json!({"do": "hub_photo_asset", "hub_url": url, "hub_device_id": hub_text, "asset_id": "p1", "size": "huge", "path": path}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "hub_photo_asset", "hub_url": url, "hub_device_id": hub_text, "asset_id": "p1"}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "hub_photo_albums", "hub_url": "hub.local", "hub_device_id": hub_text}),
        "bad_address",
    );
    fails(
        &mut sam,
        json!({"do": "hub_photo_albums", "hub_url": url, "hub_device_id": "not-a-device"}),
        "bad_argument",
    );
    let r = fails(
        &mut jo,
        json!({"do": "hub_photo_albums", "hub_url": url, "hub_device_id": hub_text}),
        "refused",
    );
    assert_eq!(r["detail"]["status"], 401);
    ok(&mut sam, json!({"do": "set_offline", "offline": true}));
    fails(
        &mut sam,
        json!({"do": "hub_photo_albums", "hub_url": url, "hub_device_id": hub_text}),
        "offline",
    );
    ok(&mut sam, json!({"do": "set_offline", "offline": false}));

    // Through an open device's two sessions, as the apps run it: the hub's photos are reads, and the read session
    // follows the test switch too.
    let handle = crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
    let run = |cmd: Json| -> Json {
        assert!(crate::is_read("hub_photo_albums".into()));
        serde_json::from_str(&crate::command(handle.clone(), cmd.to_string())).unwrap()
    };
    let albums_cmd = json!({"do": "hub_photo_albums", "hub_url": url, "hub_device_id": hub_text});
    assert_eq!(run(albums_cmd.clone())["albums"][0]["id"], "a1");
    assert_eq!(
        run(json!({"do": "set_offline", "offline": true}))["ok"],
        true
    );
    assert_eq!(run(albums_cmd.clone())["error"], "offline");
    run(json!({"do": "set_offline", "offline": false}));
    assert_eq!(run(albums_cmd)["albums"][0]["id"], "a1");
    drop(handle);
    let _ = ureq::get(format!("{url}/stop")).call();
    thread.join().unwrap();
    fails(
        &mut sam,
        json!({"do": "hub_photo_albums", "hub_url": url, "hub_device_id": hub_text}),
        "no_answer",
    );
}

#[test]
fn the_home_hubs_people_and_photo_search_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let hub = homefellow_protocol::DeviceId::random();
    let (url, thread) = fake_hub(&w.dir.path().join("sam"), hub);
    let hub_text = hub.to_text();
    assert!(crate::is_read("hub_photo_people".into()));
    assert!(crate::is_read("hub_photo_search".into()));

    let people = ok(
        &mut sam,
        json!({"do": "hub_photo_people", "hub_url": url, "hub_device_id": hub_text}),
    );
    assert_eq!(people["library_search_enabled"], true);
    assert_eq!(
        people["people"],
        json!([
            {"id": "1b2c3d4e-0000-4000-8000-00000000000b", "name": "Nora", "entity_id": "5a1e0000000000000000000000000004", "is_favorite": false},
            {"id": "3d4e5f60-0000-4000-8000-00000000000d", "name": "Grandma", "entity_id": null, "is_favorite": true},
        ])
    );

    // Every filter, as the apps send them: the search the hub is asked is written one way.
    let found = ok(
        &mut sam,
        json!({
            "do": "hub_photo_search", "hub_url": url, "hub_device_id": hub_text,
            "people": ["1b2c3d4e-0000-4000-8000-00000000000b", "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a"],
            "year": "2026", "favorites": true, "query": " the beach ", "album_id": "", "page": 1, "limit": 60,
        }),
    );
    assert_eq!(found["page"], 1);
    assert_eq!(found["has_more"], false);
    assert_eq!(found["library_search_enabled"], true);
    let photo = &found["assets"][0];
    assert_eq!(photo["asset_id"], "p2");
    assert_eq!(photo["source_ref"], "immich:p2");
    assert_eq!(photo["taken_at"], "2026-07-14T18:22:00Z");
    assert_eq!(photo["width"], 4032);
    assert_eq!(
        photo["entity_ids"],
        json!(["5a1e0000000000000000000000000004"])
    );
    assert_eq!(photo["is_favorite"], true);
    // Nothing given (or given empty) is every photo; a year may be a number; a limit past 100 is 100.
    for nothing in [
        json!({"do": "hub_photo_search", "hub_url": url, "hub_device_id": hub_text}),
        json!({"do": "hub_photo_search", "hub_url": url, "hub_device_id": hub_text, "people": [], "year": "", "query": null, "album_id": "", "favorites": false}),
    ] {
        assert_eq!(ok(&mut sam, nothing)["assets"], json!([]));
    }
    let later = ok(
        &mut sam,
        json!({"do": "hub_photo_search", "hub_url": url, "hub_device_id": hub_text, "year": 2025, "page": 3, "limit": 500}),
    );
    assert_eq!(later["page"], 3);
    // The hub refusing (a family screen) is `refused`, its words in `detail`.
    let r = fails(
        &mut sam,
        json!({"do": "hub_photo_search", "hub_url": url, "hub_device_id": hub_text, "favorites": true}),
        "refused",
    );
    assert_eq!(r["detail"]["status"], 403);
    assert!(r["detail"]["error"]
        .as_str()
        .unwrap()
        .contains("family screen"));

    // A search that isn't one is never sent.
    for bad in [
        json!({"year": "26"}),
        json!({"year": 3000}),
        json!({"year": true}),
        json!({"people": (0..11).map(|n| format!("p{n}")).collect::<Vec<_>>()}),
        json!({"people": ["a,b"]}),
        json!({"people": "1b2c3d4e"}),
        json!({"query": "w".repeat(121)}),
        json!({"album_id": "../x"}),
        json!({"page": 0}),
        json!({"page": -1}),
        json!({"limit": "sixty"}),
        json!({"favorites": "yes"}),
    ] {
        let mut cmd = json!({"do": "hub_photo_search", "hub_url": url, "hub_device_id": hub_text});
        for (k, v) in bad.as_object().unwrap() {
            cmd[k] = v.clone();
        }
        fails(&mut sam, cmd, "bad_argument");
    }
    fails(
        &mut sam,
        json!({"do": "hub_photo_people", "hub_url": "hub.local", "hub_device_id": hub_text}),
        "bad_address",
    );
    let _ = ureq::get(format!("{url}/stop")).call();
    thread.join().unwrap();
    fails(
        &mut sam,
        json!({"do": "hub_photo_people", "hub_url": url, "hub_device_id": hub_text}),
        "no_answer",
    );
}

/// A stand-in home hub's Ask on 127.0.0.1: checks each request's signature (over its sealed body) against Sam's
/// key, opens the question with the household's keys, and answers it at once, sealed. Keeps each question it
/// opened.
fn fake_ask_hub(
    sam_dir: &std::path::Path,
    hub: homefellow_protocol::DeviceId,
) -> (
    String,
    std::sync::Arc<std::sync::Mutex<Vec<Json>>>,
    std::thread::JoinHandle<()>,
) {
    use homefellow_protocol::hub::{
        open_hub_request_body, seal_hub_response, verify_hub_signature, AnswerTo,
        SEALED_CONTENT_TYPE,
    };
    use std::io::{BufRead, BufReader, Read as _, Write};
    let store = homefellow_core::FileKeyStore::open(sam_dir.join("keys")).unwrap();
    let keys = homefellow_core::keys::key_ring(&store).unwrap();
    let (sam, key) = homefellow_core::keys::device_signing_key(&store)
        .unwrap()
        .unwrap();
    let verifying = key.verifying_key();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = asked.clone();
    let thread = std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut parts = line.split(' ');
            let method = parts.next().unwrap_or("").to_owned();
            let target = parts.next().unwrap_or("").to_owned();
            if target == "/stop" {
                return;
            }
            let mut headers = std::collections::HashMap::new();
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some((n, v)) = h.split_once(':') {
                    headers.insert(n.trim().to_ascii_lowercase(), v.trim().to_owned());
                }
            }
            let len: usize = headers
                .get("content-length")
                .and_then(|l| l.parse().ok())
                .unwrap_or(0);
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body).unwrap();
            let at = homefellow_protocol::Moment::parse(&headers["homefellow-at"]).unwrap();
            let mut nonce = [0u8; 16];
            hex_decode(&headers["homefellow-nonce"], &mut nonce);
            let sig: [u8; 64] = base64_decode(&headers["homefellow-signature"])
                .try_into()
                .unwrap();
            let signed = headers["homefellow-device"] == sam.to_text()
                && verify_hub_signature(
                    &verifying, &method, &target, &hub, at, &nonce, &body, &sig,
                )
                .is_ok();
            let job = |status: &str, answer: Option<&str>| {
                json!({"job_id": "0123456789abcdef0123456789abcdef", "status": status, "answer": answer,
                       "tools_used": if answer.is_some() { json!(["address_book"]) } else { json!([]) },
                       "created_at": "2026-11-28T09:30:00.000Z"})
            };
            let (status, reply): (u16, Json) = match (method.as_str(), target.as_str()) {
                _ if !signed => (401, json!({"error": "bad signature"})),
                ("POST", "/api/v1/ask/jobs") => {
                    assert_eq!(headers["content-type"], SEALED_CONTENT_TYPE);
                    let opened =
                        open_hub_request_body(&keys, &hub, &sam, "POST", &target, &body).unwrap();
                    assert_eq!(opened.content_type, "application/json");
                    kept.lock()
                        .unwrap()
                        .push(serde_json::from_slice(&opened.body).unwrap());
                    (202, job("running", None))
                }
                // A reply to an earlier poll arrived after this question was started.
                ("GET", "/api/v1/ask/jobs/another-question") => {
                    (200, job("done", Some("Earlier answer")))
                }
                ("GET", "/api/v1/ask/jobs/0123456789abcdef0123456789abcdef") => (
                    200,
                    job(
                        "done",
                        Some("The Millers live at 12 Elm Street, Springfield."),
                    ),
                ),
                _ => (
                    404,
                    json!({"error": "there's no such question for this device"}),
                ),
            };
            let bytes = serde_json::to_vec(&reply).unwrap();
            let (kind, bytes, key) = if (200..300).contains(&status) {
                let sealed = seal_hub_response(
                    &keys,
                    &hub,
                    AnswerTo {
                        device: &sam,
                        method: &method,
                        target: &target,
                        nonce: &nonce,
                    },
                    "application/json",
                    &bytes,
                )
                .unwrap();
                (
                    SEALED_CONTENT_TYPE,
                    sealed.body,
                    format!("Homefellow-Key: {}\r\n", sealed.key_number),
                )
            } else {
                ("application/json", bytes, String::new())
            };
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\n{key}Content-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&bytes);
        }
    });
    (url, asked, thread)
}

#[test]
fn ask_on_the_home_hub_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let hub = homefellow_protocol::DeviceId::random();
    let (url, asked, thread) = fake_ask_hub(&w.dir.path().join("sam"), hub);
    let hub_text = hub.to_text();

    let job = ok(
        &mut sam,
        json!({"do": "hub_ask_start", "hub_url": url, "hub_device_id": hub_text,
               "question": "What is the Millers' address?", "today": "2026-11-28",
               "history": [{"question": "Who are the Millers?", "answer": "Friends from Springfield."}]}),
    );
    assert_eq!(job["status"], "running");
    assert_eq!(job["job_id"], "0123456789abcdef0123456789abcdef");
    let question = asked.lock().unwrap()[0].clone();
    assert_eq!(question["question"], "What is the Millers' address?");
    assert_eq!(question["today"], "2026-11-28");
    assert_eq!(
        question["history"][0]["answer"],
        "Friends from Springfield."
    );
    let done = ok(
        &mut sam,
        json!({"do": "hub_ask_poll", "hub_url": url, "hub_device_id": hub_text, "job_id": job["job_id"]}),
    );
    assert_eq!(done["status"], "done");
    assert_eq!(
        done["answer"],
        "The Millers live at 12 Elm Street, Springfield."
    );
    assert_eq!(done["tools_used"], json!(["address_book"]));

    // A different question's answer must not be saved under this question.
    fails(
        &mut sam,
        json!({"do": "hub_ask_poll", "hub_url": url, "hub_device_id": hub_text, "job_id": "another-question"}),
        "protocol",
    );

    // What goes wrong, each by its own code.
    let r = fails(
        &mut sam,
        json!({"do": "hub_ask_poll", "hub_url": url, "hub_device_id": hub_text, "job_id": "someone-elses"}),
        "refused",
    );
    assert_eq!(r["detail"]["status"], 404);
    fails(
        &mut sam,
        json!({"do": "hub_ask_start", "hub_url": url, "hub_device_id": hub_text, "question": "  "}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "hub_ask_start", "hub_url": url, "hub_device_id": hub_text, "question": "Hi", "today": "soon"}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "hub_ask_start", "hub_url": url, "hub_device_id": hub_text, "question": "Hi",
               "history": [{"question": "a"}]}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "hub_ask_poll", "hub_url": "iroh://hub", "hub_device_id": hub_text, "job_id": "x"}),
        "bad_address",
    );
    let r = fails(
        &mut jo,
        json!({"do": "hub_ask_poll", "hub_url": url, "hub_device_id": hub_text, "job_id": "x"}),
        "refused",
    );
    assert_eq!(r["detail"]["status"], 401);
    for name in ["hub_ask_start", "hub_ask_poll"] {
        assert!(crate::is_read(name.into()), "{name}");
    }
    let _ = ureq::get(format!("{url}/stop")).call();
    thread.join().unwrap();
}

/// Each device says what kind it is when it starts, joins or recovers (`device_type`), every device lists it, and a
/// family screen is refused for a phone or a computer. A device that never said is unknown.
#[test]
fn each_device_says_its_kind_and_a_phone_gets_no_family_screen() {
    let w = World::new();
    let (mut sam, mut jo, mut ipad, mut old) = (
        w.device("sam"),
        w.device("jo"),
        w.device("ipad"),
        w.device("old"),
    );
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone", "device_type": "phone"}),
    );
    let words = ok(&mut sam, json!({"do": "set_recovery", "id": "words-1"}))["words"]
        .as_str()
        .unwrap()
        .to_owned();
    let invite = |s: &mut Session, adult: bool| {
        ok(s, json!({"do": "invite", "adult": adult}))["invite"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let i = invite(&mut sam, true);
    ok(
        &mut jo,
        json!({"do": "join", "invite": i, "name": "Jo", "device_name": "Jo's Mac", "device_type": "computer"}),
    );
    let i = invite(&mut sam, false);
    ok(
        &mut ipad,
        json!({"do": "join", "invite": i, "shared": true, "device_name": "Kitchen iPad", "device_type": "tablet"}),
    );
    // Said nothing: unknown.
    let i = invite(&mut sam, true);
    ok(
        &mut old,
        json!({"do": "join", "invite": i, "name": "Gran", "device_name": "Gran's phone"}),
    );
    // A word that isn't a kind is refused before anything happens.
    let mut stray = w.device("stray");
    fails(
        &mut stray,
        json!({"do": "start", "mailbox": w.url, "household": "X", "name": "X", "device_type": "watch"}),
        "bad_argument",
    );
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut old]);
    let kinds = |s: &mut Session| -> std::collections::BTreeMap<String, String> {
        let all = if s.ops.device.store().on_family_screen().unwrap() {
            // Verify exactly the same names and types reached this copy. The
            // screen itself may query only its own type, never the roster.
            fails(s, json!({"do":"devices"}), "not_on_a_screen");
            assert_eq!(
                ok(s, json!({"do":"device_settings"}))["settings"]["device_type"],
                "tablet"
            );
            s.ops
                .dispatch("devices", &crate::args::Args(&Default::default()))
                .unwrap()
                .unwrap()
        } else {
            ok(s, json!({"do": "devices"}))
        };
        all["devices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| {
                (
                    d["name"].as_str().unwrap().to_owned(),
                    d["device_type"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let want: std::collections::BTreeMap<String, String> = [
        ("Sam's iPhone", "phone"),
        ("Jo's Mac", "computer"),
        ("Kitchen iPad", "tablet"),
        ("Gran's phone", "unknown"),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_owned(), b.to_owned()))
    .collect();
    for s in [&mut sam, &mut jo, &mut ipad, &mut old] {
        assert_eq!(kinds(s), want);
    }
    let id = |s: &mut Session| ok(s, json!({"do": "status"}))["device"].clone();
    let (sam_id, jo_id, ipad_id, old_id) = (id(&mut sam), id(&mut jo), id(&mut ipad), id(&mut old));
    // The family screen: refused for the phone and the Mac, from themselves or a grown-up's; fine for the tablet.
    fails(
        &mut sam,
        json!({"do": "set_device_settings", "device": sam_id, "change": {"family_screen": true}}),
        "not_a",
    );
    fails(
        &mut sam,
        json!({"do": "set_device_settings", "device": jo_id, "change": {"family_screen": true}}),
        "not_a",
    );
    fails(
        &mut jo,
        json!({"do": "set_device_settings", "device": jo_id, "change": {"family_screen": true}}),
        "not_a",
    );
    ok(
        &mut sam,
        json!({"do": "set_device_settings", "device": ipad_id, "change": {"shared": true, "family_screen": true}}),
    );
    // Gran's phone never said: it may, until it says it's a phone.
    ok(
        &mut old,
        json!({"do": "set_device_settings", "device": old_id, "change": {"family_screen": true}}),
    );
    ok(
        &mut old,
        json!({"do": "set_device_settings", "device": old_id, "change": {"family_screen": false}}),
    );
    assert_eq!(
        ok(
            &mut old,
            json!({"do": "set_device_type", "device_type": "phone"})
        )["device_type"],
        "phone"
    );
    fails(&mut old, json!({"do": "set_device_type"}), "bad_argument");
    settle(&mut [&mut sam, &mut old]);
    fails(
        &mut sam,
        json!({"do": "set_device_settings", "device": old_id, "change": {"family_screen": true}}),
        "not_a",
    );
    // A recovered phone says so too.
    let mut found = w.device("found");
    let sam_person = ok(&mut sam, json!({"do": "status"}))["person"].clone();
    ok(
        &mut found,
        json!({"do": "recover", "mailbox": w.url, "words": words, "person": sam_person, "device_name": "Sam's new iPhone", "device_type": "phone"}),
    );
    settle(&mut [&mut found, &mut sam]);
    assert_eq!(kinds(&mut sam)["Sam's new iPhone"], "phone");
}

#[test]
fn today_board_round_trip_via_ffi() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({
            "do": "start",
            "mailbox": w.url,
            "household": "The Riveras",
            "name": "Sam",
            "device_name": "Sam's Mac",
            "device_type": "computer",
        }),
    );

    let initial = ok(&mut sam, json!({"do": "today_board"}));
    assert_eq!(initial["board"]["customized"], false);
    assert_eq!(initial["board"]["preset"], "minimal");
    assert!(initial["board"]["presets"].as_array().unwrap().len() >= 4);

    // Apply a starter preset.
    ok(&mut sam, json!({"do": "set_today_board", "preset": "nori"}));
    let after_preset = ok(&mut sam, json!({"do": "today_board"}));
    assert_eq!(after_preset["board"]["customized"], true);
    assert_eq!(after_preset["board"]["preset"], "nori");
    assert_eq!(after_preset["board"]["widgets"][0]["variant"], "person");

    // Save a custom board.
    ok(
        &mut sam,
        json!({
            "do": "set_today_board",
            "board": {
                "widgets": [
                    {"id": "schedule", "on": true, "variant": "threeday", "size": "12x1"},
                    {"id": "todos", "on": true, "variant": "compact", "size": "6x1"}
                ]
            }
        }),
    );
    let custom = ok(&mut sam, json!({"do": "today_board"}));
    assert_eq!(custom["board"]["customized"], true);
    assert!(custom["board"]["preset"].is_null());
    assert_eq!(custom["board"]["widgets"][0]["variant"], "threeday");

    // Giving both board and preset is refused as bad_argument.
    fails(
        &mut sam,
        json!({"do": "set_today_board", "preset": "family", "board": {"widgets": []}}),
        "bad_argument",
    );

    // Omitting both resets to the household default.
    ok(&mut sam, json!({"do": "set_today_board"}));
    let reset = ok(&mut sam, json!({"do": "today_board"}));
    assert_eq!(reset["board"]["customized"], false);
}

#[test]
fn appliance_installation_and_free_labels_round_trip_without_renaming_saved_keys() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let oven = ok(&mut sam, json!({"do":"add_entity","entity":{"name":"Oven","fields":{"type":"appliance","kind":"oven","make":"Samsung"}},
        "with":{"details":{"installed_between":"2021/","free:breaker_number":"7"}}}))["id"].clone();
    fails(
        &mut sam,
        json!({"do":"set_free_detail","entity":oven,"name":"install_year","value":"2022"}),
        "out_of_range",
    );
    let installed = ok(
        &mut sam,
        json!({"do":"change_entity","entity":oven,"change":{"fields":{"type":"appliance","installed":"2022"}}}),
    );
    let get = json!({"do":"entity_page","entity":oven,"today":"2026-12-17"});
    let before = ok(&mut sam, get.clone());
    let page = &before["page"];
    assert_eq!(
        page["free"],
        json!([{"name":"breaker_number","label":"Breaker number","value":"7"}])
    );
    assert!(page["columns"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "installed" && d["value"] == "2022"));
    assert!(!page["typed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "installed_between"));
    let who = json!({"do":"who_set","table":"appliance","row":oven,"column":"installed"});
    assert_eq!(
        ok(&mut sam, who.clone())["set_by"]["entry"],
        installed["entry"]
    );
    let edit = ok(
        &mut sam,
        json!({"do":"change_entity","entity":oven,"change":{"fields":{"type":"appliance","installed":"2023-04"}}}),
    );
    assert_eq!(ok(&mut sam, who)["set_by"]["entry"], edit["entry"]);
    let clear = ok(
        &mut sam,
        json!({"do":"change_entity","entity":oven,"change":{"fields":{"type":"appliance","installed":null}}}),
    );
    let cleared = ok(&mut sam, get.clone());
    assert!(cleared["page"]["columns"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "installed" && d["value"].is_null()));
    assert_eq!(cleared["page"]["free"], page["free"]);
    assert_eq!(cleared["page"]["typed"], page["typed"]);
    ok(&mut sam, json!({"do":"undo","entry":clear["entry"]}));
    ok(&mut sam, json!({"do":"undo","entry":edit["entry"]}));
    assert_eq!(ok(&mut sam, get)["page"], before["page"]);
}

#[test]
fn maintenance_commands_round_trip_on_the_car_page() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let car = ok(
        &mut sam,
        json!({"do":"add_entity","entity":{"name":"The Honda","fields":{"type":"vehicle","kind":"car"}}}),
    )["id"].clone();
    let page = json!({"do":"entity_page","entity":car,"today":"2026-11-01"});
    let added = ok(
        &mut sam,
        json!({"do":"save_service","entity":car,"service":{"work":["oil_change"],"on":"2024-06","odometer":30125,"unit":"mi"}}),
    );
    let reply = ok(&mut sam, page.clone());
    assert_eq!(reply["page"]["service"]["records"][0]["on"], "2024-06");
    assert_eq!(reply["page"]["service"]["records"][0]["odometer"], 30125);
    let revision = reply["page"]["service"]["records"][0]["edit_revision"].clone();
    assert!(revision.is_string());
    let edit = json!({"do":"save_service","entity":car,"revision":revision,"service":{"id":added["id"],"work":["oil_change"],"on":"2024"}});
    ok(&mut sam, edit.clone());
    let mut unchanged = edit.clone();
    let latest = ok(&mut sam, page.clone());
    unchanged["revision"] = latest["page"]["service"]["records"][0]["edit_revision"].clone();
    assert!(ok(&mut sam, unchanged)["entry"].is_null());
    fails(&mut sam, edit, "record_changed");
    fails(
        &mut sam,
        json!({"do":"remove_service","service":added["id"],"revision":revision}),
        "record_changed",
    );
    let reply = ok(&mut sam, page.clone());
    assert_eq!(reply["page"]["service"]["records"][0]["on"], "2024");
    assert!(reply["page"]["service"]["records"][0]["odometer"].is_null());
    ok(
        &mut sam,
        json!({"do":"remove_service","service":added["id"],"revision":reply["page"]["service"]["records"][0]["edit_revision"]}),
    );
    assert_eq!(ok(&mut sam, page)["page"]["service"]["records"], json!([]));
}

#[test]
fn guided_questions_keep_the_unlinked_child_selectable() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let mut children = Vec::new();
    for name in ["Eli", "Nora"] {
        let added = ok(
            &mut sam,
            json!({"do":"add_entity","entity":{"name":name,"fields":{"type":"person","role":"child"}}}),
        );
        children.push(added["id"].clone());
    }
    ok(
        &mut sam,
        json!({"do":"answer_question","question":"kids_dentist","answer":{"answer":"provider","name":"Dr. Lee","for_whom":[children[0]]}}),
    );
    let reply = ok(&mut sam, json!({"do":"guided_questions","limit":50}));
    let dentist = reply["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["id"] == "kids_dentist")
        .unwrap();
    assert_eq!(
        dentist["choices"],
        json!([{"id":children[1],"name":"Nora"}])
    );
}

#[test]
fn policy_summaries_distinguish_plans_without_disclosing_identifiers() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    for kind in ["home_insurance", "car_insurance"] {
        ok(
            &mut sam,
            json!({"do":"add_entity","entity":{"name":"River Insurance","fields":{"type":"provider","does":"insurer","account":"RIV-123456"}},
           "with":{"details":{"coverage_type":kind,"plan_name":"Example plan"}}}),
        );
    }
    let reply = ok(&mut sam, json!({"do":"home_lists"}));
    let guide = &reply["lists"]["guide"];
    let panel = &guide["areas"]["insurance"];
    assert_eq!(panel["rows"].as_array().unwrap().len(), 2);
    assert!(!panel["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["kind"] == "home_insurance"));
    let local = crate::household_guide(reply["lists"].to_string()).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&local).unwrap(),
        *guide
    );
    assert!(crate::household_guide("{}".into()).is_none());
    assert!(crate::household_guide(" ".repeat(crate::MAX_COMMAND_BYTES + 1)).is_none());
    let rows = reply["lists"]["providers"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_ne!(
        rows[0]["provider_focus"]["id"],
        rows[1]["provider_focus"]["id"]
    );
    assert!(!reply.to_string().contains("123456"));
    assert!(!reply.to_string().contains("Example plan"));
    let hits = ok(
        &mut sam,
        json!({"do":"find","query":"auto insurance","limit":1}),
    );
    assert_eq!(hits["found"][0]["name"], "River Insurance");
    assert_eq!(hits["found"][0]["matched"], "Auto insurance");
    assert!(!hits.to_string().contains("123456"));
    assert!(!hits.to_string().contains("Example plan"));
    assert_eq!(
        ok(&mut sam, json!({"do":"find","query":"123456","limit":5}))["found"],
        json!([])
    );
}

#[test]
fn fridge_filter_save_round_trips_answer_code_and_opt_in_together() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let added = ok(
        &mut sam,
        json!({"do":"add_entity",
        "entity":{"name":"The fridge","fields":{"type":"appliance","kind":"fridge"}},
        "with":{"details":{"has_water_filter":true,"water_filter_model":"RV-104"},
            "todos":[{"title":"Change the fridge's water filter","note":"Filter: RV-104",
                      "timing":{"way":"repeats","every":"P4M","first_due":"2027-04-16"}}]}}),
    );
    let read = json!({"do":"entity_page","entity":added["id"],"today":"2026-12-16"});
    let reply = ok(&mut sam, read.clone());
    let typed = reply["page"]["typed"].as_array().unwrap();
    assert!(typed.iter().any(|d| d["id"] == "has_water_filter"
        && d["value"] == true
        && d["value_kind"] == "yes_no"));
    assert!(typed
        .iter()
        .any(|d| d["id"] == "water_filter_model" && d["value"] == "RV-104"));
    assert_eq!(reply["page"]["todos"].as_array().unwrap().len(), 1);
    for present in [false, true] {
        let edit = ok(
            &mut sam,
            json!({"do":"set_detail","entity":added["id"],
            "key":"has_water_filter","value":present}),
        );
        let changed = ok(&mut sam, read.clone());
        let facts = changed["page"]["typed"].as_array().unwrap();
        assert!(facts
            .iter()
            .any(|d| d["id"] == "has_water_filter" && d["value"] == present));
        assert!(facts
            .iter()
            .any(|d| d["id"] == "water_filter_model" && d["value"] == "RV-104"));
        let jobs = changed["page"]["service"]["options"].as_array().unwrap();
        assert_eq!(jobs.iter().any(|o| o["id"] == "water_filter"), present);
        assert_eq!(changed["page"]["todos"].as_array().unwrap().len(), 1);
        if !present {
            ok(&mut sam, json!({"do":"undo","entry":edit["entry"]}));
            let restored = ok(&mut sam, read.clone());
            assert!(restored["page"]["typed"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["id"] == "has_water_filter" && d["value"] == true));
        }
    }
    ok(&mut sam, json!({"do":"undo","entry":added["entry"]}));
    assert!(go(&mut sam, read)["page"].is_null());
}

#[test]
fn energy_setup_round_trips_only_supplied_facts_in_one_undo() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    for (kind, details) in [
        (
            "solar_panels",
            json!({"panel_count":24,"system_size":"7.25"}),
        ),
        ("inverter", json!({"inverter_type":"microinverter"})),
        (
            "home_battery",
            json!({"storage_capacity":"13,5","monitoring_app":"River"}),
        ),
        ("solar_panels", json!({"monitoring_app":"River"})),
    ] {
        let added = ok(
            &mut sam,
            json!({"do":"add_entity",
            "entity":{"name":kind,"fields":{"type":"appliance","kind":kind}},
            "with":{"details":details}}),
        );
        let read = json!({"do":"entity_page","entity":added["id"],"today":"2026-12-16"});
        let reply = ok(&mut sam, read.clone());
        let typed = reply["page"]["typed"].as_array().unwrap();
        assert_eq!(typed.len(), details.as_object().unwrap().len());
        for (id, value) in details.as_object().unwrap() {
            assert!(typed
                .iter()
                .any(|d| d["id"] == id.as_str() && &d["value"] == value));
        }
        assert!(reply["page"]["todos"].as_array().unwrap().is_empty());
        ok(&mut sam, json!({"do":"undo","entry":added["entry"]}));
        assert!(go(&mut sam, read)["page"].is_null());
    }
}

#[test]
fn maintenance_can_complete_a_selected_filter_reminder_once() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let fridge = ok(
        &mut sam,
        json!({"do":"add_entity","entity":{"name":"Kitchen fridge","fields":{"type":"appliance","kind":"fridge"}}}),
    )["id"].clone();
    let task = ok(
        &mut sam,
        json!({"do":"add_todo","title":"Replace filter","about":[fridge],
        "timing":{"way":"repeats","every":"P6M","first_due":"2024-09-01"}}),
    )["todo"]
        .clone();
    let page = json!({"do":"entity_page","entity":fridge,"today":"2024-09-01"});
    let choices = ok(&mut sam, page.clone())["page"]["service"]["reminders"].clone();
    assert_eq!(
        choices,
        json!([{"id":task,"title":"Replace filter","every":"P6M","due":"2024-09-01","earliest":null}])
    );
    fails(
        &mut sam,
        json!({"do":"save_service","entity":fridge,"service":{"work":["water_filter"],"on":"2024-08","complete":choices}}),
        "out_of_range",
    );
    let cmd = json!({"do":"save_service","id":"change-1","entity":fridge,
        "service":{"work":["water_filter"],"on":"2024-08-30","complete":choices}});
    let saved = ok(&mut sam, cmd.clone());
    assert_eq!(ok(&mut sam, cmd)["repeated"], true);
    let result = ok(&mut sam, page.clone());
    assert_eq!(result["page"]["service"]["records"][0]["id"], saved["id"]);
    assert_eq!(result["page"]["todos"][0]["due"], "2025-02-28");
    assert_eq!(
        result["page"]["service"]["reminders"][0]["earliest"],
        "2024-08-31"
    );
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    let result = ok(&mut sam, page.clone());
    assert_eq!(result["page"]["service"]["records"], json!([]));
    assert_eq!(result["page"]["service"]["reminders"], choices);

    // A copied grown-up selection cannot be used on another kind of device.
    settle(&mut [&mut sam]);
    let mut nora = w.device("nora");
    let mut screen = w.device("screen");
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}))["invite"].clone();
    ok(
        &mut nora,
        json!({"do":"join","invite":invite,"name":"Nora","device_name":"Nora's iPad"}),
    );
    settle(&mut [&mut sam, &mut nora]);
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}))["invite"].clone();
    ok(
        &mut screen,
        json!({"do":"join","invite":invite,"shared":true,"device_name":"Kitchen screen"}),
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(
        ok(&mut nora, page.clone())["page"]["service"]["reminders"],
        json!([])
    );
    fails(&mut screen, page.clone(), "not_on_a_screen");
    let visit = json!({"do":"save_service","entity":fridge,
        "service":{"work":["water_filter"],"on":"2024-08-30","complete":choices}});
    fails(&mut nora, visit.clone(), "childs_device");
    fails(&mut screen, visit, "not_on_a_screen");
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(
        ok(&mut sam, page)["page"]["service"],
        result["page"]["service"]
    );
}

#[test]
fn restock_supply_rechecks_the_page_and_requires_a_destination() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let fridge = ok(&mut sam, json!({"do":"add_entity","entity":{"name":"The fridge","fields":{"type":"appliance","kind":"fridge"}},
        "with":{"details":{"water_filter_model":"RV-104","water_filter_location":"Top shelf"}}}))["id"].clone();
    let page = json!({"do":"entity_page","entity":fridge,"today":"2026-12-01"});
    let supplies = ok(&mut sam, page.clone())["page"]["supplies"].clone();
    assert_eq!(
        supplies,
        json!([{"detail":"water_filter_model","label":"Water filter","location_detail":"water_filter_location","work":"water_filter","item":"Water filter RV-104"}])
    );
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    let list = ok(&mut sam, json!({"do":"add_list","name":"Hardware"}))["id"].clone();
    let mut cmd = json!({"do":"restock_supply","entity":fridge,"detail":"water_filter_model","item":supplies[0]["item"]});
    fails(&mut sam, cmd.clone(), "bad_argument");
    cmd["list"] = list.clone();

    // Neither a child nor a shared screen can reuse a parent's selection.
    settle(&mut [&mut sam]);
    let mut nora = w.device("nora");
    let mut screen = w.device("screen");
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}))["invite"].clone();
    ok(
        &mut nora,
        json!({"do":"join","invite":invite,"name":"Nora","device_name":"Nora's iPad"}),
    );
    settle(&mut [&mut sam, &mut nora]);
    let invite = ok(&mut sam, json!({"do":"invite","adult":false}))["invite"].clone();
    ok(
        &mut screen,
        json!({"do":"join","invite":invite,"shared":true,"device_name":"Kitchen screen"}),
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(ok(&mut nora, page.clone())["page"]["supplies"], json!([]));
    fails(&mut nora, cmd.clone(), "childs_device");
    fails(&mut screen, cmd.clone(), "not_on_a_screen");

    let saved = ok(&mut sam, cmd.clone());
    let read = json!({"do":"list","list":list});
    let added = ok(&mut sam, read.clone());
    assert_eq!(added["list"]["to_get"][0]["text"], "Water filter RV-104");
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    ok(
        &mut sam,
        json!({"do":"set_detail","entity":fridge,"key":"has_water_filter","value":false}),
    );
    assert_eq!(ok(&mut sam, page)["page"]["supplies"], json!([]));
    fails(&mut sam, cmd, "out_of_range");
    assert_eq!(ok(&mut sam, read)["list"]["to_get"], json!([]));
}

#[test]
fn provider_custom_details_rename_atomically_and_refuse_duplicate_numbers() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let id = ok(&mut sam,json!({"do":"add_entity","entity":{"name":"Juniper Paws","fields":{"type":"provider","does":"vet"}},
        "with":{"details":{"practitioner_name":"Dr Rivera","free:Entry":"West"}}}))["id"].clone();
    let get = json!({"do":"entity_page","entity":id,"today":"2026-12-17"});
    fails(
        &mut sam,
        json!({"do":"set_free_detail","entity":id,"previous_name":"Entry","name":"member_id","value":"Rivera-test"}),
        "out_of_range",
    );
    let before = ok(&mut sam, get.clone());
    assert_eq!(before["page"]["free"][0]["name"], "Entry");
    let renamed = ok(
        &mut sam,
        json!({"do":"set_free_detail","entity":id,"previous_name":"Entry","name":"Door","value":"East"}),
    );
    assert_eq!(
        ok(&mut sam, get.clone())["page"]["free"],
        json!([{"name":"Door","value":"East","label":"Door"}])
    );
    ok(&mut sam, json!({"do":"undo","entry":renamed["entry"]}));
    assert_eq!(ok(&mut sam, get)["page"]["free"], before["page"]["free"]);
    let dryer=ok(&mut sam,json!({"do":"add_entity","entity":{"name":"Dryer","fields":{"type":"appliance","kind":"dryer"}},"with":{"details":{"dryer_venting":"ventless"}}}))["id"].clone();
    let page = ok(
        &mut sam,
        json!({"do":"entity_page","entity":dryer,"today":"2026-12-17"}),
    );
    let options = page["page"]["service"]["options"].as_array().unwrap();
    assert!(options.iter().any(|c| c["id"] == "condenser_cleaning"));
    assert!(!options.iter().any(|c| c["id"] == "vent"));
}

#[test]
fn household_page_edit_retries_as_one_entry_and_refuses_an_old_form() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let id = ok(&mut sam,json!({"do":"add_entity","entity":{"name":"Fridge","fields":{"type":"appliance","kind":"fridge"}},
        "with":{"details":{"installed_between":"2021/","has_water_filter":true,"free:Breaker":"7"}}}))["id"].clone();
    let get = json!({"do":"entity_page","entity":id,"today":"2026-12-17"});
    let initial = ok(&mut sam, get.clone())["page"].clone();
    // An Add sheet must never replace an existing custom value. An omitted value
    // must not turn a malformed edit into a deletion.
    for custom in [
        json!({"name":"Breaker","value":"9"}),
        json!({"name":"Breaker"}),
    ] {
        let attempt = json!({"do":"edit_entity","entity":id,"edit":{
            "revision":initial["edit_revision"],"change":{"name":"Kitchen fridge"},"custom":custom}});
        let reason = if custom.get("value").is_some() {
            "out_of_range"
        } else {
            "blank"
        };
        fails(&mut sam, attempt, reason);
        assert_eq!(ok(&mut sam, get.clone())["page"], initial);
    }
    let mut command = json!({"do":"edit_entity","entity":id,"edit":{
        "revision":initial["edit_revision"],"change":{"name":"Kitchen fridge","fields":{"type":"appliance","installed":"2022"}},
        "details":{"has_water_filter":false,"water_filter_model":"001-A"},"add_names":["Cold box"],
        "custom":{"previous_name":"Breaker","name":"Panel slot","value":"8"}}});
    let mut bad = command.clone();
    bad["edit"]["details"]["has_water_filter"] = json!("yes");
    fails(&mut sam, bad, "wrong_type");
    assert_eq!(ok(&mut sam, get.clone())["page"], initial);
    command["id"] = json!("one-edit");
    let saved = ok(&mut sam, command.clone());
    assert!(saved["entry"].is_string());
    assert_eq!(ok(&mut sam, command.clone())["entry"], saved["entry"]);
    let page = ok(&mut sam, get.clone())["page"].clone();
    assert_eq!(page["name"], "Kitchen fridge");
    assert_eq!(page["other_names"][0]["name"], "Cold box");
    assert_eq!(page["free"][0]["name"], "Panel slot");
    assert!(page["typed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "has_water_filter" && d["value"] == false));
    assert!(page["typed"]
        .as_array()
        .unwrap()
        .iter()
        .all(|d| d["id"] != "installed_between"));
    command["id"] = json!("old-form");
    fails(&mut sam, command, "record_changed");
    assert_eq!(saved["id"], id);
    for entry in [Json::Null, json!(42), json!("not-an-entry")] {
        fails(&mut sam, json!({"do":"undo","entry":entry}), "bad_argument");
    }
    assert_eq!(ok(&mut sam, get.clone())["page"], page);
    let mut request = json!({"do":"undo","entry":saved["entry"],"id":"undo-page"});
    let undo = ok(&mut sam, request.clone());
    assert_eq!(undo["undoes"], saved["entry"]);
    assert_ne!(undo["entry"], saved["entry"]);
    let replay = ok(&mut sam, request.clone());
    assert_eq!(replay["entry"], undo["entry"]);
    assert_eq!(replay["undoes"], saved["entry"]);
    assert_eq!(replay["repeated"], true);
    request["entry"] = undo["entry"].clone();
    fails(&mut sam, request, "id_reused");
    assert_eq!(ok(&mut sam, get)["page"], initial);
}

#[test]
fn household_note_text_and_privacy_share_one_version_and_undo() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let id = ok(&mut sam,json!({"do":"add_entity","entity":{"name":"Fridge","fields":{"type":"appliance","kind":"fridge"}}}))["id"].clone();
    let get = json!({"do":"notes","entity":id});
    let saved = ok(
        &mut sam,
        json!({"do":"add_note","entity":id,"on":"2026-12-17","text":"Door","private":true}),
    );
    let original = ok(&mut sam, get.clone())["notes"][0].clone();
    assert_eq!(original["private"], true);
    assert!(original["edit_revision"].is_string());
    let edit = json!({"do":"change_note","note":saved["id"],"revision":original["edit_revision"],"text":"Handle","private":false});
    let changed = ok(&mut sam, edit.clone());
    let current = ok(&mut sam, get.clone())["notes"][0].clone();
    assert_eq!(current["private"], false);
    assert_eq!(current["text"], "Handle");
    fails(&mut sam, edit, "record_changed");
    fails(
        &mut sam,
        json!({"do":"remove_note","note":saved["id"],"revision":original["edit_revision"]}),
        "record_changed",
    );
    ok(&mut sam, json!({"do":"undo","entry":changed["entry"]}));
    assert_eq!(ok(&mut sam, get.clone())["notes"][0], original);
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    assert_eq!(ok(&mut sam, get)["notes"], json!([]));
}

#[test]
fn guided_provider_address_and_links_have_one_undo_and_never_replace_an_address() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let mut answer = json!({"do":"answer_question","question":"internet","answer":{"answer":"provider","name":"Fernhill","for_whom":[]},"place":"Main Street"});
    let saved = ok(&mut sam, answer.clone());
    let get = json!({"do":"entity_page","entity":saved["id"],"today":"2026-12-17"});
    let before = ok(&mut sam, get.clone())["page"].clone();
    assert!(before["columns"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "address" && d["value"] == "Main Street"));
    answer["place"] = json!("Other Street");
    fails(&mut sam, answer, "not_for_this_question");
    assert_eq!(ok(&mut sam, get)["page"], before);
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    let found = ok(&mut sam, json!({"do":"find","query":"Fernhill"}));
    assert_eq!(found["found"], json!([]));
}

#[test]
fn guided_review_never_silently_extends_to_another_child() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do":"start","mailbox":w.url,"household":"The Riveras","name":"Sam"}),
    );
    let child = |name: &str| json!({"do":"add_entity","entity":{"name":name,"fields":{"type":"person","role":"child"}}});
    let eli = ok(&mut sam, child("Eli"))["id"].clone();
    let read = json!({"do":"guided_questions","limit":50});
    let cards = ok(&mut sam, read.clone());
    let dentist = cards["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["id"] == "kids_dentist")
        .unwrap();
    let nora = ok(&mut sam, child("Nora"))["id"].clone();
    let mut answer = json!({"do":"answer_question","id":"dentist-eli","question":"kids_dentist","revision":dentist["revision"],"answer":{"answer":"provider","name":"Dr. Lee"}});
    fails(&mut sam, answer.clone(), "record_changed");
    assert_eq!(
        ok(&mut sam, json!({"do":"find","query":"Dr. Lee"}))["found"],
        json!([])
    );
    assert_eq!(dentist["choices"], json!([]));
    assert_eq!(dentist["subjects"], json!([{"id":eli,"name":"Eli"}]));
    assert_eq!(dentist["job"], "dentist");
    let updated = ok(&mut sam, read);
    let both = updated["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["id"] == "kids_dentist")
        .unwrap();
    assert_eq!(
        both["subjects"],
        json!([{"id":eli,"name":"Eli"},{"id":nora,"name":"Nora"}])
    );
    assert_ne!(dentist["revision"], both["revision"]);
    answer["revision"] = both["revision"].clone();
    fails(&mut sam, answer.clone(), "id_reused");
    answer["id"] = json!("dentist-no-selection");
    fails(&mut sam, answer.clone(), "not_for_this_question");
    answer["id"] = json!("dentist-eli-reviewed");
    answer["answer"]["for_whom"] = json!([eli]);
    let first = ok(&mut sam, answer.clone());
    let repeated = ok(&mut sam, answer);
    assert_eq!(repeated["repeated"], true);
    assert_eq!(repeated["entry"], first["entry"]);
    assert_eq!(repeated["id"], first["id"]);
}

#[test]
fn adding_and_linking_keep_their_original_receipts_on_both_devices() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let offered = ok(
        &mut sam,
        json!({"do": "details_for", "type": "appliance", "kind": "fridge"}),
    );
    let filter = offered["details"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == "has_water_filter")
        .unwrap();
    assert_eq!(filter["value_kind"], "yes_no");
    assert!(filter["choices"].is_array());
    fails(
        &mut sam,
        json!({"do": "details_for", "type": "human"}),
        "bad_argument",
    );

    let pet = json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}});
    let before = hash(&mut sam);
    fails(
        &mut sam,
        json!({"do": "add_entity", "entity": pet, "with": {"typo": true}}),
        "unknown_field",
    );
    assert_eq!(hash(&mut sam), before);
    let add = json!({"do": "add_entity", "entity": pet, "with": null, "id": "add-biscuit"});
    let first = ok(&mut sam, add.clone());
    let retried = ok(&mut sam, add.clone());
    assert_eq!(retried["id"], first["id"]);
    assert_eq!(retried["entry"], first["entry"]);
    assert_eq!(retried["repeated"], true);
    let mut changed = add;
    changed["entity"]["name"] = json!("Mango");
    fails(&mut sam, changed, "id_reused");

    let vet = ok(
        &mut sam,
        json!({"do": "add_entity", "entity": {
        "name": "River Clinic", "fields": {"type": "provider", "does": "vet"}}}),
    );
    let link = json!({"do": "add_uses", "provider": vet["id"], "entities": [first["id"], null],
        "job": "vet", "id": "vet-and-household"});
    let linked = ok(&mut sam, link.clone());
    assert_eq!(linked["id"], vet["id"]);
    let again = ok(&mut sam, link.clone());
    assert_eq!(again["entry"], linked["entry"]);
    assert_eq!(again["repeated"], true);
    let page = json!({"do": "entity_page", "entity": vet["id"], "today": "2026-12-17"});
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(
        ok(&mut jo, page.clone())["page"]["looks_after"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    ok(&mut sam, json!({"do": "undo", "entry": linked["entry"]}));
    assert_eq!(ok(&mut sam, link)["entry"], linked["entry"]);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(ok(&mut jo, page)["page"]["looks_after"], json!([]));
}
