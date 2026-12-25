//! Request identity covers every REST write sharing the token's namespace.
use super::completion::enabled;
use super::*;

#[test]
fn retry_binds_the_request_and_keeps_the_original_day() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let a = add_todo(&mut sam, "Post letters");
    let b = add_todo(&mut sam, "Collect mail");
    let mut device = joined_hub(&w, &mut sam, "hub");
    sam_lets_hub_device(
        &mut sam,
        &mut device,
        NodeSettingsChange {
            write_todos: Some(true),
            write_lists: Some(true),
            ..Default::default()
        },
    );
    let (t, toml) = tokens();
    let config = |block: &str| {
        hub_config(
            &w.dir.path().join("hub"),
            &format!("[api]\nenabled = true\n[writes]\ntodos = true\nlists = true\n{block}"),
        )
    };
    let cfg = config(&toml);
    let hub = RunningHub::start(&w, device, &cfg);
    let path = format!("/api/v1/todos/{a}/done");
    let first = post_keyed(&hub, &path, &t.writer, "letters", json!({"by":"Sam"}));
    assert_eq!(first.status, 200);
    assert_eq!(body(&first)["on"], "2026-11-28");
    drop(hub.stop());
    w.advance(86_400_000);
    let hub = RunningHub::start(&w, w.hub("hub"), &cfg);
    let retry = post_keyed(&hub, &path, &t.writer, "letters", json!({"by":" sam "}));
    assert_eq!(retry.status, 200);
    assert_eq!(body(&retry)["on"], "2026-11-28");
    assert_eq!(body(&retry)["changed"], false);
    assert_eq!(body(&retry)["already_done"], true);
    for (other, request) in [
        (path.clone(), json!({})),
        (path, json!({"by":"Sam", "on":"2026-11-29"})),
        (format!("/api/v1/todos/{b}/done"), json!({"by":"Sam"})),
        ("/api/v1/todos".to_owned(), json!({"title":"Twice"})),
        (
            "/api/v1/lists/groceries/items".to_owned(),
            json!({"text":"Pears"}),
        ),
    ] {
        let mismatch = post_keyed(&hub, &other, &t.writer, "letters", request);
        assert_eq!(mismatch.status, 409, "{}", body(&mismatch));
    }
    let local = hub.stop();
    assert_eq!(local.store().todo_ticks(&a).unwrap().len(), 1);
    assert_eq!(local.store().todo_ticks(&b).unwrap().len(), 0);
    drop(local);
    // The same display name with a new credential does not own the old receipt.
    let (replacement, block) = tokens();
    let hub = RunningHub::start(&w, w.hub("hub"), &config(&block));
    let retry = post_keyed(
        &hub,
        &format!("/api/v1/todos/{a}/done"),
        &replacement.writer,
        "letters",
        json!({"by":"Sam"}),
    );
    assert_eq!(retry.status, 409);
    assert_eq!(hub.stop().store().todo_ticks(&a).unwrap().len(), 1);
}

#[test]
fn the_key_is_bound_to_the_normalized_operation_and_its_target() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (hub, t) = enabled(&w, &mut sam);
    let send = |path, key, request| post_keyed(&hub, path, &t.writer, key, request);
    let tasks = "/api/v1/todos";
    let list = "/api/v1/lists/groceries/items";
    let first = send(
        tasks,
        "one",
        json!({"title":"  Send card ", "due":"2026-12-03"}),
    );
    assert_eq!(first.status, 201);
    let retry = send(
        tasks,
        "one",
        json!({"due":"2026-12-03","title":"Send card","note":" "}),
    );
    assert_eq!(retry.status, 200);
    assert_eq!(body(&retry)["id"], body(&first)["id"]);
    assert_eq!(body(&retry)["repeated"], true);
    let added = send(list, "two", json!({"text":"Pears"}));
    assert_eq!(added.status, 201);
    assert_eq!(send(list, "two", json!({"items":[" Pears "]})).status, 200);
    let item = format!("{list}/Pears/tick");
    assert_eq!(send(&item, "three", json!({})).status, 200);
    assert_eq!(send(&item, "three", json!({"ticked":true})).status, 200);
    for (target, key, request) in [
        (tasks, "one", json!({"title":"Send card"})),
        (
            tasks,
            "one",
            json!({"title":"Send card","due":"2026-12-04"}),
        ),
        (tasks, "one", json!({"title":"Call Jo","due":"2026-12-03"})),
        (list, "one", json!({"text":"Send card"})),
        (list, "two", json!({"text":"Milk"})),
        (item.as_str(), "two", json!({})),
        (tasks, "three", json!({"title":"Pears"})),
        (item.as_str(), "three", json!({"ticked":false})),
    ] {
        let got = send(target, key, request);
        assert_eq!(
            got.status,
            409,
            "confused {key} and {target}: {}",
            body(&got)
        );
    }
    let local = hub.stop();
    let (to_get, ticked) = groceries_items(&local);
    assert!(to_get.is_empty());
    assert_eq!(ticked, vec!["Pears"]);
    assert!(!todo_titles(&local).contains(&"Call Jo".to_owned()));
}

#[test]
fn an_unbound_earlier_key_cannot_authorize_a_second_save_or_an_unproven_reply() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (hub, t) = enabled(&w, &mut sam);
    // A 736d0901 hub wrote only the token. Reproduce that exact local format.
    let before = hub
        .ctx
        .on_device(Duration::from_secs(5), |d| {
            d.store_mut()
                .save_with(
                    Who::actor("Via Home Hub API (home-assistant)"),
                    Kind::Add,
                    vec![Write::add(
                        "todo",
                        [
                            ("title", Value::text("Send card")),
                            ("status", Value::text("open")),
                        ],
                    )],
                    &SaveOptions::token("hub-api:home-assistant:old"),
                )
                .unwrap()
        })
        .unwrap();
    for title in ["Send card", "Duplicate"] {
        let reply = post_keyed(
            &hub,
            "/api/v1/todos",
            &t.writer,
            "old",
            json!({"title":title}),
        );
        assert_eq!(reply.status, 409);
        assert!(!body(&reply).to_string().contains(&before.ids[0].to_text()));
    }
    let local = hub.stop();
    let titles = todo_titles(&local);
    assert_eq!(titles.iter().filter(|s| *s == "Send card").count(), 1);
    assert!(!titles.contains(&"Duplicate".to_owned()));
}

#[test]
fn a_parent_that_becomes_private_blocks_the_waiting_item_and_its_retry() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let who = Who::person(sam_id());
    let opts = SaveOptions::default();
    let list = sam
        .store_mut()
        .add_list(&who, "Supplies", None, &opts)
        .unwrap()
        .id;
    sam.store_mut()
        .add_list_items(&who, &list, &["Milk".to_owned()], &opts)
        .unwrap();
    let (hub, t) = enabled(&w, &mut sam);
    let path = format!("/api/v1/lists/{list}/items/Milk/tick");
    let result =
        super::completion::while_queued(&hub, &mut sam, &t.writer, &path, json!({}), |d| {
            d.store_mut()
                .save(
                    who,
                    Kind::Edit,
                    vec![Write::set(
                        "list",
                        list.clone(),
                        [("private", Value::Bool(true))],
                    )],
                )
                .unwrap();
        });
    assert_eq!(result.status, 404);
    assert_eq!(
        post_keyed(&hub, &path, &t.writer, "queued", json!({})).status,
        404
    );
    let local = hub.stop();
    let view = local.store().list(&list).unwrap().unwrap();
    assert!(view.ticked.is_empty());
    assert_eq!(view.to_get.len(), 1);
}

#[test]
fn a_task_that_has_since_become_private_withholds_its_original_receipt() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (hub, t) = enabled(&w, &mut sam);
    let make = || {
        post_keyed(
            &hub,
            "/api/v1/todos",
            &t.writer,
            "task",
            json!({"title":"Send card"}),
        )
    };
    let made = make();
    assert_eq!(made.status, 201);
    let todo = RowId::parse(body(&made)["id"].as_str().unwrap()).unwrap();
    sam_sees(&mut sam, "task", |d| {
        d.store().row("todo", &todo).unwrap().is_some()
    });
    sam.store_mut()
        .save(
            Who::person(sam_id()),
            Kind::Edit,
            vec![Write::set(
                "todo",
                todo.clone(),
                [("private", Value::Bool(true))],
            )],
        )
        .unwrap();
    sam.sync().unwrap();
    eventually("task hidden", || {
        !titles(&body(&get(&hub, "/api/v1/todos", &t.writer)), "todos")
            .contains(&"Send card".to_owned())
    });
    let replay = make();
    assert_eq!(replay.status, 404);
    assert!(!body(&replay).to_string().contains(&todo.to_text()));
    let local = hub.stop();
    assert_eq!(
        todo_titles(&local)
            .iter()
            .filter(|s| *s == "Send card")
            .count(),
        1
    );
}
