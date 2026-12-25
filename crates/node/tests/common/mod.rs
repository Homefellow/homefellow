//! What the hub's tests share: a real mailbox over HTTP in this process, the Riveras' phones, and the hub's
//! device opened the way `homefellow-node` opens it (sealed keys, counted mailbox). The phones' clocks and the
//! mailbox's are one clock the tests move; nothing sleeps for it.
#![allow(dead_code)]

use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use homefellow_core::family_screen::NodeSettingsChange;
use homefellow_core::{
    Connector, Device, MailboxAddress, MemoryKeyStore, Person, SaveOptions, SharedMailbox,
    StoreOptions, SyncResult, Who, Write,
};
use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, ManualClock, SqliteStorage, WallClock};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_near::{EndpointOptions, RelayChoice};
use homefellow_node::api::{ApiServer, ApiState};
use homefellow_node::ask::AskJobs;
use homefellow_node::backup::{Retention, Vault, VaultSettings};
use homefellow_node::config::NodeConfig;
use homefellow_node::connectors::caldav::CalendarFeeds;
use homefellow_node::connectors::immich::ImmichBridge;
use homefellow_node::context::HubContext;
use homefellow_node::http::{self as hub_http, Limits, Request, Response};
use homefellow_node::keystore::{
    EncryptedFileKeyStore, HubItem, KeyMode, MasterKey, SharedKeyStore,
};
use homefellow_node::member::{self, MailboxCounters};
use homefellow_node::supervisor::{Control, HealthHandle, Supervisor, SupervisorOptions};
use homefellow_node::tunnel::TunnelServer;
use homefellow_node::webhooks::Webhooks;
use homefellow_protocol::mailbox::DEFAULT_GRACE_MS;
use homefellow_protocol::{Kind, Moment, RowId, Value};

/// When the tests start.
pub fn t0() -> Moment {
    Moment::parse("2026-11-28T09:30:00.000Z").unwrap()
}

/// A person's id, made by the test.
pub fn person(byte: u8) -> RowId {
    RowId::from_bytes([byte; 16])
}

/// Sam, the grown-up whose phone starts the household.
pub fn sam_id() -> RowId {
    person(0x5a)
}

/// A photo of Biscuit the dog: 40 KB of bytes nobody would mistake for anything else.
pub fn biscuit_photo() -> Vec<u8> {
    (0..40_000u32).map(|i| ((i * 7 + 3) % 251) as u8).collect()
}

pub struct World {
    pub clock: Arc<ManualClock>,
    pub url: String,
    pub connector: Connector,
    pub dir: tempfile::TempDir,
    server: Option<Server>,
}

/// The hub's device and what counts its work.
pub struct Hub {
    pub device: Device,
    pub counters: Arc<MailboxCounters>,
    pub data_dir: PathBuf,
    /// The device's key store, shared with the hub's API as `homefellow-node run` shares it.
    pub keys: SharedKeyStore,
    /// The tunnel's key, kept sealed beside the device's keys.
    pub tunnel_key: zeroize::Zeroizing<[u8; 32]>,
}

impl World {
    pub fn new() -> World {
        homefellow_node::log::set_quiet(true);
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
            server: Some(server),
        }
    }

    /// The mailbox goes away (the hub's folder stays).
    pub fn stop_mailbox(&mut self) {
        if let Some(s) = self.server.take() {
            s.stop();
        }
    }

    pub fn options(&self) -> StoreOptions {
        let clock = self.clock.clone();
        StoreOptions {
            now: Arc::new(move || clock.now()),
            ..StoreOptions::default()
        }
    }

    /// A phone, with its keys in memory the test can read (a family screen or phone talking to the hub signs
    /// with them and opens the hub's answers with them).
    pub fn phone_with_keys(&self, name: &str) -> (Device, MemoryKeyStore) {
        let keys = MemoryKeyStore::new();
        let d = Device::open(
            self.dir.path().join(format!("{name}.sqlite")),
            self.options(),
            Box::new(keys.clone()),
            self.connector.clone(),
        )
        .unwrap();
        (d, keys)
    }

    /// A phone, with its keys in memory.
    pub fn phone(&self, name: &str) -> Device {
        Device::open(
            self.dir.path().join(format!("{name}.sqlite")),
            self.options(),
            Box::new(MemoryKeyStore::new()),
            self.connector.clone(),
        )
        .unwrap()
    }

    /// The hub's device in its own data folder, opened as `homefellow-node` opens it: keys sealed with a master
    /// key, every mailbox counted.
    pub fn hub(&self, name: &str) -> Hub {
        let data_dir = self.dir.path().join(name);
        let store = EncryptedFileKeyStore::open(
            member::keys_dir(&data_dir),
            KeyMode::Sealed(MasterKey::from_bytes([0x42; 32])),
        )
        .unwrap();
        let tunnel_key = store.hub_secret(HubItem::TunnelKey).unwrap();
        let keys = SharedKeyStore::new(Box::new(store));
        let counters = Arc::new(MailboxCounters::default());
        let device = member::open_device(
            &data_dir,
            Box::new(keys.clone()),
            member::counting_connector(self.connector.clone(), counters.clone()),
            self.options(),
        )
        .unwrap();
        Hub {
            device,
            counters,
            data_dir,
            keys,
            tunnel_key,
        }
    }

    pub fn advance(&self, ms: i64) {
        self.clock.advance(ms);
    }

    /// How many rows of a kind the mailbox's database holds.
    pub fn mailbox_count(&self, sql: &str) -> i64 {
        rusqlite_count(&self.dir.path().join("mailbox.db"), sql)
    }

    /// Lets the mailbox drop what every device has stored: the grace period passes, and `d` makes a request.
    pub fn drop_what_all_hold(&self, d: &mut Device) {
        self.advance(DEFAULT_GRACE_MS + 1);
        d.sync().unwrap();
    }
}

fn rusqlite_count(path: &std::path::Path, sql: &str) -> i64 {
    rusqlite::Connection::open(path)
        .unwrap()
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

/// Sam's phone starts the Riveras with a recovery code (set when it first catches up), a few to-dos, and a
/// photo of Biscuit the dog, sent. Returns Sam's phone and the photo's bytes.
pub fn riveras(w: &World) -> (Device, Vec<u8>) {
    let mut sam = w.phone("sam");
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
    sam.sync().unwrap();
    assert!(
        sam.has_recovery_code().unwrap(),
        "set when it first caught up"
    );
    for title in [
        "Book the dentist",
        "Renew the car's insurance",
        "Buy dog food",
    ] {
        add_todo(&mut sam, title);
    }
    let pic = biscuit_photo();
    let biscuit = homefellow_core::home::NewEntity {
        name: "Biscuit".into(),
        picture: None,
        fields: homefellow_core::home::KindFields::Animal(Default::default()),
    };
    let biscuit = sam
        .store_mut()
        .add_entity(&sam_id(), &biscuit, &SaveOptions::default())
        .unwrap()
        .id;
    sam.set_photo(&sam_id(), &biscuit, &pic, &SaveOptions::default())
        .unwrap();
    sam.sync().unwrap();
    let sent = sam.send_files().unwrap();
    assert_eq!(sent.sent, vec![RowId::file(&pic)]);
    (sam, pic)
}

pub fn add_todo(d: &mut Device, title: &str) -> RowId {
    d.store_mut()
        .save(
            Who::person(sam_id()),
            Kind::Add,
            vec![Write::add("todo", [("title", Value::text(title))])],
        )
        .unwrap()
        .ids[0]
        .clone()
}

/// The to-dos' titles a device holds, sorted.
pub fn todo_titles(d: &Device) -> Vec<String> {
    let mut titles: Vec<String> = d
        .store()
        .rows("todo", false)
        .unwrap()
        .iter()
        .filter_map(|r| {
            r.values
                .get("title")
                .and_then(|v| v.as_text())
                .map(str::to_owned)
        })
        .collect();
    titles.sort();
    titles
}

/// The vault for a hub, keeping everything.
pub fn vault_for(hub: &Hub) -> Vault {
    Vault::new(VaultSettings {
        dir: hub.data_dir.join("backups"),
        retention: Retention {
            keep_last: 10,
            keep_daily: 0,
            keep_weekly: 0,
            keep_monthly: 0,
        },
        post_hook: Vec::new(),
    })
}

/// The loop's options for a test: backups only when asked, side by side on this computer only.
pub fn options_for(hub: &Hub) -> SupervisorOptions {
    SupervisorOptions {
        device_name: "Home hub".into(),
        sync_interval: Duration::from_millis(200),
        backup_interval: None,
        status_file: Some(hub.data_dir.join("status.json")),
        backup_request_file: Some(hub.data_dir.join("backup-now.request")),
        temp_dir: hub.data_dir.join("tmp"),
        pairing: loopback(),
        live_watch: false,
    }
}

/// Side by side on this computer only, with no relay.
pub fn loopback() -> EndpointOptions {
    EndpointOptions {
        relay: RelayChoice::Disabled,
        loopback_only: true,
        ..EndpointOptions::default()
    }
}

/// The hub's loop over its device.
pub fn supervise(hub: Hub) -> (Supervisor, HealthHandle, Arc<Control>, PathBuf) {
    let health = HealthHandle::default();
    let control = Control::new();
    let vault = vault_for(&hub);
    let opts = options_for(&hub);
    let data_dir = hub.data_dir.clone();
    let s = Supervisor::new(
        hub.device,
        vault,
        hub.counters,
        health.clone(),
        control.clone(),
        opts,
    )
    .unwrap();
    (s, health, control, data_dir)
}

/// A mailbox that can't be reached for setting the recovery code while `blocked` is on (everything else passes
/// through): how a household ends up with no recovery code yet.
pub struct RefuseRecovery {
    pub inner: SharedMailbox,
    pub blocked: Arc<std::sync::atomic::AtomicBool>,
}

mod refuse_recovery {
    use super::RefuseRecovery;
    use homefellow_protocol::mailbox::*;
    use homefellow_protocol::{Mailbox, MailboxError, MemberList};
    use std::sync::atomic::Ordering;

    impl Mailbox for RefuseRecovery {
        fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
            self.inner.start(r)
        }
        fn join(&self, r: &JoinRequest) -> Result<JoinResponse, MailboxError> {
            self.inner.join(r)
        }
        fn leave_invite(&self, r: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
            self.inner.leave_invite(r)
        }
        fn remove_device(&self, r: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
            self.inner.remove_device(r)
        }
        fn read_members(&self, r: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
            self.inner.read_members(r)
        }
        fn collect_keys(&self, r: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
            self.inner.collect_keys(r)
        }
        fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
            self.inner.send_bundle(r)
        }
        fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
            self.inner.collect(r)
        }
        fn put_file(&self, r: &Authed<PutFile>) -> Result<Done, MailboxError> {
            self.inner.put_file(r)
        }
        fn get_file(&self, r: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
            self.inner.get_file(r)
        }
        fn set_wake(&self, r: &Authed<SetWake>) -> Result<Done, MailboxError> {
            self.inner.set_wake(r)
        }
        fn set_recovery(&self, r: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
            if self.blocked.load(Ordering::SeqCst) {
                return Err(MailboxError::Transport {
                    message: "no answer".into(),
                });
            }
            self.inner.set_recovery(r)
        }
        fn lookup_recovery(&self, r: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
            self.inner.lookup_recovery(r)
        }
        fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
            self.inner.use_recovery(r)
        }
        fn acknowledge(&self, r: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
            self.inner.acknowledge(r)
        }
        fn read_membership(&self, r: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
            self.inner.read_membership(r)
        }
        fn put_invite_copy(&self, r: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
            self.inner.put_invite_copy(r)
        }
        fn get_invite_copy(&self, r: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
            self.inner.get_invite_copy(r)
        }
        fn want_copy(&self, r: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
            self.inner.want_copy(r)
        }
        fn read_wanted(&self, r: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
            self.inner.read_wanted(r)
        }
        fn put_wanted_copy(&self, r: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
            self.inner.put_wanted_copy(r)
        }
        fn get_wanted_copy(&self, r: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
            self.inner.get_wanted_copy(r)
        }
        fn want_file(&self, r: &Authed<WantFile>) -> Result<Done, MailboxError> {
            self.inner.want_file(r)
        }
        fn cancel_invite(&self, r: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
            self.inner.cancel_invite(r)
        }
    }
}

impl World {
    /// A phone whose mailbox can't be reached for setting the recovery code while `blocked` is on.
    pub fn phone_without_recovery(
        &self,
        name: &str,
        blocked: Arc<std::sync::atomic::AtomicBool>,
    ) -> Device {
        let inner = self.connector.clone();
        let connector: Connector =
            Arc::new(move |a: &MailboxAddress| -> SyncResult<SharedMailbox> {
                Ok(Arc::new(RefuseRecovery {
                    inner: inner.connect(a)?,
                    blocked: blocked.clone(),
                }))
            });
        Device::open(
            self.dir.path().join(format!("{name}.sqlite")),
            self.options(),
            Box::new(MemoryKeyStore::new()),
            connector,
        )
        .unwrap()
    }
}

/// Sam's phone lets the hub write what `change` says (`device_settings.node_write_*`, a grown-up's to say), and
/// waits for the running hub to have heard it.
pub fn sam_lets_the_hub(sam: &mut Device, hub: &RunningHub, change: NodeSettingsChange) {
    let id = RowId::from_bytes(*hub.ctx.device_id().unwrap().as_bytes());
    sam.store_mut()
        .set_node_settings(
            &Who::person(sam_id()),
            &id,
            &change,
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    let heard = |w: &homefellow_node::connectors::WritesHealth| {
        let h = &w.household;
        w.node
            && change.write_lists.is_none_or(|b| h.lists == b)
            && change.write_calendars.is_none_or(|b| h.calendars == b)
            && change.write_todos.is_none_or(|b| h.todos == b)
            && change.write_home.is_none_or(|b| h.home == b)
    };
    hub.wait_for(20, |h| heard(&h.connectors.writes));
}

/// Sam's phone lets the hub's device (not running) write what `change` says, and the hub catches up.
pub fn sam_lets_hub_device(sam: &mut Device, hub: &mut Hub, change: NodeSettingsChange) {
    let id = RowId::from_bytes(*hub.device.device_id().unwrap().as_bytes());
    sam.store_mut()
        .set_node_settings(
            &Who::person(sam_id()),
            &id,
            &change,
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    hub.device.sync().unwrap();
}

/// The hub joined to Sam's household with an invite for a device that isn't a grown-up's, as the household's
/// home hub, caught up.
pub fn joined_hub(w: &World, sam: &mut Device, name: &str) -> Hub {
    let invite = sam.invite(false).unwrap().to_text();
    let mut hub = w.hub(name);
    member::join_with_invite(&mut hub.device, invite.as_str(), "Home hub").unwrap();
    hub.device.sync().unwrap();
    sam.sync().unwrap();
    hub.device.sync().unwrap();
    hub
}

/// A second phone (Jo's, a grown-up's) joined to Sam's household, with keys the test can read.
pub fn joined_phone(
    w: &World,
    sam: &mut Device,
    name: &str,
    adult: bool,
) -> (Device, MemoryKeyStore) {
    let invite = sam.invite(adult).unwrap().to_text();
    let (mut d, keys) = w.phone_with_keys(name);
    d.join(invite.as_str(), &format!("{name}'s phone"), Person::Nobody)
        .unwrap();
    d.sync().unwrap();
    sam.sync().unwrap();
    d.sync().unwrap();
    (d, keys)
}

/// A hub's `node.toml`, read from `extra` (TOML after `data_dir`), with paths relative to the hub's folder.
pub fn hub_config(hub_dir: &std::path::Path, extra: &str) -> NodeConfig {
    let text = format!(
        "data_dir = {}\n{extra}",
        serde_json::to_string(&hub_dir.to_string_lossy()).unwrap()
    );
    NodeConfig::parse(&text, hub_dir).unwrap()
}

/// The hub running as `homefellow-node run` runs it: its loop on a thread, its API on loopback, and whatever
/// connectors the configuration turns on.
pub struct RunningHub {
    pub ctx: Arc<HubContext>,
    pub control: Arc<Control>,
    pub health: HealthHandle,
    pub api: ApiServer,
    pub data_dir: PathBuf,
    /// The tunnel, when the configuration turns it on.
    pub tunnel: Option<TunnelServer>,
    /// Ask on the hub, when the configuration turns it on.
    pub ask: Option<Arc<AskJobs>>,
    photos: Option<Arc<ImmichBridge>>,
    feeds: Option<CalendarFeeds>,
    webhooks: Option<Webhooks>,
    thread: Option<std::thread::JoinHandle<Device>>,
}

impl RunningHub {
    /// Starts `hub` with `cfg`'s API (on a loopback port of its own), connectors and webhooks.
    pub fn start(w: &World, mut hub: Hub, cfg: &NodeConfig) -> RunningHub {
        let health = HealthHandle::default();
        let control = Control::new();
        let ctx = HubContext::new(
            member::store_path(&hub.data_dir),
            w.options(),
            hub.keys.clone(),
            control.clone(),
            health.clone(),
        );
        let photos = cfg
            .immich
            .enabled
            .then(|| ImmichBridge::start(cfg, ctx.clone()).unwrap());
        let ask = cfg
            .ask
            .enabled
            .then(|| AskJobs::start(cfg, ctx.clone()).unwrap());
        let state =
            Arc::new(ApiState::from_config(cfg, ctx.clone(), photos.clone()).with_ask(ask.clone()));
        let api = ApiServer::start_shared("127.0.0.1:0", state.clone()).unwrap();
        let tunnel = cfg
            .tunnel
            .enabled
            .then(|| TunnelServer::start(&cfg.tunnel, &hub.tunnel_key, state.clone()).unwrap());
        let feeds =
            (!cfg.calendars.is_empty()).then(|| CalendarFeeds::start(cfg, ctx.clone()).unwrap());
        let webhooks = Webhooks::configure(cfg, ctx.clone(), &mut hub.device).unwrap();
        let vault = vault_for(&hub);
        let opts = options_for(&hub);
        let data_dir = hub.data_dir.clone();
        let mut sup = Supervisor::new(
            hub.device,
            vault,
            hub.counters,
            health.clone(),
            control.clone(),
            opts,
        )
        .unwrap();
        if let Some(wh) = &webhooks {
            sup.add_tick_hook(wh.tick_hook());
        }
        let thread = std::thread::spawn(move || sup.run().unwrap());
        RunningHub {
            ctx,
            control,
            health,
            api,
            data_dir,
            tunnel,
            ask,
            photos,
            feeds,
            webhooks,
            thread: Some(thread),
        }
    }

    /// The Immich photo bridge, when the configuration turns it on.
    pub fn photos(&self) -> Option<&Arc<ImmichBridge>> {
        self.photos.as_ref()
    }

    /// The calendar feeds, when the configuration has any.
    pub fn feeds(&self) -> Option<&CalendarFeeds> {
        self.feeds.as_ref()
    }

    /// The webhooks, when the configuration has any.
    pub fn webhooks(&self) -> Option<&Webhooks> {
        self.webhooks.as_ref()
    }

    /// The API's address: `http://127.0.0.1:<port>`.
    pub fn url(&self) -> String {
        format!("http://{}", self.api.addr())
    }

    /// The tunnel's address on this computer: `iroh://<id>?relay=none&addr=127.0.0.1:<port>`.
    pub fn tunnel_url(&self) -> String {
        self.tunnel
            .as_ref()
            .expect("the configuration turns the tunnel on")
            .local_address()
    }

    /// Waits up to `secs` for `f` to hold of the hub's health.
    pub fn wait_for(
        &self,
        secs: u64,
        f: impl Fn(&homefellow_node::supervisor::NodeHealth) -> bool,
    ) {
        let deadline = std::time::Instant::now() + Duration::from_secs(secs);
        while std::time::Instant::now() < deadline {
            if f(&self.health.snapshot()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!(
            "the hub's health never got there: {:#?}",
            self.health.snapshot()
        );
    }

    /// Stops everything and hands the device back.
    pub fn stop(mut self) -> Device {
        self.control.shutdown();
        let device = self.thread.take().unwrap().join().unwrap();
        if let Some(t) = self.tunnel.take() {
            t.stop();
        }
        if let Some(a) = self.ask.take() {
            a.stop();
        }
        if let Some(f) = self.feeds.take() {
            f.stop();
        }
        if let Some(p) = self.photos.take() {
            p.stop();
        }
        if let Some(wh) = self.webhooks.take() {
            wh.stop();
        }
        device
    }
}

/// A stand-in for something the hub talks to (Immich, a calendar feed, a webhook's receiver): an HTTP server on
/// loopback answering with `answer`, keeping every request it was sent.
pub struct MockHttp {
    pub server: hub_http::Server,
    pub seen: Arc<std::sync::Mutex<Vec<Request>>>,
}

impl MockHttp {
    pub fn start(answer: impl Fn(&Request) -> Response + Send + Sync + 'static) -> MockHttp {
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = seen.clone();
        let server = hub_http::Server::start(
            "127.0.0.1:0",
            "mock",
            Limits {
                max_body_bytes: 4 * 1024 * 1024,
                ..Limits::default()
            },
            Arc::new(move |r: &Request| {
                kept.lock().unwrap().push(r.clone());
                answer(r)
            }),
        )
        .unwrap();
        MockHttp { server, seen }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.server.addr())
    }

    /// The requests sent to it so far.
    pub fn requests(&self) -> Vec<Request> {
        self.seen.lock().unwrap().clone()
    }
}

/// One request to the hub's API with the client the connectors use: (status, headers, body).
pub fn call(
    method: &str,
    url: &str,
    headers: &[(&str, String)],
    body: Option<Vec<u8>>,
) -> homefellow_node::http::Fetched {
    let agent = homefellow_node::http::client(Duration::from_secs(30), false);
    homefellow_node::http::fetch(&agent, method, url, headers, body, 256 * 1024 * 1024).unwrap()
}
