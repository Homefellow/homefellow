//! The mailbox in process: the rules over a storage, behind the protocol crate's `Mailbox` trait.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use homefellow_protocol::mailbox::QueueSettings;
use homefellow_protocol::mailbox::{
    Acknowledge, Authed, CancelInvite, CollectAfter, CollectKeys, Collected, CollectedKeys,
    CopyPart, CopyWanted, Done, GetFile, GetInviteCopy, GetWantedCopy, JoinRequest, JoinResponse,
    LeaveInvite, LookupRecovery, PutFile, PutInviteCopy, PutWantedCopy, ReadMembers,
    ReadMembership, ReadWanted, Receipt, RecoveryLookup, RecoveryResponse, RemoveRequest, Request,
    SealedFile, SendBundle, SetRecoveryRequest, SetWake, StartRequest, UseRecoveryRequest,
    WantCopy, WantFile, Wanted, WatchAuth,
};
use homefellow_protocol::{DeviceId, HouseholdId, Mailbox, MailboxError, MemberList, Moment};

use crate::rules::{self, Ctx, ForHousehold};
use crate::storage::{Storage, Tx};
use crate::{Config, WallClock};

/// The source the rate limit on recovery counts in-process calls under.
pub const IN_PROCESS_SOURCE: &str = "in-process";

/// Rings wake addresses (formats section 18) once a request that stored something is kept. It must never fail
/// or slow the request: an implementation hands the addresses on and returns at once.
pub trait Ringer: Send + Sync {
    /// Rings each address once, later, ignoring how each answers.
    fn ring(&self, addresses: Vec<String>);
}

/// Rings nothing: a mailbox with no wake relays.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoRing;

impl Ringer for NoRing {
    fn ring(&self, _addresses: Vec<String>) {}
}

/// Rings through the wake relay's client (`homefellow_wake_client::ring`), one address at a time on a thread of
/// its own, from a queue of bounded length: when the queue is full an address is let go rather than the request
/// waiting. Each ring checks the address against the relays again and never fails.
#[cfg(feature = "server")]
#[derive(Debug)]
pub struct RelayRinger {
    queue: std::sync::mpsc::SyncSender<String>,
}

#[cfg(feature = "server")]
impl RelayRinger {
    /// A ringer for addresses at `relays`, holding at most `capacity` waiting.
    pub fn start(relays: Vec<String>, capacity: usize) -> std::io::Result<Self> {
        let (queue, waiting) = std::sync::mpsc::sync_channel::<String>(capacity.max(1));
        std::thread::Builder::new()
            .name("ring".into())
            .spawn(move || {
                let relays: Vec<&str> = relays.iter().map(String::as_str).collect();
                for address in waiting {
                    let _ = homefellow_wake_client::ring(&address, &relays);
                }
            })?;
        Ok(RelayRinger { queue })
    }
}

#[cfg(feature = "server")]
impl Ringer for RelayRinger {
    fn ring(&self, addresses: Vec<String>) {
        for a in addresses {
            let _ = self.queue.try_send(a);
        }
    }
}

/// The mailbox: the rules over one storage. Requests are taken one at a time, so membership changes and the
/// household's count can never interleave.
pub struct MailboxService<S> {
    storage: Mutex<S>,
    clock: Arc<dyn WallClock>,
    config: Config,
    limiter: Mutex<Limiter>,
    start_limiter: Mutex<Limiter>,
    join_limiter: Mutex<Limiter>,
    watch_limiter: Mutex<Limiter>,
    ringer: Arc<dyn Ringer>,
    #[cfg(feature = "server")]
    watchers: Arc<crate::ws::WatchHub>,
    tidy_cursor: Mutex<Option<HouseholdId>>,
    queue: Mutex<Option<QueueSettings>>,
}

impl<S> std::fmt::Debug for MailboxService<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailboxService")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// One source's tries in its current window: when the window began (ms) and how many tries it has taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RateWindow {
    /// When the window began, in ms.
    pub start: i64,
    /// Tries taken in it.
    pub count: u32,
}

/// Counts one try against a source's window (`None` if it has none yet): the window to keep afterwards, and
/// whether the try is allowed or, if not, when the source may try again. A window that has passed, or that
/// began after `at` (the clock stepped back), starts afresh. Every rate limit uses this, in process and on
/// Cloudflare, so they count alike.
pub fn rate_step(
    window: Option<RateWindow>,
    at: Moment,
    (attempts, length): (u32, i64),
) -> (RateWindow, Result<(), Moment>) {
    let now = at.as_millis();
    let length = length.max(1);
    let mut w = window.unwrap_or(RateWindow {
        start: now,
        count: 0,
    });
    if now.saturating_sub(w.start) >= length || now < w.start {
        w = RateWindow {
            start: now,
            count: 0,
        };
    }
    if w.count >= attempts {
        let retry = Moment::from_millis(w.start.saturating_add(length))
            .unwrap_or(at)
            .max(at);
        return (w, Err(retry));
    }
    w.count = w.count.saturating_add(1);
    (w, Ok(()))
}

/// How many tries each source has made in its current window. Bounded in the sources it tracks.
#[derive(Debug, Default)]
struct Limiter {
    sources: HashMap<String, RateWindow>,
}

impl Limiter {
    /// Counts one try from `source`, or says when it may try again.
    fn allow(
        &mut self,
        source: &str,
        at: Moment,
        rate: (u32, i64),
        max_sources: usize,
    ) -> Result<(), Moment> {
        let now = at.as_millis();
        let length = rate.1.max(1);
        if !self.sources.contains_key(source) && self.sources.len() >= max_sources {
            self.sources
                .retain(|_, w| now.saturating_sub(w.start) < length);
            if self.sources.len() >= max_sources {
                let soonest = self.sources.values().map(|w| w.start).min().unwrap_or(now);
                return Err(Moment::from_millis(soonest.saturating_add(length))
                    .unwrap_or(at)
                    .max(at));
            }
        }
        let (kept, allowed) = rate_step(self.sources.get(source).copied(), at, rate);
        self.sources.insert(source.to_owned(), kept);
        allowed
    }
}

impl<S: Storage> MailboxService<S> {
    /// A mailbox over `storage`, reading the time from `clock`.
    pub fn new(storage: S, clock: Arc<dyn WallClock>, config: Config) -> Self {
        MailboxService {
            storage: Mutex::new(storage),
            clock,
            config,
            limiter: Mutex::new(Limiter::default()),
            start_limiter: Mutex::new(Limiter::default()),
            join_limiter: Mutex::new(Limiter::default()),
            watch_limiter: Mutex::new(Limiter::default()),
            ringer: Arc::new(NoRing),
            #[cfg(feature = "server")]
            watchers: Arc::new(crate::ws::WatchHub::default()),
            tidy_cursor: Mutex::new(None),
            queue: Mutex::new(None),
        }
    }

    #[cfg(feature = "server")]
    pub(crate) fn watchers(&self) -> &Arc<crate::ws::WatchHub> {
        &self.watchers
    }

    /// Authenticates a `GET /v1/watch` WebSocket upgrade, persisting its replay nonce and enforcing
    /// per-device upgrade rate limits (matching `services/mailbox/src/household.rs`).
    pub fn authenticate_watch(
        &self,
        watch: &WatchAuth,
    ) -> Result<(HouseholdId, DeviceId), MailboxError> {
        let rate_key = watch.auth.device.to_text();
        let at = self.clock.now();
        let rate = self.config.watch_upgrade_rate();
        let mut storage = self.lock();
        let ctx = self.ctx();
        let device = storage.transact(&mut |tx| rules::authenticate_watch(tx, &ctx, watch))?;
        drop(storage);
        let mut limiter = self.watch_limiter.lock().unwrap_or_else(|e| e.into_inner());
        limiter
            .allow(&rate_key, at, rate, self.config.recovery_sources)
            .map_err(|retry_after| MailboxError::TooManyTries { retry_after })?;
        Ok((watch.household, device))
    }

    /// Keeps bundles and files by `settings` from now on, instead of the configuration's: for a test that turns
    /// the queue on part way (the core's simulation does).
    pub fn set_queue_settings(&self, settings: QueueSettings) {
        *self.queue.lock().unwrap_or_else(|e| e.into_inner()) = Some(settings);
    }

    /// Rings wake addresses with `ringer`.
    pub fn with_ringer(mut self, ringer: Arc<dyn Ringer>) -> Self {
        self.ringer = ringer;
        self
    }

    /// One round of tidying, for a server to run every so often: up to `households` households, from where the
    /// last round stopped, one bounded step each, each in its own transaction. Says how many steps found more to
    /// do. A failure in one household's step leaves it as it was and goes on to the next.
    pub fn tidy_round(&self, households: usize) -> usize {
        let after = self
            .tidy_cursor
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let ids = self
            .open(|tx, _| Ok(tx.households_after(after.as_ref(), households.max(1))?))
            .unwrap_or_default();
        let mut more = 0;
        for id in &ids {
            if self
                .open(|tx, ctx| rules::tidy(tx, ctx, id, true))
                .is_ok_and(|t| t.more)
            {
                more += 1;
            }
        }
        if ids.len() >= households.max(1) {
            *self.tidy_cursor.lock().unwrap_or_else(|e| e.into_inner()) = ids.last().copied();
        }
        more
    }

    /// Its limits.
    pub fn config(&self) -> &Config {
        &self.config
    }

    fn lock(&self) -> MutexGuard<'_, S> {
        // A panic inside a request left no change behind (the transaction was dropped), so the storage is sound.
        self.storage.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ctx(&self) -> Ctx<'_> {
        let ctx = Ctx::new(self.clock.now(), &self.config);
        match *self.queue.lock().unwrap_or_else(|e| e.into_inner()) {
            Some(q) => ctx.with_queue(q),
            None => ctx,
        }
    }

    fn dispatch_watch_events(
        &self,
        household: Option<HouseholdId>,
        pokes: Vec<Option<DeviceId>>,
        removed: Vec<DeviceId>,
    ) {
        #[cfg(feature = "server")]
        if let Some(hh) = household {
            for dev in &removed {
                self.watchers.close_device(&hh, dev, 4003, "removed");
            }
            if !pokes.is_empty() {
                self.watchers.poke_household(&hh, &pokes);
            }
        }
        #[cfg(not(feature = "server"))]
        let _ = (household, pokes, removed);
    }

    /// One transaction; once it's kept, rings what it noted and notifies live watchers.
    fn open<T>(
        &self,
        f: impl FnMut(&mut dyn Tx, &Ctx) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        self.open_with_household(f, |_| None)
    }

    fn open_with_household<T>(
        &self,
        mut f: impl FnMut(&mut dyn Tx, &Ctx) -> Result<T, MailboxError>,
        household_of: impl FnOnce(&T) -> Option<HouseholdId>,
    ) -> Result<T, MailboxError> {
        let mut storage = self.lock();
        let ctx = self.ctx();
        let out = storage.transact(&mut |tx| {
            ctx.take_rings();
            ctx.take_pokes();
            ctx.take_removed();
            f(tx, &ctx)
        });
        let rings = ctx.take_rings();
        let pokes = ctx.take_pokes();
        let removed = ctx.take_removed();
        drop(storage);
        if let Ok(ref value) = out {
            if !rings.is_empty() {
                self.ringer.ring(rings);
            }
            self.dispatch_watch_events(household_of(value), pokes, removed);
        }
        out
    }

    fn authed<R: Request + ForHousehold, T>(
        &self,
        request: &Authed<R>,
        mut f: impl FnMut(&mut dyn Tx, &Ctx, DeviceId, &R) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        let mut storage = self.lock();
        let ctx = self.ctx();
        // Two transactions under one lock: the nonce is kept even if the request is then refused. The second
        // tidies the household a bounded step before the request's own rule.
        storage.transact(&mut |tx| rules::authenticate(tx, &ctx, request))?;
        let household = request.request.household();
        let out = storage.transact(&mut |tx| {
            ctx.take_rings();
            ctx.take_pokes();
            ctx.take_removed();
            rules::tidy(tx, &ctx, &household, false)?;
            f(tx, &ctx, request.auth.device, &request.request)
        });
        let rings = ctx.take_rings();
        let pokes = ctx.take_pokes();
        let removed = ctx.take_removed();
        drop(storage);
        if out.is_ok() {
            if !rings.is_empty() {
                self.ringer.ring(rings);
            }
            self.dispatch_watch_events(Some(household), pokes, removed);
        }
        out
    }

    fn limit(
        &self,
        limiter: &Mutex<Limiter>,
        source: &str,
        rate: (u32, i64),
    ) -> Result<(), MailboxError> {
        let mut limiter = limiter.lock().unwrap_or_else(|e| e.into_inner());
        limiter
            .allow(source, self.clock.now(), rate, self.config.recovery_sources)
            .map_err(|retry_after| MailboxError::TooManyTries { retry_after })
    }

    /// Recovery's first step, rate-limited by where the request came from (for HTTP, the peer's address).
    pub fn lookup_recovery_from(
        &self,
        source: &str,
        request: &LookupRecovery,
    ) -> Result<RecoveryLookup, MailboxError> {
        self.limit(&self.limiter, source, self.config.recovery_rate())?;
        self.open(|tx, _| rules::lookup_recovery(tx, request))
    }

    /// Using recovery, rate-limited by where the request came from.
    pub fn use_recovery_from(
        &self,
        source: &str,
        request: &UseRecoveryRequest,
    ) -> Result<RecoveryResponse, MailboxError> {
        self.limit(&self.limiter, source, self.config.recovery_rate())?;
        self.open_with_household(
            |tx, ctx| rules::use_recovery(tx, ctx, request),
            |r| Some(r.members.household),
        )
    }

    /// Starting a household, rate-limited by where the request came from.
    pub fn start_from(
        &self,
        source: &str,
        request: &StartRequest,
    ) -> Result<MemberList, MailboxError> {
        self.limit(&self.start_limiter, source, self.config.start_rate())?;
        self.open(|tx, ctx| rules::start(tx, ctx, request))
    }

    /// Joining a household, rate-limited by where the request came from.
    pub fn join_from(
        &self,
        source: &str,
        request: &JoinRequest,
    ) -> Result<JoinResponse, MailboxError> {
        self.limit(&self.join_limiter, source, self.config.join_rate())?;
        self.open_with_household(
            |tx, ctx| rules::join(tx, ctx, request),
            |r| Some(r.members.household),
        )
    }
}

impl<S: Storage> Mailbox for MailboxService<S> {
    fn start(&self, request: &StartRequest) -> Result<MemberList, MailboxError> {
        self.start_from(IN_PROCESS_SOURCE, request)
    }
    fn join(&self, request: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        self.join_from(IN_PROCESS_SOURCE, request)
    }
    fn leave_invite(&self, request: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        self.authed(request, rules::leave_invite)
    }
    fn remove_device(&self, request: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        self.authed(request, rules::remove_device)
    }
    fn read_members(&self, request: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        self.authed(request, |tx, _, _, r| rules::read_members(tx, r))
    }
    fn collect_keys(&self, request: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        self.authed(request, |tx, _, device, r| {
            rules::collect_keys(tx, device, r)
        })
    }
    fn send_bundle(&self, request: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        self.authed(request, rules::send_bundle)
    }
    fn collect(&self, request: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        self.authed(request, |tx, ctx, device, r| {
            rules::collect(tx, ctx, device, r)
        })
    }
    fn put_file(&self, request: &Authed<PutFile>) -> Result<Done, MailboxError> {
        self.authed(request, rules::put_file)
    }
    fn get_file(&self, request: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        self.authed(request, rules::get_file)
    }
    fn set_wake(&self, request: &Authed<SetWake>) -> Result<Done, MailboxError> {
        self.authed(request, rules::set_wake)
    }
    fn set_recovery(&self, request: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        self.authed(request, rules::set_recovery)
    }
    fn lookup_recovery(&self, request: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        self.lookup_recovery_from(IN_PROCESS_SOURCE, request)
    }
    fn use_recovery(&self, request: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        self.use_recovery_from(IN_PROCESS_SOURCE, request)
    }
    fn acknowledge(&self, request: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        self.authed(request, rules::acknowledge)
    }
    fn read_membership(&self, request: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        self.authed(request, |tx, ctx, _, r| rules::read_membership(tx, ctx, r))
    }
    fn put_invite_copy(&self, request: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        self.authed(request, rules::put_invite_copy)
    }
    fn get_invite_copy(&self, request: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        self.authed(request, rules::get_invite_copy)
    }
    fn want_copy(&self, request: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        self.authed(request, rules::want_copy)
    }
    fn read_wanted(&self, request: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        self.authed(request, rules::read_wanted)
    }
    fn put_wanted_copy(&self, request: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        self.authed(request, rules::put_wanted_copy)
    }
    fn get_wanted_copy(&self, request: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        self.authed(request, rules::get_wanted_copy)
    }
    fn want_file(&self, request: &Authed<WantFile>) -> Result<Done, MailboxError> {
        self.authed(request, rules::want_file)
    }
    fn cancel_invite(&self, request: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        self.authed(request, rules::cancel_invite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_limit_counts_per_source_resets_each_window_and_tracks_a_bounded_number_of_sources()
    {
        let config = Config {
            recovery_attempts_per_window: 2,
            recovery_window_ms: 1000,
            recovery_sources: 2,
            ..Config::default()
        };
        let at = |ms| Moment::from_millis(ms).unwrap();
        let mut l = Limiter::default();
        assert!(l
            .allow("192.0.2.1", at(0), config.recovery_rate(), 2)
            .is_ok());
        assert!(l
            .allow("192.0.2.1", at(10), config.recovery_rate(), 2)
            .is_ok());
        assert_eq!(
            l.allow("192.0.2.1", at(20), config.recovery_rate(), 2),
            Err(at(1000))
        );
        assert!(l
            .allow("192.0.2.2", at(20), config.recovery_rate(), 2)
            .is_ok());
        // A third source is refused while the other two are inside their windows...
        assert!(!l
            .allow("192.0.2.3", at(30), config.recovery_rate(), 2)
            .is_ok());
        // ...and let in once theirs have passed, when the first source starts afresh too.
        assert!(l
            .allow("192.0.2.3", at(1500), config.recovery_rate(), 2)
            .is_ok());
        assert!(l
            .allow("192.0.2.1", at(1500), config.recovery_rate(), 2)
            .is_ok());
        assert!(l.sources.len() <= 2);
    }
}
