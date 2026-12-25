//! The app's commands, driven as Swift drives them, against the real mailbox's server on 127.0.0.1: the
//! home, to-dos, what is due, the agenda, notifications, calendars, files, guided questions, lookups and
//! membership, each refusal's code, a repeated command id, bad input, the Keychain path (a phone restored from
//! a backup needs an invite) and an https:// mailbox through the phone's transport.

mod common;
#[path = "common/transport.rs"]
mod transport;

use std::net::TcpListener;
use std::sync::Arc;

use common::{fails, go, ok, settle, World};
use homefellow_core::MemoryKeyStore;
use homefellow_ffi::{Code, Header, Response, Session, Transport, TransportError};
use serde_json::{json, Value as Json};

fn hash(s: &mut Session) -> String {
    ok(s, json!({"do": "snapshot", "tables": false}))["hash"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Sam starts in Chicago with Sunday weeks; Jo joins. Both settled.
fn riveras(w: &World, sam: &mut Session, jo: &mut Session) {
    let r = ok(
        sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "device_name": "Sam's iPhone",
               "time_zone": "America/Chicago", "week_starts": "sunday"}),
    );
    assert_eq!(r["state"], "member");
    let invite = ok(sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        jo,
        json!({"do": "join", "invite": invite, "name": "Jo", "device_name": "Jo's iPhone"}),
    );
    settle(&mut [sam, jo]);
}

fn id(r: &Json) -> String {
    r["id"].as_str().unwrap().to_owned()
}

fn add(s: &mut Session, entity: Json) -> String {
    id(&ok(s, json!({"do": "add_entity", "entity": entity})))
}

#[test]
fn only_the_author_can_undo_a_removed_note_from_another_device() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let item = add(
        &mut sam,
        json!({"name":"Coffee maker","fields":{"type":"appliance","installed":"2024"}}),
    );
    let note = ok(
        &mut sam,
        json!({"do":"add_note","entity":item,"on":"2024-08-30","text":"Check filter"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let read = json!({"do":"notes","entity":item});
    let seen = ok(&mut jo, read.clone());
    assert_eq!(seen["notes"][0]["text"], "Check filter");
    let remove = json!({"do":"remove_note","note":note["id"],"id":"remove-note"});
    let receipt = ok(&mut sam, remove.clone());
    let repeat = ok(&mut sam, remove);
    assert_eq!(receipt["entry"], repeat["entry"]);
    assert_eq!(repeat["repeated"], true);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(ok(&mut jo, read.clone())["notes"], json!([]));
    // An Undo records its target even if the entry arrives later.
    // Jo's different author cannot reverse Sam's change.
    let reverse = json!({"do":"undo","entry":receipt["entry"]});
    assert_eq!(ok(&mut jo, reverse.clone())["undoes"], receipt["entry"]);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(ok(&mut sam, read.clone())["notes"], json!([]));
    let mut tablet = w.device("tablet");
    let person = ok(&mut sam, json!({"do":"status"}))["person"].clone();
    let invite = ok(&mut sam, json!({"do":"invite","adult":true}))["invite"].clone();
    ok(
        &mut tablet,
        json!({"do":"join","invite":invite,"person":person}),
    );
    settle(&mut [&mut sam, &mut jo, &mut tablet]);
    let reversed = ok(&mut tablet, reverse);
    assert_eq!(reversed["undoes"], receipt["entry"]);
    settle(&mut [&mut sam, &mut jo, &mut tablet]);
    for copy in [&mut sam, &mut jo, &mut tablet] {
        assert_eq!(ok(copy, read.clone())["notes"][0]["text"], "Check filter");
    }
    let remove = json!({"do":"delete_entity","entity":item,"id":"remove-item"});
    let receipt = ok(&mut sam, remove.clone());
    assert_eq!(ok(&mut sam, remove)["entry"], receipt["entry"]);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(hash(&mut sam), hash(&mut jo));
}

#[test]
fn departure_refuses_the_deletion_reason_and_explicit_deletion_replays_after_interruption() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let pet = add(
        &mut sam,
        json!({"name":"Biscuit","fields":{"type":"animal","kind":"dog"}}),
    );
    ok(
        &mut sam,
        json!({"do":"add_note","entity":pet,"on":"2026-11-03","text":"Groomed"}),
    );
    let before = hash(&mut sam);
    let read = json!({"do":"notes","entity":pet});
    let notes = ok(&mut sam, read.clone());
    for why in ["added_by_mistake", " added_by_mistake "] {
        fails(
            &mut sam,
            json!({"do":"mark_gone","entity":pet,"why":why}),
            "out_of_range",
        );
    }
    assert_eq!(hash(&mut sam), before);
    assert_eq!(ok(&mut sam, read.clone()), notes);
    let delete = json!({"do":"delete_entity","entity":pet,"id":"delete-pet"});
    let receipt = ok(&mut sam, delete.clone());
    let journal = rusqlite::Connection::open(w.folder("sam").join("commands.sqlite")).unwrap();
    assert_eq!(
        journal
            .execute("UPDATE command SET reply=NULL WHERE id='delete-pet'", [])
            .unwrap(),
        1
    );
    fails(
        &mut sam,
        json!({"do":"mark_gone","entity":pet,"id":"delete-pet"}),
        "id_reused",
    );
    let replay = ok(&mut sam, delete);
    assert_eq!(replay["entry"], receipt["entry"]);
    assert_eq!(replay["repeated"], true);
    ok(&mut sam, json!({"do":"undo","entry":receipt["entry"]}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(ok(&mut jo, read), notes);
}

#[test]
fn every_code_is_its_own() {
    let mut seen = std::collections::BTreeSet::new();
    for c in Code::ALL {
        assert!(seen.insert(c.as_str()), "{} twice", c.as_str());
    }
}

#[test]
fn the_home_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);

    let h = ok(&mut sam, json!({"do": "household"}))["household"].clone();
    assert_eq!(
        (
            h["name"].clone(),
            h["time_zone"].clone(),
            h["week_starts"].clone()
        ),
        (
            json!("The Riveras"),
            json!("America/Chicago"),
            json!("sunday")
        )
    );
    ok(
        &mut sam,
        json!({"do": "set_household", "change": {"address": "12 Elm Street"}}),
    );
    fails(
        &mut sam,
        json!({"do": "set_household", "change": {"week_starts": "tuesday"}}),
        "unknown_word",
    );
    fails(
        &mut sam,
        json!({"do": "set_household", "change": {"name": "  "}}),
        "blank",
    );

    let eli = add(
        &mut sam,
        json!({"name": "Eli", "fields": {"type": "person", "role": "child", "birthday": "2018-05-09"}}),
    );
    let biscuit = add(
        &mut sam,
        json!({"name": "Biscuit", "picture": "animal-03", "fields": {"type": "animal", "kind": "dog", "breed": "beagle"}}),
    );
    let honda = add(
        &mut sam,
        json!({"name": "The Honda", "fields": {"type": "vehicle", "kind": "car", "year": 2019}}),
    );
    let paws = add(
        &mut sam,
        json!({"name": "Paws & Claws", "fields": {"type": "provider", "does": "vet"}}),
    );
    fails(
        &mut sam,
        json!({"do": "add_entity", "entity": {"name": "", "fields": {"type": "animal"}}}),
        "blank",
    );
    fails(
        &mut sam,
        json!({"do": "add_entity", "entity": {"name": "Smaug", "fields": {"type": "animal", "kind": "dragon"}}}),
        "unknown_word",
    );
    fails(
        &mut sam,
        json!({"do": "add_entity", "entity": {"name": "x".repeat(2000), "fields": {"type": "animal"}}}),
        "too_long",
    );
    fails(
        &mut sam,
        json!({"do": "add_entity", "entity": {"name": "Rex", "fields": {"type": "animal", "wings": 2}}}),
        "unknown_field",
    );
    fails(
        &mut sam,
        json!({"do": "set_household", "change": {"colour": "red"}}),
        "unknown_field",
    );

    ok(
        &mut sam,
        json!({"do": "change_entity", "entity": biscuit, "change": {"fields": {"type": "animal", "born": "2022-06"}}}),
    );
    fails(
        &mut sam,
        json!({"do": "change_entity", "entity": biscuit, "change": {"fields": {"type": "vehicle", "make": "Honda"}}}),
        "fields_for_another_type",
    );
    fails(
        &mut sam,
        json!({"do": "change_entity", "entity": homefellow_protocol::RowId::random().to_text(), "change": {"name": "x"}}),
        "not_there",
    );

    ok(
        &mut sam,
        json!({"do": "set_detail", "entity": biscuit, "key": "microchip", "value": "985112003456789"}),
    );
    fails(
        &mut sam,
        json!({"do": "set_detail", "entity": biscuit, "key": "nonsense", "value": "1"}),
        "unknown_detail",
    );
    fails(
        &mut sam,
        json!({"do": "set_detail", "entity": biscuit, "key": "filter_size", "value": "16x25"}),
        "details_wrong_kind",
    );
    ok(
        &mut sam,
        json!({"do": "set_free_detail", "entity": biscuit, "name": "Favourite toy", "value": "the green ball"}),
    );
    ok(
        &mut sam,
        json!({"do": "set_free_detail", "entity": biscuit, "name": "Bed", "value": "by the stove"}),
    );
    ok(
        &mut sam,
        json!({"do": "remove_detail", "entity": biscuit, "key": "free:Bed"}),
    );

    let other = id(&ok(
        &mut sam,
        json!({"do": "add_other_name", "entity": biscuit, "name": "the dog"}),
    ));
    assert_eq!(
        ok(&mut sam, json!({"do": "other_names", "entity": biscuit}))["names"][0]["name"],
        "the dog"
    );
    let vet = id(&ok(
        &mut sam,
        json!({"do": "add_use", "entity": biscuit, "provider": paws, "job": "vet"}),
    ));
    ok(
        &mut sam,
        json!({"do": "add_use", "entity": biscuit, "provider": paws, "job": "groomer"}),
    );
    fails(
        &mut sam,
        json!({"do": "add_use", "entity": eli, "provider": biscuit, "job": "vet"}),
        "not_a",
    );
    let isp = add(
        &mut sam,
        json!({"name": "Fiberly", "fields": {"type": "provider", "does": "internet"}}),
    );
    let internet = id(&ok(
        &mut sam,
        json!({"do": "add_use", "provider": isp, "job": "internet"}),
    ));
    ok(&mut sam, json!({"do": "remove_use", "row": internet}));
    settle(&mut [&mut sam, &mut jo]);

    let note = id(&ok(
        &mut jo,
        json!({"do": "add_note", "entity": biscuit, "on": "2026-10-03", "text": "Groomed. Asked for a shorter cut next time."}),
    ));
    ok(
        &mut jo,
        json!({"do": "change_note", "note": note, "text": "Groomed. Shorter cut next time."}),
    );
    fails(
        &mut jo,
        json!({"do": "add_note", "entity": biscuit, "on": "October 3", "text": "x"}),
        "bad_argument",
    );
    settle(&mut [&mut sam, &mut jo]);
    let notes = ok(&mut sam, json!({"do": "notes", "entity": biscuit}))["notes"].clone();
    assert_eq!(notes[0]["text"], "Groomed. Shorter cut next time.");

    let page = ok(
        &mut sam,
        json!({"do": "entity_page", "entity": biscuit, "today": "2026-11-24"}),
    )["page"]
        .clone();
    assert_eq!(page["name"], "Biscuit");
    assert_eq!(page["providers"].as_array().unwrap().len(), 2);
    assert_eq!(page["free"][0]["name"], "Favourite toy");
    assert!(page["typed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "microchip"));
    fails(
        &mut sam,
        json!({"do": "entity_page", "entity": homefellow_protocol::RowId::random().to_text(), "today": "2026-11-24"}),
        "row_not_there",
    );

    let lists = ok(&mut sam, json!({"do": "home_lists"}))["lists"].clone();
    assert_eq!(lists["animals"][0]["name"], "Biscuit");
    assert_eq!(
        lists["people"].as_array().unwrap().len(),
        3,
        "Sam, Jo and Eli"
    );
    let found = ok(&mut sam, json!({"do": "find", "query": "the dog"}))["found"].clone();
    assert_eq!(found[0]["id"], biscuit.as_str());
    fails(
        &mut sam,
        json!({"do": "find", "query": "x", "limit": 0}),
        "bad_argument",
    );

    assert!(ok(
        &mut sam,
        json!({"do": "choices", "table": "animal", "column": "kind"})
    )["choices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "dog"));
    fails(
        &mut sam,
        json!({"do": "choices", "table": "animal", "column": "breed"}),
        "unknown_list",
    );
    // A reward's stars: the numbers offered, each one `add_reward` takes.
    let stars = ok(
        &mut sam,
        json!({"do": "choices", "table": "chores_reward", "column": "stars"}),
    )["choices"]
        .clone();
    assert_eq!(
        stars,
        json!([
            {"id": "10", "label": "10"}, {"id": "15", "label": "15"}, {"id": "20", "label": "20"},
            {"id": "30", "label": "30"}, {"id": "40", "label": "40"}, {"id": "60", "label": "60"},
        ])
    );
    fails(
        &mut sam,
        json!({"do": "detail_choices", "entry": "microchip"}),
        "unknown_list",
    );
    let changed = ok(
        &mut sam,
        json!({"do":"who_set","table":"household","row":"household","column":"name"}),
    );
    assert!(changed["set_by"]["entry"].is_string());
    let fuel = ok(&mut sam, json!({"do":"detail_choices","entry":"fuel"}));
    assert_eq!(fuel["choices"].as_array().unwrap().len(), 4);
    let fields = ok(
        &mut sam,
        json!({"do": "details_for", "type": "appliance", "kind": "furnace"}),
    )["details"]
        .clone();
    assert!(fields
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["id"] == "filter_size"));
    fails(
        &mut sam,
        json!({"do": "details_for", "type": "spaceship"}),
        "bad_argument",
    );
    assert_eq!(
        ok(&mut sam, json!({"do": "label", "id": "air_conditioner"}))["label"],
        "Air conditioner"
    );

    ok(
        &mut sam,
        json!({"do": "mark_gone", "entity": honda, "on": "2026-11-01", "why": "sold"}),
    );
    assert!(
        ok(&mut sam, json!({"do": "home_lists"}))["lists"]["vehicles"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    ok(&mut sam, json!({"do": "bring_back", "entity": honda}));
    fails(
        &mut sam,
        json!({"do": "mark_gone", "entity": honda, "on": "first of November"}),
        "bad_argument",
    );

    // Guided questions: "no pets" is refused while Biscuit is here; a vet answers for him.
    let qs = ok(&mut sam, json!({"do": "guided_questions", "limit": 20}))["questions"].clone();
    assert!(
        qs.as_array().unwrap().iter().any(|q| q["id"] == "school"),
        "{qs}"
    );
    fails(
        &mut sam,
        json!({"do": "answer_question", "question": "pets", "answer": {"answer": "none"}}),
        "list_not_empty",
    );
    fails(
        &mut sam,
        json!({"do": "answer_question", "question": "spaceships", "answer": {"answer": "none"}}),
        "unknown_question",
    );
    fails(
        &mut sam,
        json!({"do": "answer_question", "question": "vet", "answer": {"answer": "names", "names": ["Rex"]}}),
        "answer_doesnt_fit",
    );
    ok(
        &mut sam,
        json!({"do": "answer_question", "question": "school", "answer": {"answer": "provider", "name": "Lincoln Elementary"}}),
    );
    fails(
        &mut sam,
        json!({"do": "answer_question", "question": "vet", "answer": {"answer": "provider", "existing": paws, "for_whom": [eli]}}),
        "not_for_this_question",
    );

    // The native editor reads the precise wire value. Ask presents the same duration in words.
    ok(
        &mut sam,
        json!({"do":"set_detail","entity":honda,"key":"oil_change_every","value":"P90D"}),
    );
    let page = ok(
        &mut sam,
        json!({"do":"entity_page","entity":honda,"today":"2026-11-24"}),
    );
    assert!(page["page"]["typed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "oil_change_every" && d["value"] == "P90D"));
    let lookup = ok(
        &mut sam,
        json!({"do":"lookup","name":"entity_page","args":{"name":"The Honda (2019)"},"today":"2026-11-24"}),
    );
    assert_eq!(
        lookup["answer"]["result"]["details"]["Oil change every"],
        "Every 90 days"
    );

    // Ask's lookups.
    assert!(ok(&mut sam, json!({"do": "lookups"}))["lookups"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l["name"] == "last_done"));
    let a = ok(
        &mut sam,
        json!({"do": "lookup", "name": "find_entity", "args": {"name": "Biscuit's vet"}, "today": "2026-11-24"}),
    );
    assert!(a["text"].as_str().unwrap().contains("Paws"), "{a}");
    let unknown = ok(
        &mut sam,
        json!({"do": "lookup", "name": "weather", "args": {}, "today": "2026-11-24"}),
    );
    assert!(unknown["answer"]["result"]["note"].is_string());

    // Undo through the old command; removing another name.
    ok(&mut sam, json!({"do": "remove_other_name", "row": other}));
    ok(&mut sam, json!({"do": "remove_use", "row": vet}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(hash(&mut sam), hash(&mut jo));
}

#[test]
fn provider_links_follow_the_record_on_an_independent_copy() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let pet = add(
        &mut sam,
        json!({"name":"Biscuit", "fields":{"type":"animal", "kind":"dog"}}),
    );
    let vet = add(
        &mut sam,
        json!({"name":"Paws & Claws", "fields":{"type":"provider", "does":"vet"}}),
    );
    let page = |peer: &mut Session, name: &str| {
        let reply = ok(
            peer,
            json!({
                "do":"lookup", "name":"entity_page", "args":{"name":name}, "today":"2026-11-24"
            }),
        );
        let answer: Json = serde_json::from_str(reply["text"].as_str().unwrap()).unwrap();
        assert_eq!(answer, reply["answer"]);
        assert_eq!(answer["truncated"], false);
        answer["result"].clone()
    };
    settle(&mut [&mut sam, &mut jo]);
    let unlinked_pet = page(&mut jo, "Biscuit");
    let unlinked_provider = page(&mut jo, "Paws & Claws");
    assert!(unlinked_pet["provider_links"].is_string());
    assert!(unlinked_provider["provider_links"].is_string());
    // A job for the whole household still leaves Biscuit without a recorded vet.
    ok(
        &mut sam,
        json!({"do":"add_use", "provider":vet, "job":"vet"}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let household = page(&mut jo, "Paws & Claws");
    assert!(household["looks_after"][0]
        .as_str()
        .unwrap()
        .contains("the household"));
    assert!(household.get("provider_links").is_none());
    assert_eq!(page(&mut jo, "Biscuit"), unlinked_pet);
    let link = id(&ok(
        &mut sam,
        json!({"do":"add_use", "entity":pet, "provider":vet, "job":"vet"}),
    ));
    let second = id(&ok(
        &mut jo,
        json!({"do":"add_use", "entity":pet, "provider":vet, "job":"vet"}),
    ));
    assert_ne!(link, second);
    settle(&mut [&mut sam, &mut jo]);
    let recorded = page(&mut jo, "Biscuit")["providers"].clone();
    let subjects = page(&mut jo, "Paws & Claws")["looks_after"].clone();
    assert!(recorded[0].as_str().unwrap().contains("Paws & Claws"));
    assert!(subjects[0].as_str().unwrap().contains("Biscuit"));
    let remove = json!({"do":"remove_use", "row":link, "id":"unlink-provider"});
    let receipt = ok(&mut sam, remove.clone());
    let replay = ok(&mut sam, remove);
    assert_eq!(replay["entry"], receipt["entry"]);
    assert_eq!(replay["repeated"], true);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo, "Biscuit"), unlinked_pet);
    assert_eq!(page(&mut jo, "Paws & Claws"), household);
    let again = json!({"do":"remove_use", "row":second, "id":"unlink-again"});
    assert!(ok(&mut sam, again.clone())["entry"].is_null());
    let journal = rusqlite::Connection::open(w.folder("sam").join("commands.sqlite")).unwrap();
    journal
        .execute("UPDATE command SET reply=NULL WHERE id='unlink-again'", [])
        .unwrap();
    ok(&mut sam, json!({"do":"undo", "entry":receipt["entry"]}));
    let replay = ok(&mut sam, again);
    assert!(replay["entry"].is_null());
    assert_eq!(replay["repeated"], true);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo, "Biscuit")["providers"], recorded);
    assert_eq!(page(&mut jo, "Paws & Claws")["looks_after"], subjects);
    assert_eq!(hash(&mut sam), hash(&mut jo));
}

#[test]
fn to_dos_and_what_is_due_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let biscuit = add(
        &mut sam,
        json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}),
    );
    let jo_person = ok(&mut jo, json!({"do": "status"}))["person"]
        .as_str()
        .unwrap()
        .to_owned();

    let groom = ok(
        &mut sam,
        json!({"do": "add_todo", "id": "groom-1", "title": "Take Biscuit to the groomer", "about": [biscuit],
               "timing": {"way": "repeats", "every": "P8W"}, "last_done": "2026-10-03", "shows_before": "P1W"}),
    );
    let groom_id = id(&groom);
    assert_eq!(groom["todo"], groom_id.as_str());
    let again = ok(
        &mut sam,
        json!({"do": "add_todo", "id": "groom-1", "title": "Take Biscuit to the groomer", "about": [biscuit],
               "timing": {"way": "repeats", "every": "P8W"}, "last_done": "2026-10-03", "shows_before": "P1W"}),
    );
    assert_eq!(
        (again["repeated"].clone(), id(&again)),
        (json!(true), groom_id.clone())
    );
    let book = id(&ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Book Biscuit's grooming", "who": jo_person, "timing": {"way": "before_todo", "todo": groom_id, "days_before": 14}}),
    ));
    let stamps = id(&ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Buy stamps"}),
    ));
    fails(
        &mut sam,
        json!({"do": "add_todo", "title": "Bad who", "who": biscuit}),
        "not_a",
    );
    // A repeating one needs a first day or the last time it was done; with neither it would have no day.
    fails(
        &mut sam,
        json!({"do": "add_todo", "title": "Descale the kettle", "timing": {"way": "repeats", "every": "P3M"}}),
        "repeats_undated",
    );
    ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Descale the kettle", "timing": {"way": "repeats", "every": "P3M", "first_due": "2026-12-20"}}),
    );
    fails(
        &mut sam,
        json!({"do": "add_todo", "title": "Bad timing", "timing": {"way": "sometime"}}),
        "unreadable",
    );
    fails(
        &mut sam,
        json!({"do": "add_todo", "title": "Bad field", "colour": "red"}),
        "unknown_field",
    );
    fails(
        &mut sam,
        json!({"do": "set_timing", "todo": book, "timing": {"way": "before_todo", "todo": book, "days_before": 1}}),
        "timed_from_itself",
    );
    fails(
        &mut sam,
        json!({"do": "skip", "todo": stamps, "on": "2026-11-24"}),
        "not_repeating",
    );
    fails(
        &mut sam,
        json!({"do": "tie_appointment", "todo": stamps, "event": homefellow_protocol::RowId::random().to_text()}),
        "not_repeating",
    );

    ok(
        &mut sam,
        json!({"do": "change_todo", "todo": stamps, "change": {"note": "Forever stamps"}}),
    );
    fails(
        &mut sam,
        json!({"do": "change_todo", "todo": stamps, "change": {"title": null}}),
        "blank",
    );
    ok(
        &mut sam,
        json!({"do": "set_todo_about", "todo": stamps, "about": [biscuit]}),
    );
    ok(
        &mut sam,
        json!({"do": "set_timing", "todo": stamps, "timing": {"way": "on", "due": "2026-11-24"}}),
    );

    let due = ok(&mut sam, json!({"do": "due", "today": "2026-11-24"}))["todos"].clone();
    let g = due
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == groom_id.as_str())
        .unwrap()
        .clone();
    assert_eq!(
        (g["due"].clone(), g["target"].clone(), g["week_of"].clone()),
        (json!("2026-11-28"), json!(true), json!("2026-11-22"))
    );
    let today = ok(&mut jo, json!({"do": "today", "today": "2026-11-24"}))["todos"].clone();
    settle(&mut [&mut sam, &mut jo]);
    let today_jo = ok(&mut jo, json!({"do": "today", "today": "2026-11-24"}))["todos"].clone();
    assert!(today.as_array().unwrap().len() <= today_jo.as_array().unwrap().len());
    assert!(today_jo
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["id"] == stamps.as_str()));
    let everyone = ok(
        &mut sam,
        json!({"do": "today", "today": "2026-11-24", "everyone": true}),
    )["todos"]
        .clone();
    assert!(everyone.as_array().unwrap().len() >= today_jo.as_array().unwrap().len());

    let tick = ok(
        &mut jo,
        json!({"do": "tick", "todo": groom_id, "on": "2026-11-25"}),
    );
    let tick_id = tick["tick"].as_str().unwrap().to_owned();
    ok(
        &mut jo,
        json!({"do": "skip", "todo": groom_id, "on": "2026-11-26"}),
    );
    let sheet = ok(
        &mut jo,
        json!({"do": "todo", "todo": groom_id, "today": "2026-11-26"}),
    )["todo"]
        .clone();
    assert_eq!(sheet["timing"]["way"], "repeats");
    assert_eq!(sheet["timing"]["every"], "P8W");
    assert_eq!(
        sheet["ticks"].as_array().unwrap().len(),
        3,
        "last done, the tick and the skip: {sheet}"
    );
    assert_eq!(sheet["ticks"][0]["skipped"], true);
    assert!(sheet["added_by"].is_string());
    ok(&mut jo, json!({"do": "take_back_tick", "tick": tick_id}));
    ok(&mut sam, json!({"do": "not_needed", "todo": stamps}));
    ok(&mut sam, json!({"do": "reopen", "todo": stamps}));
    let mistake = id(&ok(&mut sam, json!({"do": "add_todo", "title": "Mistake"})));
    ok(&mut sam, json!({"do": "remove_todo", "todo": mistake}));
    fails(
        &mut sam,
        json!({"do": "todo", "todo": homefellow_protocol::RowId::random().to_text(), "today": "2026-11-24"}),
        "row_not_there",
    );
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(hash(&mut sam), hash(&mut jo));
}

#[test]
fn a_late_alarm_acknowledgment_cannot_take_the_newer_schedule() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let task = ok(
        &mut sam,
        json!({"do":"add_todo","title":"Pack pears","timing":{"way":"on","due":"2026-11-26"}}),
    );
    let ask = |s: &mut Session, hour| {
        ok(s, json!({"do":"notification_plan","now":"2026-11-24T20:00","hour":hour,"minute":0,"versioned":true}))["plan"].clone()
    };
    let acknowledge = |plan: &Json| {
        let ids = plan["schedule"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| &n["id"])
            .collect::<Vec<_>>();
        json!({"do":"notifications_scheduled","ids":ids,"plan_version":plan["version"]})
    };
    let early = ask(&mut sam, 8);
    let late = ask(&mut sam, 10);
    let id = &late["schedule"][0]["id"];
    assert_eq!(early["schedule"][0]["id"], *id);
    assert_ne!(early["schedule"][0]["at"], late["schedule"][0]["at"]);
    fails(&mut sam, acknowledge(&early), "plan_changed");
    assert_eq!(late["version"].as_str().unwrap().len(), 64);
    assert_ne!(early["version"], late["version"]);
    fails(
        &mut sam,
        json!({"do":"notifications_scheduled","ids":[id]}),
        "plan_changed",
    );
    let mut wrong = acknowledge(&late);
    wrong["ids"] = json!([]);
    fails(&mut sam, wrong, "plan_changed");
    assert_eq!(ok(&mut sam, acknowledge(&late))["recorded"], 1);
    fails(&mut sam, acknowledge(&late), "plan_changed");

    let first = ask(&mut sam, 8);
    let mut other = w.device("sam");
    let second = ask(&mut other, 8);
    assert_ne!(first["version"], second["version"]);
    fails(&mut sam, acknowledge(&first), "plan_changed");
    ok(&mut other, acknowledge(&second));
    let pending = ask(&mut other, 8);
    drop(other);
    let mut restart = w.device("sam");
    fails(&mut restart, acknowledge(&pending), "plan_changed");

    let previous_owner = ask(&mut restart, 8);
    let sam_id = ok(&mut sam, json!({"do":"status"}))["person"].clone();
    let jo_id = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    for person in [jo_id, sam_id] {
        ok(
            &mut sam,
            json!({"do":"set_device_person","person":person,"change":true}),
        );
    }
    fails(&mut restart, acknowledge(&previous_owner), "plan_changed");

    // An older client only has IDs. The old 08:00 callback cannot confirm
    // 10:00 on its own handle. A new plan can always carry a version.
    let original =
        |hour| json!({"do":"notification_plan","now":"2026-11-24T20:00","hour":hour,"minute":0});
    ok(&mut sam, original(8));
    ok(&mut sam, original(10));
    let latest = ok(&mut sam, original(10));
    fails(
        &mut sam,
        json!({"do":"notifications_scheduled","ids":[id]}),
        "plan_changed",
    );
    ok(&mut sam, acknowledge(&latest["plan"]));

    let before_tick = ask(&mut restart, 8);
    settle(&mut [&mut sam, &mut jo]);
    ok(
        &mut jo,
        json!({"do":"tick","todo":task["id"],"on":"2026-11-25"}),
    );
    settle(&mut [&mut jo, &mut sam]);
    fails(&mut restart, acknowledge(&before_tick), "plan_changed");
    let empty = ask(&mut restart, 8);
    assert_eq!(empty["schedule"], json!([]));
    assert_eq!(empty["cancel"], json!([id]));
    fails(&mut restart, acknowledge(&pending), "plan_changed");
    assert_eq!(ok(&mut restart, acknowledge(&empty))["recorded"], 0);
}

#[test]
fn the_agenda_events_and_notifications_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let eli = add(
        &mut sam,
        json!({"name": "Eli", "fields": {"type": "person", "role": "child"}}),
    );

    // No calendar for new events: the dentist is kept in Homefellow only.
    let added = ok(
        &mut sam,
        json!({"do": "add_event", "id": "dentist", "title": "Dentist", "starts": "2026-11-26T09:00", "ends": "2026-11-26T10:00"}),
    );
    assert!(added["write"].is_null());
    let dentist = added["event"].as_str().unwrap().to_owned();
    ok(
        &mut sam,
        json!({"do": "set_event_for", "event": dentist, "entity": eli}),
    );
    ok(
        &mut sam,
        json!({"do": "add_event", "title": "Soccer", "starts": "2026-11-24T17:00", "ends": "2026-11-24T18:00", "repeats": "FREQ=WEEKLY"}),
    );

    let week = ok(&mut sam, json!({"do": "week_around", "day": "2026-11-24"}));
    assert_eq!(
        week["from"], "2026-11-22T06:00:00.000Z",
        "Sunday's midnight in Chicago"
    );
    let agenda = ok(
        &mut sam,
        json!({"do": "agenda", "from": week["from"], "to": week["to"]}),
    )["agenda"]
        .clone();
    assert_eq!(agenda["zone"], "America/Chicago");
    assert_eq!(agenda["week_starts"], "sunday");
    let items = agenda["items"].as_array().unwrap();
    let d = items.iter().find(|i| i["title"] == "Dentist").unwrap();
    assert_eq!(
        (d["starts"].clone(), d["for_whom"][0]["name"].clone()),
        (json!("2026-11-26T09:00"), json!("Eli"))
    );
    assert!(d["calendar"].is_null(), "Homefellow's own");
    fails(
        &mut sam,
        json!({"do": "agenda", "from": week["to"], "to": week["from"]}),
        "bad_agenda_range",
    );
    fails(
        &mut sam,
        json!({"do": "agenda", "from": "yesterday", "to": week["to"]}),
        "bad_argument",
    );

    ok(
        &mut sam,
        json!({"do": "change_event", "event": dentist, "title": "Dentist for Eli", "starts": "2026-11-27T09:00", "ends": "2026-11-27T10:00", "time_zone": "America/Chicago", "place": "Dr. Lee"}),
    );
    ok(
        &mut sam,
        json!({"do": "remove_event_for", "event": dentist, "entity": eli}),
    );
    // Said again, it changes nothing.
    assert!(ok(
        &mut sam,
        json!({"do": "remove_event_for", "event": dentist, "entity": eli})
    )["entry"]
        .is_null());
    settle(&mut [&mut sam, &mut jo]);
    let agenda = ok(
        &mut jo,
        json!({"do": "agenda", "from": week["from"], "to": week["to"]}),
    )["agenda"]
        .clone();
    let d = agenda["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["event"] == dentist.as_str())
        .unwrap()
        .clone();
    assert_eq!(
        (
            d["title"].clone(),
            d["place"].clone(),
            d["for_whom"].clone()
        ),
        (json!("Dentist for Eli"), json!("Dr. Lee"), json!([]))
    );
    // The core's typed calls: who it's for as a whole set, kind and note, a typed change, and removing.
    let nora = add(
        &mut jo,
        json!({"name": "Nora", "fields": {"type": "person", "role": "child"}}),
    );
    ok(
        &mut jo,
        json!({"do": "set_event_whom", "event": dentist, "for": [eli, nora]}),
    );
    ok(
        &mut jo,
        json!({"do": "set_event_kind", "event": dentist, "kind": "appointment"}),
    );
    ok(
        &mut jo,
        json!({"do": "set_event_note", "event": dentist, "note": "Bring the forms"}),
    );
    ok(
        &mut jo,
        json!({"do": "change_own_event", "event": dentist, "change": {"place": "Dr. Lee, 2nd floor"}}),
    );
    fails(
        &mut jo,
        json!({"do": "change_own_event", "event": dentist, "change": {"colour": "red"}}),
        "unknown_field",
    );
    fails(
        &mut jo,
        json!({"do": "change_own_event", "event": dentist, "change": {"repeats": "FREQ=SOMETIMES"}}),
        "bad_repeat",
    );
    fails(
        &mut jo,
        json!({"do": "change_own_event", "event": dentist, "change": {"time": {"starts": "2026-11-27T09:00"}}}),
        "bad_event_time",
    );
    let a2 = ok(
        &mut jo,
        json!({"do": "agenda", "from": week["from"], "to": week["to"]}),
    )["agenda"]
        .clone();
    let d = a2["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["event"] == dentist.as_str())
        .unwrap()
        .clone();
    assert_eq!(
        (
            d["for_whom"].as_array().unwrap().len(),
            d["kind"].clone(),
            d["note"].clone(),
            d["place"].clone()
        ),
        (
            2,
            json!("appointment"),
            json!("Bring the forms"),
            json!("Dr. Lee, 2nd floor")
        )
    );
    ok(&mut jo, json!({"do": "remove_own_event", "event": dentist}));
    // An event added with who it's for, its kind and note, in one entry: one undo takes back all of it.
    let party = ok(
        &mut jo,
        json!({"do": "add_event", "title": "Party", "starts": "2026-11-28T15:00", "ends": "2026-11-28T17:00",
                                   "for": [nora], "kind": "birthday_party", "note": "Bring a gift"}),
    );
    let a3 = ok(
        &mut jo,
        json!({"do": "agenda", "from": week["from"], "to": week["to"]}),
    )["agenda"]
        .clone();
    let p = a3["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"] == "Party")
        .unwrap()
        .clone();
    assert_eq!(
        (p["for_whom"][0]["name"].clone(), p["kind"].clone()),
        (json!("Nora"), json!("birthday_party"))
    );
    ok(&mut jo, json!({"do": "undo", "entry": party["entry"]}));
    let a4 = ok(
        &mut jo,
        json!({"do": "agenda", "from": week["from"], "to": week["to"]}),
    )["agenda"]
        .clone();
    assert!(a4["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|i| i["title"] != "Party"));
    // A calendar's event is its phone's to change: the app opens the phone's own editor.
    let cal = json!({"calendar": {"key": "JO-k", "name": "Kids", "account": "iCloud"}, "from": "2026-11-01", "to": "2026-12-31",
        "from_at": "2026-11-01T00:00:00.000Z", "to_at": "2027-01-01T00:00:00.000Z", "permission": true, "finished": true,
        "events": [{"source_id": "K1", "title": "Swim", "starts": "2026-11-27T16:00", "ends": "2026-11-27T17:00",
            "starts_at": "2026-11-27T16:00:00.000Z", "ends_at": "2026-11-27T17:00:00.000Z", "all_day": false, "time_zone": "UTC"}]});
    let swim = ok(
        &mut jo,
        json!({"do": "take_calendar_reading", "reading": cal}),
    )["events"][0]["event"]
        .clone();
    fails(
        &mut jo,
        json!({"do": "change_own_event", "event": swim, "change": {"title": "Swimming"}}),
        "not_yours_to_set",
    );
    fails(
        &mut jo,
        json!({"do": "remove_own_event", "event": swim}),
        "not_yours_to_set",
    );
    ok(
        &mut jo,
        json!({"do": "set_event_whom", "event": swim, "for": [nora]}),
    );
    fails(
        &mut jo,
        json!({"do": "add_event", "title": "", "starts": "2026-11-24T17:00", "ends": "2026-11-24T18:00"}),
        "bad_argument",
    );
    fails(
        &mut jo,
        json!({"do": "add_event", "title": "Backwards", "starts": "2026-11-24T17:00", "ends": "2026-11-24T16:00"}),
        "bad_new_event",
    );

    // Notifications: a to-do due Thursday; the plan is recorded only as given.
    ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Pack Eli's lunch", "timing": {"way": "on", "due": "2026-11-26"}}),
    );
    let plan = ok(
        &mut sam,
        json!({"do": "notification_plan", "now": "2026-11-24T20:00", "hour": 8, "minute": 0}),
    )["plan"]
        .clone();
    let ids: Vec<Json> = plan["schedule"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].clone())
        .collect();
    assert!(!ids.is_empty());
    assert_eq!(plan["schedule"][0]["time_zone"], "America/Chicago");
    fails(
        &mut sam,
        json!({"do": "notifications_scheduled", "ids": ["someone-else's"]}),
        "plan_changed",
    );
    fails(
        &mut sam,
        json!({"do": "notifications_scheduled", "ids": ids}),
        "plan_changed",
    );
    ok(
        &mut sam,
        json!({"do": "notification_plan", "now": "2026-11-24T20:00", "hour": 8, "minute": 0}),
    );
    assert_eq!(
        ok(
            &mut sam,
            json!({"do": "notifications_scheduled", "ids": ids})
        )["recorded"],
        ids.len()
    );
    fails(
        &mut sam,
        json!({"do": "notification_plan", "now": "2026-11-24T20:00", "hour": 24, "minute": 0}),
        "bad_argument",
    );
    fails(
        &mut sam,
        json!({"do": "notification_plan", "now": "tonight", "hour": 8, "minute": 0}),
        "bad_argument",
    );
}

fn reading(key: &str, name: &str, events: Json) -> Json {
    json!({"calendar": {"key": key, "name": name, "account": "iCloud", "colour": "#3A7BD5"}, "from": "2026-11-01", "to": "2026-12-31",
        "from_at": "2026-11-01T00:00:00.000Z", "to_at": "2027-01-01T00:00:00.000Z", "permission": true, "finished": true, "events": events})
}

#[test]
fn calendars_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let dentist = json!([{"source_id": "EK-1", "title": "Dentist", "starts": "2026-11-26T09:00", "ends": "2026-11-26T10:00",
        "starts_at": "2026-11-26T09:00:00.000Z", "ends_at": "2026-11-26T10:00:00.000Z", "all_day": false, "time_zone": "UTC"}]);
    ok(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": reading("SAM-family", "Family", dentist)}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let cals = ok(&mut jo, json!({"do": "calendars"}))["calendars"].clone();
    let family = cals[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        (cals[0]["name"].clone(), cals[0]["sent_here"].clone()),
        (json!("Family"), json!(false))
    );

    // Jo's phone has Family too: the first reading is refused as a look-alike, naming the one it looks like.
    let r = fails(
        &mut jo,
        json!({"do": "take_calendar_reading", "reading": reading("JO-family", "Family", json!([]))}),
        "looks_like_calendar",
    );
    assert_eq!(r["detail"]["calendar"], family.as_str());
    let local = json!([{"key": "JO-family", "name": "Family", "account": "iCloud"}, {"key": "JO-work", "name": "Work"}]);
    let m = ok(
        &mut jo,
        json!({"do": "likely_calendar_matches", "local": local}),
    )["matches"]
        .clone();
    assert_eq!(m, json!([{"calendar": family, "key": "JO-family"}]));
    fails(
        &mut jo,
        json!({"do": "likely_calendar_matches", "local": [{"key": "x", "name": "y", "colour": "z"}]}),
        "bad_argument",
    );
    ok(
        &mut jo,
        json!({"do": "link_local_calendar", "calendar": family, "key": "JO-family"}),
    );
    fails(
        &mut sam,
        json!({"do": "link_local_calendar", "calendar": family, "key": "SAM-family"}),
        "calendar_sent_here",
    );
    fails(
        &mut jo,
        json!({"do": "link_local_calendar", "calendar": homefellow_protocol::RowId::random().to_text(), "key": "JO-x"}),
        "unknown_calendar",
    );
    fails(
        &mut jo,
        json!({"do": "link_local_calendar", "calendar": family, "key": ""}),
        "bad_argument",
    );
    assert_eq!(
        ok(&mut jo, json!({"do": "calendars"}))["calendars"][0]["key"],
        "JO-family"
    );
    ok(
        &mut jo,
        json!({"do": "unlink_local_calendar", "calendar": family}),
    );
    ok(
        &mut jo,
        json!({"do": "link_local_calendar", "calendar": family, "key": "JO-family"}),
    );

    // Calendar ownership (`whose`): assign Family to Sam, verify it reads back, then clear back to shared.
    let sam_id = ok(&mut sam, json!({"do": "status"}))["person"]
        .as_str()
        .unwrap()
        .to_string();
    ok(
        &mut sam,
        json!({"do": "set_calendar_whose", "calendar": family, "whose": sam_id}),
    );
    assert_eq!(
        ok(&mut sam, json!({"do": "calendars"}))["calendars"][0]["whose"],
        sam_id
    );
    // With nobody said on the Dentist, it's Sam's now, on every device, and the agenda says the calendar stood in.
    settle(&mut [&mut sam, &mut jo]);
    let week = json!({"do": "agenda", "from": "2026-11-22T06:00:00.000Z", "to": "2026-11-29T06:00:00.000Z"});
    for d in [&mut sam, &mut jo] {
        let item = ok(d, week.clone())["agenda"]["items"][0].clone();
        assert_eq!(
            (
                item["title"].clone(),
                item["for_whom"][0]["entity"].clone(),
                item["for_whom_from_calendar"].clone()
            ),
            (json!("Dentist"), json!(sam_id), json!(true))
        );
    }
    ok(
        &mut sam,
        json!({"do": "set_calendar_whose", "calendar": family, "whose": null}),
    );
    assert!(ok(&mut sam, json!({"do": "calendars"}))["calendars"][0]["whose"].is_null());
    let item = ok(&mut sam, week)["agenda"]["items"][0].clone();
    assert_eq!(
        (
            item["for_whom"].clone(),
            item["for_whom_from_calendar"].clone()
        ),
        (json!([]), json!(false))
    );

    // Shown as, by Sam's own key.
    let share = json!({"do": "set_shown_as", "id": "sam-busy", "key": "SAM-family", "shown_as": "busy_only"});
    let saved = ok(&mut sam, share.clone());
    assert!(saved["entry"].is_string());
    assert_eq!(ok(&mut sam, share)["entry"], saved["entry"]);
    let local = ok(
        &mut sam,
        json!({"do": "set_shown_as", "id": "sam-off", "key": "new", "shown_as": "off"}),
    );
    assert_eq!(local.get("entry"), Some(&Json::Null));
    assert_eq!(
        ok(&mut sam, json!({"do": "shown_as", "key": "SAM-family"}))["shown_as"],
        "busy_only"
    );
    fails(
        &mut sam,
        json!({"do": "set_shown_as", "key": "SAM-family", "shown_as": "sometimes"}),
        "bad_argument",
    );

    // Jo takes over sending Family, then reads it.
    ok(
        &mut jo,
        json!({"do": "take_over_calendar", "calendar": family, "key": "JO-family"}),
    );
    let after = ok(&mut jo, json!({"do": "calendars"}))["calendars"][0].clone();
    assert_eq!(after["sent_here"], true);
    settle(&mut [&mut sam, &mut jo]);
    fails(
        &mut sam,
        json!({"do": "take_calendar_reading", "reading": reading("SAM-family", "Family", json!([]))}),
        "calendar_sent_by_another",
    );
    assert_eq!(hash(&mut sam), hash(&mut jo));
}

#[test]
fn a_reviewed_portrait_keeps_the_newer_choice_and_replays_the_original_receipt() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let biscuit = add(
        &mut sam,
        json!({"name":"Biscuit", "picture":"animal-01", "fields":{"type":"animal","kind":"dog"}}),
    );
    settle(&mut [&mut sam, &mut jo]);
    let page = |s: &mut Session| {
        ok(
            s,
            json!({"do":"entity_page","entity":biscuit,"today":"2026-11-24"}),
        )["page"]
            .clone()
    };
    let before = page(&mut sam);
    let path = w.folder("biscuit.jpg");
    let contents = b"\xff\xd8\xff a new photo of Biscuit";
    let file = homefellow_protocol::RowId::file(contents).to_text();
    std::fs::write(&path, contents).unwrap();
    let save = |id: &str, revision: &Json| {
        json!({
            "do":"set_photo","entity":biscuit, "id":id,"path":path,"revision":revision
        })
    };
    // Only the ring changed. A new portrait still has to review Jo's work.
    let newer = ok(
        &mut jo,
        json!({"do":"edit_entity","entity":biscuit,
        "edit":{"revision":before["edit_revision"],"colour":"plum"}}),
    );
    assert!(newer["entry"].is_string());
    settle(&mut [&mut sam, &mut jo]);
    let after = page(&mut sam);
    assert_ne!(before["edit_revision"], after["edit_revision"]);
    let clean = hash(&mut sam);
    fails(
        &mut sam,
        save("old", &before["edit_revision"]),
        "record_changed",
    );
    fails(&mut sam, save("missing", &Json::Null), "bad_argument");
    assert_eq!(hash(&mut sam), clean);
    assert!(ok(&mut sam, json!({"do":"file_path","file":file}))["path"].is_null());
    assert_eq!(ok(&mut sam, json!({"do":"send_files"}))["sent"], json!([]));

    let request = save("reopened", &after["edit_revision"]);
    let first = ok(&mut sam, request.clone());
    let reply = ok(&mut sam, request.clone());
    assert_eq!(reply["entry"], first["entry"]);
    assert_eq!(reply["repeated"], true);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo)["picture"], file);
    ok(&mut sam, json!({"do":"undo","entry":first["entry"]}));
    assert_eq!(ok(&mut sam, request)["entry"], first["entry"]);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo)["picture"], "animal-01");
    assert_eq!(hash(&mut sam), hash(&mut jo));
}

#[test]
fn files_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let biscuit = add(
        &mut sam,
        json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}),
    );
    let photo = w.folder("biscuit.jpg");
    std::fs::write(&photo, b"\xff\xd8\xff a small photo of Biscuit").unwrap();
    ok(
        &mut sam,
        json!({"do": "set_photo", "entity": biscuit, "path": photo}),
    );
    let page = ok(
        &mut sam,
        json!({"do": "entity_page", "entity": biscuit, "today": "2026-11-24"}),
    )["page"]
        .clone();
    let file = page["picture"].as_str().unwrap().to_owned();
    assert!(ok(&mut sam, json!({"do": "file_path", "file": file}))["path"].is_string());
    let sent = ok(&mut sam, json!({"do": "send_files"}));
    assert_eq!(sent["sent"], json!([file]));
    settle(&mut [&mut sam, &mut jo]);
    assert!(ok(&mut jo, json!({"do": "file_path", "file": file}))["path"].is_null());
    let got = ok(&mut jo, json!({"do": "fetch_files"}));
    assert_eq!(got["fetched"], json!([file]));
    let path = ok(&mut jo, json!({"do": "fetch_file", "file": file}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(std::fs::read(path).unwrap(), std::fs::read(&photo).unwrap());

    let empty = w.folder("empty.jpg");
    std::fs::write(&empty, b"").unwrap();
    fails(
        &mut sam,
        json!({"do": "add_file", "path": empty}),
        "file_empty",
    );
    let big = w.folder("big.jpg");
    std::fs::write(&big, vec![0u8; homefellow_core::MAX_FILE_BYTES + 1]).unwrap();
    fails(
        &mut sam,
        json!({"do": "set_photo", "entity": biscuit, "path": big}),
        "file_too_large",
    );
    fails(
        &mut sam,
        json!({"do": "add_file", "path": w.folder("missing.jpg")}),
        "file_unreadable",
    );
    fails(
        &mut sam,
        json!({"do": "add_file", "path": photo, "kind": "x".repeat(65)}),
        "file_bad_kind",
    );
    // A file nobody sent: the mailbox's own refusal, passed on.
    let r = fails(
        &mut jo,
        json!({"do": "fetch_file", "file": homefellow_protocol::RowId::random().to_text()}),
        "refused",
    );
    assert_eq!(r["detail"]["error"], "not_found");
}

#[test]
fn replacement_words_supersede_an_unfinished_recovery_sheet_on_another_device() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let previous = ok(&mut sam, json!({"do":"set_recovery","keep":true}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        ok(&mut sam, json!({"do":"status"}))["recovery_waiting"],
        true
    );
    let current = ok(&mut jo, json!({"do":"set_recovery","keep":true}));
    settle(&mut [&mut sam, &mut jo]);
    assert!(previous["words"] != current["words"]);
    assert_eq!(
        ok(&mut sam, json!({"do":"status"}))["recovery_waiting"],
        false
    );
    assert!(ok(&mut sam, json!({"do":"recovery_words"}))["words"] == current["words"]);
    assert_eq!(
        ok(&mut jo, json!({"do":"status"}))["recovery_waiting"],
        true
    );
}

#[test]
fn membership_devices_and_the_recovery_code_kept_until_written_down() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let words = ok(&mut sam, json!({"do": "set_recovery", "keep": true}))["words"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        ok(&mut sam, json!({"do": "recovery_words"}))["words"],
        words.as_str(),
        "kept while it's being written down"
    );
    ok(&mut sam, json!({"do": "recovery_shown"}));
    // Written down: no longer waiting, but still shown on request on this adult's device (the key is kept).
    let status = ok(&mut sam, json!({"do": "status"}));
    assert_eq!(status["recovery_waiting"], false);
    // Whether it follows the person is only what the app reports, and it hasn't yet.
    assert!(status["recovery_key_follows"].is_null());
    ok(&mut sam, json!({"do": "set_key_sync", "on": false}));
    assert_eq!(
        ok(&mut sam, json!({"do": "status"}))["recovery_key_follows"],
        false
    );
    assert_eq!(
        ok(&mut sam, json!({"do": "recovery_words"}))["words"],
        words.as_str()
    );
    // Every adult's device holds it: Jo's, sealed to it in the change that set it.
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        ok(&mut jo, json!({"do": "recovery_words"}))["words"],
        words.as_str()
    );
    assert!(ok(&mut jo, json!({"do": "status"}))["recovery_key_follows"].is_null());

    let devices = ok(&mut jo, json!({"do": "devices"}))["devices"].clone();
    let list = devices.as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(
        (list[0]["name"].clone(), list[0]["this_device"].clone()),
        (json!("Sam's iPhone"), json!(false))
    );
    assert_eq!(
        (
            list[1]["name"].clone(),
            list[1]["this_device"].clone(),
            list[1]["adult"].clone()
        ),
        (json!("Jo's iPhone"), json!(true), json!(true))
    );
    assert!(list[0]["last_entry_at"].is_string());

    // A child's device can't invite or remove.
    let invite = ok(&mut sam, json!({"do": "invite", "adult": false}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut eli = w.device("eli");
    ok(
        &mut eli,
        json!({"do": "join", "invite": invite, "name": "Eli"}),
    );
    settle(&mut [&mut sam, &mut jo, &mut eli]);
    fails(
        &mut eli,
        json!({"do": "invite", "adult": true}),
        "not_adult",
    );
    assert_eq!(
        ok(&mut eli, json!({"do": "devices"}))["devices"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn a_phone_restored_from_a_backup_needs_an_invite_and_joins_as_new() {
    let w = World::new();
    let folder = w.folder("sam");
    let keychain = MemoryKeyStore::new();
    let mut sam = Session::open_with(&folder, Box::new(keychain.clone()), None).unwrap();
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "time_zone": "America/Chicago"}),
    );
    let old_device = ok(&mut sam, json!({"do": "status"}))["device"].clone();
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    // The same Keychain after a restart: still a member.
    drop(sam);
    let mut sam = Session::open_with(&folder, Box::new(keychain), None).unwrap();
    assert_eq!(ok(&mut sam, json!({"do": "status"}))["state"], "member");
    drop(sam);
    // Restored from a backup: the folder comes back, the Keychain's items (this device only) don't.
    let mut restored = Session::open_with(&folder, Box::new(MemoryKeyStore::new()), None).unwrap();
    assert_eq!(
        ok(&mut restored, json!({"do": "status"}))["state"],
        "needs_invite"
    );
    // The core's door refuses every save on it.
    fails(
        &mut restored,
        json!({"do": "add_todo", "title": "x"}),
        "device_needs_invite",
    );
    let r = ok(
        &mut restored,
        json!({"do": "join", "invite": invite, "name": "Sam's new phone"}),
    );
    assert_eq!(r["state"], "member");
    assert_ne!(r["device"], old_device, "joins as a new device");
}

use transport::PlainTransport;

/// A transport with no connection.
struct NoSignal;

impl Transport for NoSignal {
    fn post(&self, _: String, _: Vec<Header>, _: Vec<u8>) -> Result<Response, TransportError> {
        Err(TransportError::NoAnswer {
            reason: "The Internet connection appears to be offline.".into(),
        })
    }
}

#[test]
fn an_https_mailbox_goes_through_the_phones_transport() {
    let w = World::new();
    let https = w.url.replacen("http://", "https://", 1);
    let mut sam = Session::open_with(
        &w.folder("sam"),
        Box::new(MemoryKeyStore::new()),
        Some(Arc::new(PlainTransport)),
    )
    .unwrap();
    let r = ok(
        &mut sam,
        json!({"do": "start", "mailbox": https, "household": "The Riveras", "name": "Sam"}),
    );
    assert_eq!(r["mailbox"], https.as_str());
    let invite = ok(&mut sam, json!({"do": "invite", "adult": true}))["invite"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut jo = Session::open_with(
        &w.folder("jo"),
        Box::new(MemoryKeyStore::new()),
        Some(Arc::new(PlainTransport)),
    )
    .unwrap();
    ok(
        &mut jo,
        json!({"do": "join", "invite": invite, "name": "Jo"}),
    );
    ok(&mut sam, json!({"do": "add_todo", "title": "Buy stamps"}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(hash(&mut sam), hash(&mut jo));
    // Without a transport (the command-line device), https:// goes through the Rust client's own TLS: here to a
    // port nothing listens on.
    let mut cli = w.device("cli");
    fails(
        &mut cli,
        json!({"do": "start", "mailbox": "https://127.0.0.1:1", "household": "H", "name": "Sam"}),
        "no_answer",
    );
    // With no signal, the core's ordinary "no answer".
    let mut offline = Session::open_with(
        &w.folder("off"),
        Box::new(MemoryKeyStore::new()),
        Some(Arc::new(NoSignal)),
    )
    .unwrap();
    fails(
        &mut offline,
        json!({"do": "start", "mailbox": https, "household": "H", "name": "Sam"}),
        "no_answer",
    );
    fails(
        &mut offline,
        json!({"do": "start", "mailbox": "ftp://example.org", "household": "H", "name": "Sam"}),
        "bad_argument",
    );
}

/// Every new command, given nothing, the wrong types, or ids that name nothing: always a typed refusal, never
/// a panic, and never an "other".
#[test]
fn bad_input_to_every_command_is_a_typed_refusal() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let names = [
        "household",
        "set_household",
        "add_entity",
        "change_entity",
        "mark_gone",
        "merge_people",
        "bring_back",
        "set_detail",
        "set_free_detail",
        "remove_detail",
        "add_other_name",
        "remove_other_name",
        "other_names",
        "add_use",
        "remove_use",
        "add_note",
        "change_note",
        "remove_note",
        "notes",
        "entity_page",
        "home_lists",
        "find",
        "choices",
        "detail_choices",
        "details_for",
        "label",
        "guided_questions",
        "answer_question",
        "lookups",
        "lookup",
        "add_todo",
        "change_todo",
        "set_todo_about",
        "set_timing",
        "tie_appointment",
        "tick",
        "skip",
        "take_back_tick",
        "not_needed",
        "reopen",
        "remove_todo",
        "todo",
        "due",
        "today",
        "agenda",
        "week_around",
        "notification_plan",
        "notifications_scheduled",
        "calendars",
        "likely_calendar_matches",
        "link_local_calendar",
        "unlink_local_calendar",
        "take_over_calendar",
        "set_calendar_whose",
        "set_shown_as",
        "shown_as",
        "remove_event_for",
        "change_event",
        "remove_event",
        "set_event_whom",
        "set_event_kind",
        "set_event_note",
        "change_own_event",
        "remove_own_event",
        "add_file",
        "set_photo",
        "send_files",
        "fetch_files",
        "fetch_file",
        "file_path",
        "devices",
        "recovery_words",
        "recovery_shown",
    ];
    let nobody = homefellow_protocol::RowId::random().to_text();
    let junk = [
        json!({}),
        json!({"id": nobody, "todo": nobody, "entity": nobody, "event": nobody, "file": nobody, "row": nobody, "note": nobody, "tick": nobody,
               "calendar": nobody, "provider": nobody, "today": "2026-11-24", "day": "2026-11-24", "on": "2026-11-24", "key": "k", "name": "n",
               "value": "v", "text": "t", "title": "t", "job": "vet", "query": "q", "type": "person", "table": "animal", "column": "kind",
               "entry": "microchip", "question": "vet", "answer": {"answer": "skip"}, "change": {}, "entity_": {}, "local": [], "ids": [],
               "about": [nobody], "shown_as": "off", "starts": "2026-11-24T09:00", "ends": "2026-11-24T10:00", "now": "2026-11-24T09:00",
               "hour": 8, "minute": 0, "from": "2026-11-24T00:00:00.000Z", "to": "2026-11-25T00:00:00.000Z", "path": "/nonexistent"}),
        json!({"id": 7, "todo": [], "entity": {}, "today": "Tuesday", "on": 12, "key": 3, "name": false, "value": [1], "change": [], "local": {},
               "ids": "x", "about": "x", "shown_as": 1, "starts": "9am", "hour": -1, "from": 0, "path": 5, "limit": "x", "answer": "yes",
               "timing": [], "entity_page": null}),
        json!({"todo": "../../etc", "entity": "\u{0}", "today": "2026-02-30", "on": "--02-30", "day": "99999-01-01", "key": "\u{7}".repeat(5000),
               "name": "x".repeat(5000), "from": "2026-11-24T00:00:00Z", "to": "2026-11-24T00:00:00.000Z", "now": "2026-11-24T24:00",
               "hour": 23, "minute": 60, "limit": 1000000, "ids": ["a", "a", "a"]}),
    ];
    for name in names {
        for j in &junk {
            let mut cmd = j.clone();
            cmd["do"] = json!(name);
            // The ids above must be valid command ids or nothing runs at all; make each one fresh.
            if cmd["id"].is_string() {
                cmd["id"] = json!(format!("{name}-junk"));
            }
            let r = go(&mut sam, cmd.clone());
            let shown: String = cmd.to_string().chars().take(120).collect();
            assert_ne!(r["error"], "panicked", "{shown}");
            assert_ne!(r["error"], "other", "{shown}: {r}");
            assert_ne!(r["error"], "door_refused", "{shown}: {r}");
            if r["ok"] == false {
                assert!(
                    Code::ALL.iter().any(|c| r["error"] == c.as_str()),
                    "{shown}: {r}"
                );
            }
        }
    }
    // Nothing above broke the device.
    ok(&mut sam, json!({"do": "add_todo", "title": "Still fine"}));
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(hash(&mut sam), hash(&mut jo));
}

/// A server that accepts and never answers: a weak signal, a captive network.
fn silent_server() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for c in l.incoming().flatten() {
            held.push(c);
        }
    });
    url
}

/// Reads never wait behind the network: with a sync waiting on a mailbox that never answers, a read of Today's
/// list, the agenda, a page and search each come back at once, on the read session.
#[test]
fn reads_never_wait_behind_a_sync_that_gets_no_answer() {
    let w = World::new();
    let folder = w.folder("sam");
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "time_zone": "America/Chicago"}),
    );
    let biscuit = add(
        &mut sam,
        json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}),
    );
    ok(&mut sam, json!({"do": "add_todo", "title": "Buy stamps"}));
    drop(sam);
    // Point the device at the silent mailbox.
    let db = rusqlite::Connection::open(folder.join("household.sqlite")).unwrap();
    let n = db
        .execute(
            "UPDATE setting SET value = ?1 WHERE value = ?2",
            rusqlite::params![silent_server(), w.url],
        )
        .unwrap();
    assert!(n >= 1, "couldn't repoint the mailbox");
    drop(db);
    let handle = homefellow_ffi::open(folder.to_string_lossy().into_owned()).unwrap();
    let h = handle.clone();
    std::thread::spawn(move || homefellow_ffi::command(h, json!({"do": "sync"}).to_string()));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let reads = [
        json!({"do": "today", "today": "2026-11-24", "everyone": true}),
        json!({"do": "agenda", "from": "2026-11-22T06:00:00.000Z", "to": "2026-11-29T06:00:00.000Z"}),
        json!({"do": "entity_page", "entity": biscuit, "today": "2026-11-24"}),
        json!({"do": "find", "query": "the dog"}),
        json!({"do": "status"}),
    ];
    for r in reads {
        let t = std::time::Instant::now();
        let reply: Json =
            serde_json::from_str(&homefellow_ffi::command(handle.clone(), r.to_string())).unwrap();
        assert_eq!(reply["ok"], true, "{r} gave {reply}");
        assert!(
            t.elapsed() < std::time::Duration::from_secs(2),
            "{r} waited {:?} behind the sync",
            t.elapsed()
        );
    }
    // A change still waits its turn behind the sync: it's on the other session.
    assert!(
        homefellow_ffi::is_read("agenda".into()) && !homefellow_ffi::is_read("add_todo".into())
    );
}

/// The app's release builds refuse a mailbox that isn't https.
#[test]
fn https_only_refuses_a_plain_http_mailbox() {
    let w = World::new();
    let mut s = Session::open_with(
        &w.folder("sam"),
        Box::new(MemoryKeyStore::new()),
        Some(Arc::new(PlainTransport)),
    )
    .unwrap();
    s.set_https_only(true);
    fails(
        &mut s,
        json!({"do": "start", "mailbox": w.url, "household": "H", "name": "Sam"}),
        "bad_address",
    );
    assert_eq!(ok(&mut s, json!({"do": "status"}))["state"], "not_set_up");
}

/// Changing an event goes through the core's checks: an end before the start, a zone that isn't one and a repeat
/// that isn't one are refused, and leaving the zone out keeps the household's.
#[test]
fn changing_an_event_fails_closed() {
    let w = World::new();
    let mut sam = w.device("sam");
    ok(
        &mut sam,
        json!({"do": "start", "mailbox": w.url, "household": "The Riveras", "name": "Sam", "time_zone": "America/Chicago"}),
    );
    let event = ok(&mut sam, json!({"do": "add_event", "title": "Grooming", "starts": "2026-11-25T10:00", "ends": "2026-11-25T11:00"}))["event"].clone();
    let zone_of = |s: &mut Session| {
        let all = ok(s, json!({"do": "events"}));
        all["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == event)
            .unwrap()["time_zone"]
            .clone()
    };
    ok(
        &mut sam,
        json!({"do": "change_event", "event": event, "title": "Grooming", "starts": "2026-11-25T10:30", "ends": "2026-11-25T11:00"}),
    );
    assert_eq!(
        zone_of(&mut sam),
        "America/Chicago",
        "the zone isn't dropped"
    );
    let bad = [
        (
            json!({"starts": "2026-11-25T12:00", "ends": "2026-11-25T11:00"}),
            "bad_event_time",
        ),
        (
            json!({"starts": "2026-11-25T10:00", "ends": "2026-11-25T11:00", "time_zone": "Mars/Olympus"}),
            "bad_time_zone",
        ),
        (
            json!({"starts": "2026-11-25T10:00", "ends": "2026-11-25T11:00", "repeats": "EVERY BLUE MOON"}),
            "bad_repeat",
        ),
        (
            json!({"starts": "2026-11-25T10:00", "ends": "2026-11-25T11:00", "all_day": true}),
            "bad_event_time",
        ),
    ];
    for (fields, code) in bad {
        let mut cmd = fields.clone();
        cmd["do"] = json!("change_event");
        cmd["event"] = event.clone();
        cmd["title"] = json!("Grooming");
        fails(&mut sam, cmd, code);
    }
    fails(
        &mut sam,
        json!({"do": "add_event", "title": "Bad", "starts": "2026-11-25T10:00", "ends": "2026-11-25T11:00", "time_zone": "Mars/Olympus"}),
        "bad_time_zone",
    );
    let person = ok(&mut sam, json!({"do": "status"}))["person"].clone();
    fails(
        &mut sam,
        json!({"do": "set_event_for", "event": event, "entity": event}),
        "not_there",
    );
    fails(
        &mut sam,
        json!({"do": "set_event_for", "event": person, "entity": person}),
        "not_there",
    );
}

/// Side by side through the commands, the copy carried in pieces as a phone's channel would; a backup written.
#[test]
fn side_by_side_and_a_backup_through_the_commands() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    ok(
        &mut sam,
        json!({"do": "add_todo", "title": "Take Biscuit to the vet"}),
    );
    // This mailbox keeps copies: the invite's copy is left with it.
    assert_eq!(
        ok(&mut sam, json!({"do": "invite", "adult": true}))["copy_left"],
        true
    );
    let mut nora = w.device("nora");
    // The one-time secret the new phone's code showed, as the member phone scanned it.
    let secret = "c2VjcmV0IGZyb20gdGhlIGNvZGU=";
    let hello = ok(
        &mut nora,
        json!({"do": "near_hello", "name": "Nora's iPad", "secret": secret}),
    )["hello"]
        .clone();
    let check = ok(
        &mut sam,
        json!({"do": "near_check", "hello": hello, "secret": secret}),
    );
    assert_eq!(
        (check["name"].clone(), check["belongs"].clone()),
        (json!("Nora's iPad"), json!(false))
    );
    let compared = ok(
        &mut nora,
        json!({"do":"near_confirmation","hello":hello,"secret":secret,"nonce":check["nonce"]}),
    );
    assert_eq!(compared["confirmation"], check["confirmation"]);
    let out = w.folder("sam").join("for-nora.copy");
    let admitted = ok(
        &mut sam,
        json!({"do": "admit_near", "hello": hello, "secret": secret, "adult": true, "path": out}),
    );
    let length = admitted["length"].as_u64().unwrap();
    assert_eq!(admitted["sha256"].as_str().unwrap().len(), 64);
    // Carried in pieces of 1000 bytes, the way a channel cut part way would resume.
    let into = w.folder("nora").join("from-sam.copy");
    let mut offset = 0u64;
    loop {
        let piece = ok(
            &mut sam,
            json!({"do": "copy_read", "path": out, "offset": offset, "max": 1000}),
        );
        assert_eq!(piece["size"].as_u64(), Some(length));
        let wrote = ok(
            &mut nora,
            json!({"do": "copy_write", "path": into, "offset": offset, "bytes": piece["bytes"]}),
        );
        offset = piece["next"].as_u64().unwrap();
        assert_eq!(wrote["size"].as_u64(), Some(offset));
        if piece["done"] == true {
            break;
        }
    }
    fails(
        &mut nora,
        json!({"do": "copy_write", "path": into, "offset": 3, "bytes": "AAAA"}),
        "bad_argument",
    );
    std::fs::remove_file(&out).unwrap();
    let r = ok(
        &mut nora,
        json!({"do": "join_near", "invite_sealed": admitted["invite_sealed"], "path": into, "name": "Nora", "device_name": "Nora's iPad", "device_type": "tablet"}),
    );
    assert_eq!(r["state"], "member");
    assert!(
        r["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "copy_loaded"),
        "{r}"
    );
    assert!(!into.exists(), "the copy file is gone once loaded");
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    assert_eq!(hash(&mut sam), hash(&mut nora));
    let joined = json!({"do":"near_joined","device":check["device"]});
    assert_eq!(ok(&mut sam, joined)["joined"], true);
    // With membership already established the same transfer refills a
    // current member. It cannot grant a second admission.
    let refill = ok(
        &mut nora,
        json!({"do":"near_hello","name":"Nora","secret":secret}),
    );
    let refill = ok(
        &mut sam,
        json!({"do":"admit_near","hello":refill["hello"],"secret":secret,
        "adult":true,"path":out}),
    );
    assert!(refill["invite_sealed"].is_null());
    assert_eq!(
        ok(&mut nora, json!({"do":"load_near","path":out}))["state"],
        "member"
    );
    assert_eq!(
        ok(&mut nora, json!({"do":"near_files_not_held","files":[]}))["files_owed"],
        0
    );
    assert_eq!(
        ok(&mut nora, json!({"do":"carry_on_without_copy"}))["copy_state"],
        "filled"
    );
    // Admitted side by side, it said what kind of device it is, and every device lists it.
    let listed = ok(&mut sam, json!({"do": "devices"}))["devices"].clone();
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["name"] == "Nora's iPad" && d["device_type"] == "tablet"),
        "{listed}"
    );
    // A hello that isn't one.
    fails(
        &mut sam,
        json!({"do": "near_check", "hello": "AAAA", "secret": secret}),
        "bad_hello",
    );
    assert_eq!(
        ok(&mut nora, json!({"do": "status"}))["copy_state"],
        "filled"
    );
    assert_eq!(
        ok(&mut nora, json!({"do": "files_owed"}))["files"],
        json!([])
    );
    // A backup, sealed to the recovery key: its length and hash for wherever the app keeps it.
    let backup = w.folder("sam").join("riveras.backup");
    let b = ok(&mut sam, json!({"do": "write_backup", "path": backup}));
    assert_eq!(
        b["length"].as_u64(),
        Some(std::fs::metadata(&backup).unwrap().len())
    );
    assert!(b["records"].as_u64().unwrap() > 0);
    let info = ok(&mut jo, json!({"do": "backup_info", "path": backup}));
    assert_eq!(
        (
            info["maker_belongs"].clone(),
            info["this_household"].clone()
        ),
        (json!(true), json!(true))
    );
    // Sealed to the household's current recovery words.
    assert_eq!(info["current_key"], json!(true));
    fails(
        &mut jo,
        json!({"do": "load_backup", "path": backup, "words": "not words"}),
        "bad_recovery_code",
    );
    // New words: the backup was written before them, and says so before it's loaded.
    ok(&mut sam, json!({"do": "set_recovery", "id": "words-again"}));
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    let info = ok(&mut jo, json!({"do": "backup_info", "path": backup}));
    assert_eq!(
        (info["this_household"].clone(), info["current_key"].clone()),
        (json!(true), json!(false))
    );
}

#[test]
fn a_recovered_calendar_must_still_belong_to_the_same_person() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let first = ok(&mut sam, json!({"do":"status"}));
    let sender = &first["device"];
    let invite = ok(&mut sam, json!({"do":"invite", "adult":true}))["invite"].clone();
    let mut replacement = w.device("new");
    ok(
        &mut replacement,
        json!({"do":"join","invite":invite,"person":first["person"],"device_name":"New phone"}),
    );
    let visibility = |v: &str| json!({"do":"set_shown_as","key":"old","shown_as":v});
    ok(&mut sam, visibility("busy_only"));
    ok(
        &mut sam,
        json!({"do":"take_calendar_reading","reading":reading("old","Work",json!([]))}),
    );
    settle(&mut [&mut sam, &mut jo, &mut replacement]);
    let matches = json!({"do":"likely_calendar_matches","local":[{"key":"new","name":"Work","account":"iCloud"}]});
    let offered = ok(&mut replacement, matches.clone())["matches"][0].clone();
    assert_eq!(offered["restore_from"], *sender);
    assert!(ok(&mut jo, matches.clone())["matches"][0]
        .get("restore_from")
        .is_none());
    let recover = json!({"do":"take_over_calendar","calendar":offered["calendar"],"key":"new","restore_from":sender});
    fails(&mut jo, recover.clone(), "record_changed");

    ok(&mut sam, visibility("off"));
    settle(&mut [&mut sam, &mut jo, &mut replacement]);
    assert!(ok(&mut replacement, matches)["matches"][0]
        .get("restore_from")
        .is_none());
    fails(&mut replacement, recover.clone(), "record_changed");
    assert_eq!(
        ok(&mut replacement, json!({"do":"calendars"}))["calendars"][0]["sent_by"],
        *sender
    );
    ok(&mut sam, visibility("busy_only"));
    settle(&mut [&mut sam, &mut jo, &mut replacement]);
    let mut malformed = recover.clone();
    malformed["restore_from"] = Json::Null;
    fails(&mut replacement, malformed, "bad_argument");
    ok(&mut replacement, recover);
    assert_eq!(
        ok(&mut replacement, json!({"do":"shown_as","key":"new"}))["shown_as"],
        "busy_only"
    );
    settle(&mut [&mut sam, &mut jo, &mut replacement]);
    let new_sender = ok(&mut replacement, json!({"do":"status"}))["device"].clone();
    for device in [&mut sam, &mut jo, &mut replacement] {
        assert_eq!(
            ok(device, json!({"do":"calendars"}))["calendars"][0]["sent_by"],
            new_sender
        );
    }
}
