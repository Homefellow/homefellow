//! The in-process run: several [`Device`]s and one real mailbox (`homefellow-mailbox` over memory storage), with
//! a clock for each device and one for the mailbox, and a [`Wire`] between each device and the mailbox that can
//! hold back, repeat, drop or lose what passes, or rewrite what the mailbox hands back. Used by tests, and later
//! by the harness. No network: everything is in this process.
#![forbid(unsafe_code)]

pub mod queue;

use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use homefellow_core::{
    Device, KeyStore, MemoryKeyStore, Snapshot, Status, Stop, StoreOptions, SyncError, SyncReport,
    SyncResult,
};
use homefellow_mailbox::{Config, MailboxService, WallClock};
use homefellow_protocol::mailbox::*;
use homefellow_protocol::{Bundle, Mailbox, MailboxError, MemberList, Moment, Value};
use queue::{Queue, Service, SharedStorage};

/// The address every simulated device uses for the one mailbox (the wire ignores it).
pub const ADDRESS: &str = "sim://mailbox";

/// 2026-12-02T19:10:00.000Z, when every simulated world starts.
pub const START: i64 = 1_796_238_600_000;

/// A small seeded random source (SplitMix64), so a failing run can be replayed from its seed.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// A source from a seed.
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A number below `n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }
    /// True `percent` times in a hundred.
    pub fn chance(&mut self, percent: u64) -> bool {
        self.next_u64() % 100 < percent
    }
}

/// How often the wire interferes, each in percent of requests.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Interference {
    /// The request never reaches the mailbox.
    pub drop_request: u64,
    /// The mailbox does it, and the answer is lost.
    pub lose_answer: u64,
    /// The request reaches the mailbox twice; the device gets one of the two answers.
    pub repeat: u64,
    /// The request is held back and reaches the mailbox later, just before the next one; the device hears
    /// nothing now.
    pub delay: u64,
}

impl Interference {
    /// None at all.
    pub const NONE: Interference = Interference {
        drop_request: 0,
        lose_answer: 0,
        repeat: 0,
        delay: 0,
    };
    /// A bad line: something goes wrong with about half the requests.
    pub const ROUGH: Interference = Interference {
        drop_request: 10,
        lose_answer: 15,
        repeat: 10,
        delay: 15,
    };
}

type Late = Box<dyn FnOnce(&dyn Mailbox) + Send>;
/// Rewrites what the mailbox hands back to one device, to play a mailbox that misbehaves.
pub type Tamper = Box<dyn FnMut(&mut Collected) + Send>;
/// Rewrites the member list the mailbox answers with.
pub type MembersTamper = Box<dyn FnMut(&mut MemberList) + Send>;
/// Rewrites the mailbox's answer to "use recovery".
pub type RecoveryTamper = Box<dyn FnMut(&mut RecoveryResponse) + Send>;

struct WireState {
    rng: Rng,
    interference: Interference,
    offline: bool,
    late: Vec<Late>,
    tamper: Option<Tamper>,
    blocked: Vec<&'static str>,
    answers_lost: Vec<&'static str>,
    held: Vec<&'static str>,
    fake_receipts: usize,
    budget: Option<usize>,
    members_tamper: Option<MembersTamper>,
    refusals: Vec<(&'static str, MailboxError)>,
    recovery_tamper: Option<RecoveryTamper>,
}

/// What passes between one device and the mailbox. Implements `Mailbox`, so a device can't tell it apart from
/// the mailbox itself.
pub struct Wire {
    inner: Arc<dyn Mailbox + Send + Sync>,
    state: Mutex<WireState>,
    log: Arc<Mutex<Vec<Bundle>>>,
}

impl Wire {
    fn lock(&self) -> MutexGuard<'_, WireState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// Sets how often it interferes.
    pub fn set_interference(&self, i: Interference) {
        self.lock().interference = i;
    }
    /// Cuts the line, or restores it. Held-back requests still arrive once it's restored.
    pub fn set_offline(&self, offline: bool) {
        self.lock().offline = offline;
    }
    /// Rewrites every collect's answer from now on, or stops doing so.
    pub fn set_tamper(&self, tamper: Option<Tamper>) {
        self.lock().tamper = tamper;
    }
    /// Drops every request to these paths (such as `SendBundle::PATH`) from now on: they never arrive.
    pub fn block(&self, paths: &[&'static str]) {
        self.lock().blocked = paths.to_vec();
    }
    /// Every request to these paths reaches the mailbox from now on, and its answer is lost.
    pub fn lose_answers(&self, paths: &[&'static str]) {
        self.lock().answers_lost = paths.to_vec();
    }
    /// Every request to these paths is held back from now on: the device hears nothing, and the request reaches
    /// the mailbox when `flush` is called (or just before this wire's next request).
    pub fn hold(&self, paths: &[&'static str]) {
        self.lock().held = paths.to_vec();
    }
    /// The next `n` bundles sent never reach the mailbox, and the device is told they were stored: a mailbox
    /// that confirms and then loses what it was sent. The receipts carry a number and a time later than any real
    /// one, so the real ones, learned later, are the ones every device keeps.
    pub fn fake_receipts(&self, n: usize) {
        self.lock().fake_receipts = n;
    }
    /// Answers the next request to `path` with `refusal`, without passing it on: a mailbox that says what it
    /// likes.
    pub fn refuse_once(&self, path: &'static str, refusal: MailboxError) {
        self.lock().refusals.push((path, refusal));
    }
    /// Rewrites every member list the mailbox answers with (reading the list), or stops doing so.
    pub fn set_members_tamper(&self, t: Option<MembersTamper>) {
        self.lock().members_tamper = t;
    }
    /// Rewrites every answer to "use recovery", or stops doing so.
    pub fn set_recovery_tamper(&self, t: Option<RecoveryTamper>) {
        self.lock().recovery_tamper = t;
    }
    /// Lets `n` more requests through and then cuts the line (`None`: no limit).
    pub fn set_budget(&self, n: Option<usize>) {
        self.lock().budget = n;
    }
    /// Delivers whatever is held back.
    pub fn flush(&self) {
        let late = std::mem::take(&mut self.lock().late);
        for f in late {
            f(&*self.inner);
        }
    }

    fn go<R: Clone + Send + 'static, T: 'static>(
        &self,
        path: &'static str,
        request: &R,
        f: fn(&dyn Mailbox, &R) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        let lost = || MailboxError::Transport {
            message: "the wire lost it".into(),
        };
        {
            let mut s = self.lock();
            if let Some(i) = s.refusals.iter().position(|(p, _)| *p == path) {
                return Err(s.refusals.remove(i).1);
            }
        }
        let (offline, drop, delay, repeat, lose) = {
            let mut s = self.lock();
            let i = s.interference;
            let spent = match s.budget.as_mut() {
                Some(0) => true,
                Some(n) => {
                    *n -= 1;
                    false
                }
                None => false,
            };
            let blocked = s.blocked.contains(&path);
            let lost = s.answers_lost.contains(&path);
            let held = s.held.contains(&path);
            (
                s.offline || spent,
                blocked || s.rng.chance(i.drop_request),
                held || s.rng.chance(i.delay),
                s.rng.chance(i.repeat),
                lost || s.rng.chance(i.lose_answer),
            )
        };
        if offline {
            return Err(lost());
        }
        self.flush();
        if drop {
            return Err(lost());
        }
        if delay {
            let r = request.clone();
            self.lock().late.push(Box::new(move |m: &dyn Mailbox| {
                let _ = f(m, &r);
            }));
            return Err(lost());
        }
        let first = f(&*self.inner, request);
        let answer = if repeat {
            let second = f(&*self.inner, request);
            if self.lock().rng.chance(50) {
                second
            } else {
                first
            }
        } else {
            first
        };
        if lose {
            return Err(lost());
        }
        answer
    }
}

impl Mailbox for Wire {
    fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
        self.go(StartRequest::PATH, r, |m, r| m.start(r))
    }
    fn join(&self, r: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        self.go(JoinRequest::PATH, r, |m, r| m.join(r))
    }
    fn leave_invite(&self, r: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        self.go(LeaveInvite::PATH, r, |m, r| m.leave_invite(r))
    }
    fn remove_device(&self, r: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        self.go(RemoveRequest::PATH, r, |m, r| m.remove_device(r))
    }
    fn read_members(&self, r: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        let mut got = self.go(ReadMembers::PATH, r, |m, r| m.read_members(r))?;
        if let Some(t) = self.lock().members_tamper.as_mut() {
            t(&mut got);
        }
        Ok(got)
    }
    fn collect_keys(&self, r: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        self.go(CollectKeys::PATH, r, |m, r| m.collect_keys(r))
    }
    fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        self.log
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(r.request.bundle.clone());
        {
            let mut s = self.lock();
            if s.fake_receipts > 0 {
                s.fake_receipts -= 1;
                let received = r
                    .auth
                    .at
                    .plus_millis(365 * 24 * 3_600_000)
                    .unwrap_or(r.auth.at);
                return Ok(Receipt {
                    number: 9_000_000_000_000_000,
                    received,
                });
            }
        }
        self.go(SendBundle::PATH, r, |m, r| m.send_bundle(r))
    }
    fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        let mut got = self.go(CollectAfter::PATH, r, |m, r| m.collect(r))?;
        if let Some(t) = self.lock().tamper.as_mut() {
            t(&mut got);
        }
        Ok(got)
    }
    fn put_file(&self, r: &Authed<PutFile>) -> Result<Done, MailboxError> {
        self.go(PutFile::PATH, r, |m, r| m.put_file(r))
    }
    fn get_file(&self, r: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        self.go(GetFile::PATH, r, |m, r| m.get_file(r))
    }
    fn set_wake(&self, r: &Authed<SetWake>) -> Result<Done, MailboxError> {
        self.go(SetWake::PATH, r, |m, r| m.set_wake(r))
    }
    fn set_recovery(&self, r: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        self.go(SetRecoveryRequest::PATH, r, |m, r| m.set_recovery(r))
    }
    fn lookup_recovery(&self, r: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        self.go(LookupRecovery::PATH, r, |m, r| m.lookup_recovery(r))
    }
    fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        let mut got = self.go(UseRecoveryRequest::PATH, r, |m, r| m.use_recovery(r))?;
        if let Some(t) = self.lock().recovery_tamper.as_mut() {
            t(&mut got);
        }
        Ok(got)
    }
    fn acknowledge(&self, r: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        self.go(Acknowledge::PATH, r, |m, r| m.acknowledge(r))
    }
    fn read_membership(&self, r: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        // Rewritten as a collect is: who belongs, read alone, can be lied about the same ways.
        let mut got = self.go(ReadMembership::PATH, r, |m, r| m.read_membership(r))?;
        if let Some(t) = self.lock().tamper.as_mut() {
            t(&mut got);
        }
        Ok(got)
    }
    fn put_invite_copy(&self, r: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        self.go(PutInviteCopy::PATH, r, |m, r| m.put_invite_copy(r))
    }
    fn get_invite_copy(&self, r: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        self.go(GetInviteCopy::PATH, r, |m, r| m.get_invite_copy(r))
    }
    fn want_copy(&self, r: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        self.go(WantCopy::PATH, r, |m, r| m.want_copy(r))
    }
    fn read_wanted(&self, r: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        self.go(ReadWanted::PATH, r, |m, r| m.read_wanted(r))
    }
    fn put_wanted_copy(&self, r: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        self.go(PutWantedCopy::PATH, r, |m, r| m.put_wanted_copy(r))
    }
    fn get_wanted_copy(&self, r: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        self.go(GetWantedCopy::PATH, r, |m, r| m.get_wanted_copy(r))
    }
    fn want_file(&self, r: &Authed<WantFile>) -> Result<Done, MailboxError> {
        self.go(WantFile::PATH, r, |m, r| m.want_file(r))
    }
    fn cancel_invite(&self, r: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        self.go(CancelInvite::PATH, r, |m, r| m.cancel_invite(r))
    }
}

/// The mailbox's clock: the world's time plus its own offset.
struct MailboxClock {
    world: Arc<AtomicI64>,
    offset: Arc<AtomicI64>,
}

impl WallClock for MailboxClock {
    fn now(&self) -> Moment {
        let ms = self
            .world
            .load(Ordering::SeqCst)
            .saturating_add(self.offset.load(Ordering::SeqCst));
        Moment::from_millis(ms).unwrap_or_else(|_| Moment::now())
    }
}

/// One world: the true time, one real mailbox, and a folder for the devices' files.
pub struct Sim {
    /// Rules used by newly created devices, including replacement phones.
    pub initial_rules: u32,
    /// The mailbox, reached directly (devices reach it through their wires, and the queue).
    pub mailbox: Arc<Service>,
    /// The queue in front of it: what devices reach (formats section 14), keeping everything until told
    /// otherwise.
    pub queue: Arc<Queue>,
    world: Arc<AtomicI64>,
    mailbox_offset: Arc<AtomicI64>,
    dir: tempfile::TempDir,
    seed: u64,
    made: u64,
    /// Every bundle any device tried to send, in order, whether or not it arrived.
    pub sent_bundles: Arc<Mutex<Vec<Bundle>>>,
}

impl Sim {
    /// A world from a seed, with a mailbox handing back at most `page` items per collect (small, so collecting
    /// takes several requests and can be cut off in the middle).
    pub fn new(seed: u64, page: usize) -> Sim {
        Sim::with_config(
            seed,
            Config {
                collect_max_items: page.max(1),
                ..Config::default()
            },
        )
    }

    /// A world whose mailbox has these limits.
    pub fn with_config(seed: u64, config: Config) -> Sim {
        let world = Arc::new(AtomicI64::new(START));
        let mailbox_offset = Arc::new(AtomicI64::new(0));
        let clock = Arc::new(MailboxClock {
            world: world.clone(),
            offset: mailbox_offset.clone(),
        });
        let storage = SharedStorage::default();
        let mailbox = Arc::new(MailboxService::new(storage.clone(), clock.clone(), config));
        let queue = Arc::new(Queue::new(mailbox.clone(), storage, clock));
        Sim {
            initial_rules: homefellow_protocol::RULES_VERSION,
            mailbox,
            queue,
            world,
            mailbox_offset,
            dir: temp_dir(),
            seed,
            made: 0,
            sent_bundles: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// The true time.
    pub fn now(&self) -> Moment {
        Moment::from_millis(self.world.load(Ordering::SeqCst)).unwrap_or_else(|_| Moment::now())
    }

    /// Moves the true time on, for every clock.
    pub fn advance(&self, ms: i64) {
        self.world.fetch_add(ms, Ordering::SeqCst);
    }

    /// Sets how far the mailbox's clock is from the true time.
    pub fn set_mailbox_offset(&self, ms: i64) {
        self.mailbox_offset.store(ms, Ordering::SeqCst);
    }

    /// The folder the devices' files are in.
    pub fn dir(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }

    /// A new device, not set up, with its own wire, clock and secure storage.
    pub fn device(&mut self, name: &str) -> SimDevice {
        self.made += 1;
        let wire = Arc::new(Wire {
            inner: self.queue.clone(),
            state: Mutex::new(WireState {
                rng: Rng::new(self.seed.wrapping_mul(1000).wrapping_add(self.made)),
                interference: Interference::NONE,
                offline: false,
                late: Vec::new(),
                tamper: None,
                blocked: Vec::new(),
                answers_lost: Vec::new(),
                held: Vec::new(),
                fake_receipts: 0,
                budget: None,
                members_tamper: None,
                refusals: Vec::new(),
                recovery_tamper: None,
            }),
            log: self.sent_bundles.clone(),
        });
        let path = self.dir.path().join(format!("{name}-{}.sqlite", self.made));
        let mut d = SimDevice {
            name: name.to_owned(),
            path,
            keys: MemoryKeyStore::new(),
            world: self.world.clone(),
            offset: Arc::new(AtomicI64::new(0)),
            wire,
            device: None,
            rules_version: self.initial_rules,
        };
        d.open();
        d
    }

    /// Every bundle sent so far.
    pub fn bundles(&self) -> Vec<Bundle> {
        self.sent_bundles
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

/// One simulated device: its files, its secure storage, its clock and its wire.
pub struct SimDevice {
    /// A name for messages.
    pub name: String,
    /// Its database file.
    pub path: PathBuf,
    /// Its secure storage, kept across restarts.
    pub keys: MemoryKeyStore,
    world: Arc<AtomicI64>,
    offset: Arc<AtomicI64>,
    /// Its line to the mailbox.
    pub wire: Arc<Wire>,
    device: Option<Device>,
    /// The rules version its build knows.
    pub rules_version: u32,
}

impl SimDevice {
    fn options(&self) -> StoreOptions {
        let (world, offset) = (self.world.clone(), self.offset.clone());
        StoreOptions {
            rules_version: self.rules_version,
            now: Arc::new(move || {
                Moment::from_millis(
                    world
                        .load(Ordering::SeqCst)
                        .saturating_add(offset.load(Ordering::SeqCst)),
                )
                .unwrap_or_else(|_| Moment::now())
            }),
        }
    }

    fn open(&mut self) {
        let keys: Box<dyn KeyStore> = Box::new(self.keys.clone());
        let wire: Arc<dyn Mailbox + Send + Sync> = self.wire.clone();
        self.device = Some(
            Device::open(
                &self.path,
                self.options(),
                keys,
                homefellow_core::fixed_mailbox(wire),
            )
            .expect("the device opens"),
        );
    }

    /// The device.
    pub fn dev(&mut self) -> &mut Device {
        if self.device.is_none() {
            self.open();
        }
        self.device.as_mut().expect("opened above")
    }

    /// Closes the app and opens it again, as a phone killing it would.
    pub fn restart(&mut self) {
        self.device = None;
        self.open();
    }

    /// The database file's bytes, as a backup would copy them (the app is closed for the copy and opened again).
    pub fn backup(&mut self) -> Vec<u8> {
        self.device = None;
        let bytes = std::fs::read(&self.path).expect("read the database");
        self.open();
        bytes
    }

    /// Puts back a database file from `backup`, keeping secure storage as it is: a phone that lost its newest
    /// saves.
    pub fn restore_file(&mut self, bytes: &[u8]) {
        self.device = None;
        for ext in ["-wal", "-shm"] {
            let mut p = self.path.clone().into_os_string();
            p.push(ext);
            let _ = std::fs::remove_file(p);
        }
        std::fs::write(&self.path, bytes).expect("write the database");
        self.open();
    }

    /// Updates the app to a build knowing `rules_version`, and opens it.
    pub fn upgrade(&mut self, rules_version: u32) {
        self.rules_version = rules_version;
        self.restart();
    }

    /// Sets how far this device's clock is from the true time.
    pub fn set_clock_offset(&self, ms: i64) {
        self.offset.store(ms, Ordering::SeqCst);
    }

    /// The device's time.
    pub fn now(&self) -> Moment {
        Moment::from_millis(
            self.world
                .load(Ordering::SeqCst)
                .saturating_add(self.offset.load(Ordering::SeqCst)),
        )
        .unwrap_or_else(|_| Moment::now())
    }

    /// Everything the device's record holds, to compare.
    pub fn snapshot(&mut self) -> Snapshot {
        self.dev().store().snapshot().expect("a snapshot")
    }

    /// A copy of this device as a phone restored from a backup: its database file, and empty secure storage.
    pub fn restored_copy(&mut self, sim: &mut Sim, name: &str) -> SimDevice {
        self.device = None;
        let mut copy = sim.device(name);
        copy.device = None;
        std::fs::copy(&self.path, &copy.path).expect("copy the database");
        self.open();
        copy.open();
        copy
    }

    /// Syncs until there's nothing left to do, riding out a wire that loses things (up to `tries` attempts).
    pub fn settle(&mut self, tries: usize) -> SyncResult<SyncReport> {
        let mut all = SyncReport::default();
        for _ in 0..tries {
            match self.dev().sync() {
                Ok(r) => {
                    let done = r.stopped.is_none();
                    let removed = r.stopped == Some(Stop::Removed);
                    all.sent.extend(r.sent);
                    all.received.extend(r.received);
                    all.events.extend(r.events);
                    if done || removed {
                        all.stopped = r.stopped;
                        return Ok(all);
                    }
                    all.stopped = r.stopped;
                }
                Err(e) if is_offline(&e) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(all)
    }

    /// The device's status.
    pub fn status(&mut self) -> Status {
        self.dev().status().expect("a status")
    }
}

/// Whether an error only means the mailbox didn't answer this time.
pub fn is_offline(e: &SyncError) -> bool {
    matches!(e, SyncError::Mailbox(MailboxError::Transport { .. }))
}

/// Tries `op` until it doesn't fail for want of an answer, up to `tries` times.
pub fn retry<T>(tries: usize, mut op: impl FnMut() -> SyncResult<T>) -> SyncResult<T> {
    let mut last = None;
    for _ in 0..tries {
        match op() {
            Err(e) if is_offline(&e) => last = Some(e),
            other => return other,
        }
    }
    Err(last.unwrap_or(SyncError::TooManyRounds))
}

/// A to-do's whole timing, every member present, with the given ones filled.
pub fn timing(members: &[(&str, Value)]) -> Value {
    let all = [
        "due",
        "before_event",
        "before_occurrence",
        "before_todo",
        "days_before",
        "repeats_every",
        "first_due",
        "appointment",
    ];
    homefellow_core::group(all.iter().map(|k| {
        (
            *k,
            members
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Null),
        )
    }))
}

/// A temporary folder: in memory where the machine has one (`/dev/shm`), since every save is fully synced.
pub fn temp_dir() -> tempfile::TempDir {
    let shm = std::path::Path::new("/dev/shm");
    if shm.is_dir() {
        if let Ok(d) = tempfile::tempdir_in(shm) {
            return d;
        }
    }
    tempfile::tempdir().expect("a temporary folder")
}
