//! The address book's commands driven as Swift and Kotlin drive them, three devices keeping in step through
//! the real mailbox's server on 127.0.0.1.

use std::net::TcpListener;
use std::sync::Arc;

use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
use serde_json::{json, Value as Json};

use crate::Session;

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

fn go(s: &mut Session, cmd: Json) -> Json {
    serde_json::from_str(&s.run(&cmd.to_string())).unwrap()
}

#[track_caller]
fn ok(s: &mut Session, cmd: Json) -> Json {
    let r = go(s, cmd.clone());
    assert_eq!(r["ok"], true, "{cmd} gave {r}");
    r
}

#[track_caller]
fn fails(s: &mut Session, cmd: Json, code: &str) -> Json {
    let r = go(s, cmd.clone());
    assert_eq!(r["ok"], false, "{cmd} gave {r}");
    assert_eq!(r["error"], code, "{cmd} gave {r}");
    r
}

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

fn hash(s: &mut Session) -> Json {
    ok(s, json!({"do": "snapshot", "tables": false}))["hash"].clone()
}

fn invite(sam: &mut Session, adult: bool) -> String {
    ok(sam, json!({"do": "invite", "adult": adult}))["invite"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Sam's phone, Nora's iPad (a child's) and the kitchen screen (shared), in step.
fn riveras(w: &World) -> (Session, Session, Session) {
    let mut sam = w.device("sam");
    let mut nora = w.device("nora");
    let mut screen = w.device("screen");
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone"}),
    );
    let to_nora = invite(&mut sam, false);
    ok(
        &mut nora,
        json!({"do": "join", "invite": to_nora, "name": "Nora", "device_name": "Nora's iPad"}),
    );
    let to_screen = invite(&mut sam, false);
    ok(
        &mut screen,
        json!({"do": "join", "invite": to_screen, "device_name": "Kitchen screen", "shared": true}),
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(ok(&mut nora, json!({"do": "status"}))["role"], "child");
    assert_eq!(ok(&mut screen, json!({"do": "status"}))["role"], "shared");
    (sam, nora, screen)
}

const CSV: &str = "Family,Street,Apt,City,State,Zip,Tags\r\n\
The Miller Family,12 Oak St,,Springfield,IL,62704,family\r\n\
Aunt Sarah,\"400 Lake Shore Dr, Unit 9\",,Chicago,IL,60611,family; neighbors\r\n\
,No Label Rd,,Peoria,IL,61602,\r\n";

fn labels(s: &mut Session, cmd: Json) -> Vec<String> {
    ok(s, cmd)["contacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_csv_just_past_its_limit_is_too_long_not_a_bad_command() {
    use homefellow_core::contacts_csv::MAX_CSV_BYTES;
    let w = World::new();
    let (mut sam, _, _) = riveras(&w);
    let mut csv = String::from("label,city\n");
    while csv.len() <= MAX_CSV_BYTES {
        csv.push_str("\"The Okafors\",Evanston\n");
    }
    let cmd = json!({"do": "contacts_preview_csv", "csv": csv});
    let text = cmd.to_string();
    assert!(
        text.len() > MAX_CSV_BYTES,
        "its quotes escaped, past the CSV's own limit"
    );
    assert!(
        text.len() <= crate::MAX_COMMAND_BYTES,
        "and still a command taken"
    );
    let r = fails(&mut sam, cmd, "too_long");
    assert!(r["message"].as_str().unwrap().contains("csv"), "{r}");
}

#[test]
fn the_address_book_through_the_commands() {
    let w = World::new();
    let (mut sam, mut nora, mut screen) = riveras(&w);

    // Add, read, change, tag and track a year's card.
    let added = ok(
        &mut sam,
        json!({"do": "add_contact", "id": "add-okafors", "contact": {"label": "The Okafors", "street1": "77 Elm Ave", "city": "Evanston", "region": "IL", "postal_code": "60201", "tags": ["Neighbors"]}}),
    );
    let okafors = added["contact"].as_str().unwrap().to_owned();
    assert_eq!(added["id"], okafors);
    assert!(added["entry"].is_string());
    let again = ok(
        &mut sam,
        json!({"do": "add_contact", "id": "add-okafors", "contact": {"label": "The Okafors", "street1": "77 Elm Ave", "city": "Evanston", "region": "IL", "postal_code": "60201", "tags": ["Neighbors"]}}),
    );
    assert_eq!(again["repeated"], true);
    assert_eq!(again["contact"], okafors);
    let c = ok(&mut sam, json!({"do": "contact_get", "contact": okafors}))["contact"].clone();
    assert_eq!(c["label"], "The Okafors");
    assert_eq!(c["tags"], json!(["neighbors"]));
    assert_eq!(c["missing_address"], json!([]));
    ok(
        &mut sam,
        json!({"do": "change_contact", "id": "chg-1", "contact": okafors, "change": {"street2": "Apt 2B", "greeting": "Chidi & Ada"}}),
    );
    ok(
        &mut sam,
        json!({"do": "set_contact_tags", "id": "tags-1", "contact": okafors, "tags": ["neighbors", "Holiday Cards"]}),
    );
    ok(
        &mut sam,
        json!({"do": "set_card_year", "id": "year-1", "contact": okafors, "year": "2026", "include": true, "sent_on": "2026-12-04"}),
    );
    ok(
        &mut sam,
        json!({"do": "set_card_year", "id": "year-2", "contact": okafors, "year": "2026", "sent_on": null, "received_on": "2026-12-10"}),
    );
    let c = ok(&mut sam, json!({"do": "contact_get", "contact": okafors}))["contact"].clone();
    assert_eq!(c["street2"], "Apt 2B");
    assert_eq!(c["greeting"], "Chidi & Ada");
    assert_eq!(c["tags"], json!(["holiday_cards", "neighbors"]));
    assert_eq!(
        c["card_years"],
        json!([{"year": "2026", "include": true, "sent_on": null, "received_on": "2026-12-10"}])
    );
    fails(
        &mut sam,
        json!({"do": "set_card_year", "id": "year-3", "contact": okafors, "year": "1850", "include": true}),
        "out_of_range",
    );
    fails(
        &mut sam,
        json!({"do": "set_card_year", "id": "year-4", "contact": okafors, "year": "2026", "include": "yes"}),
        "unreadable",
    );
    fails(
        &mut sam,
        json!({"do": "change_contact", "id": "chg-2", "contact": okafors, "change": {"label": null}}),
        "blank",
    );
    fails(
        &mut sam,
        json!({"do": "change_contact", "id": "chg-3", "contact": okafors, "change": {"nickname": "x"}}),
        "unknown_field",
    );
    fails(
        &mut sam,
        json!({"do": "set_contact_tags", "contact": okafors}),
        "bad_argument",
    );
    fails(&mut sam, json!({"do": "add_contact"}), "bad_argument");
    fails(
        &mut sam,
        json!({"do": "contact_get", "contact": "0123456789abcdef0123456789abcdef"}),
        "not_there",
    );
    fails(
        &mut sam,
        json!({"do": "contacts_list", "colour": "teal"}),
        "unknown_field",
    );

    // Preview, import, import again: the second records nothing.
    let preview = ok(
        &mut sam,
        json!({"do": "contacts_preview_csv", "csv": CSV, "default_tag": "holiday_cards"}),
    )["preview"]
        .clone();
    assert_eq!(preview["has_label"], true);
    assert_eq!(
        preview["counts"],
        json!({"new": 2, "update": 0, "unchanged": 0, "previously_removed": 0, "invalid": 1, "missing_address": 0})
    );
    assert_eq!(
        preview["rows"][1]["fields"]["street1"],
        "400 Lake Shore Dr, Unit 9"
    );
    assert_eq!(preview["rows"][2]["problems"], json!(["no_label"]));
    assert_eq!(
        preview["columns"][2],
        json!({"column": 2, "header": "Apt", "field": "street2"})
    );
    let imported = ok(
        &mut sam,
        json!({"do": "contacts_import_csv", "id": "import-1", "csv": CSV, "default_tag": "holiday_cards", "year": "2026"}),
    );
    assert_eq!(
        (imported["added"].as_u64(), imported["invalid"].as_u64()),
        (Some(2), Some(1))
    );
    assert_eq!(imported["entries"].as_array().unwrap().len(), 1);
    let repeated = ok(
        &mut sam,
        json!({"do": "contacts_import_csv", "id": "import-1", "csv": CSV, "default_tag": "holiday_cards", "year": "2026"}),
    );
    assert_eq!(repeated["repeated"], true);
    let again = ok(
        &mut sam,
        json!({"do": "contacts_import_csv", "id": "import-2", "csv": CSV, "mapping_override": {"street2": null}, "default_tag": "holiday_cards", "year": "2026"}),
    );
    assert_eq!(again["entries"], json!([]));
    assert_eq!(again["unchanged"], 2);
    assert_eq!(
        labels(&mut sam, json!({"do": "contacts_list", "year": "2026"})),
        ["Aunt Sarah", "The Miller Family", "The Okafors"]
    );
    assert_eq!(
        labels(
            &mut sam,
            json!({"do": "contacts_list", "tag": "neighbors", "query": "chicago"})
        ),
        ["Aunt Sarah"]
    );

    // Export for a printer.
    let shutterfly = ok(
        &mut sam,
        json!({"do": "contacts_export_csv", "format": "shutterfly", "tag": "holiday_cards", "only_complete": true}),
    );
    assert_eq!(shutterfly["rows"], 3);
    assert_eq!(
        shutterfly["csv"],
        "Name,Address Line 1,Address Line 2,City,State,Zip Code,Country\r\n\
             Aunt Sarah,\"400 Lake Shore Dr, Unit 9\",,Chicago,IL,60611,\r\n\
             The Miller Family,12 Oak St,,Springfield,IL,62704,\r\n\
             The Okafors,77 Elm Ave,Apt 2B,Evanston,IL,60201,\r\n"
    );
    fails(
        &mut sam,
        json!({"do": "contacts_export_csv", "format": "vistaprint"}),
        "unreadable",
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);

    // Nora's iPad reads and exports, and changes nothing.
    assert_eq!(labels(&mut nora, json!({"do": "contacts_list"})).len(), 3);
    ok(&mut nora, json!({"do": "contact_get", "contact": okafors}));
    assert_eq!(
        ok(
            &mut nora,
            json!({"do": "contacts_export_csv", "format": "avery"})
        )["rows"],
        3
    );
    fails(
        &mut nora,
        json!({"do": "add_contact", "id": "n-1", "contact": {"label": "The Nora Fan Club"}}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "change_contact", "id": "n-2", "contact": okafors, "change": {"city": "Peoria"}}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "remove_contact", "id": "n-3", "contact": okafors}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "set_contact_tags", "id": "n-4", "contact": okafors, "tags": []}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "set_card_year", "id": "n-5", "contact": okafors, "year": "2026", "include": false}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "contacts_preview_csv", "csv": CSV}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "contacts_import_csv", "id": "n-6", "csv": CSV}),
        "childs_device",
    );

    // The kitchen screen neither reads nor changes it.
    for cmd in [
        json!({"do": "contacts_list"}),
        json!({"do": "contact_get", "contact": okafors}),
        json!({"do": "contacts_preview_csv", "csv": CSV}),
        json!({"do": "contacts_export_csv"}),
        json!({"do": "add_contact", "id": "s-1", "contact": {"label": "The Screen Family"}}),
        json!({"do": "remove_contact", "id": "s-2", "contact": okafors}),
        json!({"do": "set_contact_tags", "id": "s-3", "contact": okafors, "tags": []}),
        json!({"do": "set_card_year", "id": "s-4", "contact": okafors, "year": "2026"}),
        json!({"do": "contacts_import_csv", "id": "s-5", "csv": CSV}),
    ] {
        fails(&mut screen, cmd, "not_on_a_screen");
    }

    // Removed on Sam's phone; seen as removed on the next preview.
    ok(
        &mut sam,
        json!({"do": "remove_contact", "id": "rm-1", "contact": okafors}),
    );
    assert_eq!(
        labels(&mut sam, json!({"do": "contacts_list"})),
        ["Aunt Sarah", "The Miller Family"]
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(hash(&mut sam), hash(&mut nora));
    assert_eq!(hash(&mut sam), hash(&mut screen));
    fails(
        &mut nora,
        json!({"do": "contact_get", "contact": okafors}),
        "not_there",
    );
}

#[test]
fn an_address_and_its_tags_have_one_review_receipt_and_undo() {
    let w = World::new();
    let (mut sam, mut nora, mut screen) = riveras(&w);
    let before = json!({"label":"The Okafors", "city":"Evanston", "tags":["family", "neighbors"]});
    let id = ok(&mut sam, json!({"do":"add_contact", "contact":before}))["contact"].clone();
    let get = json!({"do":"contact_get", "contact":id});
    let original = ok(&mut sam, get.clone());
    let edit = json!({"do":"change_contact", "contact":id, "id":"address-edit",
        "change":{"city":"Springfield",
            "review":{"id":id, "before":before, "tags":["neighbors","Book Club","book__club"]}}});
    let mut invalid = edit.clone();
    invalid["id"] = json!("address-invalid");
    invalid["change"]["review"]["tags"] = json!(["___"]);
    fails(&mut sam, invalid, "blank");
    assert_eq!(ok(&mut sam, get.clone()), original);
    let mut missing = edit.clone();
    missing["id"] = json!("address-missing");
    missing["change"]["review"] = Json::Null;
    fails(&mut sam, missing, "unreadable");
    let mut extra = edit.clone();
    extra["id"] = json!("address-extra");
    extra["change"]["review"]["before"]["nickname"] = json!("wrong");
    fails(&mut sam, extra, "unknown_field");

    let saved = ok(&mut sam, edit.clone());
    assert!(saved["entry"].is_string());
    let current = ok(&mut sam, get.clone());
    assert_eq!(current["contact"]["city"], "Springfield");
    assert_eq!(
        current["contact"]["tags"],
        json!(["book_club", "neighbors"])
    );
    let mut conflict = edit.clone();
    conflict["id"] = json!("another-edit");
    conflict["change"]["city"] = Json::Null;
    conflict["change"]["review"]["tags"] = json!([]);
    fails(&mut sam, conflict.clone(), "record_changed");
    assert_eq!(ok(&mut sam, get.clone()), current);
    conflict["id"] = edit["id"].clone();
    fails(&mut sam, conflict, "id_reused");
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    fails(&mut nora, edit.clone(), "childs_device");
    fails(&mut screen, edit.clone(), "not_on_a_screen");
    ok(&mut sam, json!({"do":"undo","entry":saved["entry"]}));
    let again = ok(&mut sam, edit);
    assert_eq!(again["repeated"], true);
    assert_eq!(again["entry"], saved["entry"]);
    assert_eq!(ok(&mut sam, get), original);
}

#[test]
fn a_reviewed_csv_import_refuses_a_new_match_and_retries_only_its_original_delivery() {
    let w = World::new();
    let (mut sam, _, _) = riveras(&w);
    let csv = "Family,Street,Zip\nThe Okafors,77 Elm Ave,60201\nThe Millers,5 Oak St,62704\n";
    let preview = json!({"do":"contacts_preview_csv","csv":csv});
    let first = ok(&mut sam, preview.clone())["preview"].clone();
    assert_eq!(first["counts"]["new"], 2);
    assert!(first["revision"].is_string());
    let request = |id: &str, revision: &Json| json!({"do":"contacts_import_csv","id":id,"csv":csv,"revision":revision});
    let current = ok(&mut sam, json!({"do":"add_contact","contact":{"label":"The Okafors","postal_code":"60201","street1":"12 Oak St"}}))["id"].clone();
    fails(&mut sam, request("no-preview", &Json::Null), "unreadable");
    fails(
        &mut sam,
        request("wrong-preview", &first["revision"]),
        "record_changed",
    );
    let after = ok(&mut sam, json!({"do":"contacts_list"}))["contacts"].clone();
    assert_eq!(after.as_array().unwrap().len(), 1);
    assert_eq!(after[0]["street1"], "12 Oak St");
    let next = ok(&mut sam, preview)["preview"].clone();
    assert_eq!(next["rows"][0]["id"], current);
    assert_ne!(first["revision"], next["revision"]);
    let delivery = request("reviewed-import", &next["revision"]);
    let saved = ok(&mut sam, delivery.clone());
    assert_eq!(saved["added"], 1);
    assert_eq!(saved["updated"], 1);
    let correction =
        json!({"do":"change_contact","contact":current,"change":{"street1":"8 Hill St"}});
    ok(&mut sam, correction);
    let again = ok(&mut sam, delivery);
    assert_eq!(again["repeated"], true);
    assert_eq!(again["entries"], saved["entries"]);
    assert_eq!(
        ok(&mut sam, json!({"do":"contact_get","contact":current}))["contact"]["street1"],
        "8 Hill St"
    );
}
