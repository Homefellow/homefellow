//! The hub in a household, end to end: Sam's phone (a grown-up's) starts the Riveras, the hub joins with an
//! invite for a device that isn't a grown-up's, and then — with Sam's phone in a drawer — the hub answers a new
//! device's copy request and stores a photo again that the device asked for, writes a backup that checks out,
//! and the backup restores on another device. A grown-up's invite is refused and its keys deleted.

mod common;

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use common::*;
use homefellow_core::limits::Role;
use homefellow_core::{CopyState, Device, Event, Person, Status, Stop};
use homefellow_node::backup::{self, BackupOutcome, FILES_DIR, HFBACKUP, MANIFEST};
use homefellow_node::member;
use homefellow_node::ops::{self, OpsServer, OpsState};
use homefellow_node::supervisor::{NodeState, Supervisor, Tick};
use homefellow_node::NodeError;
use homefellow_protocol::{RecoveryCode, RowId};

fn holds(d: &Device, pic: &[u8]) -> bool {
    d.file_path(&RowId::file(pic))
        .is_some_and(|p| std::fs::read(p).unwrap() == pic)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn agree(a: &Device, b: &Device) {
    assert_eq!(a.store().snapshot().unwrap(), b.store().snapshot().unwrap());
}

#[test]
fn the_hub_joins_answers_heals_backs_up_and_restores_while_the_grown_up_is_away() {
    let w = World::new();
    let (mut sam, pic) = riveras(&w);

    // The hub joins with a link to an invite for a child's device, as the household's home hub: nobody's device.
    let invite = sam.invite(false).unwrap().to_text();
    let mut hub = w.hub("hub");
    let link = format!("homefellow://join?invite={}", invite.as_str());
    let joined = member::join_with_invite(&mut hub.device, &link, "Home hub").unwrap();
    assert!(joined.stopped.is_none(), "{joined:?}");
    let Status::Member { adult, .. } = hub.device.status().unwrap() else {
        panic!("not a member");
    };
    assert_eq!(adult, Some(false), "never a grown-up's device");
    assert_eq!(hub.device.role().unwrap(), Role::Node);
    assert_eq!(hub.device.person().unwrap(), None, "nobody's device");

    // Its first tick holds everything Sam's phone made, the photo included.
    let (mut sup, health, _control, data_dir) = supervise(hub);
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);
    sam.sync().unwrap();
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);
    assert!(holds(sup.device(), &pic), "the hub fetched the photo");
    assert_eq!(
        todo_titles(sup.device()),
        vec![
            "Book the dentist",
            "Buy dog food",
            "Renew the car's insurance"
        ]
    );
    agree(&sam, sup.device());
    let h = health.snapshot();
    assert_eq!(h.state, NodeState::Member);
    assert_eq!(h.household_name.as_deref(), Some("The Riveras"));
    assert_eq!(h.grown_ups, Some(false));
    assert_eq!(h.files_held, 1);
    assert_eq!(h.files_missing, 0);
    assert!(h.position > 0);
    assert!(h.last_ok_at.is_some());

    // Both hold everything: after the grace period the mailbox lets the history and the photo go.
    assert!(w.mailbox_count("SELECT COUNT(*) FROM item WHERE device IS NOT NULL") > 0);
    w.drop_what_all_hold(&mut sam);
    sup.tick().unwrap();
    assert_eq!(
        w.mailbox_count("SELECT COUNT(*) FROM item WHERE device IS NOT NULL"),
        0,
        "the history went"
    );
    assert_eq!(
        w.mailbox_count("SELECT COUNT(*) FROM file"),
        0,
        "the photo went"
    );

    // Sam invites Nora's iPad with no copy, then the phone goes in a drawer.
    let (nora_invite, _) = sam.invite_with_copy(false, false).unwrap();
    let mut nora = w.phone("nora");
    let r = nora
        .join(&nora_invite.to_text(), "Nora's iPad", Person::Nobody)
        .unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy), "{r:?}");

    // The hub answers the copy request on its next tick.
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);
    let h = health.snapshot();
    assert_eq!(h.copies_answered, 1, "the hub left Nora's iPad a copy");
    assert!(h.copy_parts_left >= 1);
    let r = nora.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::CopyLoaded { .. })),
        "{r:?}"
    );
    assert_eq!(todo_titles(&nora), todo_titles(sup.device()));

    // The photo isn't at the mailbox any more: Nora's iPad asks, and the hub stores it again.
    let got = nora.fetch_files().unwrap();
    assert_eq!(
        got.waiting,
        vec![RowId::file(&pic)],
        "missing, and asked for"
    );
    assert_eq!(health.snapshot().files_healed, 0);
    sup.tick().unwrap();
    assert_eq!(health.snapshot().files_healed, 1, "the hub stored it again");
    assert_eq!(nora.fetch_files().unwrap().fetched, vec![RowId::file(&pic)]);
    assert!(holds(&nora, &pic));
    sup.tick().unwrap();
    nora.sync().unwrap();
    agree(&nora, sup.device());

    // A backup: the household sealed to the recovery code, the photo beside it sealed the same way.
    let BackupOutcome::Written(record) = sup.backup_now().unwrap() else {
        panic!("no backup");
    };
    assert_eq!(record.files, 1);
    let snap = data_dir.join("backups").join(&record.snapshot);
    for part in [HFBACKUP, MANIFEST, FILES_DIR] {
        assert!(snap.join(part).exists(), "{part}");
    }
    let manifest = backup::verify_snapshot(&snap).unwrap();
    assert_eq!(manifest.position, record.position);
    assert_eq!((manifest.files, manifest.missing_files), (1, 0));
    let sealed = std::fs::read(snap.join(FILES_DIR).join("000001.sealed")).unwrap();
    assert!(
        !contains(&sealed, &pic[1000..1064]),
        "no photo in plain sight"
    );
    let hfbackup = std::fs::read(snap.join(HFBACKUP)).unwrap();
    assert!(
        !contains(&hfbackup, b"Book the dentist"),
        "no to-do in plain sight"
    );
    assert!(!contains(&hfbackup, b"Riveras"));
    // Nothing in the snapshot names the household or its files.
    let pic_id = RowId::file(&pic).to_text();
    let manifest_text = std::fs::read_to_string(snap.join(MANIFEST)).unwrap();
    assert!(!manifest_text.contains("Riveras"));
    assert!(!manifest_text.contains(&pic_id));
    let h = health.snapshot();
    assert_eq!(
        h.backup.last.as_ref().map(|r| &r.snapshot),
        Some(&record.snapshot)
    );
    assert!(!h.backup.needs_recovery_code);
    assert!(data_dir.join("status.json").exists());

    // A changed byte anywhere is found.
    let copy = w.dir.path().join("tampered");
    std::fs::create_dir_all(copy.join(FILES_DIR)).unwrap();
    for e in &manifest.entries {
        std::fs::copy(snap.join(&e.path), copy.join(&e.path)).unwrap();
    }
    std::fs::copy(snap.join(MANIFEST), copy.join(MANIFEST)).unwrap();
    backup::verify_snapshot(&copy).unwrap();
    let mut changed = sealed.clone();
    changed[sealed.len() / 2] ^= 1;
    std::fs::write(copy.join(FILES_DIR).join("000001.sealed"), changed).unwrap();
    assert!(backup::verify_snapshot(&copy).is_err());

    // Restoring: Sam's phone comes out of the drawer and invites a new hub with no copy; nothing at the mailbox
    // goes back far enough, so it waits for a copy — and the snapshot fills it, photo and all.
    let words = sam
        .recovery_words()
        .unwrap()
        .expect("Sam's phone keeps the code");
    let (invite, _) = sam.invite_with_copy(false, false).unwrap();
    let mut spare = w.hub("spare");
    let r = member::join_with_invite(&mut spare.device, &invite.to_text(), "Spare hub").unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy), "{r:?}");
    assert!(todo_titles(&spare.device).is_empty());

    let wrong = RecoveryCode::generate().words();
    assert!(backup::restore_snapshot(&snap, &mut spare.device, &wrong).is_err());
    let restored = backup::restore_snapshot(&snap, &mut spare.device, &words).unwrap();
    assert_eq!(restored.files_restored, 1);
    assert_eq!(restored.position, record.position);
    assert!(holds(&spare.device, &pic), "the photo is back");
    assert_eq!(todo_titles(&spare.device), todo_titles(sup.device()));
    let r = spare.device.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(spare.device.copy_state().unwrap(), CopyState::Filled);
    // Restoring again changes nothing.
    let again = backup::restore_snapshot(&snap, &mut spare.device, &words).unwrap();
    assert_eq!(again.files_restored, 0);
    assert_eq!(again.files_already_here, 1);
}

#[test]
fn a_grown_ups_invite_is_refused_and_its_keys_deleted() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let invite = sam.invite(true).unwrap().to_text();
    let mut hub = w.hub("hub");
    let err = member::join_with_invite(&mut hub.device, &invite, "Home hub").unwrap_err();
    assert!(matches!(err, NodeError::GrownUpsDevice), "{err}");
    assert!(err.to_string().contains("child's device"), "{err}");
    assert_eq!(
        hub.device.status().unwrap(),
        Status::NotSetUp,
        "nothing kept"
    );
    let keys: Vec<String> = std::fs::read_dir(member::keys_dir(&hub.data_dir))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !keys
            .iter()
            .any(|k| k.starts_with("identity") || k.starts_with("household-keys")),
        "no grown-up's keys left on the hub: {keys:?}"
    );

    // A data folder that became a grown-up's device some other way never runs.
    let mut other = w.hub("other");
    let invite = sam.invite(true).unwrap().to_text();
    other
        .device
        .join(&invite, "Home hub", Person::Nobody)
        .unwrap();
    assert_eq!(member::is_grown_ups(&other.device).unwrap(), Some(true));
    let err = Supervisor::new(
        other.device,
        vault_for(&w.hub("unused")),
        other.counters,
        Default::default(),
        homefellow_node::supervisor::Control::new(),
        options_for(&w.hub("unused2")),
    )
    .err()
    .expect("refused");
    assert!(matches!(err, NodeError::GrownUpsDevice));
    let keys: Vec<String> = std::fs::read_dir(member::keys_dir(&other.data_dir))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !keys.iter().any(|k| k.starts_with("identity")),
        "deleted there too: {keys:?}"
    );
}

#[test]
fn a_hub_that_joined_before_hubs_joined_as_such_becomes_the_households_home_hub() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    // A hub joined the way earlier builds joined it: a device that isn't a grown-up's, nobody's.
    let invite = sam.invite(false).unwrap().to_text();
    let mut hub = w.hub("hub");
    hub.device
        .join(&invite, "Home hub", Person::Nobody)
        .unwrap();
    hub.device.sync().unwrap();
    assert_eq!(hub.device.role().unwrap(), Role::Child);

    // Its loop starts: it takes the home hub's role, and writes only what a grown-up lets it.
    let (mut sup, health, _control, _) = supervise(hub);
    assert_eq!(sup.device().role().unwrap(), Role::Node);
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);
    let h = health.snapshot();
    assert!(h.connectors.writes.node);
    assert_eq!(h.connectors.writes.household, Default::default());
    let refused = sup
        .device_mut()
        .store_mut()
        .save(
            homefellow_core::Who::actor("api:home-assistant"),
            homefellow_protocol::Kind::Add,
            vec![homefellow_core::Write::add(
                "todo",
                [("title", homefellow_protocol::Value::text("Fix the gate"))],
            )],
        )
        .unwrap_err();
    assert!(
        matches!(
            refused,
            homefellow_core::CoreError::Refused(homefellow_core::Refusal::ChildsDevice)
        ),
        "{refused}"
    );

    // A grown-up's phone says it isn't the household's home hub: on the next start it stays as it is.
    let me = RowId::from_bytes(*sup.device().device_id().unwrap().as_bytes());
    sam.sync().unwrap();
    sam.store_mut()
        .set_node_settings(
            &homefellow_core::Who::person(sam_id()),
            &me,
            &homefellow_core::family_screen::NodeSettingsChange {
                node: Some(false),
                ..Default::default()
            },
            &homefellow_core::SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);
    assert_eq!(sup.device().role().unwrap(), Role::Child);
    assert!(!health.snapshot().connectors.writes.node);
    let mut device = sup.into_device();
    assert!(!member::adopt_node_role(&mut device).unwrap());
    assert_eq!(device.role().unwrap(), Role::Child);
}

#[test]
fn a_household_with_no_recovery_code_gets_a_warning_not_a_crash() {
    let w = World::new();
    let blocked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let mut sam = w.phone_without_recovery("sam", blocked.clone());
    sam.start_household(
        &w.url,
        "The Riveras",
        "Sam's iPhone",
        Person::New {
            id: sam_id(),
            name: "Sam".into(),
        },
    )
    .unwrap();
    // Sam's phone couldn't set the recovery code it makes when it starts the household.
    assert!(!sam.has_recovery_code().unwrap());
    let invite = sam.invite(false).unwrap().to_text();
    let mut hub = w.hub("hub");
    member::join_with_invite(&mut hub.device, &invite, "Home hub").unwrap();
    assert!(!hub.device.has_recovery_code().unwrap());
    let (mut sup, health, _, data_dir) = supervise(hub);
    sup.tick().unwrap();
    assert_eq!(sup.backup_now().unwrap(), BackupOutcome::NoRecoveryCode);
    let h = health.snapshot();
    assert!(h.backup.needs_recovery_code);
    assert!(h.backup.last.is_none());
    assert!(
        std::fs::read_dir(data_dir.join("backups"))
            .map(|d| d.count())
            .unwrap_or(0)
            == 0,
        "nothing half-written left behind"
    );
    // The loop carries on.
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);

    // Once a grown-up's phone sets the code, the next backup works.
    blocked.store(false, std::sync::atomic::Ordering::SeqCst);
    sam.sync().unwrap();
    assert!(sam.has_recovery_code().unwrap());
    sup.tick().unwrap();
    assert!(matches!(
        sup.backup_now().unwrap(),
        BackupOutcome::Written(_)
    ));
    assert!(!health.snapshot().backup.needs_recovery_code);
}

#[test]
fn backoff_doubles_while_the_mailbox_cant_be_reached() {
    let mut w = World::new();
    let (mut sam, _) = riveras(&w);
    let invite = sam.invite(false).unwrap().to_text();
    let mut hub = w.hub("hub");
    member::join_with_invite(&mut hub.device, &invite, "Home hub").unwrap();
    let (mut sup, health, _, _) = supervise(hub);
    assert_eq!(sup.tick().unwrap(), Tick::CaughtUp);
    assert_eq!(sup.delay_after(&Tick::CaughtUp), Duration::from_millis(200));
    // The mailbox goes away.
    w.stop_mailbox();
    assert_eq!(sup.tick().unwrap(), Tick::Offline);
    assert_eq!(sup.delay_after(&Tick::Offline), Duration::from_millis(200));
    assert_eq!(sup.tick().unwrap(), Tick::Offline);
    assert_eq!(sup.delay_after(&Tick::Offline), Duration::from_millis(400));
    assert_eq!(sup.tick().unwrap(), Tick::Offline);
    assert_eq!(sup.delay_after(&Tick::Offline), Duration::from_millis(800));
    let h = health.snapshot();
    assert_eq!(h.consecutive_errors, 3);
    assert!(h.last_error.is_some());
    // Backing up still works from what the hub holds.
    assert!(matches!(
        sup.backup_now().unwrap(),
        BackupOutcome::Written(_)
    ));
}

/// One HTTP request to the console; the status and the body.
fn http(addr: SocketAddr, request: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut bytes = Vec::new();
    s.read_to_end(&mut bytes).unwrap();
    let out = String::from_utf8_lossy(&bytes).into_owned();
    let status = out[9..12].parse().unwrap();
    let body = out
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_owned())
        .unwrap_or_default();
    (status, body)
}

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ok() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_running_loop_and_its_console() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let invite = sam.invite(false).unwrap().to_text();
    let mut hub = w.hub("hub");
    member::join_with_invite(&mut hub.device, &invite, "Home hub").unwrap();
    let vault = vault_for(&hub);
    let (sup, health, control, data_dir) = supervise(hub);

    let (token, hash) = ops::new_token();
    let console = OpsServer::start(
        "127.0.0.1:0",
        OpsState {
            health: health.clone(),
            control: control.clone(),
            token_hash: hash,
            vault: Some(vault),
        },
    )
    .unwrap();
    let addr = console.addr();
    let running = std::thread::spawn(move || sup.run());
    wait_for("the first tick", || health.snapshot().last_ok_at.is_some());

    let host = format!("Host: {addr}\r\n");
    let bearer = format!("Authorization: Bearer {}\r\n", token.as_str());
    let (status, body) = http(addr, &format!("GET /healthz HTTP/1.1\r\n{host}\r\n"));
    assert_eq!((status, body.trim()), (200, "ok"));
    let (status, _) = http(addr, &format!("GET /api/status HTTP/1.1\r\n{host}\r\n"));
    assert_eq!(status, 401);
    let (status, _) = http(
        addr,
        &format!("GET /api/status HTTP/1.1\r\n{host}Authorization: Bearer nope\r\n\r\n"),
    );
    assert_eq!(status, 401);
    let (status, body) = http(
        addr,
        &format!("GET /api/status HTTP/1.1\r\n{host}{bearer}\r\n"),
    );
    assert_eq!(status, 200);
    let status_json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(status_json["household_name"], "The Riveras");
    assert_eq!(status_json["state"], "member");
    assert_eq!(status_json["grown_ups"], false);

    // The page, as a browser asks for it: the token as the password.
    use base64::Engine as _;
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("hub:{}", token.as_str()));
    let (status, page) = http(
        addr,
        &format!("GET / HTTP/1.1\r\n{host}Authorization: Basic {basic}\r\n\r\n"),
    );
    assert_eq!(status, 200);
    assert!(page.contains("The Riveras"));
    assert!(page.contains("Back up now"));
    let (status, _) = http(addr, &format!("GET / HTTP/1.1\r\n{host}\r\n"));
    assert_eq!(status, 401);

    // A form from another site is refused, even carrying the password.
    let (status, _) = http(
        addr,
        &format!(
            "POST /api/backup-now HTTP/1.1\r\n{host}Origin: http://evil.example\r\n\
             Authorization: Basic {basic}\r\nContent-Length: 0\r\n\r\n"
        ),
    );
    assert_eq!(status, 403);
    assert!(health.snapshot().backup.last.is_none());

    // Back up now, from the API.
    let (status, _) = http(
        addr,
        &format!("POST /api/backup-now HTTP/1.1\r\n{host}{bearer}Content-Length: 0\r\n\r\n"),
    );
    assert_eq!(status, 202);
    wait_for("the backup", || health.snapshot().backup.last.is_some());
    let snapshot = health.snapshot().backup.last.unwrap().snapshot;
    let (status, bytes) = http(
        addr,
        &format!("GET /api/backups/{snapshot}/household.hfbackup HTTP/1.1\r\n{host}{bearer}\r\n"),
    );
    assert_eq!(status, 200);
    assert!(!bytes.is_empty());
    let (status, _) = http(
        addr,
        &format!(
            "GET /api/backups/..%2F..%2Fkeys/household.hfbackup HTTP/1.1\r\n{host}{bearer}\r\n"
        ),
    );
    assert_eq!(status, 404);

    // `homefellow-node backup-now` asks through a file beside the status.
    let before = health.snapshot().backup.history.len();
    std::fs::write(data_dir.join("backup-now.request"), b"1").unwrap();
    wait_for("the second backup", || {
        health.snapshot().backup.history.len() > before
    });
    assert!(!data_dir.join("backup-now.request").exists());

    // Stopping returns the device, which is still a member.
    control.shutdown();
    let device = running.join().unwrap().unwrap();
    assert!(matches!(device.status().unwrap(), Status::Member { .. }));
    console.stop();
    let written = homefellow_node::supervisor::read_health(&data_dir.join("status.json")).unwrap();
    assert_eq!(written.household_name.as_deref(), Some("The Riveras"));
    assert_eq!(written.backup.history.len(), 2);
}

#[test]
fn joining_from_the_console_with_an_invite() {
    let w = World::new();
    let (mut sam, pic) = riveras(&w);
    let hub = w.hub("hub");
    let (sup, health, control, _) = supervise(hub);
    assert_eq!(health.snapshot().state, NodeState::WaitingToJoin);
    let running = std::thread::spawn(move || sup.run());

    control.request_join("not an invite at all");
    wait_for("the refusal", || {
        health.snapshot().pairing.last_result.is_some()
    });
    assert!(!health.snapshot().joined);

    let invite = sam.invite(false).unwrap().to_text();
    control.request_join(&format!("homefellow://join?invite={}", invite.as_str()));
    wait_for("joining", || health.snapshot().joined);
    wait_for("the photo", || health.snapshot().files_held == 1);
    let h = health.snapshot();
    assert_eq!(h.household_name.as_deref(), Some("The Riveras"));
    assert_eq!(
        h.pairing.last_result.as_deref(),
        Some("Joined The Riveras.")
    );
    control.shutdown();
    let device = running.join().unwrap().unwrap();
    assert!(device.file_path(&RowId::file(&pic)).is_some());
}

/// The mailbox in the hub's process holds the family's own household, and refuses anyone else who reaches it
/// starting one of their own (so it can't be used to fill the hub's disk), unless `max_households` says more.
#[cfg(feature = "embedded-mailbox")]
#[test]
fn the_mailbox_in_the_hub_holds_the_familys_household_and_refuses_a_second() {
    use std::sync::Arc;

    use homefellow_core::{
        Connector, MailboxAddress, MemoryKeyStore, SharedMailbox, StoreOptions, SyncError,
        SyncResult,
    };
    use homefellow_mailbox_client::HttpMailbox;
    use homefellow_node::config::MailboxConfig;
    use homefellow_node::mailbox::{mailbox_config, EmbeddedMailbox};
    use homefellow_protocol::MailboxError;

    homefellow_node::log::set_quiet(true);
    let dir = tempfile::tempdir().unwrap();
    let connector: Connector = Arc::new(|a: &MailboxAddress| -> SyncResult<SharedMailbox> {
        Ok(Arc::new(HttpMailbox::new(
            a.as_str(),
            Duration::from_secs(10),
        )))
    });
    let open = |name: &str| {
        Device::open(
            dir.path().join(format!("{name}.sqlite")),
            StoreOptions::default(),
            Box::new(MemoryKeyStore::new()),
            connector.clone(),
        )
        .unwrap()
    };
    let start = |d: &mut Device, url: &str, household: &str, who: u8| {
        d.start_household(
            url,
            household,
            "A phone",
            Person::New {
                id: person(who),
                name: "Someone".into(),
            },
        )
    };

    let config = mailbox_config(&MailboxConfig::default());
    assert_eq!(config.max_households, 1);
    let mailbox =
        EmbeddedMailbox::start("127.0.0.1:0", &dir.path().join("mailbox.db"), config).unwrap();
    let url = format!("http://{}", mailbox.addr().unwrap());
    let mut sam = open("sam");
    start(&mut sam, &url, "The Riveras", 0x5a).unwrap();
    // Someone else who reaches it is refused, and their phone is left as it was: not set up.
    let mut stranger = open("stranger");
    let refused = start(&mut stranger, &url, "Somebody else", 0x77).unwrap_err();
    assert!(
        matches!(refused, SyncError::Mailbox(MailboxError::Full)),
        "{refused:?}"
    );
    assert!(matches!(stranger.status().unwrap(), Status::NotSetUp));
    // The family's own household goes on as before.
    sam.sync().unwrap();
    mailbox.stop();

    // Told it may hold two, it takes a second.
    let roomier = mailbox_config(&MailboxConfig {
        max_households: 2,
        ..MailboxConfig::default()
    });
    let mailbox =
        EmbeddedMailbox::start("127.0.0.1:0", &dir.path().join("mailbox.db"), roomier).unwrap();
    let url = format!("http://{}", mailbox.addr().unwrap());
    let mut second = open("second");
    start(&mut second, &url, "The Okafors", 0x0a).unwrap();
    let mut third = open("third");
    assert!(matches!(
        start(&mut third, &url, "One too many", 0x0b).unwrap_err(),
        SyncError::Mailbox(MailboxError::Full)
    ));
    mailbox.stop();
}

#[test]
fn a_partial_snapshot_cannot_displace_the_last_verified_backup() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let vault = vault_for(&w.hub("vault"));
    let BackupOutcome::Written(before) = vault.write(&mut sam).unwrap() else {
        panic!("missing recovery code")
    };
    add_todo(&mut sam, "Buy blueberries");
    assert!(matches!(vault.write(&mut sam), Err(NodeError::Backup(_))));
    assert_eq!(vault.records(10), vec![before.clone()]);
    backup::verify_snapshot(&vault.dir().join(&before.snapshot)).unwrap();
    assert!(sam.backup_wanted().unwrap());
    sam.sync().unwrap();
    let BackupOutcome::Written(next) = vault.write(&mut sam).unwrap() else {
        panic!("missing replacement")
    };
    assert!(next.position > before.position);
    assert!(!sam.backup_wanted().unwrap());
}
