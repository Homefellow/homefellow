//! The deploy build under `wrangler dev`, with the deploy configuration (wrangler.toml, its placeholders filled
//! for this machine and Apple pointed at the stand-in). Run by check.sh; ignored by a plain `cargo test`.

mod common;

use std::thread;
use std::time::Duration;

use common::*;
use homefellow_wake_client::ApnsEnvironment;

#[test]
#[ignore = "needs wrangler dev with the deploy build: run services/wake/check.sh"]
fn the_deploy_build_registers_rings_and_has_no_test_hooks() {
    let apple = Apple::get();
    let push = apns(ApnsEnvironment::Production);
    // The test headers mean nothing here: a configuration serving no app would refuse this registration.
    let wake = wake_address(Some("ignored"), Some(r#"{"topics": []}"#), &push);
    assert_eq!(ring(None, None, &wake).status, 204);
    let got = apple.wait_for(push.token(), 1, Duration::from_secs(10));
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].token_check, Ok(()));
    assert_eq!(
        got[0].headers.get("apns-push-type").map(String::as_str),
        Some("background")
    );
    // The deploy configuration's burst of 3, then nothing until its 20 s interval: the held ring isn't waited for.
    for _ in 0..5 {
        assert_eq!(ring(None, None, &wake).status, 204);
    }
    thread::sleep(Duration::from_secs(2));
    assert_eq!(apple.pushes(push.token()).len(), 3);
    // The registration limit is the deploy configuration's 30 at once, not a test's.
    let mut statuses = Vec::new();
    for _ in 0..31 {
        statuses.push(
            register(
                None,
                Some(r#"{"registrations_burst": 1000}"#),
                &apns(ApnsEnvironment::Production),
                None,
            )
            .status,
        );
    }
    // One registration was made above; so 29 more are taken, then refused.
    assert_eq!(
        statuses.iter().filter(|s| **s == 200).count(),
        29,
        "{statuses:?}"
    );
    assert_eq!(statuses.last(), Some(&429));
}
