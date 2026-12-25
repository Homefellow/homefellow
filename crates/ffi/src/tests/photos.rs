//! The photo picks' commands driven as Swift and Kotlin drive them, three devices keeping in step through the
//! real mailbox's server on 127.0.0.1.

use std::net::TcpListener;
use std::sync::Arc;

use homefellow_core::photos::{file_ref_key, PHOTO_PICK_MAX_BYTES};
use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
use homefellow_protocol::RowId;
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

    /// A photo's proof written where an app would write it, and its path.
    fn proof(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_string_lossy().into_owned()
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
        json!({"do": "join", "invite": to_nora, "name": "Nora", "device_name": "Nora's iPad", "device_type": "tablet"}),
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

fn photo(n: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(29).wrapping_add(n))
        .collect()
}

fn titles(s: &mut Session) -> Vec<String> {
    ok(s, json!({"do": "photo_collections"}))["collections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["title"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn photo_picks_through_the_commands() {
    let w = World::new();
    let (mut sam, mut nora, mut screen) = riveras(&w);

    // Sam makes the year's card picks and the kitchen frame.
    let made = ok(
        &mut sam,
        json!({"do": "add_photo_collection", "id": "pc-1", "collection": {"title": "2026 holiday card picks", "kind": "holiday_card", "year": "2026"}}),
    );
    let card = made["collection"].as_str().unwrap().to_owned();
    assert_eq!(made["id"], card);
    let again = ok(
        &mut sam,
        json!({"do": "add_photo_collection", "id": "pc-1", "collection": {"title": "2026 holiday card picks", "kind": "holiday_card", "year": "2026"}}),
    );
    assert_eq!(
        (again["repeated"].clone(), again["collection"].clone()),
        (json!(true), json!(card))
    );
    let frame = ok(
        &mut sam,
        json!({"do": "add_photo_collection", "id": "pc-2", "collection": {"title": "Kitchen frame", "kind": "frame"}}),
    )["collection"]
        .as_str()
        .unwrap()
        .to_owned();
    fails(
        &mut sam,
        json!({"do": "add_photo_collection", "id": "pc-3", "collection": {"title": "Old", "year": "1850"}}),
        "out_of_range",
    );
    fails(
        &mut sam,
        json!({"do": "add_photo_collection", "id": "pc-4", "collection": {"title": "Odd", "kind": "scrapbook"}}),
        "unknown_word",
    );
    fails(
        &mut sam,
        json!({"do": "add_photo_collection", "id": "pc-5", "collection": {"title": "  "}}),
        "blank",
    );
    ok(
        &mut sam,
        json!({"do": "change_photo_collection", "id": "pc-6", "collection": card, "change": {"note": "Pick by Dec 1"}}),
    );
    fails(
        &mut sam,
        json!({"do": "change_photo_collection", "id": "pc-7", "collection": card, "change": {"title": null}}),
        "blank",
    );

    // A proof by its path, then the same photo again: one pick.
    let beach = photo(1, 200_000);
    let path = w.proof("beach.jpg", &beach);
    let picked = ok(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-1", "collection": card, "path": path, "caption": "At the lake", "taken_on": "2026-07"}),
    );
    let beach_pick = picked["pick"].as_str().unwrap().to_owned();
    assert!(picked["entry"].is_string());
    let twice = ok(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-2", "collection": card, "path": path}),
    );
    assert_eq!(
        (twice["pick"].clone(), twice["entry"].clone()),
        (json!(beach_pick), Json::Null)
    );
    // A photo kept elsewhere, with no proof.
    let elsewhere = ok(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-3", "collection": card, "ref_key": "immich:3f2a-91", "caption": "Pumpkin patch"}),
    )["pick"]
        .as_str()
        .unwrap()
        .to_owned();
    // Too large a proof, a bad reference, nothing at all.
    let big = w.proof("big.jpg", &photo(2, PHOTO_PICK_MAX_BYTES + 1));
    fails(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-4", "collection": card, "path": big}),
        "too_long",
    );
    fails(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-5", "collection": card, "ref_key": "immich"}),
        "unreadable",
    );
    fails(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-6", "collection": card}),
        "blank",
    );
    fails(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-7", "collection": card, "ref_key": "immich:x", "album": "y"}),
        "unknown_field",
    );

    // Liking: on, the other way, and said outright.
    let liked = ok(
        &mut sam,
        json!({"do": "toggle_photo_vote", "id": "v-1", "pick": beach_pick}),
    );
    assert_eq!(liked["voted"], true);
    let same = ok(
        &mut sam,
        json!({"do": "toggle_photo_vote", "id": "v-2", "pick": beach_pick, "on": true}),
    );
    assert_eq!(
        (same["voted"].clone(), same["entry"].clone()),
        (json!(true), Json::Null)
    );
    fails(
        &mut sam,
        json!({"do": "toggle_photo_vote", "id": "v-3", "pick": beach_pick, "on": "yes"}),
        "bad_argument",
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);

    // Nora's iPad picks and likes, as Nora, and changes nothing else.
    let ducks = w.proof("ducks.jpg", &photo(3, 50_000));
    let noras = ok(
        &mut nora,
        json!({"do": "add_photo_pick", "id": "n-1", "collection": card, "path": ducks}),
    )["pick"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        ok(
            &mut nora,
            json!({"do": "toggle_photo_vote", "id": "n-2", "pick": beach_pick})
        )["voted"],
        true
    );
    fails(
        &mut nora,
        json!({"do": "add_photo_collection", "id": "n-3", "collection": {"title": "Nora's"}}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "change_photo_collection", "id": "n-4", "collection": card, "change": {"title": "Mine"}}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "remove_photo_pick", "id": "n-5", "pick": elsewhere}),
        "childs_device",
    );
    fails(
        &mut nora,
        json!({"do": "remove_photo_collection", "id": "n-6", "collection": card}),
        "childs_device",
    );
    settle(&mut [&mut sam, &mut nora, &mut screen]);

    let page = ok(
        &mut sam,
        json!({"do": "photo_collection", "collection": card}),
    );
    assert_eq!(page["collection"]["title"], "2026 holiday card picks");
    assert_eq!(page["collection"]["kind"], "holiday_card");
    assert_eq!(page["collection"]["note"], "Pick by Dec 1");
    assert_eq!(page["collection"]["pick_count"], 3);
    assert_eq!(page["collection"]["vote_count"], 2);
    let picks = page["picks"].as_array().unwrap();
    assert_eq!(picks[0]["id"], beach_pick, "the most liked first");
    assert_eq!(picks[0]["votes"], 2);
    assert_eq!(picks[0]["caption"], "At the lake");
    assert_eq!(picks[0]["taken_on"], "2026-07");
    assert_eq!(picks[0]["source"], "file");
    assert_eq!(
        picks[0]["ref_key"],
        file_ref_key(&RowId::file(&beach)).as_str()
    );
    assert_eq!(page["collection"]["cover"], picks[0]["file"]);
    assert!(picks.iter().any(|p| p["id"] == noras));
    let ext = picks.iter().find(|p| p["id"] == elsewhere).unwrap();
    assert_eq!(
        (ext["source"].clone(), ext["file"].clone()),
        (json!("immich"), Json::Null)
    );

    // A personal tablet uses the same photo projection until it leaves the layout.
    let ipad = ok(&mut nora, json!({"do": "status"}))["device"].clone();
    for enabled in [true, false] {
        ok(
            &mut sam,
            json!({"do": "set_device_settings", "device": ipad, "change": {"family_screen": enabled}}),
        );
        settle(&mut [&mut sam, &mut nora, &mut screen]);
        if enabled {
            assert_eq!(titles(&mut nora), ["Kitchen frame"]);
            fails(
                &mut nora,
                json!({"do": "photo_collection", "collection": card}),
                "not_on_a_screen",
            );
        } else {
            assert_eq!(titles(&mut nora).len(), 2);
            ok(
                &mut nora,
                json!({"do": "photo_collection", "collection": card}),
            );
        }
    }

    // The kitchen screen sees its frame only, and changes nothing.
    assert_eq!(titles(&mut screen), ["Kitchen frame"]);
    ok(
        &mut screen,
        json!({"do": "photo_collection", "collection": frame}),
    );
    fails(
        &mut screen,
        json!({"do": "photo_collection", "collection": card}),
        "not_on_a_screen",
    );
    for cmd in [
        json!({"do": "add_photo_collection", "id": "s-1", "collection": {"title": "Screen"}}),
        json!({"do": "add_photo_pick", "id": "s-2", "collection": frame, "ref_key": "immich:9"}),
        json!({"do": "toggle_photo_vote", "id": "s-3", "pick": beach_pick}),
        json!({"do": "remove_photo_pick", "id": "s-4", "pick": beach_pick}),
    ] {
        fails(&mut screen, cmd, "not_on_a_screen");
    }

    // A file ID from a personal page is not a frame pick. The screen
    // may use it only while someone actually includes it in a frame.
    let proof = RowId::file(&beach).to_text();
    let read = json!({"do":"file_path","file":proof,"id":"frame-file"});
    fails(&mut screen, read.clone(), "not_on_a_screen");
    fails(
        &mut screen,
        json!({"do":"fetch_file","file":proof}),
        "not_on_a_screen",
    );
    let to_frame = ok(
        &mut sam,
        json!({"do":"add_photo_pick","collection":frame,"file":proof}),
    );
    settle(&mut [&mut sam, &mut screen]);
    ok(&mut screen, read.clone());
    ok(
        &mut sam,
        json!({"do":"remove_photo_pick","pick":to_frame["pick"]}),
    );
    settle(&mut [&mut sam, &mut screen]);
    fails(&mut screen, read, "not_on_a_screen");

    // Taking the beach photo out of its only collection lets go of its proof too; picking it again from its
    // proof brings the same pick back, and the file.
    ok(
        &mut sam,
        json!({"do": "remove_photo_pick", "id": "rm-1", "pick": beach_pick}),
    );
    let late = ok(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-2", "collection": card, "path": path}),
    );
    assert_eq!(late["repeated"], true);
    assert_eq!(late["pick"], beach_pick);
    assert!(late["entry"].is_null());
    let file = RowId::file(&beach).to_text();
    assert_eq!(
        ok(
            &mut sam,
            json!({"do": "photo_collection", "collection": card})
        )["collection"]["pick_count"],
        2
    );
    fails(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-8", "collection": card, "file": file}),
        "not_there",
    );
    let again = w.proof("beach-again.jpg", &beach);
    let back = ok(
        &mut sam,
        json!({"do": "add_photo_pick", "id": "pk-9", "collection": card, "path": again}),
    );
    assert_eq!(back["pick"], beach_pick);
    assert!(ok(&mut sam, json!({"do": "file_path", "file": file}))["path"].is_string());
    fails(
        &mut sam,
        json!({"do": "photo_collection", "collection": "0123456789abcdef0123456789abcdef"}),
        "not_there",
    );
    assert_eq!(
        titles(&mut sam),
        ["2026 holiday card picks", "Kitchen frame"]
    );
    ok(
        &mut sam,
        json!({"do": "remove_photo_collection", "id": "rm-2", "collection": frame}),
    );
    assert_eq!(titles(&mut sam), ["2026 holiday card picks"]);
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(hash(&mut sam), hash(&mut nora));
    assert_eq!(hash(&mut sam), hash(&mut screen));
    assert!(titles(&mut screen).is_empty());
}

#[test]
fn photo_destinations_and_removal_are_bound_to_the_collection_the_family_saw() {
    let w = World::new();
    let (mut sam, mut nora, mut screen) = riveras(&w);
    let id = ok(
        &mut sam,
        json!({"do":"add_photo_collection","id":"lake-trip","collection":{"title":"Lake trip"}}),
    )["collection"]
        .clone();
    let get = json!({"do":"photo_collection", "collection":id});
    let first = ok(&mut sam, get.clone())["collection"].clone();
    fails(
        &mut sam,
        json!({"do":"remove_photo_collection","id":"wrong-sheet","collection":id,"revision":"0".repeat(64)}),
        "record_changed",
    );
    assert!(first["revision"].is_string());
    assert!(first["destination"].is_string());
    let opening = json!({"id":id,"before":{"title":"Lake trip","kind":"collection"},"revision":first["revision"]});
    let frame = json!({"do":"change_photo_collection","collection":id,"change":{"kind":"frame","review":opening}});
    let mut broken = frame.clone();
    broken["change"]["review"] = Json::Null;
    broken["id"] = json!("no-review");
    fails(&mut sam, broken, "unreadable");
    assert_eq!(ok(&mut sam, get.clone())["collection"], first);
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    let pick = json!({"do":"add_photo_pick","id":"porch","collection":id,"destination":first["destination"],"ref_key":"immich:porch"});
    let made = ok(&mut nora, pick.clone());
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    let page = ok(&mut sam, get.clone());
    let second = &page["collection"];
    assert_eq!(second["destination"], first["destination"]);
    assert_ne!(second["revision"], first["revision"]);
    let mut stale = frame.clone();
    stale["id"] = json!("old-frame");
    fails(&mut sam, stale, "record_changed");
    fails(
        &mut sam,
        json!({"do":"remove_photo_collection","id":"old-remove","collection":id,"revision":first["revision"]}),
        "record_changed",
    );
    assert_eq!(ok(&mut sam, get.clone()), page);
    fails(&mut screen, get.clone(), "not_on_a_screen");
    let mut approved = frame;
    approved["id"] = json!("agreed-frame");
    approved["change"]["review"]["revision"] = second["revision"].clone();
    ok(&mut sam, approved);
    settle(&mut [&mut sam, &mut nora, &mut screen]);
    assert_eq!(ok(&mut screen, get.clone())["picks"][0]["id"], made["pick"]);
    let retry = ok(&mut nora, pick);
    assert_eq!(retry["repeated"], true);
    assert_eq!(retry["entry"], made["entry"]);
    fails(
        &mut nora,
        json!({"do":"add_photo_pick","id":"boat","collection":id,"destination":first["destination"],"ref_key":"immich:boat"}),
        "record_changed",
    );
    let current = ok(&mut nora, get.clone());
    assert_ne!(current["collection"]["destination"], first["destination"]);
    assert_eq!(current["picks"].as_array().unwrap().len(), 1);
    fails(
        &mut nora,
        json!({"do":"remove_photo_collection","id":"child-remove","collection":id,"revision":current["collection"]["revision"]}),
        "childs_device",
    );
    let remove = json!({"do":"remove_photo_collection","id":"approved-remove","collection":id,"revision":current["collection"]["revision"]});
    let deleted = ok(&mut sam, remove.clone());
    assert_eq!(ok(&mut sam, remove)["entry"], deleted["entry"]);
    fails(&mut sam, get, "not_there");
}
