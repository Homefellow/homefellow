//! Joining side by side over a real iroh channel on this computer (no relay): the hub shows its `hfnear2:` code
//! and this test plays Sam's phone exactly as the apps' admitter does (`NearAdmitter.kt`): check the hello, send
//! the nonce, admit, send the sealed invite and the copy, then the photos the hub is owed. Admitted as the
//! household's, the hub joins as the household's home hub with the photo; admitted as a grown-up's, it refuses
//! and deletes its keys.

mod common;

use std::sync::mpsc;
use std::time::Duration;

use common::*;
use homefellow_core::family_screen::DeviceSettingsChange;
use homefellow_core::limits::Role;
use homefellow_core::{Device, SaveOptions, Status, Who};
use homefellow_near::{NearCode, NearError};
use homefellow_node::pairing::{self, NearJoined, PairingEvent};
use homefellow_node::supervisor::Tick;
use homefellow_node::{NodeError, NodeResult};
use homefellow_protocol::copy::{piece_from_text, piece_to_text};
use homefellow_protocol::RowId;
use serde_json::{json, Value};

const WAIT: Duration = Duration::from_secs(30);

/// The hub's side, running on its own thread: hands back the hub and how joining went.
type HubThread = std::thread::JoinHandle<(Hub, NodeResult<NearJoined>)>;

/// Starts the hub's side on its own thread; returns the code it shows, its digits when they come, and the thread.
fn hub_side(hub: Hub) -> (String, mpsc::Receiver<String>, HubThread) {
    let (code_tx, code_rx) = mpsc::channel();
    let (digits_tx, digits_rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let mut hub = hub;
        let temp = hub.data_dir.join("tmp");
        let r = pairing::join_near(
            &mut hub.device,
            "Home hub",
            loopback(),
            WAIT,
            &temp,
            &mut |e| match e {
                PairingEvent::Code(c) => code_tx.send(c).unwrap(),
                PairingEvent::Digits(d) => digits_tx.send(d).unwrap(),
                _ => {}
            },
        );
        (hub, r)
    });
    let code = code_rx.recv_timeout(WAIT).expect("the hub showed a code");
    (code, digits_rx, handle)
}

/// Sam's phone admitting the device that shows `code`: `adult` and `shared` as the person chose. Returns how
/// the conversation ended on the phone's side.
fn admit(
    sam: &mut Device,
    code: &str,
    digits: &mpsc::Receiver<String>,
    adult: bool,
    shared: bool,
    dir: &std::path::Path,
) -> Result<usize, NearError> {
    let secret = NearCode::parse(code).unwrap().secret;
    let link = homefellow_near::connect(code, WAIT, false)?;
    let hello: Value = serde_json::from_str(&link.recv_say("hello")?).unwrap();
    let hello = piece_from_text(hello["hello"].as_str().unwrap()).unwrap();
    let check = sam.near_check(&hello, &secret).unwrap();
    assert_eq!(check.name, "Home hub");
    assert!(!check.belongs);
    link.send_say(&json!({"kind": "nonce", "nonce": piece_to_text(&check.nonce)}).to_string())?;
    // Both screens show the same six digits.
    let theirs = digits.recv_timeout(WAIT).unwrap();
    assert_eq!(theirs, pairing::format_digits(&check.confirmation));

    std::fs::create_dir_all(dir).unwrap();
    let copy = dir.join("copy");
    let admitted = sam.admit_near(&hello, &secret, adult, &copy).unwrap();
    let mut invite = json!({
        "kind": "invite",
        "invite_sealed": piece_to_text(admitted.invite_sealed.as_ref().unwrap()),
    });
    if shared {
        invite["shared"] = json!(true);
        invite["name"] = json!("Home hub");
    }
    link.send_say(&invite.to_string())?;
    link.send_file(
        &copy,
        admitted.copy.bytes,
        &admitted.copy.sha256,
        "The Riveras",
        None,
        |_, _| {},
    )?;

    let owed: Value = serde_json::from_str(&link.recv_say("owed")?).unwrap();
    let owed: Vec<RowId> = owed["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| RowId::parse(f.as_str().unwrap()).unwrap())
        .collect();
    let files = sam.near_files(&owed, dir).unwrap();
    let not_held: Vec<String> = files.not_held.iter().map(RowId::to_text).collect();
    link.send_say(
        &json!({"kind": "files", "count": files.files.len(), "not_held": not_held}).to_string(),
    )?;
    for f in &files.files {
        link.send_file(&f.path, f.bytes, &f.sha256, "photo", None, |_, _| {})?;
    }
    link.recv_say("all_here")?;
    link.close();
    Ok(files.files.len())
}

#[test]
fn the_hub_joins_side_by_side_as_the_households_with_the_photos() {
    let w = World::new();
    let (mut sam, pic) = riveras(&w);
    let (code, digits, hub_thread) = hub_side(w.hub("hub"));
    assert!(code.starts_with("hfnear2:"));
    let sent = admit(
        &mut sam,
        &code,
        &digits,
        false,
        true,
        &w.dir.path().join("sam-near"),
    )
    .unwrap();
    assert_eq!(sent, 1, "the photo went over the same channel");
    let (mut hub, joined) = hub_thread.join().unwrap();
    let joined = joined.unwrap();
    assert!(joined.shared && !joined.refill);
    assert_eq!(joined.files_taken, 1);
    let Status::Member { adult, .. } = hub.device.status().unwrap() else {
        panic!("not a member");
    };
    assert_eq!(adult, Some(false));
    // The phone said "The household's, shared"; the hub joined as the household's home hub all the same.
    assert_eq!(hub.device.role().unwrap(), Role::Node);
    // As the apps do for the household's devices, Sam's phone then marks it shared, names it and turns the
    // family-screen layout on: it stays the home hub, and a hub has no screen to filter what it reads.
    let hub_row = RowId::from_bytes(*hub.device.device_id().unwrap().as_bytes());
    sam.sync().unwrap();
    sam.store_mut()
        .set_device_settings(
            &Who::person(sam_id()),
            &hub_row,
            &DeviceSettingsChange {
                shared: Some(true),
                name: Some("Home hub".into()),
                family_screen: Some(true),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    hub.device.sync().unwrap();
    assert!(hub.device.store().device_is_shared(&hub_row).unwrap());
    assert_eq!(hub.device.role().unwrap(), Role::Node);
    assert!(!hub.device.store().on_family_screen().unwrap());
    assert_eq!(
        std::fs::read(hub.device.file_path(&RowId::file(&pic)).unwrap()).unwrap(),
        pic
    );
    assert_eq!(todo_titles(&hub.device), todo_titles(&sam));

    // And it runs like any hub.
    let (mut sup, health, _, _) = supervise(hub);
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);
    assert_eq!(health.snapshot().files_missing, 0);
}

#[test]
fn a_grown_ups_admission_side_by_side_is_refused_and_its_keys_deleted() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (code, digits, hub_thread) = hub_side(w.hub("hub"));
    let phone = admit(
        &mut sam,
        &code,
        &digits,
        true,
        false,
        &w.dir.path().join("sam-near"),
    );
    // The phone hears why instead of the list of files owed.
    match phone {
        Err(NearError::OtherSide { why }) => assert!(why.contains("grown-up"), "{why}"),
        other => panic!("the phone should hear the refusal: {other:?}"),
    }
    let (hub, joined) = hub_thread.join().unwrap();
    assert!(
        matches!(joined, Err(NodeError::GrownUpsDevice)),
        "{joined:?}"
    );
    assert_eq!(hub.device.status().unwrap(), Status::NotSetUp);
}
