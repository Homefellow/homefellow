//! The hub's loop: keep in step, answer, heal, back up, and say how it's going.
//!
//! Each tick runs the device's `sync`, which collects, sends, and — once caught up — answers what other devices
//! asked for: a copy for a device too far behind or just joined, and each wanted file the hub holds, stored
//! again. Then it fetches any photo or file it lacks, so it can heal others later. Ticks come every
//! `sync_interval_secs`, at once while there's more to do, and further apart (doubling, up to five minutes)
//! while the mailbox can't be reached. Backups come every `interval_hours`, or when asked.
//!
//! [`NodeHealth`] is the snapshot the console shows and `status.json` keeps. [`Control`] is how the console,
//! `homefellow-node backup-now` and SIGTERM/SIGINT reach the loop, and how the hub's API and connectors hand it
//! work to do with the device ([`Control::on_device`]): every write goes through the household's one door on the
//! loop's thread, between ticks, and the next tick sends it at once. [`TickHook`]s look at the device after
//! each tick (the webhooks find what's new there).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use homefellow_core::{CopyState, Device, Event, Status, Stop, SyncError};
use homefellow_near::{EndpointOptions, NearError, NearListener};
use homefellow_protocol::{MailboxError, Moment};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::backup::{run_post_hook, BackupOutcome, BackupRecord, Vault, HOOK_TIMEOUT};
use crate::member::{self, MailboxCounters};
use crate::pairing::{self, PairingEvent};
use crate::{NodeError, NodeResult};

/// The longest the loop waits between tries while the mailbox can't be reached.
pub const MAX_BACKOFF: Duration = Duration::from_secs(5 * 60);
/// How long a code to scan from the console stays up.
pub const PAIRING_WINDOW: Duration = Duration::from_secs(10 * 60);
/// How many backups the health lists.
const HISTORY: usize = 10;
/// How soon a backup that failed (or had no recovery code to seal to) is tried again.
const RETRY_BACKUP: Duration = Duration::from_secs(60 * 60);

/// Where the hub stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeState {
    /// Starting up.
    #[default]
    Starting,
    /// Not part of a household yet.
    WaitingToJoin,
    /// Part of the household, keeping in step.
    Member,
    /// The data folder was restored without its keys: it needs a new invite.
    NeedsInvite,
    /// A grown-up removed it: it needs a new invite.
    Removed,
    /// It was let in as a grown-up's device, which a hub never is.
    RefusedGrownUps,
}

/// The backup vault's part of the health.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupHealth {
    /// Whether it backs up on its own.
    pub enabled: bool,
    /// The vault's folder.
    pub dir: Option<String>,
    /// Hours between backups.
    pub interval_hours: u64,
    /// A backup is being written now.
    pub running: bool,
    /// The household has no recovery code, so nothing can be sealed.
    pub needs_recovery_code: bool,
    /// The newest snapshot.
    pub last: Option<BackupRecord>,
    /// When a backup was last tried.
    pub last_attempt_at: Option<String>,
    /// Why the last try failed.
    pub last_error: Option<String>,
    /// The newest snapshots, newest first.
    pub history: Vec<BackupRecord>,
    /// When the next is due, roughly.
    pub next_due_at: Option<String>,
}

/// Joining from the console.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingHealth {
    /// The code to scan while one is up. Never written to `status.json` or the JSON status: only the console's
    /// page shows it.
    #[serde(skip)]
    pub code: Option<String>,
    /// Until when it's up.
    pub open_until: Option<String>,
    /// The six digits, once a phone has connected.
    pub digits: Option<String>,
    /// What's happening: "showing", "connected", "receiving", "loading", "photos".
    pub stage: Option<String>,
    /// How the last try went.
    pub last_result: Option<String>,
}

/// What the hub reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeHealth {
    /// This build.
    pub version: String,
    /// When the loop started.
    pub started_at: Option<String>,
    /// When this snapshot was taken.
    pub updated_at: Option<String>,
    /// Where it stands.
    pub state: NodeState,
    /// Part of a household.
    pub joined: bool,
    /// The household's name.
    pub household_name: Option<String>,
    /// The household's id.
    pub household_id: Option<String>,
    /// This device's id.
    pub device_id: Option<String>,
    /// This device's name.
    pub device_name: String,
    /// Whether the member list has it as a grown-up's device (never true while running).
    pub grown_ups: Option<bool>,
    /// How far through the household's history it holds.
    pub position: u64,
    /// "filled", "waiting" (for a copy itself) or "gap".
    pub copy_state: String,
    /// The last time it tried to keep in step.
    pub last_sync_at: Option<String>,
    /// The last time that went all the way.
    pub last_ok_at: Option<String>,
    /// Why the last try didn't.
    pub last_error: Option<String>,
    /// Tries in a row that didn't.
    pub consecutive_errors: u32,
    /// Seconds until the next try.
    pub next_sync_in_secs: u64,
    /// Tries since starting.
    pub syncs: u64,
    /// Copies left for other devices since starting.
    pub copies_answered: u64,
    /// Parts of copies left.
    pub copy_parts_left: u64,
    /// Files stored again for devices that asked, since starting.
    pub files_healed: u64,
    /// Files it fetched for itself, since starting.
    pub files_fetched: u64,
    /// Files it holds.
    pub files_held: u64,
    /// Files the household has that it doesn't hold yet.
    pub files_missing: u64,
    /// The backup vault.
    pub backup: BackupHealth,
    /// The mailbox in this process, by address, when it runs.
    pub mailbox: Option<String>,
    /// Joining from the console.
    pub pairing: PairingHealth,
    /// The hub's API and connectors: never a secret.
    #[serde(default)]
    pub connectors: crate::connectors::ConnectorsHealth,
}

/// The health, shared between the loop and the console.
#[derive(Debug, Clone, Default)]
pub struct HealthHandle(Arc<Mutex<NodeHealth>>);

impl HealthHandle {
    /// Shares `health`.
    pub fn new(health: NodeHealth) -> HealthHandle {
        HealthHandle(Arc::new(Mutex::new(health)))
    }
    /// A copy as it is now.
    pub fn snapshot(&self) -> NodeHealth {
        self.lock().clone()
    }
    /// Changes it.
    pub fn update(&self, f: impl FnOnce(&mut NodeHealth)) {
        f(&mut self.lock());
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, NodeHealth> {
        // Every change is a few field writes: a panic can't leave it half written in a way that matters.
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Work for the loop to do with the device, on its thread: a write from the hub's API or a connector.
pub type DeviceJob = Box<dyn FnOnce(&mut Device) + Send>;

/// Looks at the device after each tick that found it a member.
pub type TickHook = Box<dyn FnMut(&mut Device, &Tick) + Send>;

/// Why work handed to the loop has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobRefused {
    /// The loop didn't get to it in time (it's keeping in step, or not running); it won't be done.
    NotDone,
    /// It was started and didn't finish in time; it may yet be done.
    Unknown,
    /// The hub is stopping.
    Stopping,
}

impl std::fmt::Display for JobRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            JobRefused::NotDone => {
                "the hub is busy keeping in step; nothing was changed, try again"
            }
            JobRefused::Unknown => "the hub didn't finish in time; check before trying again",
            JobRefused::Stopping => "the hub is stopping",
        })
    }
}

#[derive(Default)]
struct Requests {
    shutdown: bool,
    backup: bool,
    pair: bool,
    poke: bool,
    join: Option<Zeroizing<String>>,
    jobs: VecDeque<DeviceJob>,
}

const JOB_WAITING: u8 = 0;
const JOB_RUNNING: u8 = 1;
const JOB_ABANDONED: u8 = 2;
/// How long work that was started is waited for past its caller's timeout.
const JOB_FINISH_GRACE: Duration = Duration::from_secs(60);

/// How the console and signals reach the loop: each request wakes it.
#[derive(Default)]
pub struct Control {
    requests: Mutex<Requests>,
    wake: Condvar,
}

impl Control {
    /// A new control.
    pub fn new() -> Arc<Control> {
        Arc::new(Control::default())
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Requests> {
        self.requests.lock().unwrap_or_else(|p| p.into_inner())
    }
    fn ask(&self, f: impl FnOnce(&mut Requests)) {
        f(&mut self.lock());
        self.wake.notify_all();
    }
    /// Stops the loop after what it's doing.
    pub fn shutdown(&self) {
        self.ask(|r| r.shutdown = true);
    }
    /// Whether it's stopping.
    pub fn is_shutting_down(&self) -> bool {
        self.lock().shutdown
    }
    /// Asks for a backup now.
    pub fn request_backup(&self) {
        self.ask(|r| r.backup = true);
    }
    /// Wakes the supervisor immediately to run a sync tick (called by the live mailbox watcher on `"poke"`).
    pub fn poke(&self) {
        self.ask(|r| r.poke = true);
    }
    /// Asks it to show a code to scan.
    pub fn request_pairing(&self) {
        self.ask(|r| r.pair = true);
    }
    /// Asks it to join with an invite.
    pub fn request_join(&self, invite: &str) {
        let invite = Zeroizing::new(invite.to_owned());
        self.ask(|r| r.join = Some(invite));
    }
    /// Device jobs still waiting in the queue. This includes timed-out jobs
    /// until the loop dequeues them, and excludes work already being run.
    pub fn queued_jobs(&self) -> usize {
        self.lock().jobs.len()
    }

    /// Hands work to the loop, to run on its thread with the device between ticks.
    pub fn submit(&self, job: DeviceJob) {
        self.ask(|r| r.jobs.push_back(job));
    }
    /// Runs `f` with the device on the loop's thread and waits up to `timeout` for its answer. Work the loop
    /// hasn't started by then is dropped, never done late ([`JobRefused::NotDone`]); work it has started is
    /// waited for a little longer.
    pub fn on_device<R: Send + 'static>(
        &self,
        timeout: Duration,
        f: impl FnOnce(&mut Device) -> R + Send + 'static,
    ) -> Result<R, JobRefused> {
        if self.is_shutting_down() {
            return Err(JobRefused::Stopping);
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let state = Arc::new(AtomicU8::new(JOB_WAITING));
        let mine = state.clone();
        self.submit(Box::new(move |device: &mut Device| {
            if mine
                .compare_exchange(JOB_WAITING, JOB_RUNNING, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return;
            }
            let _ = tx.send(f(device));
        }));
        match rx.recv_timeout(timeout) {
            Ok(r) => Ok(r),
            Err(_) => {
                if state
                    .compare_exchange(
                        JOB_WAITING,
                        JOB_ABANDONED,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    )
                    .is_ok()
                {
                    return Err(JobRefused::NotDone);
                }
                rx.recv_timeout(JOB_FINISH_GRACE)
                    .map_err(|_| JobRefused::Unknown)
            }
        }
    }
    fn take(&self) -> Requests {
        let mut r = self.lock();
        Requests {
            shutdown: r.shutdown,
            backup: std::mem::take(&mut r.backup),
            pair: std::mem::take(&mut r.pair),
            poke: std::mem::take(&mut r.poke),
            join: r.join.take(),
            jobs: std::mem::take(&mut r.jobs),
        }
    }
    fn take_jobs(&self) -> VecDeque<DeviceJob> {
        std::mem::take(&mut self.lock().jobs)
    }
    /// Waits up to `timeout`; true if a request came.
    fn wait(&self, timeout: Duration) -> bool {
        let r = self.lock();
        let pending = |r: &Requests| {
            r.shutdown || r.backup || r.pair || r.poke || r.join.is_some() || !r.jobs.is_empty()
        };
        if pending(&r) {
            return true;
        }
        let (r, _) = self
            .wake
            .wait_timeout_while(r, timeout, |r| !pending(r))
            .unwrap_or_else(|p| p.into_inner());
        pending(&r)
    }
}

/// How the loop runs.
#[derive(Debug, Clone)]
pub struct SupervisorOptions {
    /// What the household sees it called.
    pub device_name: String,
    /// Time between ticks when all is well.
    pub sync_interval: Duration,
    /// Time between backups; None: only when asked.
    pub backup_interval: Option<Duration>,
    /// Where to keep the health for `homefellow-node status`.
    pub status_file: Option<PathBuf>,
    /// Where `homefellow-node backup-now` asks for a backup.
    pub backup_request_file: Option<PathBuf>,
    /// Where files arriving side by side wait.
    pub temp_dir: PathBuf,
    /// How a code to scan from the console listens.
    pub pairing: EndpointOptions,
    /// Whether to keep a live WebSocket watch (`GET /v1/watch`) open against a remote mailbox.
    /// Automatically disabled when the hub hosts an embedded local mailbox (`[mailbox] enabled = true`).
    pub live_watch: bool,
}

impl SupervisorOptions {
    /// The options `node.toml` gives.
    pub fn from_config(c: &crate::config::NodeConfig) -> SupervisorOptions {
        SupervisorOptions {
            device_name: c.device_name.trim().to_owned(),
            sync_interval: Duration::from_secs(c.sync_interval_secs),
            backup_interval: c
                .backup
                .enabled
                .then(|| Duration::from_secs(c.backup.interval_hours * 3600)),
            status_file: Some(c.status_file()),
            backup_request_file: Some(c.backup_request_file()),
            temp_dir: c.temp_dir(),
            pairing: EndpointOptions::default(),
            live_watch: !c.mailbox.enabled,
        }
    }
}

/// What one tick found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tick {
    /// Not part of a household.
    NotJoined,
    /// Removed, or restored without its keys.
    NeedsInvite,
    /// Caught up.
    CaughtUp,
    /// More to do at once.
    More,
    /// The mailbox couldn't be reached, or refused for now.
    Offline,
    /// The mailbox asked it to wait this long.
    Wait(Duration),
    /// Something else went wrong; tried again with backoff.
    Failed,
}

struct PairingWindow {
    listener: NearListener,
    until: Instant,
}

/// The loop, owning the device.
pub struct Supervisor {
    device: Device,
    vault: Vault,
    counters: Arc<MailboxCounters>,
    health: HealthHandle,
    control: Arc<Control>,
    opts: SupervisorOptions,
    errors: u32,
    next_backup: Option<Instant>,
    pairing: Option<PairingWindow>,
    hook: Option<JoinHandle<()>>,
    last_written: Option<(String, Instant)>,
    tick_hooks: Vec<TickHook>,
    watch_connected: Arc<std::sync::atomic::AtomicBool>,
    watch_stop: Arc<std::sync::atomic::AtomicBool>,
    watch_thread: Option<JoinHandle<()>>,
}

fn now_text() -> String {
    Moment::now().to_text()
}

fn copy_state_text(s: &CopyState) -> &'static str {
    match s {
        CopyState::Filled => "filled",
        CopyState::Waiting { .. } => "waiting",
        CopyState::Gap { .. } => "gap",
    }
}

impl Supervisor {
    /// The loop over `device`, refusing a grown-up's device.
    pub fn new(
        mut device: Device,
        vault: Vault,
        counters: Arc<MailboxCounters>,
        health: HealthHandle,
        control: Arc<Control>,
        opts: SupervisorOptions,
    ) -> NodeResult<Supervisor> {
        if let Err(e) = member::refuse_grown_ups(&mut device) {
            health.update(|h| h.state = NodeState::RefusedGrownUps);
            return Err(e);
        }
        member::adopt_node_role(&mut device)?;
        let interval_hours = opts.backup_interval.map_or(0, |d| d.as_secs() / 3600);
        let dir = vault.dir().to_string_lossy().into_owned();
        let enabled = opts.backup_interval.is_some();
        health.update(|h| {
            h.version = crate::VERSION.to_owned();
            h.device_name = opts.device_name.clone();
            h.backup.enabled = enabled;
            h.backup.interval_hours = interval_hours;
            h.backup.dir = Some(dir);
        });
        let mut s = Supervisor {
            device,
            vault,
            counters,
            health,
            control,
            opts,
            errors: 0,
            next_backup: None,
            pairing: None,
            hook: None,
            last_written: None,
            tick_hooks: Vec::new(),
            watch_connected: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            watch_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            watch_thread: None,
        };
        s.schedule_first_backup();
        s.refresh()?;
        Ok(s)
    }

    /// The device.
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// The device, to change.
    pub fn device_mut(&mut self) -> &mut Device {
        &mut self.device
    }

    /// The device back, once the loop is done.
    pub fn into_device(self) -> Device {
        self.device
    }

    /// The health it reports.
    pub fn health(&self) -> &HealthHandle {
        &self.health
    }

    /// Adds something that looks at the device after each tick that found it a member.
    pub fn add_tick_hook(&mut self, hook: TickHook) {
        self.tick_hooks.push(hook);
    }

    /// Runs the work handed to the loop ([`Control::submit`]), in order; a job that panics is said in the log
    /// and the rest go on. Returns how many ran.
    pub fn run_jobs(&mut self) -> usize {
        self.run_these(self.control.take_jobs())
    }

    fn run_these(&mut self, jobs: VecDeque<DeviceJob>) -> usize {
        let n = jobs.len();
        for job in jobs {
            let device = &mut self.device;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || job(device))).is_err()
            {
                log_line!("error", "work handed to the hub failed part way");
            }
        }
        n
    }

    /// The first backup: an interval after the newest snapshot in the vault, or now if there's none.
    fn schedule_first_backup(&mut self) {
        let Some(interval) = self.opts.backup_interval else {
            return;
        };
        let history = self.vault.records(HISTORY);
        let due_in = history
            .first()
            .and_then(|r| Moment::parse(&r.created_at).ok())
            .map(|at| {
                let age = Moment::now()
                    .as_millis()
                    .saturating_sub(at.as_millis())
                    .max(0);
                interval.saturating_sub(Duration::from_millis(age as u64))
            })
            .unwrap_or(Duration::ZERO);
        self.next_backup = Some(Instant::now() + due_in);
        let next = Moment::now()
            .plus_millis(due_in.as_millis() as i64)
            .map(|m| m.to_text())
            .ok();
        self.health.update(|h| {
            h.backup.last = history.first().cloned();
            h.backup.history = history;
            h.backup.next_due_at = next;
        });
    }

    /// Reads where the device stands into the health.
    fn refresh(&mut self) -> NodeResult<Status> {
        let status = self.device.status()?;
        let household = self
            .device
            .store()
            .household()
            .ok()
            .flatten()
            .and_then(|h| h.name);
        let device_id = self.device.device_id().ok().map(|d| d.to_text());
        let position = self
            .device
            .store()
            .local_get("sync.collected_to")
            .ok()
            .flatten()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let copy_state = self
            .device
            .copy_state()
            .map(|s| copy_state_text(&s).to_owned())
            .unwrap_or_default();
        let files_held = std::fs::read_dir(self.device.files_dir())
            .map(|d| {
                d.flatten()
                    .filter(|e| !e.file_name().to_string_lossy().contains('.'))
                    .count() as u64
            })
            .unwrap_or(0);
        let files_missing = self.device.missing_files().map_or(0, |m| m.len() as u64);
        let (state, joined, household_id, grown_ups) = match &status {
            Status::NotSetUp => (NodeState::WaitingToJoin, false, None, None),
            Status::NeedsInvite => (NodeState::NeedsInvite, false, None, None),
            Status::Removed { household } => {
                (NodeState::Removed, false, Some(household.to_text()), None)
            }
            Status::Member { household, adult } => (
                if *adult == Some(true) {
                    NodeState::RefusedGrownUps
                } else {
                    NodeState::Member
                },
                true,
                Some(household.to_text()),
                *adult,
            ),
        };
        let healed = self.counters.files_stored();
        let parts = self.counters.copy_parts();
        let (node, may) = self.household_writes();
        self.health.update(|h| {
            h.connectors.writes.node = node;
            h.connectors.writes.household = may;
            h.state = state;
            h.joined = joined;
            h.household_name = household;
            h.household_id = household_id;
            h.device_id = device_id;
            h.grown_ups = grown_ups;
            h.position = position;
            h.copy_state = copy_state;
            h.files_held = files_held;
            h.files_missing = files_missing;
            h.files_healed = healed;
            h.copy_parts_left = parts;
            h.updated_at = Some(now_text());
        });
        Ok(status)
    }

    /// Whether the household knows this device as its home hub, and what a grown-up has let it write.
    fn household_writes(&self) -> (bool, crate::connectors::HouseholdWrites) {
        let store = self.device.store();
        let node = matches!(store.role(), Ok(homefellow_core::limits::Role::Node));
        let writes = self
            .device
            .device_id()
            .ok()
            .and_then(|d| {
                store
                    .node_settings(&homefellow_protocol::RowId::from_bytes(*d.as_bytes()))
                    .ok()
            })
            .filter(|_| node)
            .map(|s| s.node_writes.into())
            .unwrap_or_default();
        (node, writes)
    }

    /// One tick: the work handed to it first, then keep in step (which answers copies and wanted files and sends
    /// what that work saved), then fetch what's missing, then the tick hooks.
    pub fn tick(&mut self) -> NodeResult<Tick> {
        self.run_jobs();
        match self.refresh()? {
            Status::NotSetUp => return Ok(Tick::NotJoined),
            Status::NeedsInvite | Status::Removed { .. } => return Ok(Tick::NeedsInvite),
            Status::Member {
                adult: Some(true), ..
            } => return Err(NodeError::GrownUpsDevice),
            Status::Member { .. } => {}
        }
        let at = now_text();
        let outcome = match self.device.sync() {
            Ok(report) => {
                let answered = report
                    .events
                    .iter()
                    .filter(|e| matches!(e, Event::CopyAnswered { .. }))
                    .count() as u64;
                for e in &report.events {
                    log_event(e);
                }
                self.health.update(|h| h.copies_answered += answered);
                match report.stopped {
                    None | Some(Stop::WaitingForCopy) => Ok(Tick::CaughtUp),
                    Some(Stop::MoreToDo) | Some(Stop::Gap) => Ok(Tick::More),
                    Some(Stop::Offline) | Some(Stop::StaleRequests) => {
                        Err(("the mailbox couldn't be reached".to_owned(), Tick::Offline))
                    }
                    Some(Stop::WaitUntil(t)) => {
                        let ms = t
                            .as_millis()
                            .saturating_sub(Moment::now().as_millis())
                            .max(1000);
                        Err((
                            format!("the mailbox asked to wait until {t}"),
                            Tick::Wait(Duration::from_millis(ms as u64)),
                        ))
                    }
                    Some(Stop::Removed) | Some(Stop::NotAMember) => {
                        log_line!(
                            "warn",
                            "this hub was removed from the household; it needs a new invite"
                        );
                        Ok(Tick::NeedsInvite)
                    }
                    Some(Stop::RecoveryRefused) => {
                        Err(("recovery was refused".to_owned(), Tick::Failed))
                    }
                    Some(Stop::UpgradeRequired) => Err((
                        "this hub needs an update to understand newer household items".to_owned(),
                        Tick::Wait(Duration::from_secs(300)),
                    )),
                    Some(Stop::Maintenance { retry_after_secs }) => Err((
                        "the mailbox is paused for maintenance".to_owned(),
                        Tick::Wait(Duration::from_secs(
                            retry_after_secs.unwrap_or(60).clamp(5, 3600),
                        )),
                    )),
                    Some(Stop::HouseholdGone) => Err((
                        "the mailbox reported this household is gone (local copy kept)".to_owned(),
                        Tick::Wait(Duration::from_secs(300)),
                    )),
                    Some(Stop::UnreadableResponse) => Err((
                        "the mailbox returned an unreadable response".to_owned(),
                        Tick::Failed,
                    )),
                }
            }
            Err(SyncError::Mailbox(MailboxError::Transport { message })) => Err((
                format!("the mailbox couldn't be reached: {message}"),
                Tick::Offline,
            )),
            Err(SyncError::WaitUntil(t)) => Err((
                format!("the mailbox asked to wait until {t}"),
                Tick::Wait(Duration::from_secs(60)),
            )),
            Err(e) => Err((e.to_string(), Tick::Failed)),
        };
        let tick = match outcome {
            Ok(t) => {
                if self.errors > 0 {
                    log_line!("info", "keeping in step again");
                }
                self.errors = 0;
                self.fetch_files();
                self.health.update(|h| {
                    h.last_ok_at = Some(at.clone());
                    h.last_error = None;
                });
                t
            }
            Err((why, t)) => {
                self.errors = self.errors.saturating_add(1);
                if self.errors == 1 || self.errors.is_power_of_two() {
                    log_line!("warn", "{why} (try {})", self.errors);
                }
                self.health.update(|h| h.last_error = Some(why));
                t
            }
        };
        let errors = self.errors;
        self.health.update(|h| {
            h.syncs += 1;
            h.last_sync_at = Some(at);
            h.consecutive_errors = errors;
        });
        self.refresh()?;
        if !matches!(tick, Tick::NeedsInvite) {
            let mut hooks = std::mem::take(&mut self.tick_hooks);
            for hook in &mut hooks {
                let device = &mut self.device;
                let t = &tick;
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || hook(device, t)))
                    .is_err()
                {
                    log_line!(
                        "error",
                        "looking at what's new after keeping in step failed"
                    );
                }
            }
            self.tick_hooks = hooks;
        }
        Ok(tick)
    }

    /// Fetches the files the household has that the hub doesn't, so it can heal other devices.
    fn fetch_files(&mut self) {
        match self.device.fetch_files() {
            Ok(f) => {
                let n = f.fetched.len() as u64;
                for (id, why) in &f.failed {
                    log_line!("warn", "file {id} couldn't be fetched: {why}");
                }
                self.health.update(|h| h.files_fetched += n);
            }
            Err(e) => log_line!("warn", "fetching files: {e}"),
        }
    }

    /// How long to wait after a tick.
    pub fn delay_after(&self, tick: &Tick) -> Duration {
        let base = self.opts.sync_interval;
        match tick {
            Tick::CaughtUp => {
                if self.watch_connected.load(Ordering::SeqCst) {
                    base.max(Duration::from_secs(600))
                } else {
                    base
                }
            }
            Tick::NotJoined => base,
            Tick::More => Duration::from_millis(250),
            Tick::NeedsInvite => base.max(Duration::from_secs(60)),
            Tick::Wait(d) => *d,
            Tick::Offline | Tick::Failed => {
                let factor = 1u32 << self.errors.saturating_sub(1).min(10);
                base.saturating_mul(factor).min(MAX_BACKOFF)
            }
        }
    }

    /// Writes a snapshot now: verified, retention applied, the hook started. A household with no recovery code
    /// is said in the health and the log, never a crash.
    pub fn backup_now(&mut self) -> NodeResult<BackupOutcome> {
        member::refuse_grown_ups(&mut self.device)?;
        if let Some(f) = &self.opts.backup_request_file {
            let _ = std::fs::remove_file(f);
        }
        self.health.update(|h| {
            h.backup.running = true;
            h.backup.last_attempt_at = Some(now_text());
        });
        let result = self.vault.write(&mut self.device);
        // A backup that didn't happen is tried again within the hour.
        let wait = match &result {
            Ok(BackupOutcome::Written(_)) => self.opts.backup_interval,
            _ => self.opts.backup_interval.map(|i| i.min(RETRY_BACKUP)),
        };
        if let Some(interval) = wait {
            self.next_backup = Some(Instant::now() + interval);
        }
        let next = wait.and_then(|i| {
            Moment::now()
                .plus_millis(i.as_millis() as i64)
                .ok()
                .map(|m| m.to_text())
        });
        match &result {
            Ok(BackupOutcome::Written(record)) => {
                log_line!(
                    "info",
                    "backed up to {} ({} files, {} bytes)",
                    record.snapshot,
                    record.files,
                    record.bytes
                );
                match self.vault.prune() {
                    Ok(gone) if !gone.is_empty() => {
                        log_line!("info", "let go of {} older backups", gone.len())
                    }
                    Ok(_) => {}
                    Err(e) => log_line!("warn", "letting go of older backups: {e}"),
                }
                let history = self.vault.records(HISTORY);
                self.health.update(|h| {
                    h.backup.last = Some(record.clone());
                    h.backup.history = history;
                    h.backup.needs_recovery_code = false;
                    h.backup.last_error = None;
                });
                self.start_hook(record);
            }
            Ok(BackupOutcome::NoRecoveryCode) => {
                log_line!(
                    "warn",
                    "no backup: the household has no recovery code yet; set one on a grown-up's phone \
                     (Settings, then Recovery code)"
                );
                self.health.update(|h| {
                    h.backup.needs_recovery_code = true;
                    h.backup.last_error = None;
                });
            }
            Err(e) => {
                log_line!("error", "backup failed: {e}");
                let why = e.to_string();
                self.health.update(|h| h.backup.last_error = Some(why));
            }
        }
        self.health.update(|h| {
            h.backup.running = false;
            h.backup.next_due_at = next;
        });
        self.write_status(true);
        result
    }

    /// Starts the post-backup hook on its own thread, unless the last one is still running.
    fn start_hook(&mut self, record: &BackupRecord) {
        let argv = self.vault.post_hook().to_vec();
        if argv.is_empty() {
            return;
        }
        if self.hook.as_ref().is_some_and(|h| !h.is_finished()) {
            log_line!(
                "warn",
                "the last post-backup hook is still running; not starting another"
            );
            return;
        }
        let snapshot = self.vault.dir().join(&record.snapshot);
        let vault = self.vault.dir().to_path_buf();
        let health = self.health.clone();
        let name = record.snapshot.clone();
        self.hook = std::thread::Builder::new()
            .name("post-backup hook".into())
            .spawn(move || {
                let result = run_post_hook(&argv, &snapshot, &vault, HOOK_TIMEOUT);
                if result == "ok" {
                    log_line!("info", "post-backup hook: ok");
                } else {
                    log_line!("warn", "post-backup hook: {result}");
                }
                // The loop writes the status file with it on its next tick.
                health.update(|h| {
                    for r in h.backup.history.iter_mut().chain(h.backup.last.iter_mut()) {
                        if r.snapshot == name {
                            r.hook = Some(result.clone());
                        }
                    }
                });
            })
            .ok();
    }

    fn request_file_present(&self) -> bool {
        self.opts
            .backup_request_file
            .as_ref()
            .is_some_and(|f| f.exists())
    }

    fn backup_due(&self) -> bool {
        self.next_backup.is_some_and(|t| Instant::now() >= t)
    }

    /// Joins with an invite pasted into the console.
    fn join_from_console(&mut self, invite: &str) {
        let name = self.opts.device_name.clone();
        let result = member::join_with_invite(&mut self.device, invite, &name);
        let said = match &result {
            Ok(_) => {
                let household = self
                    .device
                    .store()
                    .household()
                    .ok()
                    .flatten()
                    .and_then(|h| h.name)
                    .unwrap_or_else(|| "the household".to_owned());
                log_line!("info", "joined {household}");
                format!("Joined {household}.")
            }
            Err(e) => {
                log_line!("warn", "joining with an invite: {e}");
                e.to_string()
            }
        };
        self.health.update(|h| h.pairing.last_result = Some(said));
        let _ = self.refresh();
    }

    /// Opens a code to scan, for the console's "Show a code to scan".
    fn open_pairing(&mut self) {
        match pairing::can_pair(&self.device) {
            Ok(true) if !self.health.snapshot().joined => {}
            _ => {
                self.health.update(|h| {
                    h.pairing.last_result = Some("Already part of a household.".to_owned())
                });
                return;
            }
        }
        if let Some(w) = self.pairing.take() {
            w.listener.stop();
        }
        match NearListener::start(self.opts.pairing.clone()) {
            Ok(listener) => {
                let code = listener.code_text();
                let until = Moment::now()
                    .plus_millis(PAIRING_WINDOW.as_millis() as i64)
                    .ok()
                    .map(|m| m.to_text());
                self.health.update(|h| {
                    h.pairing = PairingHealth {
                        code: Some(code),
                        open_until: until,
                        digits: None,
                        stage: Some("showing".to_owned()),
                        last_result: None,
                    }
                });
                self.pairing = Some(PairingWindow {
                    listener,
                    until: Instant::now() + PAIRING_WINDOW,
                });
                log_line!("info", "showing a code to scan for ten minutes");
            }
            Err(e) => {
                let why = format!("Couldn't show a code: {e}");
                self.health.update(|h| h.pairing.last_result = Some(why));
            }
        }
    }

    fn close_pairing(&mut self, result: Option<String>) {
        if let Some(w) = self.pairing.take() {
            w.listener.stop();
        }
        self.health.update(|h| {
            h.pairing.code = None;
            h.pairing.open_until = None;
            h.pairing.digits = None;
            h.pairing.stage = None;
            if result.is_some() {
                h.pairing.last_result = result;
            }
        });
    }

    /// Waits a moment for a phone to scan the code, and joins with it if one does.
    fn serve_pairing(&mut self) {
        let Some(window) = self.pairing.take() else {
            return;
        };
        if Instant::now() >= window.until {
            self.pairing = Some(window);
            self.close_pairing(Some(
                "The code ran out. Show a new one to try again.".into(),
            ));
            return;
        }
        match window.listener.accept(Duration::from_secs(2)) {
            Ok(link) => {
                let health = self.health.clone();
                let mut on = |e: PairingEvent| {
                    health.update(|h| match e {
                        PairingEvent::Code(_) => {}
                        PairingEvent::Connected => h.pairing.stage = Some("connected".into()),
                        PairingEvent::Digits(d) => h.pairing.digits = Some(d),
                        PairingEvent::Copy { .. } => h.pairing.stage = Some("receiving".into()),
                        PairingEvent::Loading => h.pairing.stage = Some("loading".into()),
                        PairingEvent::Photos { .. } => h.pairing.stage = Some("photos".into()),
                    })
                };
                let name = self.opts.device_name.clone();
                let secret = window.listener.secret();
                let result = pairing::converse(
                    &mut self.device,
                    &name,
                    &secret,
                    &link,
                    &self.opts.temp_dir,
                    &mut on,
                );
                link.close();
                self.pairing = Some(window);
                let said = match result {
                    Ok(j) => {
                        log_line!(
                            "info",
                            "joined side by side ({} files came with it)",
                            j.files_taken
                        );
                        "Joined.".to_owned()
                    }
                    Err(e) => {
                        log_line!("warn", "joining side by side: {e}");
                        e.to_string()
                    }
                };
                self.close_pairing(Some(said));
                let _ = self.refresh();
            }
            Err(NearError::NoOneCame) => self.pairing = Some(window),
            Err(e) => {
                self.pairing = Some(window);
                self.close_pairing(Some(format!("Couldn't connect: {e}")));
            }
        }
    }

    /// Waits up to `delay`, waking early for a request (the console, `backup-now`, a signal).
    fn wait(&self, delay: Duration) {
        let deadline = Instant::now() + delay;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return;
            }
            let step = (deadline - now).min(Duration::from_secs(1));
            if self.control.wait(step) || self.request_file_present() {
                return;
            }
        }
    }

    /// Writes the health to the status file: when something besides the time changed, or once a minute.
    fn write_status(&mut self, force: bool) {
        let Some(path) = self.opts.status_file.clone() else {
            return;
        };
        let health = self.health.snapshot();
        let mut steady = health.clone();
        steady.updated_at = None;
        steady.last_sync_at = None;
        steady.last_ok_at = None;
        steady.next_sync_in_secs = 0;
        steady.syncs = 0;
        let key = serde_json::to_string(&steady).unwrap_or_default();
        let fresh = self
            .last_written
            .as_ref()
            .is_some_and(|(k, at)| *k == key && at.elapsed() < Duration::from_secs(60));
        if fresh && !force {
            return;
        }
        match write_health(&path, &health) {
            Ok(()) => self.last_written = Some((key, Instant::now())),
            Err(e) => log_line!("warn", "writing {}: {e}", path.display()),
        }
    }

    /// Runs until asked to stop: ticks, backups, console requests. Returns the device.
    pub fn run(mut self) -> NodeResult<Device> {
        self.health.update(|h| h.started_at = Some(now_text()));
        log_line!("info", "home hub {} running", crate::VERSION);
        loop {
            let mut requests = self.control.take();
            if requests.shutdown {
                break;
            }
            self.run_these(std::mem::take(&mut requests.jobs));
            if let Some(invite) = requests.join {
                self.join_from_console(&invite);
            }
            if requests.pair {
                self.open_pairing();
            }
            if self.pairing.is_some() && self.health.snapshot().joined {
                // Joined another way (an invite) while the code was up.
                self.close_pairing(None);
            }
            if self.pairing.is_some() {
                self.serve_pairing();
            }
            let tick = match self.tick() {
                Ok(t) => t,
                Err(NodeError::GrownUpsDevice) => {
                    let _ = member::refuse_grown_ups(&mut self.device);
                    self.health.update(|h| h.state = NodeState::RefusedGrownUps);
                    self.write_status(true);
                    self.close_pairing(None);
                    return Err(NodeError::GrownUpsDevice);
                }
                Err(e) => {
                    log_line!("error", "{e}");
                    self.errors = self.errors.saturating_add(1);
                    Tick::Failed
                }
            };
            let member = !matches!(tick, Tick::NotJoined | Tick::NeedsInvite);
            if member && self.opts.live_watch && self.watch_thread.is_none() {
                self.start_watch_thread();
            } else if !member && self.watch_thread.is_some() {
                self.stop_watch_thread();
            }
            if member && (requests.backup || self.request_file_present() || self.backup_due()) {
                let _ = self.backup_now();
            } else if requests.backup || self.request_file_present() {
                if let Some(f) = &self.opts.backup_request_file {
                    let _ = std::fs::remove_file(f);
                }
                self.health.update(|h| {
                    h.backup.last_attempt_at = Some(now_text());
                    h.backup.last_error = Some("Not part of a household yet.".to_owned());
                });
                self.write_status(true);
            }
            let mut delay = self.delay_after(&tick);
            if self.pairing.is_some() {
                delay = delay.min(Duration::from_millis(100));
            }
            self.health
                .update(|h| h.next_sync_in_secs = delay.as_secs());
            self.write_status(false);
            self.wait(delay);
        }
        log_line!("info", "stopping");
        self.stop_watch_thread();
        self.close_pairing(None);
        self.write_status(true);
        Ok(self.device)
    }

    /// Spawns a lightweight background thread holding a live `GET /v1/watch` WebSocket to a remote mailbox.
    /// Pokes wake `Control`'s Condvar immediately; `400`/non-101 falls back cleanly to polling.
    fn start_watch_thread(&mut self) {
        self.watch_stop.store(false, Ordering::SeqCst);
        let control = self.control.clone();
        let connected = self.watch_connected.clone();
        let stop = self.watch_stop.clone();
        let handle = std::thread::Builder::new()
            .name("mailbox-watch".into())
            .spawn(move || run_watch_loop(control, connected, stop));
        if let Ok(h) = handle {
            self.watch_thread = Some(h);
        }
    }

    fn stop_watch_thread(&mut self) {
        self.watch_stop.store(true, Ordering::SeqCst);
        self.watch_connected.store(false, Ordering::SeqCst);
        if let Some(h) = self.watch_thread.take() {
            let _ = h.join();
        }
    }
}

fn run_watch_loop(
    control: Arc<Control>,
    connected: Arc<std::sync::atomic::AtomicBool>,
    stop: Arc<std::sync::atomic::AtomicBool>,
) {
    use homefellow_mailbox_client::watch::{WatchConnectError, WatchEvent, WatchStream};
    use rand_core::RngCore as _;

    let should_stop = || stop.load(Ordering::SeqCst) || control.is_shutting_down();
    let sleep_interruptible = |dur: Duration| {
        let end = Instant::now() + dur;
        while !should_stop() {
            let now = Instant::now();
            if now >= end {
                break;
            }
            std::thread::sleep((end - now).min(Duration::from_millis(250)));
        }
    };

    let mut backoff_secs: u64 = 0;
    let mut auth_retries: u32 = 0;
    while !should_stop() {
        let auth = match control.on_device(Duration::from_secs(10), |d| d.watch_auth(false)) {
            Ok(Ok(a)) => a,
            Ok(Err(_)) => {
                // Not set up, removed, or invalid address: back off quietly.
                sleep_interruptible(Duration::from_secs(30));
                continue;
            }
            Err(JobRefused::Stopping) => break,
            Err(_) => {
                sleep_interruptible(Duration::from_secs(5));
                continue;
            }
        };
        let (url, headers) = auth;
        match WatchStream::connect(&url, &headers, Duration::from_secs(15)) {
            Ok(mut ws) => {
                connected.store(true, Ordering::SeqCst);
                backoff_secs = 0;
                auth_retries = 0;
                // Close any connect-time race cleanly.
                control.poke();
                let _ = ws.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = ws.set_write_timeout(Some(Duration::from_secs(10)));
                let mut last_ping = Instant::now();
                let mut stop_permanently = false;
                while !should_stop() {
                    match ws.next_event() {
                        Ok(Some(WatchEvent::Poke)) => {
                            control.poke();
                        }
                        Ok(Some(WatchEvent::Pong)) => {}
                        Ok(Some(WatchEvent::Closed { code, .. })) => {
                            if code == Some(4003) {
                                control.poke();
                                stop_permanently = true;
                            } else if code == Some(4004) {
                                stop_permanently = true;
                            }
                            break;
                        }
                        Ok(None) => {
                            if last_ping.elapsed() >= Duration::from_secs(50) {
                                if ws.send_ping().is_err() {
                                    break;
                                }
                                last_ping = Instant::now();
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = ws.close();
                connected.store(false, Ordering::SeqCst);
                if stop_permanently || should_stop() {
                    break;
                }
            }
            Err(WatchConnectError::HttpStatus(status)) => {
                connected.store(false, Ordering::SeqCst);
                if matches!(status, 401 | 403 | 409) {
                    // Run normal HTTP sync to learn clock offset (409) or confirm removal (403), then retry once.
                    control.poke();
                    auth_retries += 1;
                    if auth_retries > 2 {
                        sleep_interruptible(Duration::from_secs(60));
                    } else {
                        sleep_interruptible(Duration::from_secs(5));
                    }
                    continue;
                }
                // Any other non-101 (including 400 from plain/self-hosted server): disable WS for this session.
                log_line!(
                    "info",
                    "mailbox returned HTTP {status} for /v1/watch; using polling"
                );
                break;
            }
            Err(WatchConnectError::Io(_)) => {
                connected.store(false, Ordering::SeqCst);
            }
        }
        // Jittered reconnect backoff: 0..30s initial jitter, then exponential up to 60s.
        let wait = if backoff_secs == 0 {
            let jitter = u64::from(rand_core::OsRng.next_u32() % 30_000);
            backoff_secs = 4;
            Duration::from_millis(jitter)
        } else {
            let d = Duration::from_secs(backoff_secs);
            backoff_secs = (backoff_secs * 2).min(60);
            d
        };
        sleep_interruptible(wait);
    }
    connected.store(false, Ordering::SeqCst);
}

/// Writes the health to `path` whole, readable only by this user.
pub fn write_health(path: &std::path::Path, health: &NodeHealth) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(health).map_err(std::io::Error::other)?;
    crate::keystore::write_private(path, &json)
}

/// Reads a health written by [`write_health`].
pub fn read_health(path: &std::path::Path) -> Option<NodeHealth> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn log_event(e: &Event) {
    match e {
        Event::CopyAnswered { device } => log_line!("info", "left a copy for device {device}"),
        Event::Joined { device, adult, .. } => log_line!(
            "info",
            "device {device} joined ({})",
            if *adult {
                "a grown-up's"
            } else {
                "not a grown-up's"
            }
        ),
        Event::Removed { device, .. } => log_line!("info", "device {device} was removed"),
        Event::CopyLoaded { position, .. } => {
            log_line!("info", "loaded a copy of the household to {position}")
        }
        Event::TooFarBehind { .. } => {
            log_line!(
                "info",
                "too far behind: asked the household's devices for a copy"
            )
        }
        Event::ThisDeviceRemoved { .. } => log_line!("warn", "this hub was removed"),
        Event::MembershipRejected { .. }
        | Event::BundleRejected { .. }
        | Event::Gap { .. }
        | Event::Missing { .. }
        | Event::KeyUnreadable { .. }
        | Event::ListMismatch
        | Event::DifferentBundle { .. }
        | Event::BadHeldClaim { .. }
        | Event::ShortCollect { .. }
        | Event::CopyRefused { .. }
        | Event::CopyTooLarge { .. }
        | Event::QueueRefused { .. }
        | Event::RecoveryRefused { .. } => log_line!("warn", "{e:?}"),
        _ => {}
    }
}

/// Stops the loop on SIGTERM or SIGINT (Ctrl-C); a second one stops the process at once.
pub fn stop_on_signals(control: Arc<Control>) -> NodeResult<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| NodeError::io("starting the signal watcher", e))?;
    std::thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            rt.block_on(async move {
                wait_for_signal().await;
                log_line!("info", "asked to stop; finishing what it's doing");
                control.shutdown();
                wait_for_signal().await;
                log_line!("warn", "asked again: stopping now");
                std::process::exit(130);
            })
        })
        .map_err(|e| NodeError::io("starting the signal watcher", e))?;
    Ok(())
}

#[cfg(unix)]
async fn wait_for_signal() {
    use tokio::signal::unix::{signal, SignalKind};
    match (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    ) {
        (Ok(mut term), Ok(mut int)) => {
            tokio::select! {
                _ = term.recv() => {}
                _ = int.recv() => {}
            }
        }
        _ => {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
}

#[cfg(not(unix))]
async fn wait_for_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_wakes_the_wait_and_is_taken_once() {
        let control = Control::new();
        assert!(!control.wait(Duration::from_millis(10)));
        let c = control.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            c.request_backup();
        });
        let started = Instant::now();
        assert!(control.wait(Duration::from_secs(10)));
        assert!(started.elapsed() < Duration::from_secs(5));
        t.join().unwrap();
        let r = control.take();
        assert!(r.backup && !r.shutdown && !r.pair && r.join.is_none() && r.jobs.is_empty());
        assert!(!control.take().backup, "taken once");
        control.request_join("hf1-x");
        control.request_pairing();
        let r = control.take();
        assert_eq!(r.join.as_deref().map(String::as_str), Some("hf1-x"));
        assert!(r.pair);
        control.shutdown();
        assert!(control.is_shutting_down());
        assert!(control.take().shutdown, "stopping stays");
        assert!(control.wait(Duration::from_secs(10)));
    }

    #[test]
    fn work_not_started_in_time_is_dropped_never_done_late() {
        let dir = tempfile::tempdir().unwrap();
        let unreached: homefellow_core::Connector = Arc::new(
            |_: &homefellow_core::MailboxAddress| -> homefellow_core::SyncResult<homefellow_core::SharedMailbox> {
                Err(SyncError::NoMailbox)
            },
        );
        let mut device = Device::open(
            dir.path().join("d.sqlite"),
            homefellow_core::StoreOptions::default(),
            Box::new(homefellow_core::MemoryKeyStore::new()),
            unreached,
        )
        .unwrap();
        let control = Control::new();
        let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let r = ran.clone();
        let got = control.on_device(Duration::from_millis(30), move |_: &mut Device| {
            r.store(true, Ordering::SeqCst);
            1
        });
        assert_eq!(got, Err(JobRefused::NotDone));
        // The loop gets to it later: it's skipped.
        let jobs = control.take_jobs();
        assert_eq!(jobs.len(), 1);
        for job in jobs {
            job(&mut device);
        }
        assert!(!ran.load(Ordering::SeqCst), "never done late");

        // Work the loop takes in time is answered.
        let c = control.clone();
        let worker = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                let jobs = c.take_jobs();
                if !jobs.is_empty() {
                    for job in jobs {
                        job(&mut device);
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let got = control.on_device(Duration::from_secs(10), |d: &mut Device| {
            matches!(d.status().unwrap(), Status::NotSetUp)
        });
        assert_eq!(got, Ok(true));
        worker.join().unwrap();
        control.shutdown();
        assert_eq!(
            control.on_device(Duration::from_secs(1), |_| ()),
            Err(JobRefused::Stopping)
        );
    }

    #[test]
    fn the_health_round_trips_without_the_code() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("status.json");
        let mut h = NodeHealth {
            household_name: Some("The Riveras".into()),
            state: NodeState::Member,
            ..NodeHealth::default()
        };
        h.pairing.code = Some("hfnear2:secret".into());
        write_health(&path, &h).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"member\""));
        assert!(!text.contains("hfnear2"), "the code never reaches the disk");
        let back = read_health(&path).unwrap();
        assert_eq!(back.household_name.as_deref(), Some("The Riveras"));
        assert_eq!(back.pairing.code, None);
    }

    #[test]
    fn control_poke_wakes_wait_immediately() {
        let control = Control::new();
        let c = control.clone();
        let started = Instant::now();
        let poker = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            c.poke();
        });
        assert!(control.wait(Duration::from_secs(10)));
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(control.take().poke);
        poker.join().unwrap();
    }
}
