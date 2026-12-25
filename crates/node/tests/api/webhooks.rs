//! Nothing on the wire is inferred from a lookup failure. The second valid
//! event is a barrier so an empty receiver cannot make the test pass.
#[path = "webhooks/subscriptions.rs"]
mod subscriptions;

use super::*;
use homefellow_core::{NewTodo, Store};
use std::sync::{mpsc, Mutex};

fn watching(w: &World, sam: &mut Device, target: &MockHttp) -> RunningHub {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("receiver.secret");
    std::fs::write(&path, "riveras-receiver").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let (hub, _) = start(
        w,
        sam,
        "",
        &format!(
            r#"
[[webhooks]]
name = "receiver"
url = "{}/receiver"
secret_file = "{}"
events = ["list.item_added","list.item_ticked","todo.added","todo.completed","contact.changed","chore.ticked"]
"#,
            target.url(),
            path.display()
        ),
    );
    hub.wait_for(10, |h| h.syncs >= 2);
    hub
}

fn make_private(s: &mut Store, table: &'static str, row: &RowId, yes: bool) {
    s.save(
        Who::person(sam_id()),
        Kind::Edit,
        vec![Write::set(
            table,
            row.clone(),
            [("private", Value::Bool(yes))],
        )],
    )
    .unwrap();
}

fn add(s: &mut Store, list: &RowId, item: &str) -> RowId {
    s.add_list_items(
        &Who::person(sam_id()),
        list,
        &[item.to_owned()],
        &SaveOptions::default(),
    )
    .unwrap()
    .id
}

fn todo(s: &mut Store, title: &str) -> homefellow_core::Done {
    s.add_todo(
        &sam_id(),
        &NewTodo {
            title: title.to_owned(),
            ..Default::default()
        },
        &SaveOptions::default(),
    )
    .unwrap()
}

#[test]
fn webhooks_require_live_parents_and_never_replay_private_history() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let target = receiver(|_| 200);
    let hub = watching(&w, &mut sam, &target);
    let who = Who::person(sam_id());
    let opts = &SaveOptions::default();
    let s = sam.store_mut();
    let parent = s.add_list(&who, "Presents", None, opts).unwrap();
    add(s, &parent.id, "Birthday card");
    s.undo(parent.entry.unwrap(), sam_id()).unwrap();
    let gifts = s.add_list(&who, "Gifts", None, opts).unwrap().id;
    make_private(s, "list", &gifts, true);
    add(s, &gifts, "Bicycle");
    make_private(s, "list", &gifts, false);
    let task = todo(s, "Wrap the bicycle");
    make_private(s, "todo", &task.id, true);
    make_private(s, "todo", &task.id, false);
    let groceries = homefellow_core::family_lists::groceries_id();
    let gone = add(s, &groceries, "Bread");
    s.remove_list_item(&who, &gone, opts).unwrap();
    let undone = todo(s, "Order the cake");
    s.undo(undone.entry.unwrap(), sam_id()).unwrap();
    add(s, &groceries, "Pears");
    sam.sync().unwrap();
    eventually("shared item reaches receiver", || {
        target.requests().iter().any(|r| {
            serde_json::from_slice::<Json>(&r.body).unwrap()["data"]["item"]["text"] == "Pears"
        })
    });
    hub.stop();
    assert_eq!(target.requests().len(), 1);
}

#[derive(Copy, Clone, Debug)]
enum Withdraw {
    MakePrivate,
    UndoParent,
    RemoveItem,
    DisableLists,
    DisableThenRestore,
    RenameParent,
    LookupFailed,
}

#[test]
fn webhooks_cancel_retry_and_waiting_delivery_on_private_list() {
    withdraw(Withdraw::MakePrivate);
}

#[test]
fn webhooks_cancel_retry_and_waiting_delivery_on_parent_undo() {
    withdraw(Withdraw::UndoParent);
}

#[test]
fn webhooks_cancel_retry_and_waiting_delivery_on_item_removal() {
    withdraw(Withdraw::RemoveItem);
}

#[test]
fn webhooks_cancel_retry_and_waiting_delivery_on_disabled_app() {
    withdraw(Withdraw::DisableLists);
}

#[test]
fn webhooks_cancel_retry_and_waiting_delivery_on_app_restart() {
    withdraw(Withdraw::DisableThenRestore);
}

#[test]
fn webhooks_cancel_retry_and_waiting_delivery_on_payload_change() {
    withdraw(Withdraw::RenameParent);
}

#[test]
fn webhooks_cancel_retry_and_waiting_delivery_on_failed_lookup() {
    withdraw(Withdraw::LookupFailed);
}

// Each test owns its household, receiver and the signal that releases
// the first POST. No sleep races the one-second retry window.
fn withdraw(why: Withdraw) {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (release, held) = mpsc::channel();
    let held = Mutex::new(held);
    let target = receiver(move |i| {
        if i == 0 {
            held.lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(8))
                .unwrap();
            503
        } else if i == 1 {
            503
        } else {
            200
        }
    });
    let hub = watching(&w, &mut sam, &target);
    let who = Who::person(sam_id());
    let opts = &SaveOptions::default();
    let s = sam.store_mut();
    s.set_household_app(&sam_id(), "lists", true, opts).unwrap();
    let parent = s.add_list(&who, "Supplies", None, opts).unwrap();
    let first = add(s, &parent.id, "Ribbon");
    let waiting = add(s, &parent.id, "Wrapping paper");
    sam.sync().unwrap();
    eventually("first allowed POST held open", || {
        !target.requests().is_empty()
    });
    let s = sam.store_mut();
    match why {
        Withdraw::MakePrivate => make_private(s, "list", &parent.id, true),
        Withdraw::UndoParent => {
            s.undo(parent.entry.unwrap(), sam_id()).unwrap();
        }
        Withdraw::RemoveItem => {
            for id in [first, waiting] {
                s.remove_list_item(&who, &id, opts).unwrap();
            }
        }
        Withdraw::DisableLists | Withdraw::DisableThenRestore => {
            s.set_household_app(&sam_id(), "lists", false, opts)
                .unwrap();
            if matches!(why, Withdraw::DisableThenRestore) {
                s.set_household_app(&sam_id(), "lists", true, opts).unwrap();
            }
        }
        Withdraw::RenameParent => {
            s.change_list(&who, &parent.id, Some("Supplies for Nora"), None, opts)
                .unwrap();
        }
        Withdraw::LookupFailed => {}
    }
    let barrier = todo(s, "Water the garden").entry.unwrap();
    sam.sync().unwrap();
    eventually("hub has the withdrawal and the next entry", || {
        hub.ctx
            .read(|store| Ok(store.entry(&barrier).unwrap().is_some()))
            .unwrap()
    });
    let fault = matches!(why, Withdraw::LookupFailed).then(|| {
        // On this throwaway hub, inject a read error for every
        // list lookup, including on reopened connections. A virtual
        // column evaluates abs(i64::MIN) on SELECT * and overflows.
        // No stored value or household entry changes.
        let file = homefellow_node::member::store_path(&hub.data_dir);
        let connection = rusqlite::Connection::open_with_flags(
            file,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )
        .unwrap();
        connection
            .execute_batch(
                "ALTER TABLE list ADD COLUMN unreadable AS (abs(-9223372036854775808)) VIRTUAL",
            )
            .unwrap();
        assert!(hub
            .ctx
            .read(|store| Ok(store.row("list", &parent.id).is_err()))
            .unwrap());
        // Other lookups must still work, including on a reopened connection.
        let separate = Store::open(
            homefellow_node::member::store_path(&hub.data_dir),
            w.options(),
        )
        .unwrap();
        assert!(separate.household().unwrap().is_some());
        assert!(separate.row("list", &parent.id).is_err());
        connection
    });
    release.send(()).unwrap();
    // A fresh to-do still reaches the receiver after a failed POST and
    // a full retry interval, including when Lists is disabled.
    eventually("shared task retried", || {
        target
            .requests()
            .iter()
            .filter(|r| r.header("x-homefellow-event") == Some("todo.added"))
            .count()
            >= 2
            || target.requests().len() > 3
    });
    if let Some(connection) = fault {
        connection
            .execute_batch("ALTER TABLE list DROP COLUMN unreadable")
            .unwrap();
        assert!(hub
            .ctx
            .read(|store| Ok(store.row("list", &parent.id).unwrap().is_some()))
            .unwrap());
    }
    let status = serde_json::to_string(&hub.health.snapshot()).unwrap();
    for hidden in ["Ribbon", "Wrapping paper", "Supplies", &parent.id.to_text()] {
        assert!(!status.contains(hidden));
    }
    hub.stop();
    let requests = target.requests();
    let events: Vec<_> = requests
        .iter()
        .map(|r| r.header("x-homefellow-event").unwrap())
        .collect();
    assert_eq!(
        events,
        ["list.item_added", "todo.added", "todo.added"],
        "{why:?}"
    );
    assert_eq!(requests[1].body, requests[2].body);
    assert_eq!(
        requests[1].header("x-homefellow-delivery"),
        requests[2].header("x-homefellow-delivery")
    );
    assert_eq!(
        serde_json::from_slice::<Json>(&requests[0].body).unwrap()["data"]["item"]["text"],
        "Ribbon"
    );
}

#[test]
fn webhooks_include_current_chore_contact_and_task_with_valid_references() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let target = receiver(|_| 200);
    let hub = watching(&w, &mut sam, &target);
    let who = Who::person(sam_id());
    let opts = &SaveOptions::default();
    let day = homefellow_protocol::FullDate::parse("2026-11-28").unwrap();
    let s = sam.store_mut();
    for app in ["chores", "contacts"] {
        s.set_household_app(&sam_id(), app, true, opts).unwrap();
    }
    let nora = RowId::random();
    s.save(
        who.clone(),
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                nora.clone(),
                [
                    ("type", Value::text("person")),
                    ("name", Value::text("Nora")),
                ],
            ),
            Write::set("person", nora.clone(), [("role", Value::text("child"))]),
        ],
    )
    .unwrap();
    let chore = s
        .add_chore(
            &who,
            &homefellow_core::chores::NewChore {
                title: "Feed Biscuit".into(),
                icon: None,
                days: 127,
                stars: 2,
                for_whom: vec![nora.clone()],
            },
            opts,
        )
        .unwrap();
    s.tick_chore(&who, &chore.id, &nora, day, opts).unwrap();
    let card = s
        .add_contact(
            &sam_id(),
            &NewContact {
                label: "The Okafors".into(),
                city: Some("Springfield".into()),
                ..NewContact::default()
            },
            opts,
        )
        .unwrap();
    s.set_contact_tags(
        &sam_id(),
        &card.id,
        &["Neighbours".into(), "School".into()],
        opts,
    )
    .unwrap();
    let task = todo(s, "Walk Biscuit");
    s.tick(&sam_id(), &task.id, day, None, opts).unwrap();
    sam.sync().unwrap();
    eventually("to-do completion reached receiver", || {
        target
            .requests()
            .iter()
            .any(|r| r.header("x-homefellow-event") == Some("todo.completed"))
    });
    hub.stop();
    let events = target
        .requests()
        .iter()
        .map(|r| {
            assert_eq!(
                r.header("x-homefellow-signature-256"),
                Some(signature("riveras-receiver", &r.body).as_str())
            );
            serde_json::from_slice::<Json>(&r.body).unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        events
            .iter()
            .map(|e| e["event"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "chore.ticked",
            "contact.changed",
            "contact.changed",
            "todo.added",
            "todo.completed"
        ]
    );
    assert_eq!(events[0]["data"]["child"]["name"], "Nora");
    assert_eq!(events[0]["data"]["stars"], 2);
    assert_eq!(
        events[1]["data"],
        json!({"contact":{"id":card.id,"label":"The Okafors"}})
    );
    assert_eq!(events[2]["data"], events[1]["data"]);
    assert_eq!(events[4]["data"]["done_by"]["name"], "Sam");
    assert_eq!(events[4]["data"]["on"], "2026-11-28");
}

#[test]
fn webhooks_revalidate_each_delivery_in_one_batch() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let target = receiver(|_| 200);
    let hub = watching(&w, &mut sam, &target);
    let before = hub.health.snapshot().syncs;
    let started = Instant::now();
    let mut items: Vec<_> = (1..=24).map(|n| format!("Seed packet {n}")).collect();
    sam.store_mut()
        .add_list_items(
            &Who::person(sam_id()),
            &homefellow_core::family_lists::groceries_id(),
            &items,
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    eventually("whole batch received", || {
        target.requests().len() >= items.len()
    });
    let syncs = hub.health.snapshot().syncs - before;
    eprintln!("Hub syncs during the 24-item POST batch = {syncs}");
    // This fixture polls every 200 ms. Allow initial catch-up and a
    // final poll, but never start a fresh sync for every POST.
    let polls = started.elapsed().as_millis() / 200;
    assert!(
        u128::from(syncs) <= polls + 3,
        "{syncs} syncs in {polls} polling intervals"
    );
    hub.stop();
    let mut delivered = target
        .requests()
        .iter()
        .map(|r| {
            serde_json::from_slice::<Json>(&r.body).unwrap()["data"]["item"]["text"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    delivered.sort();
    items.sort();
    assert_eq!(delivered, items);
}
