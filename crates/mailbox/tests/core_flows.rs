//! The core's devices against the real plain server over HTTP, as a queue: the flows of the core's simulated
//! copies (crates/sim/tests/all/copies.rs), with nothing standing in for the mailbox. The devices' clocks and the
//! mailbox's are one clock the test moves; nothing sleeps.

mod common;

use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use common::t0;
use homefellow_core::{
    Connector, Device, Event, MailboxAddress, MemoryKeyStore, Person, SaveOptions, SharedMailbox,
    Stop, StoreOptions, SyncReport, SyncResult, Who, Write,
};
use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, ManualClock, SqliteStorage, WallClock};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::mailbox::{DAY_MS, DEFAULT_GRACE_MS};
use homefellow_protocol::{Kind, RowId, Value};

struct World {
    clock: Arc<ManualClock>,
    url: String,
    connector: Connector,
    dir: tempfile::TempDir,
    _server: Server,
}

impl World {
    fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(ManualClock::new(t0()));
        let storage = SqliteStorage::open(&dir.path().join("mailbox.db")).unwrap();
        let config = Config {
            tidy_every_ms: 0,
            ..Config::default()
        };
        let service = Arc::new(MailboxService::new(storage, clock.clone(), config));
        let server = Server::start(
            TcpListener::bind("127.0.0.1:0").unwrap(),
            service,
            Logging::Off,
        )
        .unwrap();
        let url = format!("http://{}", server.addr());
        let connector: Connector = Arc::new(|a: &MailboxAddress| -> SyncResult<SharedMailbox> {
            Ok(Arc::new(HttpMailbox::new(
                a.as_str(),
                Duration::from_secs(10),
            )))
        });
        World {
            clock,
            url,
            connector,
            dir,
            _server: server,
        }
    }

    fn device(&self, name: &str) -> Device {
        let clock = self.clock.clone();
        let options = StoreOptions {
            now: Arc::new(move || clock.now()),
            ..StoreOptions::default()
        };
        Device::open(
            self.dir.path().join(format!("{name}.sqlite")),
            options,
            Box::new(MemoryKeyStore::new()),
            self.connector.clone(),
        )
        .unwrap()
    }

    fn advance(&self, ms: i64) {
        self.clock.advance(ms);
    }
}

fn person(byte: u8) -> RowId {
    RowId::from_bytes([byte; 16])
}

fn add_todo(d: &mut Device, title: &str) -> RowId {
    d.store_mut()
        .save(
            Who::person(person(0x5a)),
            Kind::Add,
            vec![Write::add("todo", [("title", Value::text(title))])],
        )
        .unwrap()
        .ids[0]
        .clone()
}

fn title(d: &Device, todo: &RowId) -> Option<Value> {
    d.store()
        .row("todo", todo)
        .unwrap()
        .map(|r| r.get("title").clone())
}

/// Syncs every device until none has anything more to do.
fn settle(devices: &mut [&mut Device]) {
    for _ in 0..6 {
        for d in devices.iter_mut() {
            let r = d.sync().unwrap();
            assert!(r.stopped.is_none(), "{r:?}");
        }
    }
}

fn agree(devices: &mut [&mut Device]) {
    let first = devices[0].store().snapshot().unwrap();
    for d in devices.iter().skip(1) {
        assert_eq!(d.store().snapshot().unwrap(), first);
    }
}

fn copy_loaded(r: &SyncReport) -> bool {
    r.events
        .iter()
        .any(|e| matches!(e, Event::CopyLoaded { .. }))
}

/// Sam and Jo, with a few to-dos, in step.
fn household(w: &World) -> (Device, Device) {
    let mut sam = w.device("sam");
    sam.start_household(
        &w.url,
        "The Riveras",
        "Sam's iPhone",
        Some(person(0x5a)).into(),
    )
    .unwrap();
    let mut jo = w.device("jo");
    let invite = sam.invite(true).unwrap().to_text();
    jo.join(&invite, "Jo's iPhone", Some(person(0x70)).into())
        .unwrap();
    for i in 0..5 {
        add_todo(&mut sam, &format!("Before {i}"));
    }
    settle(&mut [&mut sam, &mut jo]);
    (sam, jo)
}

/// Lets the mailbox drop what every device has stored: a grace period on, and a request to tidy. Checks that it
/// did: no bundle, and no file, is left in the mailbox's database.
fn drop_what_all_hold(w: &World, d: &mut Device) {
    let count = |sql: &str| -> i64 {
        rusqlite::Connection::open(w.dir.path().join("mailbox.db"))
            .unwrap()
            .query_row(sql, [], |r| r.get(0))
            .unwrap()
    };
    assert!(count("SELECT COUNT(*) FROM item WHERE device IS NOT NULL") > 0);
    w.advance(DEFAULT_GRACE_MS + 1);
    d.sync().unwrap();
    assert_eq!(
        count("SELECT COUNT(*) FROM item WHERE device IS NOT NULL"),
        0,
        "the bundles went"
    );
    assert_eq!(count("SELECT COUNT(*) FROM file"), 0, "the files went");
}

#[test]
fn joining_by_the_invites_copy_on_a_household_whose_history_is_gone() {
    let w = World::new();
    let (mut sam, mut jo) = household(&w);
    drop_what_all_hold(&w, &mut sam);
    let (invite, left) = sam.invite_with_copy(true, true).unwrap();
    assert!(left, "the copy was left with the invite");
    let mut nora = w.device("nora");
    let r = nora
        .join(&invite.to_text(), "Nora's iPad", Person::Nobody)
        .unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(copy_loaded(&r), "{r:?}");
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    agree(&mut [&mut sam, &mut jo, &mut nora]);
}

#[test]
fn joining_with_no_copy_asks_and_waits_for_another_device() {
    let w = World::new();
    let (mut sam, mut jo) = household(&w);
    drop_what_all_hold(&w, &mut sam);
    let (invite, _) = sam.invite_with_copy(true, false).unwrap();
    let mut nora = w.device("nora");
    let r = nora
        .join(&invite.to_text(), "Nora's iPad", Person::Nobody)
        .unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy), "{r:?}");
    assert_eq!(nora.sync().unwrap().stopped, Some(Stop::WaitingForCopy));
    let r = sam.sync().unwrap();
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::CopyAnswered { .. })),
        "{r:?}"
    );
    // Jo comes after: nothing left to answer, and no error.
    let r = jo.sync().unwrap();
    assert!(
        !r.events
            .iter()
            .any(|e| matches!(e, Event::CopyAnswered { .. })),
        "{r:?}"
    );
    let r = nora.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(copy_loaded(&r));
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    agree(&mut [&mut sam, &mut jo, &mut nora]);
}

#[test]
fn a_device_too_far_behind_gets_a_copy_and_keeps_what_it_made_offline() {
    let w = World::new();
    let (mut sam, mut jo) = household(&w);
    // Jo's phone goes in a drawer with a change not sent: it simply doesn't sync for a month.
    let made = jo
        .store_mut()
        .save(
            Who::person(person(0x70)),
            Kind::Add,
            vec![Write::add(
                "todo",
                [("title", Value::text("Made in the drawer"))],
            )],
        )
        .unwrap()
        .ids[0]
        .clone();
    for i in 0..4 {
        add_todo(&mut sam, &format!("While Jo was away {i}"));
    }
    sam.sync().unwrap();
    w.advance(31 * DAY_MS);
    add_todo(&mut sam, "A month on");
    sam.sync().unwrap();
    let r = jo.sync().unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy), "{r:?}");
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::TooFarBehind { .. })),
        "{r:?}"
    );
    sam.sync().unwrap();
    let r = jo.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(copy_loaded(&r));
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(
        title(&sam, &made),
        Some(Value::text("Made in the drawer")),
        "Jo's change made offline reached Sam"
    );
}

#[test]
fn a_file_gone_from_the_queue_is_asked_for_and_stored_again() {
    let w = World::new();
    let (mut sam, mut jo) = household(&w);
    let pic: Vec<u8> = (0..40_000u32).map(|i| (i % 251) as u8).collect();
    let biscuit = homefellow_core::home::NewEntity {
        name: "Biscuit".into(),
        picture: None,
        fields: homefellow_core::home::KindFields::Animal(Default::default()),
    };
    let biscuit = sam
        .store_mut()
        .add_entity(&person(0x5a), &biscuit, &SaveOptions::default())
        .unwrap()
        .id;
    sam.set_photo(&person(0x5a), &biscuit, &pic, &SaveOptions::default())
        .unwrap();
    sam.send_files().unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(jo.fetch_files().unwrap().fetched, vec![RowId::file(&pic)]);
    // Both hold it: a grace period on it goes from the mailbox.
    drop_what_all_hold(&w, &mut sam);
    // Nora joins later, from the invite's copy, which lists the photo but doesn't carry it.
    let (invite, _) = sam.invite_with_copy(true, true).unwrap();
    let mut nora = w.device("nora");
    nora.join(&invite.to_text(), "Nora's iPad", Person::Nobody)
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    let got = nora.fetch_files().unwrap();
    assert_eq!(
        got.waiting,
        vec![RowId::file(&pic)],
        "missing, never an error, and asked for"
    );
    // Jo's phone opens and stores it again; Nora fetches it.
    jo.sync().unwrap();
    assert_eq!(nora.fetch_files().unwrap().fetched, vec![RowId::file(&pic)]);
}

#[derive(Default)]
struct CallCounts {
    collect: std::sync::atomic::AtomicUsize,
    ack: std::sync::atomic::AtomicUsize,
    wanted: std::sync::atomic::AtomicUsize,
}

/// Wraps a real `HttpMailbox`, counting calls and optionally simulating an un-upgraded server that drops
/// unknown fields on `CollectAfter` (causing `BadSignature` if `ack_through` is sent) and omits `has_wanted` /
/// `holding_back` on `Collected`.
struct CountingMailbox {
    inner: HttpMailbox,
    counts: Arc<CallCounts>,
    old_server: bool,
}

impl homefellow_protocol::Mailbox for CountingMailbox {
    fn start(
        &self,
        r: &homefellow_protocol::mailbox::StartRequest,
    ) -> Result<homefellow_protocol::MemberList, homefellow_protocol::MailboxError> {
        self.inner.start(r)
    }
    fn join(
        &self,
        r: &homefellow_protocol::mailbox::JoinRequest,
    ) -> Result<homefellow_protocol::mailbox::JoinResponse, homefellow_protocol::MailboxError> {
        self.inner.join(r)
    }
    fn leave_invite(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::LeaveInvite>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.leave_invite(r)
    }
    fn remove_device(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::RemoveRequest>,
    ) -> Result<homefellow_protocol::MemberList, homefellow_protocol::MailboxError> {
        self.inner.remove_device(r)
    }
    fn read_members(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::ReadMembers>,
    ) -> Result<homefellow_protocol::MemberList, homefellow_protocol::MailboxError> {
        self.inner.read_members(r)
    }
    fn collect_keys(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::CollectKeys>,
    ) -> Result<homefellow_protocol::mailbox::CollectedKeys, homefellow_protocol::MailboxError>
    {
        self.inner.collect_keys(r)
    }
    fn send_bundle(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::SendBundle>,
    ) -> Result<homefellow_protocol::mailbox::Receipt, homefellow_protocol::MailboxError> {
        self.inner.send_bundle(r)
    }
    fn collect(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::CollectAfter>,
    ) -> Result<homefellow_protocol::mailbox::Collected, homefellow_protocol::MailboxError> {
        self.counts
            .collect
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self.old_server && r.request.ack_through.is_some() {
            // An un-upgraded server drops unknown fields before re-serializing and checking the signature.
            return Err(homefellow_protocol::MailboxError::BadSignature);
        }
        let mut page = self.inner.collect(r)?;
        if self.old_server {
            page.has_wanted = None;
            page.holding_back = None;
        }
        Ok(page)
    }
    fn put_file(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::PutFile>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.put_file(r)
    }
    fn get_file(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::GetFile>,
    ) -> Result<homefellow_protocol::mailbox::SealedFile, homefellow_protocol::MailboxError> {
        self.inner.get_file(r)
    }
    fn set_wake(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::SetWake>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.set_wake(r)
    }
    fn set_recovery(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::SetRecoveryRequest>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.set_recovery(r)
    }
    fn lookup_recovery(
        &self,
        r: &homefellow_protocol::mailbox::LookupRecovery,
    ) -> Result<homefellow_protocol::mailbox::RecoveryLookup, homefellow_protocol::MailboxError>
    {
        self.inner.lookup_recovery(r)
    }
    fn use_recovery(
        &self,
        r: &homefellow_protocol::mailbox::UseRecoveryRequest,
    ) -> Result<homefellow_protocol::mailbox::RecoveryResponse, homefellow_protocol::MailboxError>
    {
        self.inner.use_recovery(r)
    }
    fn acknowledge(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::Acknowledge>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.counts
            .ack
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.acknowledge(r)
    }
    fn read_membership(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::ReadMembership>,
    ) -> Result<homefellow_protocol::mailbox::Collected, homefellow_protocol::MailboxError> {
        self.inner.read_membership(r)
    }
    fn put_invite_copy(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::PutInviteCopy>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.put_invite_copy(r)
    }
    fn get_invite_copy(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::GetInviteCopy>,
    ) -> Result<homefellow_protocol::mailbox::CopyPart, homefellow_protocol::MailboxError> {
        self.inner.get_invite_copy(r)
    }
    fn want_copy(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::WantCopy>,
    ) -> Result<homefellow_protocol::mailbox::CopyWanted, homefellow_protocol::MailboxError> {
        self.inner.want_copy(r)
    }
    fn read_wanted(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::ReadWanted>,
    ) -> Result<homefellow_protocol::mailbox::Wanted, homefellow_protocol::MailboxError> {
        self.counts
            .wanted
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.read_wanted(r)
    }
    fn put_wanted_copy(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::PutWantedCopy>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.put_wanted_copy(r)
    }
    fn get_wanted_copy(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::GetWantedCopy>,
    ) -> Result<homefellow_protocol::mailbox::CopyPart, homefellow_protocol::MailboxError> {
        self.inner.get_wanted_copy(r)
    }
    fn want_file(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::WantFile>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.want_file(r)
    }
    fn cancel_invite(
        &self,
        r: &homefellow_protocol::mailbox::Authed<homefellow_protocol::mailbox::CancelInvite>,
    ) -> Result<homefellow_protocol::mailbox::Done, homefellow_protocol::MailboxError> {
        self.inner.cancel_invite(r)
    }
}

fn counted_device(w: &World, name: &str, counts: Arc<CallCounts>, old_server: bool) -> Device {
    let clock = w.clock.clone();
    let options = StoreOptions {
        now: Arc::new(move || clock.now()),
        ..StoreOptions::default()
    };
    let connector: Connector = Arc::new(move |a: &MailboxAddress| -> SyncResult<SharedMailbox> {
        Ok(Arc::new(CountingMailbox {
            inner: HttpMailbox::new(a.as_str(), Duration::from_secs(10)),
            counts: counts.clone(),
            old_server,
        }))
    });
    Device::open(
        w.dir.path().join(format!("{name}.sqlite")),
        options,
        Box::new(MemoryKeyStore::new()),
        connector,
    )
    .unwrap()
}

#[test]
fn single_round_trip_sync_skips_wanted_and_piggybacks_ack() {
    let w = World::new();
    let sam_counts = Arc::new(CallCounts::default());
    let jo_counts = Arc::new(CallCounts::default());
    let mut sam = counted_device(&w, "sam", sam_counts.clone(), false);
    sam.start_household(
        &w.url,
        "The Riveras",
        "Sam's iPhone",
        Some(person(0x5a)).into(),
    )
    .unwrap();
    let mut jo = counted_device(&w, "jo", jo_counts.clone(), false);
    let invite = sam.invite(true).unwrap().to_text();
    jo.join(&invite, "Jo's iPhone", Some(person(0x70)).into())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);

    // Reset counters and run an idle sync on Jo: must be exactly 1 collect, 0 ack, 0 wanted.
    use std::sync::atomic::Ordering::SeqCst;
    jo_counts.collect.store(0, SeqCst);
    jo_counts.ack.store(0, SeqCst);
    jo_counts.wanted.store(0, SeqCst);
    let r = jo.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(jo_counts.collect.load(SeqCst), 1);
    assert_eq!(jo_counts.ack.load(SeqCst), 0);
    assert_eq!(jo_counts.wanted.load(SeqCst), 0);

    // Sam adds a todo and syncs; Jo syncs to receive it: ack is piggybacked on Jo's trailing collect!
    let todo = add_todo(&mut sam, "Pick up milk");
    sam.sync().unwrap();
    jo_counts.collect.store(0, SeqCst);
    jo_counts.ack.store(0, SeqCst);
    jo_counts.wanted.store(0, SeqCst);
    let r = jo.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(title(&jo, &todo), Some(Value::text("Pick up milk")));
    assert_eq!(
        jo_counts.ack.load(SeqCst),
        0,
        "ack must piggyback on trailing collect"
    );
    assert_eq!(
        jo_counts.wanted.load(SeqCst),
        0,
        "wanted must be skipped when has_wanted == Some(false)"
    );
    // Confirm the server actually recorded both devices' piggybacked acks by advancing past grace.
    drop_what_all_hold(&w, &mut sam);
}

#[test]
fn new_client_syncs_cleanly_against_old_server_without_ack_through_or_inline_wanted() {
    let w = World::new();
    let sam_counts = Arc::new(CallCounts::default());
    let jo_counts = Arc::new(CallCounts::default());
    let mut sam = counted_device(&w, "sam-old", sam_counts.clone(), true);
    sam.start_household(
        &w.url,
        "The Riveras",
        "Sam's iPhone",
        Some(person(0x5a)).into(),
    )
    .unwrap();
    let mut jo = counted_device(&w, "jo-old", jo_counts.clone(), true);
    let invite = sam.invite(true).unwrap().to_text();
    jo.join(&invite, "Jo's iPhone", Some(person(0x70)).into())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);

    use std::sync::atomic::Ordering::SeqCst;
    jo_counts.ack.store(0, SeqCst);
    jo_counts.wanted.store(0, SeqCst);
    let todo = add_todo(&mut sam, "Old server still works");
    sam.sync().unwrap();
    let r = jo.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(
        title(&jo, &todo),
        Some(Value::text("Old server still works"))
    );
    assert!(
        jo_counts.ack.load(SeqCst) >= 1,
        "must fall back to /v1/ack on old server"
    );
    assert!(
        jo_counts.wanted.load(SeqCst) >= 1,
        "must fall back to /v1/wanted on old server"
    );
    agree(&mut [&mut sam, &mut jo]);
}
