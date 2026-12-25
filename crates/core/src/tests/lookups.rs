//! Ask's lookups over the Riveras: loose arguments, what each matched, sizes capped, and nothing from a table
//! kept on this device only.

use homefellow_protocol::{FullDate, Length, Value};
use serde_json::json;

use super::harness::{jo, sam, World};
use super::home::{add, day, dog, none, person, provider};
use super::todos::event;
use crate::edits::Field;
use crate::home::{KindFields, VehicleFields};
use crate::lookups::{Answer, LOOKUPS, MAX_ANSWER};
use crate::todos::{NewTodo, Timing};
use crate::{EntityChange, StoredEvents, Write};

fn riveras() -> (World, FullDate) {
    let mut w = World::new(&[jo()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let jo_p = person(&mut w, 0, "Jo");
    let eli = person(&mut w, 0, "Eli");
    let paws = provider(&mut w, 0, "Paws & Claws", "vet");
    w.store(0)
        .add_use(&jo(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    w.store(0)
        .add_use(&jo(), Some(&biscuit), &paws, "groomer", &none())
        .unwrap();
    let honda = add(
        &mut w,
        0,
        "the Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            plate: Field::Set("ABC 123".into()),
            vin: Field::Set("1HGCM82633A004352".into()),
            ..Default::default()
        }),
    );
    let fix = EntityChange {
        fields: Some(KindFields::Vehicle(VehicleFields {
            plate: Field::Set("ABC 124".into()),
            ..Default::default()
        })),
        ..Default::default()
    };
    w.store(0)
        .change_entity(&sam(), &honda, &fix, &none())
        .unwrap();
    w.store(0)
        .set_detail(
            &jo(),
            &biscuit,
            "microchip",
            &Value::text("985112004"),
            &none(),
        )
        .unwrap();
    w.store(0)
        .add_note(
            &jo(),
            &biscuit,
            day("2026-10-03"),
            "Groomed. Asked for a shorter cut next time.",
            &none(),
        )
        .unwrap();
    let furnace = add(
        &mut w,
        0,
        "the furnace",
        KindFields::empty(crate::EntityType::Appliance),
    );
    w.store(0)
        .add_note(
            &sam(),
            &furnace,
            day("2026-11-03"),
            "Serviced, $180",
            &none(),
        )
        .unwrap();
    let groom = w
        .store(0)
        .add_todo(
            &jo_p,
            &NewTodo {
                title: "Take Biscuit to the groomer".into(),
                who: Some(jo_p.clone()),
                about: vec![biscuit.clone()],
                timing: Timing::Repeats {
                    every: Length::parse("P8W").unwrap(),
                    first_due: None,
                },
                last_done: Some(day("2026-10-03")),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(0)
        .add_todo(
            &jo(),
            &NewTodo {
                title: "Book Biscuit's grooming".into(),
                about: vec![biscuit.clone()],
                timing: Timing::BeforeTodo {
                    todo: groom,
                    days_before: 14,
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.store(0)
        .add_todo(
            &jo(),
            &NewTodo {
                title: "Buy stamps".into(),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let dentist = event(&mut w, 0, "Dentist", "2026-11-05T09:00", "2026-11-05T10:00");
    w.save(
        0,
        homefellow_protocol::Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", Value::from(&dentist)),
                ("entity", Value::from(&eli)),
            ],
        )],
    );
    event(&mut w, 0, "Soccer", "2026-11-07T10:00", "2026-11-07T11:00");
    (w, day("2026-11-02"))
}

fn ask(w: &World, name: &str, args: serde_json::Value, today: FullDate) -> Answer {
    let store = &w.devices[0].store;
    let a = store
        .lookup(name, &args, today, &StoredEvents(store))
        .unwrap();
    assert!(
        a.to_text().len() <= MAX_ANSWER,
        "{name} answered {} bytes",
        a.to_text().len()
    );
    a
}

#[test]
fn when_was_biscuit_last_groomed() {
    let (w, today) = riveras();
    // Matched by whole words: the model passes the words the to-do uses ("groomer"), not other forms of them.
    let a = ask(&w, "last_done", json!({ "what": "Biscuit groomer" }), today);
    assert_eq!(
        a.matched.as_deref(),
        Some("Biscuit groomer → Take Biscuit to the groomer")
    );
    assert_eq!(a.result["last_done"], "2026-10-03");
    assert_eq!(a.result["by"], "Jo");
    assert_eq!(a.result["next_due"], "the week of 2026-11-23");
    assert_eq!(a.result["before_it"]["title"], "Book Biscuit's grooming");
    assert_eq!(a.result["before_it"]["due"], "2026-11-14");
    // A bare string, or another name for the argument, works too.
    assert_eq!(
        ask(&w, "last_done", json!("Biscuit groomed"), today).result["last_done"],
        "2026-10-03"
    );
    assert_eq!(
        ask(&w, "last_done", json!({ "task": "groomer" }), today).result["todo"],
        "Take Biscuit to the groomer"
    );
    // Nothing to-do-like: the latest matching note answers.
    let a = ask(
        &w,
        "last_done",
        json!({ "what": "furnace serviced" }),
        today,
    );
    assert_eq!(a.result["note_on"], "2026-11-03");
    assert!(ask(&w, "last_done", json!({}), today).result["note"].is_string());
}

#[test]
fn find_and_read_an_entity() {
    let (w, today) = riveras();
    let a = ask(&w, "find_entity", json!({ "name": "the vet" }), today);
    assert_eq!(a.result[0]["name"], "Paws & Claws");
    assert_eq!(
        ask(&w, "find_entity", json!("the car"), today).result[0]["name"],
        "the Honda"
    );
    assert_eq!(
        ask(&w, "find_entity", json!({ "query": "zebra" }), today).result,
        json!([])
    );
    let page = ask(&w, "entity_page", json!({ "entity": "biscuit" }), today);
    assert_eq!(page.matched.as_deref(), Some("biscuit → Biscuit"));
    assert_eq!(page.result["details"]["Microchip"], "985112004");
    assert_eq!(page.result["details"]["Kind"], "Dog");
    assert_eq!(
        page.result["providers"],
        json!(["Paws & Claws (groomer)", "Paws & Claws (vet)"])
    );
    assert_eq!(page.result["notes"][0]["on"], "2026-10-03");
    let honda = ask(&w, "entity_page", json!("the Honda"), today);
    assert_eq!(honda.result["details"]["VIN"], "••••4352");
    let paws = ask(&w, "entity_page", json!("Paws and Claws"), today);
    assert_eq!(
        paws.result["looks_after"],
        json!(["Biscuit (groomer)", "Biscuit (vet)"])
    );
}

#[test]
fn events_todos_and_history() {
    let (w, today) = riveras();
    let a = ask(&w, "events_between", json!({ "from": "this week" }), today);
    assert_eq!(a.matched.as_deref(), Some("2026-11-02 to 2026-11-08"));
    let titles: Vec<&str> = a.result["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Dentist", "Soccer"]);
    assert_eq!(a.result["events"][0]["for"], json!(["Eli"]));
    assert_eq!(a.result["events"][0]["time"], "09:00");
    let eli = ask(
        &w,
        "events_between",
        json!({ "from": "2026-11-01", "to": "2026-11-30", "about": "Eli" }),
        today,
    );
    assert_eq!(eli.result["events"].as_array().unwrap().len(), 1);
    // Reversed dates are put in order; a long span is cut, and says so.
    let long = ask(
        &w,
        "events_between",
        json!({ "from": "2027-12-31", "to": "2026-01-01" }),
        today,
    );
    assert!(long.result["note"].is_string());
    assert!(
        ask(&w, "events_between", json!({ "from": "someday" }), today).result["note"].is_string()
    );

    let open = ask(&w, "todos", json!({}), today);
    assert_eq!(open.result["todos"].as_array().unwrap().len(), 3);
    let soon = ask(
        &w,
        "todos",
        json!({ "which": "due_soon" }),
        day("2026-11-10"),
    );
    let titles: Vec<&str> = soon.result["todos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Book Biscuit's grooming"]);
    let about = ask(&w, "todos", json!({ "about": "the dog" }), today);
    assert_eq!(about.matched.as_deref(), Some("open, about Biscuit"));
    assert_eq!(about.result["todos"].as_array().unwrap().len(), 2);

    let h = ask(
        &w,
        "history",
        json!({ "name": "the Honda", "field": "plate" }),
        today,
    );
    assert_eq!(h.matched.as_deref(), Some("the Honda → the Honda, Plate"));
    let changes = h.result["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(
        (
            changes[0]["value"].as_str(),
            changes[0]["who"].as_str(),
            changes[0]["is"].as_str()
        ),
        (Some("ABC 124"), Some("someone"), Some("current"))
    );
    assert_eq!(changes[1]["is"], "replaced");
    let chip = ask(
        &w,
        "history",
        json!({ "name": "Biscuit", "detail": "microchip number" }),
        today,
    );
    assert_eq!(chip.result["changes"][0]["value"], "985112004");
    let fields = ask(&w, "history", json!({ "name": "Biscuit" }), today);
    assert!(fields.result["fields"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == "Microchip"));
    let vin = ask(
        &w,
        "history",
        json!({ "name": "the Honda", "field": "vin" }),
        today,
    );
    assert_eq!(vin.result["changes"][0]["value"], "••••4352");
}

#[test]
fn unknown_lookups_and_huge_households_still_answer_within_the_cap() {
    let (mut w, today) = riveras();
    assert!(
        ask(&w, "delete_everything", json!({}), today).result["note"]
            .as_str()
            .unwrap()
            .contains("entity_page")
    );
    for i in 0..300 {
        w.store(0)
            .add_todo(
                &jo(),
                &NewTodo {
                    title: format!("Chore number {i} with a fairly long title to fill the answer"),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
    }
    let a = ask(&w, "todos", json!({}), today);
    assert!(a.truncated);
    for l in LOOKUPS {
        ask(
            &w,
            l.name,
            json!({ "name": "Biscuit", "what": "Biscuit", "field": "name" }),
            today,
        );
        ask(&w, l.name, json!(null), today);
        ask(&w, l.name, json!(["odd"]), today);
        ask(&w, l.name, json!({ "name": "x".repeat(100_000) }), today);
    }
}

#[test]
fn nothing_from_a_table_kept_on_this_device_only() {
    let (mut w, today) = riveras();
    const SECRET: &str = "Biscuit secret-on-this-device";
    w.store(0).local_set("ask.model", SECRET).unwrap();
    let conn = &w.devices[0].store.conn;
    conn.execute(
        r#"INSERT INTO "chat" ("id", "title", "started_at") VALUES ('c1', ?1, '2026-11-01')"#,
        [SECRET],
    )
    .unwrap();
    conn.execute(r#"INSERT INTO "chat_message" ("id", "chat", "from", "text", "at") VALUES ('m1', 'c1', 'person', ?1, '2026-11-01')"#, [SECRET]).unwrap();
    conn.execute(
        r#"INSERT INTO "notification" ("id", "todo", "fires_at") VALUES (?1, 'x', 'y')"#,
        [SECRET],
    )
    .unwrap();
    let questions = [
        ("find_entity", json!("secret")),
        ("entity_page", json!("Biscuit")),
        ("events_between", json!({ "from": "this month" })),
        ("todos", json!({ "about": "Biscuit" })),
        ("last_done", json!("secret device")),
        ("history", json!({ "name": "Biscuit", "field": "name" })),
    ];
    for (name, args) in questions {
        let text = ask(&w, name, args, today).to_text();
        assert!(
            !text.contains("secret-on-this-device"),
            "{name} leaked: {text}"
        );
    }
}
