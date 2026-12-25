//! A receiver may catch up across restart only while that exact subscription continues.
use super::*;
use homefellow_core::family_lists::groceries_id;
use homefellow_node::webhooks::CURSOR_SETTING;

fn routes(hub: &Hub, receiver: &MockHttp, name: &str, events: &[&str]) -> String {
    let secret = hub.data_dir.join("receiver.secret");
    std::fs::write(&secret, "riveras-receiver").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    format!(
        r#"
[[webhooks]]
name = "{name}"
url = "{}/receiver"
secret_file = "{}"
events = {events:?}
"#,
        receiver.url(),
        secret.display()
    )
}

fn run(w: &World, hub: Hub, extra: &str) -> RunningHub {
    let cfg = hub_config(&hub.data_dir, extra);
    let running = RunningHub::start(w, hub, &cfg);
    running.wait_for(10, |h| h.syncs >= 2 && h.consecutive_errors == 0);
    running
}

fn delivered(target: &MockHttp) -> Vec<String> {
    target
        .requests()
        .iter()
        .map(|request| {
            let item = serde_json::from_slice::<Json>(&request.body).unwrap();
            item["data"]["item"]["text"].as_str().unwrap().to_owned()
        })
        .collect()
}

fn send(sam: &mut Device, text: &str) {
    add(sam.store_mut(), &groceries_id(), text);
    sam.sync().unwrap();
}

fn barrier(sam: &mut Device, target: &MockHttp) {
    send(sam, "Pears");
    eventually("delivery after activation", || {
        delivered(target).iter().any(|text| text == "Pears")
    });
}

#[test]
fn disabled_webhooks_leave_no_backlog_for_reactivation() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let target = receiver(|_| 200);
    let on = routes(&hub, &target, "kitchen", &["list.item_added"]);
    drop(run(&w, hub, &on).stop());
    let off = run(&w, w.hub("hub"), "");
    assert!(off.webhooks().is_none());
    send(&mut sam, "Peaches");
    eventually("manual edit reaches the dormant hub", || {
        off.ctx
            .read(|store| {
                Ok(store
                    .list(&groceries_id())
                    .unwrap()
                    .unwrap()
                    .to_get
                    .iter()
                    .any(|t| t.text == "Peaches"))
            })
            .unwrap()
    });
    drop(off.stop());
    assert!(target.requests().is_empty());
    let again = run(&w, w.hub("hub"), &on);
    barrier(&mut sam, &target);
    again.stop();
    assert_eq!(delivered(&target), ["Pears"]);
}

#[test]
fn subscriptions_are_bound_to_recipient_and_event_across_restart() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let keep = receiver(|_| 200);
    let old = receiver(|_| 200);
    let moved = receiver(|_| 200);
    let added = receiver(|_| 200);
    let stable = routes(&hub, &keep, "kitchen", &["list.item_added"]);
    let before = stable.clone()
        + &routes(&hub, &old, "door", &["list.item_added"])
        + &routes(&hub, &added, "hall", &["list.item_ticked"]);
    drop(run(&w, hub, &before).stop());
    send(&mut sam, "Milk");
    let hub = w.hub("hub");
    let after = stable
        + &routes(&hub, &moved, "door", &["list.item_added"])
        + &routes(
            &hub,
            &added,
            "hall",
            &["list.item_ticked", "list.item_added"],
        );
    let running = run(&w, hub, &after);
    barrier(&mut sam, &added);
    running.stop();
    assert_eq!(delivered(&keep), ["Milk", "Pears"]);
    assert!(old.requests().is_empty());
    assert_eq!(delivered(&moved), ["Pears"]);
    assert_eq!(delivered(&added), ["Pears"]);
}

#[test]
fn an_unbound_webhook_cursor_starts_from_a_fresh_point() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let mut hub = joined_hub(&w, &mut sam, "hub");
    let target = receiver(|_| 200);
    let on = routes(&hub, &target, "kitchen", &["list.item_added"]);
    hub.device
        .store_mut()
        .local_set(CURSOR_SETTING, "0")
        .unwrap();
    send(&mut sam, "Plums");
    let running = run(&w, hub, &on);
    barrier(&mut sam, &target);
    let device = running.stop();
    assert_eq!(delivered(&target), ["Pears"]);
    let cursor = device.store().local_get(CURSOR_SETTING).unwrap().unwrap();
    for text in [
        "kitchen",
        "receiver",
        "list.item_added",
        &target.url(),
        "Plums",
        "Pears",
    ] {
        assert!(!cursor.contains(text));
    }
}

#[test]
fn a_secret_change_retires_the_cursor_even_if_startup_stops_offline() {
    use homefellow_node::context::HubContext;
    use homefellow_node::supervisor::{Control, HealthHandle, Tick};
    use homefellow_node::webhooks::Webhooks;

    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let target = receiver(|_| 200);
    let on = routes(&hub, &target, "kitchen", &["list.item_added"]);
    let device = run(&w, hub, &on).stop();
    assert!(device.store().local_get(CURSOR_SETTING).unwrap().is_some());
    drop(device);
    send(&mut sam, "Milk");

    let mut hub = w.hub("hub");
    let config = hub_config(&hub.data_dir, &on);
    let ctx = HubContext::new(
        config.store_path(),
        w.options(),
        hub.keys.clone(),
        Control::new(),
        HealthHandle::default(),
    );
    let file = hub.data_dir.join("receiver.secret");
    std::fs::write(&file, "rotated-receiver").unwrap();
    let hooks = Webhooks::configure(&config, ctx, &mut hub.device)
        .unwrap()
        .unwrap();
    let mut tick = hooks.tick_hook();
    for status in [Tick::Offline, Tick::More, Tick::Failed] {
        tick(&mut hub.device, &status);
        assert!(hub
            .device
            .store()
            .local_get(CURSOR_SETTING)
            .unwrap()
            .is_none());
    }
    hooks.stop();
    drop((tick, hub));
    std::fs::write(file, "riveras-receiver").unwrap();
    let running = run(&w, w.hub("hub"), &on);
    barrier(&mut sam, &target);
    running.stop();
    assert_eq!(delivered(&target), ["Pears"]);
}
