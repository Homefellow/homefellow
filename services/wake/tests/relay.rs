//! The relay under `wrangler dev` (the test build), against the scripted stand-in for Apple. Run by check.sh;
//! ignored by a plain `cargo test`, since they need it.

mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::*;
use homefellow_wake_client::{ApnsEnvironment, PushAddress, Refusal, UnregisterRequest};

/// Long enough for a push that's coming to have come.
const SETTLE: Duration = Duration::from_millis(1500);

fn refusal(a: &Answer) -> Refusal {
    serde_json::from_str(&a.body).unwrap_or_else(|_| panic!("not a refusal: {a:?}"))
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_ring_becomes_one_empty_background_push_with_the_right_headers() {
    let apple = Apple::get();
    // No namespace: the deployed shape.
    for (environment, service) in [
        (ApnsEnvironment::Sandbox, "sandbox"),
        (ApnsEnvironment::Production, "production"),
    ] {
        let push = apns(environment);
        let wake = wake_address(None, None, &push);
        assert!(wake.starts_with(&format!("{}/w/", relay())), "{wake}");
        assert_eq!(ring(None, None, &wake).status, 204);
        let got = apple.wait_for(push.token(), 1, Duration::from_secs(10));
        assert_eq!(got.len(), 1, "one push");
        let p = &got[0];
        assert_eq!(p.service, service);
        assert_eq!(p.method, "POST");
        assert_eq!(p.token_check, Ok(()));
        let h = |name: &str| p.headers.get(name).map(String::as_str);
        assert_eq!(h("apns-topic"), Some(TOPIC));
        assert_eq!(h("apns-push-type"), Some("background"));
        assert_eq!(h("apns-priority"), Some("5"));
        assert_eq!(h("apns-collapse-id"), Some("wake"));
        assert!(h("apns-expiration")
            .and_then(|e| e.parse::<i64>().ok())
            .is_some_and(|e| e > 0));
        // The whole body: wake in the background, nothing to show, nothing about anyone.
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&p.body).unwrap(),
            serde_json::json!({"aps": {"content-available": 1}})
        );
        assert!(!p.headers.contains_key("apns-id"));
        thread::sleep(SETTLE);
        assert_eq!(apple.pushes(push.token()).len(), 1, "and only one");
    }
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn rings_past_the_burst_are_dropped_silently_and_fold_into_one_push_later() {
    let apple = Apple::get();
    let ns = namespace("rate");
    let config = r#"{"ring_interval_ms": 3000, "ring_burst": 2, "topics": ["org.homefellow.app"]}"#;
    let push = apns(ApnsEnvironment::Sandbox);
    let wake = wake_address(Some(&ns), Some(config), &push);
    let started = Instant::now();
    for _ in 0..6 {
        let a = ring(Some(&ns), Some(config), &wake);
        assert_eq!((a.status, a.body.as_str()), (204, ""));
    }
    // The burst at once.
    let got = apple.wait_for(push.token(), 2, Duration::from_secs(5));
    assert_eq!(got.len(), 2);
    thread::sleep(Duration::from_millis(800));
    assert_eq!(
        apple.pushes(push.token()).len(),
        2,
        "nothing more before the interval"
    );
    // The four held back become one push when the rate allows: about one interval after the first.
    let got = apple.wait_for(push.token(), 3, Duration::from_secs(10));
    assert_eq!(got.len(), 3);
    let late = got[2].at.duration_since(started);
    assert!(late >= Duration::from_millis(2500), "{late:?}");
    assert!(got
        .iter()
        .all(|p| p.headers.get("apns-collapse-id").map(String::as_str) == Some("wake")));
    thread::sleep(Duration::from_secs(4));
    assert_eq!(
        apple.pushes(push.token()).len(),
        3,
        "only one for all those held back"
    );
    // Once quiet again, a ring goes straight through.
    assert_eq!(ring(Some(&ns), Some(config), &wake).status, 204);
    assert_eq!(
        apple
            .wait_for(push.token(), 4, Duration::from_secs(5))
            .len(),
        4
    );
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_dead_token_is_removed_and_the_mailbox_still_sees_2xx() {
    let apple = Apple::get();
    let ns = namespace("dead");
    for (status, reason) in [
        (410, "Unregistered"),
        (400, "BadDeviceToken"),
        (400, "DeviceTokenNotForTopic"),
    ] {
        let push = apns(ApnsEnvironment::Production);
        let wake = wake_address(Some(&ns), None, &push);
        apple.answer(push.token(), status, reason);
        assert_eq!(ring(Some(&ns), None, &wake).status, 204);
        assert_eq!(
            apple
                .wait_for(push.token(), 1, Duration::from_secs(5))
                .len(),
            1
        );
        thread::sleep(SETTLE);
        // Gone: a ring answers the same and pushes nothing.
        assert_eq!(ring(Some(&ns), None, &wake).status, 204);
        thread::sleep(SETTLE);
        assert_eq!(
            apple.pushes(push.token()).len(),
            1,
            "{status} {reason}: removed"
        );
        // And it can't be renewed: registering again gives a new address.
        let again = register(Some(&ns), None, &push, Some(&wake));
        assert_ne!(again.json()["wake"].as_str(), Some(wake.as_str()));
    }
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_push_apple_refuses_for_a_while_is_tried_again_later_with_backoff() {
    let apple = Apple::get();
    let ns = namespace("retry");
    let config = r#"{"ring_burst": 20, "retry_base_ms": 1000, "retry_max_ms": 2000, "retry_tries": 2, "topics": ["org.homefellow.app"]}"#;
    for (status, reason) in [
        (500, "InternalServerError"),
        (503, "ServiceUnavailable"),
        (429, "TooManyRequests"),
    ] {
        let push = apns(ApnsEnvironment::Production);
        let wake = wake_address(Some(&ns), Some(config), &push);
        apple.answer(push.token(), status, reason);
        assert_eq!(ring(Some(&ns), Some(config), &wake).status, 204);
        // The ring, then two tries more with no ring: after about 1 s, then about 2 s more. Then given up.
        let got = apple.wait_for(push.token(), 3, Duration::from_secs(12));
        assert_eq!(got.len(), 3, "{status}: tried again");
        let gap1 = got[1].at.duration_since(got[0].at);
        let gap2 = got[2].at.duration_since(got[1].at);
        assert!(gap1 >= Duration::from_millis(900), "{status}: {gap1:?}");
        assert!(
            gap2 >= Duration::from_millis(1900),
            "{status}: backoff doubles: {gap2:?}"
        );
        thread::sleep(Duration::from_secs(4));
        assert_eq!(
            apple.pushes(push.token()).len(),
            3,
            "{status}: given up after its tries"
        );
        // Kept: once Apple takes pushes again, a ring goes through.
        apple.answer(push.token(), 200, "");
        assert_eq!(ring(Some(&ns), Some(config), &wake).status, 204);
        assert_eq!(
            apple
                .wait_for(push.token(), 4, Duration::from_secs(5))
                .len(),
            4,
            "{status}: kept"
        );
    }
    // A refusal that would only come again (our own mistake, not Apple's state) isn't retried, and keeps the
    // registration.
    let push = apns(ApnsEnvironment::Production);
    let wake = wake_address(Some(&ns), Some(config), &push);
    apple.answer(push.token(), 400, "BadCollapseId");
    assert_eq!(ring(Some(&ns), Some(config), &wake).status, 204);
    thread::sleep(Duration::from_secs(3));
    assert_eq!(apple.pushes(push.token()).len(), 1);
    assert_eq!(ring(Some(&ns), Some(config), &wake).status, 204);
    assert_eq!(
        apple
            .wait_for(push.token(), 2, Duration::from_secs(5))
            .len(),
        2
    );
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_refused_provider_token_pauses_all_sending_and_the_held_push_follows() {
    let apple = Apple::get();
    let ns = namespace("pause");
    let config = r#"{"pause_ms": 4000, "retry_base_ms": 500, "topics": ["org.homefellow.app"]}"#;
    let refused = apns(ApnsEnvironment::Production);
    let other = apns(ApnsEnvironment::Production);
    let refused_wake = wake_address(Some(&ns), Some(config), &refused);
    let other_wake = wake_address(Some(&ns), Some(config), &other);
    apple.answer(refused.token(), 403, "InvalidProviderToken");
    assert_eq!(ring(Some(&ns), Some(config), &refused_wake).status, 204);
    let paused_at = apple.wait_for(refused.token(), 1, Duration::from_secs(5))[0].at;
    // Apple takes the token again by the time the pause ends, so the retry doesn't start another.
    apple.answer(refused.token(), 200, "");
    thread::sleep(Duration::from_millis(300));
    // Paused: another device's ring reaches nothing yet...
    assert_eq!(ring(Some(&ns), Some(config), &other_wake).status, 204);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        apple.pushes(other.token()).len(),
        0,
        "nothing sent in a pause"
    );
    // ...and its push follows when the pause ends.
    let got = apple.wait_for(other.token(), 1, Duration::from_secs(8));
    assert_eq!(got.len(), 1, "the held push follows");
    assert!(
        got[0].at.duration_since(paused_at) >= Duration::from_millis(3800),
        "{:?}",
        got[0].at.duration_since(paused_at)
    );
    let log = std::fs::read_to_string(std::env::var("WAKE_LOG").unwrap()).unwrap();
    assert!(log.contains("alert: sending paused for 4 s: apple answered 403 InvalidProviderToken"));
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn many_429s_pause_all_sending() {
    let apple = Apple::get();
    let ns = namespace("pause429");
    let config = r#"{"pause_ms": 4000, "pause_after_429s": 2, "retry_base_ms": 500, "topics": ["org.homefellow.app"]}"#;
    let (a, b, c) = (
        apns(ApnsEnvironment::Production),
        apns(ApnsEnvironment::Production),
        apns(ApnsEnvironment::Production),
    );
    let (wa, wb, wc) = (
        wake_address(Some(&ns), Some(config), &a),
        wake_address(Some(&ns), Some(config), &b),
        wake_address(Some(&ns), Some(config), &c),
    );
    apple.answer(a.token(), 429, "TooManyRequests");
    apple.answer(b.token(), 429, "TooManyRequests");
    // Simulate time in flight before each refusal. The pause must still last
    // four seconds from the second answer, even if the ring started earlier.
    let delayed_ring = |address: &str| {
        let sent = (now_ms() - 1500).to_string();
        let reply = post_with(
            address,
            Some(&ns),
            Some(config),
            &[("wake-test-now", &sent)],
            "",
        );
        assert_eq!(reply.status, 204);
    };
    delayed_ring(&wa);
    apple.wait_for(a.token(), 1, Duration::from_secs(5));
    apple.answer(a.token(), 200, "");
    delayed_ring(&wb);
    let paused_at = apple.wait_for(b.token(), 1, Duration::from_secs(5))[0].at;
    apple.answer(b.token(), 200, "");
    thread::sleep(Duration::from_millis(300));
    ring(Some(&ns), Some(config), &wc);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(apple.pushes(c.token()).len(), 0, "paused after two 429s");
    let got = apple.wait_for(c.token(), 1, Duration::from_secs(8));
    assert_eq!(got.len(), 1);
    let held = got[0].at.duration_since(paused_at);
    assert!(held >= Duration::from_millis(3800), "{held:?}");
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_bad_wake_address_is_indistinguishable_from_a_good_one() {
    let apple = Apple::get();
    let ns = namespace("indistinct");
    let push = apns(ApnsEnvironment::Production);
    let good = wake_address(Some(&ns), None, &push);
    let dead_push = apns(ApnsEnvironment::Production);
    let dead = wake_address(Some(&ns), None, &dead_push);
    apple.answer(dead_push.token(), 410, "Unregistered");
    let id = good.rsplit('/').next().unwrap();
    let base = format!("{}/w/", relay());
    let addresses = [
        good.clone(),
        dead.clone(),
        format!("{base}{}", random_hex(33)),
        format!("{base}{}{}", &id[..2], random_hex(32)),
        format!("{base}{}", id.to_uppercase()),
        format!("{base}{}", &id[1..]),
        format!("{base}nothing"),
        base.clone(),
    ];
    // The work header is the test build's own, compared in the next test.
    let comparable = |a: &Answer| {
        let mut h: Vec<(String, String)> = a
            .headers
            .iter()
            .filter(|(k, _)| k != "date" && k != "cf-ray" && k != "wake-test-work")
            .cloned()
            .collect();
        h.sort();
        (a.status, h, a.body.clone())
    };
    let first = comparable(&ring(Some(&ns), None, &addresses[0]));
    assert_eq!(first.0, 204);
    for address in &addresses[1..] {
        assert_eq!(
            comparable(&ring(Some(&ns), None, address)),
            first,
            "{address}"
        );
    }
    // The good one rang, and the dead one too (which is how it was found dead); the others reached nothing.
    assert_eq!(
        apple
            .wait_for(push.token(), 1, Duration::from_secs(5))
            .len(),
        1
    );
    thread::sleep(SETTLE);
    assert_eq!(
        comparable(&ring(Some(&ns), None, &dead)),
        first,
        "after it's removed, too"
    );
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn registering_again_renews_only_with_the_current_address_and_otherwise_rotates() {
    let apple = Apple::get();
    let ns = namespace("rotate");
    let push = apns(ApnsEnvironment::Production);
    let a = wake_address(Some(&ns), None, &push);
    let renewed = register(Some(&ns), None, &push, Some(&a));
    assert_eq!(
        renewed.json()["wake"].as_str(),
        Some(a.as_str()),
        "the same address back"
    );
    // Knowing the token alone gets a new address, and the old one stops.
    let b = wake_address(Some(&ns), None, &push);
    assert_ne!(a, b);
    assert_eq!(ring(Some(&ns), None, &a).status, 204);
    thread::sleep(SETTLE);
    assert_eq!(
        apple.pushes(push.token()).len(),
        0,
        "the old address wakes nothing"
    );
    assert_eq!(ring(Some(&ns), None, &b).status, 204);
    assert_eq!(
        apple
            .wait_for(push.token(), 1, Duration::from_secs(5))
            .len(),
        1
    );
    // Renewing with a stale address rotates too.
    let c = register(Some(&ns), None, &push, Some(&a));
    let c = c.json()["wake"].as_str().unwrap().to_owned();
    assert!(c != a && c != b);
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn removing_needs_both_the_wake_address_and_the_push_address() {
    let apple = Apple::get();
    let ns = namespace("remove");
    let push = apns(ApnsEnvironment::Production);
    let wake = wake_address(Some(&ns), None, &push);
    let unregister = |wake: &str, push: &PushAddress| {
        let body = serde_json::to_string(&UnregisterRequest {
            wake: wake.to_owned(),
            push: push.clone(),
        })
        .unwrap();
        post(
            &format!("{}/v1/unregister", relay()),
            Some(&ns),
            None,
            &body,
        )
    };
    // The wrong push address, or another wake address: the same answer, and nothing removed.
    assert_eq!(
        unregister(&wake, &apns(ApnsEnvironment::Production)).status,
        204
    );
    assert_eq!(
        unregister(&format!("{}/w/{}", relay(), random_hex(33)), &push).status,
        204
    );
    assert_eq!(ring(Some(&ns), None, &wake).status, 204);
    assert_eq!(
        apple
            .wait_for(push.token(), 1, Duration::from_secs(5))
            .len(),
        1
    );
    // Both: removed.
    assert_eq!(unregister(&wake, &push).status, 204);
    assert_eq!(ring(Some(&ns), None, &wake).status, 204);
    thread::sleep(SETTLE);
    assert_eq!(apple.pushes(push.token()).len(), 1);
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn registrations_from_one_source_are_limited() {
    let ns = namespace("source");
    let config = r#"{"registrations_burst": 3, "registration_refill_ms": 60000, "topics": ["org.homefellow.app"]}"#;
    for _ in 0..3 {
        assert_eq!(
            register(
                Some(&ns),
                Some(config),
                &apns(ApnsEnvironment::Production),
                None
            )
            .status,
            200
        );
    }
    let a = register(
        Some(&ns),
        Some(config),
        &apns(ApnsEnvironment::Production),
        None,
    );
    assert_eq!(a.status, 429);
    let Refusal::TooManyTries { retry_after_secs } = refusal(&a) else {
        panic!("{a:?}")
    };
    assert!((1..=60).contains(&retry_after_secs), "{retry_after_secs}");
    assert!(a
        .headers
        .iter()
        .any(|(k, v)| k == "retry-after" && v == &retry_after_secs.to_string()));
    // Another source is untouched.
    assert_eq!(
        register(
            Some(&namespace("other")),
            Some(config),
            &apns(ApnsEnvironment::Production),
            None
        )
        .status,
        200
    );
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn the_total_cap_refuses_all_but_renewals_so_full_reveals_nothing() {
    let ns = namespace("cap");
    let config = r#"{"max_registrations": 2, "topics": ["org.homefellow.app"]}"#;
    let (a, b, c) = (
        apns(ApnsEnvironment::Production),
        apns(ApnsEnvironment::Production),
        apns(ApnsEnvironment::Production),
    );
    let wa = wake_address(Some(&ns), Some(config), &a);
    let wb = wake_address(Some(&ns), Some(config), &b);
    let new = register(Some(&ns), Some(config), &c, None);
    assert_eq!((new.status, refusal(&new)), (503, Refusal::Full));
    // A registered token, without its current address: the very same answer as a new one.
    let known = register(Some(&ns), Some(config), &a, None);
    assert_eq!(
        (known.status, known.body.as_str()),
        (new.status, new.body.as_str())
    );
    let stale = register(Some(&ns), Some(config), &a, Some(&wb));
    assert_eq!(
        (stale.status, stale.body.as_str()),
        (new.status, new.body.as_str())
    );
    // A renewal with its own current address always gets through, and keeps its address.
    let renewed = register(Some(&ns), Some(config), &a, Some(&wa));
    assert_eq!(renewed.json()["wake"].as_str(), Some(wa.as_str()));
    // Room again once one goes.
    let body = serde_json::to_string(&UnregisterRequest {
        wake: wb.clone(),
        push: b.clone(),
    })
    .unwrap();
    assert_eq!(
        post(
            &format!("{}/v1/unregister", relay()),
            Some(&ns),
            Some(config),
            &body
        )
        .status,
        204
    );
    assert_eq!(register(Some(&ns), Some(config), &c, None).status, 200);
    thread::sleep(Duration::from_millis(500));
    let log = std::fs::read_to_string(std::env::var("WAKE_LOG").unwrap()).unwrap();
    assert!(log.contains("alert: registrations are near full (80% of max_registrations)"));
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn one_shard_holds_at_most_its_cap_and_says_so_like_full() {
    let ns = namespace("shardcap");
    let config = r#"{"max_registrations": 1000, "shard_cap": 1, "topics": ["org.homefellow.app"]}"#;
    let first = apns(ApnsEnvironment::Production);
    let same_shard = loop {
        let p = apns(ApnsEnvironment::Production);
        if shard_of(&p) == shard_of(&first) {
            break p;
        }
    };
    let other_shard = loop {
        let p = apns(ApnsEnvironment::Production);
        if shard_of(&p) != shard_of(&first) {
            break p;
        }
    };
    let a = wake_address(Some(&ns), Some(config), &first);
    let full = register(Some(&ns), Some(config), &same_shard, None);
    assert_eq!((full.status, refusal(&full)), (503, Refusal::Full));
    assert_eq!(
        register(Some(&ns), Some(config), &other_shard, None).status,
        200
    );
    // A renewal gets through; the registered token without its address gets exactly what a new one got.
    assert_eq!(
        register(Some(&ns), Some(config), &first, Some(&a)).json()["wake"].as_str(),
        Some(a.as_str())
    );
    let known = register(Some(&ns), Some(config), &first, None);
    assert_eq!(
        (known.status, known.body.as_str()),
        (full.status, full.body.as_str())
    );
    thread::sleep(Duration::from_millis(500));
    let log = std::fs::read_to_string(std::env::var("WAKE_LOG").unwrap()).unwrap();
    assert!(log.contains("alert: a shard is near full (80% of shard_cap)"));
    assert!(log.contains("alert: a shard is full (shard_cap)"));
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn ipv6_sources_count_by_their_64_and_their_48() {
    let ns = namespace("v6");
    let config = r#"{"registrations_burst": 2, "registrations_burst_48": 3, "registration_refill_ms": 600000, "registration_refill_48_ms": 600000, "topics": ["org.homefellow.app"]}"#;
    let third = u16::from_str_radix(&random_hex(2), 16).unwrap();
    let prefix = format!("2001:db8:{third:x}");
    let from = |ip: &str| {
        let body = serde_json::to_string(&homefellow_wake_client::RegisterRequest {
            push: apns(ApnsEnvironment::Production),
            current: None,
        })
        .unwrap();
        post_with(
            &format!("{}/v1/register", relay()),
            Some(&ns),
            Some(config),
            &[("CF-Connecting-IP", ip)],
            &body,
        )
        .status
    };
    // Two from one /64, then that /64 is refused.
    assert_eq!(from(&format!("{prefix}:1::1")), 200);
    assert_eq!(from(&format!("{prefix}:1::2")), 200);
    assert_eq!(from(&format!("{prefix}:1::3")), 429);
    // A third from another /64 of the same /48 is the /48's last; a fresh /64 after that is refused.
    assert_eq!(from(&format!("{prefix}:2::1")), 200);
    assert_eq!(from(&format!("{prefix}:3::1")), 429);
    assert_eq!(from(&format!("{prefix}:ffff::1")), 429);
    // Another /48 is untouched, and so is an IPv4 address.
    assert_eq!(from(&format!("2001:db8:{:x}:1::1", third ^ 1)), 200);
    assert_eq!(from("192.0.2.77"), 200);
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_registration_idle_for_30_days_is_removed_and_its_place_freed() {
    let apple = Apple::get();
    let ns = namespace("idle");
    let config = r#"{"max_registrations": 1, "topics": ["org.homefellow.app"]}"#;
    let push = apns(ApnsEnvironment::Production);
    let wake = wake_address(Some(&ns), Some(config), &push);
    let other = apns(ApnsEnvironment::Production);
    assert_eq!(
        register(Some(&ns), Some(config), &other, None).status,
        503,
        "full while it's there"
    );
    let day = 86_400_000;
    sweep(&ns, Some(config), shard_of(&push), now_ms() + 29 * day);
    assert_eq!(ring(Some(&ns), Some(config), &wake).status, 204);
    assert_eq!(
        apple
            .wait_for(push.token(), 1, Duration::from_secs(5))
            .len(),
        1,
        "29 days: kept"
    );
    // Rung today; 31 days on it has been idle for 30.
    sweep(&ns, Some(config), shard_of(&push), now_ms() + 31 * day);
    assert_eq!(ring(Some(&ns), Some(config), &wake).status, 204);
    thread::sleep(SETTLE);
    assert_eq!(apple.pushes(push.token()).len(), 1, "removed");
    assert_eq!(
        register(Some(&ns), Some(config), &other, None).status,
        200,
        "its place is free"
    );
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_source_limit_deletes_its_row_once_refilled() {
    let ns = namespace("limitrow");
    let config = r#"{"registrations_burst": 1, "registration_refill_ms": 1000, "topics": ["org.homefellow.app"]}"#;
    let rows = || {
        post(
            &format!("{}/test/limit-rows", relay()),
            Some(&ns),
            Some(config),
            "",
        )
        .json()["rows"]
            .as_u64()
    };
    assert_eq!(rows(), Some(0));
    assert_eq!(
        register(
            Some(&ns),
            Some(config),
            &apns(ApnsEnvironment::Production),
            None
        )
        .status,
        200
    );
    assert_eq!(rows(), Some(1));
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(rows(), Some(0), "the alarm deleted it");
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn registrations_the_relay_wont_serve_are_refused_by_kind() {
    let ns = namespace("refused");
    let reg = |push: &PushAddress, config: Option<&str>| register(Some(&ns), config, push, None);
    let other_app = PushAddress::Apns {
        token: random_hex(32),
        environment: ApnsEnvironment::Production,
        topic: "org.example.other".into(),
    };
    let a = reg(&other_app, None);
    assert_eq!((a.status, refusal(&a)), (403, Refusal::TopicNotServed));
    let no_sandbox = r#"{"sandbox": false, "topics": ["org.homefellow.app"]}"#;
    let a = reg(&apns(ApnsEnvironment::Sandbox), Some(no_sandbox));
    assert_eq!((a.status, refusal(&a)), (403, Refusal::TopicNotServed));
    assert_eq!(
        reg(&apns(ApnsEnvironment::Production), Some(no_sandbox)).status,
        200
    );
    let a = reg(
        &PushAddress::Fcm {
            token: "dQw4w9WgXcQ:APA91bH".into(),
        },
        None,
    );
    assert_eq!((a.status, refusal(&a)), (501, Refusal::PlatformNotServed));
    let bad_token = PushAddress::Apns {
        token: "AB".repeat(32),
        environment: ApnsEnvironment::Production,
        topic: TOPIC.into(),
    };
    let a = reg(&bad_token, None);
    assert_eq!(
        (a.status, refusal(&a)),
        (
            400,
            Refusal::BadRequest {
                problem: homefellow_wake_client::Problem::Token
            }
        )
    );
    let url = format!("{}/v1/register", relay());
    let a = post(&url, Some(&ns), None, "not json");
    assert_eq!(
        (a.status, refusal(&a)),
        (
            400,
            Refusal::BadRequest {
                problem: homefellow_wake_client::Problem::NotJson
            }
        )
    );
    let a = post(&url, Some(&ns), None, &" ".repeat(5000));
    assert_eq!(
        (a.status, refusal(&a)),
        (
            400,
            Refusal::BadRequest {
                problem: homefellow_wake_client::Problem::TooLarge
            }
        )
    );
    assert_eq!(
        post(&format!("{}/v1/other", relay()), Some(&ns), None, "").status,
        404
    );
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn a_ring_does_the_same_work_whatever_its_address() {
    let apple = Apple::get();
    let ns = namespace("work");
    let config =
        r#"{"ring_interval_ms": 60000, "ring_burst": 1, "topics": ["org.homefellow.app"]}"#;
    let live = apns(ApnsEnvironment::Production);
    let dead = apns(ApnsEnvironment::Production);
    let rotated = apns(ApnsEnvironment::Production);
    apple.answer(dead.token(), 410, "Unregistered");
    let live_wake = wake_address(Some(&ns), Some(config), &live);
    let dead_wake = wake_address(Some(&ns), Some(config), &dead);
    let old_wake = wake_address(Some(&ns), Some(config), &rotated);
    wake_address(Some(&ns), Some(config), &rotated);
    let work = |address: &str| {
        ring(Some(&ns), Some(config), address)
            .header("wake-test-work")
            .map(str::to_owned)
    };
    let pushed = work(&live_wake);
    assert_eq!(
        pushed.as_deref(),
        Some("shard,read"),
        "one shard call and one read, nothing else, before answering"
    );
    let cases = [
        ("live, past its burst: held", live_wake.clone()),
        ("live, held already", live_wake.clone()),
        ("about to be found dead", dead_wake.clone()),
        ("made up, same shard", same_shard(&live_wake)),
        (
            "made up, any shard",
            format!("{}/w/{}", relay(), random_hex(33)),
        ),
        ("rotated away", old_wake),
    ];
    for (what, address) in &cases {
        assert_eq!(work(address), pushed, "{what}");
    }
    apple.wait_for(dead.token(), 1, Duration::from_secs(5));
    thread::sleep(SETTLE);
    assert_eq!(work(&dead_wake), pushed, "removed");
}

#[test]
#[ignore = "measures; run by check.sh after the others"]
fn measure_reply_times() {
    let apple = Apple::get();
    let ns = namespace("timing");
    let report = |what: &str, burst: u32| {
        let config = format!(
            r#"{{"ring_interval_ms": 86400000, "ring_burst": {burst}, "topics": ["org.homefellow.app"]}}"#
        );
        let push = apns(ApnsEnvironment::Production);
        apple.slow(push.token(), 300);
        let wake = wake_address(Some(&ns), Some(&config), &push);
        let fake = same_shard(&wake);
        // Warm the shard and the connection.
        for _ in 0..5 {
            ring(Some(&ns), Some(&config), &fake);
        }
        let (mut real, mut made_up) = (Vec::new(), Vec::new());
        for _ in 0..150 {
            real.push(ring(Some(&ns), Some(&config), &wake).took);
            made_up.push(ring(Some(&ns), Some(&config), &fake).took);
        }
        let (rm, r90) = median_p90(real);
        let (fm, f90) = median_p90(made_up);
        println!("REPLY TIMES {what}: 150 pairs; real address median {rm:.2} ms (p90 {r90:.2}); made-up id, same shard, median {fm:.2} ms (p90 {f90:.2})");
    };
    report(
        "within the burst (every ring pushes, Apple answers after 300 ms)",
        1000,
    );
    report("past the burst (every ring after the first is held)", 1);
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn the_log_never_holds_a_push_address_or_a_wake_address_and_rings_write_nothing() {
    let apple = Apple::get();
    let ns = namespace("log");
    let push = apns(ApnsEnvironment::Production);
    let dead = apns(ApnsEnvironment::Production);
    apple.answer(dead.token(), 410, "Unregistered");
    let wake = wake_address(Some(&ns), None, &push);
    let dead_wake = wake_address(Some(&ns), None, &dead);
    for address in [&wake, &wake, &wake, &dead_wake, &dead_wake] {
        ring(Some(&ns), None, address);
    }
    apple.wait_for(dead.token(), 1, Duration::from_secs(5));
    // The held ring is pushed by the shard's alarm, after the interval (2 s in wrangler.local.toml).
    apple.wait_for(push.token(), 3, Duration::from_secs(10));
    thread::sleep(SETTLE);
    let log = std::fs::read_to_string(std::env::var("WAKE_LOG").expect("WAKE_LOG")).unwrap();
    // Lines starting "[wrangler:" are the local development server's own access log, which has every URL in it
    // like any access log: not part of a deployment (wrangler.toml turns invocation logs and traces off). The
    // rest is everything the Worker itself wrote.
    let worker: Vec<&str> = log
        .lines()
        .filter(|l| !l.trim_start().starts_with("[wrangler:"))
        .collect();
    let text = worker.join("\n");
    for secret in [
        push.token(),
        dead.token(),
        wake.rsplit('/').next().unwrap(),
        dead_wake.rsplit('/').next().unwrap(),
    ] {
        assert!(!text.contains(secret), "the log holds an address");
        assert!(
            !text.contains(&secret[..16]),
            "the log holds part of an address"
        );
    }
    // Nothing like any token or id from any test: no long run of hex at all.
    for line in &worker {
        let longest = line
            .split(|c: char| !c.is_ascii_hexdigit())
            .map(str::len)
            .max()
            .unwrap_or(0);
        assert!(longest < 16, "a line with a long hex run: {line}");
    }
    // Nothing at all from a ring's path: after wrangler's banner, every line the Worker wrote is about a
    // registration, an alert or a shard's daily summary.
    let ready = log
        .lines()
        .position(|l| l.contains("Ready on"))
        .expect("wrangler dev's banner");
    for line in log
        .lines()
        .skip(ready + 1)
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("[wrangler:"))
    {
        let known = ["register: ", "unregister: ", "alert: ", "shard summary: "]
            .iter()
            .any(|p| line.starts_with(p));
        assert!(known, "a line of a kind not allowed: {line}");
    }
    assert!(
        text.contains("register: new"),
        "the log isn't empty by accident"
    );
}

#[test]
#[ignore = "needs wrangler dev: run services/wake/check.sh"]
fn nothing_keeps_a_wake_address_locally_neither_the_observability_store_nor_storage() {
    let apple = Apple::get();
    let ns = namespace("store");
    let push = apns(ApnsEnvironment::Production);
    let wake = wake_address(Some(&ns), None, &push);
    let id = wake.rsplit('/').next().unwrap().to_owned();
    ring(Some(&ns), None, &wake);
    ring(Some(&ns), None, &same_shard(&wake));
    apple.wait_for(push.token(), 1, Duration::from_secs(5));
    thread::sleep(SETTLE);
    // wrangler dev's own store of requests and logs, which a deployment's invocation logs and traces stand for.
    for table in ["spans", "logs"] {
        let url = format!(
            "{}/cdn-cgi/local/explorer/api/local/observability/query",
            relay()
        );
        let a = post_with(
            &url,
            None,
            None,
            &[("Content-Type", "application/json")],
            &format!(r#"{{"sql": "SELECT * FROM {table}"}}"#),
        );
        assert!(
            !a.body.contains(&id),
            "the observability store kept a wake address in {table}"
        );
        assert!(
            a.body.contains("not enabled"),
            "check.sh turns the local observability store off: {}",
            a.body
        );
    }
    // Every file the relay's state is in: the id is stored only as its hash.
    let mut stack = vec![std::path::PathBuf::from(
        std::env::var("WAKE_STATE").expect("WAKE_STATE"),
    )];
    let mut files = 0;
    while let Some(p) = stack.pop() {
        if p.is_dir() {
            stack.extend(std::fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
        } else if let Ok(bytes) = std::fs::read(&p) {
            files += 1;
            assert!(
                !bytes.windows(id.len()).any(|w| w == id.as_bytes()),
                "{} holds a wake address",
                p.display()
            );
        }
    }
    assert!(files > 0, "the state was found");
}
