//! One household's Durable Object: the rules in crates/mailbox over its SQLite database, with files' bytes in R2.
//!
//! Requests reach it only from the front Worker, already size-checked. It reads its own clock and configuration
//! (only a test build takes them from the front Worker). It takes requests one at a time, as the plain server
//! does, so nothing it does across an await (an R2 upload, a call to the index) can interleave with another
//! request for the same household. A request for a household that isn't here is answered by the rules over an
//! empty storage in memory, and stores nothing; only a start that checks out makes the household's tables.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use std::sync::Arc;

use futures_util::lock::Mutex;
use homefellow_mailbox::rules::{self, Ctx, ForHousehold};
use homefellow_mailbox::wire::{body_limit, encode, known_path, Call};
use homefellow_mailbox::{
    rate_step, Config, MailboxService, ManualClock, MemoryStorage, NonceState, RateWindow, Storage,
    Tx,
};
use homefellow_protocol::keys::{FileAddress, TicketHash};
use homefellow_protocol::mailbox::{
    Authed, Done, GetFile, PutFile, Request as MailboxRequest, SealedFile, StartRequest, WatchAuth,
    HEADER_APP, HEADER_AT, HEADER_DEVICE, HEADER_HOUSEHOLD, HEADER_NONCE, HEADER_SIGNATURE,
    WATCH_PATH,
};
use homefellow_protocol::{DeviceId, HouseholdId, Mailbox, MailboxError, MemberList, Moment};
use serde::Serialize;
use worker::{
    durable_object, Bucket, DurableObject, Env, Method, Request, Response, Result, SqlStorage,
    State, WebSocket, WebSocketIncomingMessage, WebSocketPair, WebSocketRequestResponsePair,
};

use crate::budget;
use crate::context::{alarm_at, platform_now, Context};
use crate::index::{self, Answer, Op};
use crate::metrics;
use crate::store::{self, dry_run, transact, DoTx};

/// How long a file's upload may stay pending before its bytes are swept away.
const SWEEP_AFTER_MS: i64 = 60 * 60 * 1000;
/// How many pending uploads one sweep deletes before checking again.
const SWEEP_BATCH: u32 = 50;
/// How many bounded steps of tidying one alarm takes at most before it sets itself again.
const ALARM_STEPS: usize = 16;
/// How soon after a mutating request an alarm tidies the household, if none is set: the alarm then sets itself
/// for when the next thing may go.
const TIDY_ALARM_MS: i64 = 60 * 60 * 1000;
/// Safety-net alarm cadence for households that only receive reads (so a config flip such as enabling `limit_ms`
/// still tidies idle households without arming an alarm on every read).
const IDLE_ALARM_MS: i64 = 24 * 60 * 60 * 1000;
/// The soonest an alarm sets itself again, so a household never wakes in a tight loop.
const ALARM_GAP_MS: i64 = 60 * 1000;

/// The header naming the household the front Worker routed the request by.
pub const HOUSEHOLD_HEADER: &str = "hf-household";
/// The header carrying, for a recovery lookup, the household the ticket's index named.
pub const OWNER_HEADER: &str = "hf-ticket-owner";

/// In-memory rate-limit key for zero-storage-growth mutations and `/v1/watch` upgrades inside a
/// household's Durable Object (zero SQLite writes).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum LimitKey {
    SetRecovery,
    SetWake(DeviceId),
    InviteOp,
    Watch(DeviceId),
}

/// Bounded in-memory window map for zero-storage-growth mutations inside a household DO.
#[derive(Debug, Default)]
struct MemLimits {
    windows: HashMap<LimitKey, RateWindow>,
}

impl MemLimits {
    fn peek(
        &self,
        key: &LimitKey,
        now: Moment,
        rate: (u32, i64),
    ) -> std::result::Result<(), Moment> {
        rate_step(self.windows.get(key).copied(), now, rate).1
    }

    fn record(&mut self, key: LimitKey, now: Moment, rate: (u32, i64)) {
        let now_ms = now.as_millis();
        if self.windows.len() >= 128 && !self.windows.contains_key(&key) {
            let max_window = rate.1.max(3_600_000);
            self.windows
                .retain(|_, w| now_ms.saturating_sub(w.start) < max_window && now_ms >= w.start);
        }
        let (kept, _) = rate_step(self.windows.get(&key).copied(), now, rate);
        self.windows.insert(key, kept);
    }

    #[cfg(feature = "test-hooks")]
    fn clear(&mut self) {
        self.windows.clear();
    }
}

/// One household.
#[durable_object]
pub struct Household {
    state: State,
    env: Env,
    sql: SqlStorage,
    one_at_a_time: Mutex<()>,
    migrated: Cell<bool>,
    /// In-memory nonce cache for idempotent read-only requests (seeded from SQLite on first load, flushed on
    /// the next mutating request). Eliminates SQLite row writes on read polls while keeping the 5-minute window
    /// enforced in memory.
    mem_nonces: RefCell<HashMap<DeviceId, NonceState>>,
    /// In-memory rate limits for zero-storage-growth mutations and `/v1/watch` upgrades (0 SQLite writes).
    mem_limits: RefCell<MemLimits>,
    /// Cached UTC day (`YYYYMMDD`) last pulsed to `METRICS`, avoiding SQLite reads/writes on same-day requests.
    stats_day: Cell<Option<i64>>,
    /// Cached `YYYY-MM` cohort month derived from item #1 (`Started`), avoiding repeated reads.
    cohort_month: RefCell<Option<String>>,
}

/// What a step of handling a request gives back.
type Res<T> = std::result::Result<T, MailboxError>;

/// Changes to recovery tickets the rules made, to be made in the index after the commit.
type OwnerChanges = Vec<(TicketHash, Option<HouseholdId>)>;

fn failed(message: impl Into<String>) -> MailboxError {
    MailboxError::Transport {
        message: message.into(),
    }
}

/// What a request needs while it's handled.
struct Handling<'a> {
    object: &'a Household,
    context: Context,
    household: HouseholdId,
    writes: Cell<u32>,
    /// Whether `DoTx::put_nonces` should update only the in-memory cache without writing SQLite.
    mem_only_nonces: Cell<bool>,
    /// Wake addresses noted by rules whose transactions were kept: rung once the request is answered.
    rings: RefCell<Vec<String>>,
    /// Live watcher pokes noted by rules whose transactions were kept.
    pokes: RefCell<Vec<Option<DeviceId>>>,
    /// Devices removed in committed transactions (whose live watch sockets are closed with 4003).
    removed: RefCell<Vec<DeviceId>>,
    /// Total households in the registry right after a fresh `Start` succeeded (`0` for non-start calls).
    started_total: Cell<u64>,
    #[cfg(feature = "test-hooks")]
    sql_rows_written: Cell<u64>,
}

/// Idempotent read calls whose replay nonces live in memory between evictions so read polls do zero SQLite
/// writes. Mutating calls (including `Collect` carrying `ack_through`) always persist nonces to SQLite
/// (flushing any cached in-memory nonces with them).
fn is_mem_nonce_call(call: &Call) -> bool {
    match call {
        Call::Collect(r) => r.request.ack_through.is_none(),
        Call::ReadMembers(_)
        | Call::CollectKeys(_)
        | Call::GetFile(_)
        | Call::ReadMembership(_)
        | Call::GetInviteCopy(_)
        | Call::ReadWanted(_)
        | Call::GetWantedCopy(_) => true,
        _ => false,
    }
}

impl Handling<'_> {
    fn tx(&self) -> DoTx<'_> {
        DoTx::new(
            &self.object.sql,
            self.household,
            &self.writes,
            &self.object.mem_nonces,
            self.mem_only_nonces.get(),
            self.context.fail_write(),
            #[cfg(feature = "test-hooks")]
            &self.sql_rows_written,
        )
    }

    /// Runs `rule` in one transaction over a fresh view, set up by `prepare`, and hands back the view
    /// afterwards too (for what the rules recorded to do after the commit).
    fn run<T>(
        &self,
        prepare: impl Fn(&mut DoTx),
        rule: impl Fn(&mut dyn Tx, &Ctx) -> Res<T>,
    ) -> Res<(T, OwnerChanges)> {
        let ctx = Ctx::new(self.context.moment()?, &self.context.config);
        let mut changes = Vec::new();
        let mut pending_nonces = Vec::new();
        let out = transact(&self.object.state, &mut || {
            ctx.take_rings();
            ctx.take_pokes();
            ctx.take_removed();
            pending_nonces.clear();
            let mut tx = self.tx();
            prepare(&mut tx);
            let r = rule(&mut tx, &ctx)?;
            changes = std::mem::take(&mut tx.owner_changes);
            pending_nonces = std::mem::take(&mut tx.pending_mem_nonces);
            Ok(r)
        })?;
        if !pending_nonces.is_empty() {
            let mut cache = self.object.mem_nonces.borrow_mut();
            for (device, state) in pending_nonces {
                cache.insert(device, state);
            }
        }
        self.rings.borrow_mut().extend(ctx.take_rings());
        self.pokes.borrow_mut().extend(ctx.take_pokes());
        self.removed.borrow_mut().extend(ctx.take_removed());
        Ok((out, changes))
    }

    /// Like [`run`](Self::run) for a signed request: the household is tidied a bounded step first, in the same
    /// transaction.
    fn run_tidied<T>(
        &self,
        prepare: impl Fn(&mut DoTx),
        rule: impl Fn(&mut dyn Tx, &Ctx) -> Res<T>,
    ) -> Res<(T, OwnerChanges)> {
        self.run(prepare, |tx, ctx| {
            rules::tidy(tx, ctx, &self.household, false)?;
            rule(tx, ctx)
        })
    }

    /// Like [`run`](Self::run) with nothing to prepare or carry out.
    fn simple<T>(&self, rule: impl Fn(&mut dyn Tx, &Ctx) -> Res<T>) -> Res<T> {
        self.run(|_| {}, rule).map(|(t, _)| t)
    }

    /// The rules' verdict on a request without keeping anything it did.
    fn verdict<T>(
        &self,
        prepare: impl Fn(&mut DoTx),
        rule: impl Fn(&mut dyn Tx, &Ctx) -> Res<T>,
    ) -> Res<T> {
        let ctx = Ctx::new(self.context.moment()?, &self.context.config);
        dry_run(&self.object.state, &mut || {
            let mut tx = self.tx();
            prepare(&mut tx);
            // As the request itself will be: tidied first, so room freed by tidying counts.
            rules::tidy(&mut tx, &ctx, &self.household, false)?;
            rule(&mut tx, &ctx)
        })
    }

    /// The first step of every signed request, in its own transaction, as on the plain server: the nonce is
    /// kept even if the request is then refused.
    fn authenticate<R: MailboxRequest + ForHousehold>(&self, authed: &Authed<R>) -> Res<DeviceId> {
        self.simple(|tx, ctx| rules::authenticate(tx, ctx, authed))?;
        Ok(authed.auth.device)
    }

    /// Checks membership, signature, timestamp, and nonce replay without writing any SQLite rows.
    /// Used when an in-memory mutation cap is tripped so strangers still receive `BadSignature` /
    /// `NotAMember` while a spamming member receives `TooManyTries` with 0 SQLite writes.
    fn authenticate_dry_run<R: MailboxRequest + ForHousehold>(
        &self,
        authed: &Authed<R>,
    ) -> Res<DeviceId> {
        let prev = self.mem_only_nonces.replace(true);
        let ctx = Ctx::new(self.context.moment()?, &self.context.config);
        let res = dry_run(&self.object.state, &mut || {
            let mut tx = self.tx();
            rules::authenticate(&mut tx, &ctx, authed)
        });
        self.mem_only_nonces.set(prev);
        res?;
        Ok(authed.auth.device)
    }

    fn index(&self, name: &str) -> Res<worker::Stub> {
        index::stub(&self.object.env, self.context.namespace(), name)
    }

    fn bucket(&self) -> Res<Bucket> {
        self.object
            .env
            .bucket("FILES")
            .map_err(|_| failed("no files bucket"))
    }

    async fn answer(&self, call: Call, owner: Option<HouseholdId>) -> (u16, Vec<u8>) {
        match call {
            // Already started: the rules refuse it before they ask how many households there are.
            Call::Start(r) => encode(self.simple(|tx, ctx| rules::start(tx, ctx, &r))),
            Call::Join(r) => encode(self.simple(|tx, ctx| rules::join(tx, ctx, &r))),
            Call::UseRecovery(r) => encode(self.simple(|tx, ctx| rules::use_recovery(tx, ctx, &r))),
            Call::LookupRecovery(r) => encode(
                self.run(
                    |tx| {
                        tx.owners.insert(r.ticket_hash, owner);
                    },
                    |tx, _| rules::lookup_recovery(tx, &r),
                )
                .map(|(t, _)| t),
            ),
            Call::LeaveInvite(r) => encode(self.authed_limited(
                &r,
                LimitKey::InviteOp,
                self.context.config.invite_op_rate(),
                |tx, ctx, d| rules::leave_invite(tx, ctx, d, &r.request),
            )),
            // A removal that carries a new recovery code claims its ticket as a change of code does.
            Call::Remove(r) => match r.request.recovery.as_ref().map(|s| s.set.body.ticket_hash) {
                Some(ticket) => {
                    let device = self.authenticate(&r);
                    match device {
                        Ok(device) => encode(
                            self.with_ticket(ticket, |tx: &mut dyn Tx, ctx: &Ctx| {
                                rules::remove_device(tx, ctx, device, &r.request)
                            })
                            .await,
                        ),
                        Err(e) => encode::<homefellow_protocol::MemberList>(Err(e)),
                    }
                }
                None => encode(self.authed(&r, |tx, ctx, d| {
                    rules::remove_device(tx, ctx, d, &r.request)
                })),
            },
            Call::ReadMembers(r) => {
                encode(self.authed(&r, |tx, _, _| rules::read_members(tx, &r.request)))
            }
            Call::CollectKeys(r) => {
                encode(self.authed(&r, |tx, _, d| rules::collect_keys(tx, d, &r.request)))
            }
            Call::Send(r) => {
                encode(self.authed(&r, |tx, ctx, d| rules::send_bundle(tx, ctx, d, &r.request)))
            }
            Call::Collect(r) => {
                encode(self.authed(&r, |tx, ctx, d| rules::collect(tx, ctx, d, &r.request)))
            }
            Call::SetWake(r) => encode(self.authed_limited(
                &r,
                LimitKey::SetWake(r.auth.device),
                self.context.config.wake_set_rate(),
                |tx, ctx, d| rules::set_wake(tx, ctx, d, &r.request),
            )),
            Call::PutFile(r) => encode(self.put_file(&r).await),
            Call::GetFile(r) => encode(self.get_file(&r).await),
            Call::SetRecovery(r) => encode(self.set_recovery(&r).await),
            Call::Acknowledge(r) => {
                encode(self.authed(&r, |tx, ctx, d| rules::acknowledge(tx, ctx, d, &r.request)))
            }
            Call::ReadMembership(r) => {
                encode(self.authed(&r, |tx, ctx, _| rules::read_membership(tx, ctx, &r.request)))
            }
            Call::PutInviteCopy(r) => encode(self.authed(&r, |tx, ctx, d| {
                rules::put_invite_copy(tx, ctx, d, &r.request)
            })),
            Call::GetInviteCopy(r) => encode(self.authed(&r, |tx, ctx, d| {
                rules::get_invite_copy(tx, ctx, d, &r.request)
            })),
            Call::WantCopy(r) => {
                encode(self.authed(&r, |tx, ctx, d| rules::want_copy(tx, ctx, d, &r.request)))
            }
            Call::ReadWanted(r) => {
                encode(self.authed(&r, |tx, ctx, d| rules::read_wanted(tx, ctx, d, &r.request)))
            }
            Call::PutWantedCopy(r) => encode(self.authed(&r, |tx, ctx, d| {
                rules::put_wanted_copy(tx, ctx, d, &r.request)
            })),
            Call::GetWantedCopy(r) => encode(self.authed(&r, |tx, ctx, d| {
                rules::get_wanted_copy(tx, ctx, d, &r.request)
            })),
            Call::WantFile(r) => {
                encode(self.authed(&r, |tx, ctx, d| rules::want_file(tx, ctx, d, &r.request)))
            }
            Call::CancelInvite(r) => encode(self.authed_limited(
                &r,
                LimitKey::InviteOp,
                self.context.config.invite_op_rate(),
                |tx, ctx, d| rules::cancel_invite(tx, ctx, d, &r.request),
            )),
        }
    }

    fn authed<R: MailboxRequest + ForHousehold, T>(
        &self,
        authed: &Authed<R>,
        rule: impl Fn(&mut dyn Tx, &Ctx, DeviceId) -> Res<T>,
    ) -> Res<T> {
        let device = self.authenticate(authed)?;
        self.run_tidied(|_| {}, |tx, ctx| rule(tx, ctx, device))
            .map(|(t, _)| t)
    }

    /// Like [`authed`](Self::authed), with an in-memory per-household/per-device cap on zero-storage-growth
    /// mutations. When over the cap, verifies the caller's signature with zero SQLite writes before returning
    /// `TooManyTries`.
    fn authed_limited<R: MailboxRequest + ForHousehold, T>(
        &self,
        authed: &Authed<R>,
        key: LimitKey,
        rate: (u32, i64),
        rule: impl Fn(&mut dyn Tx, &Ctx, DeviceId) -> Res<T>,
    ) -> Res<T> {
        let now = self.context.moment()?;
        if let Err(retry_after) = self.object.mem_limits.borrow().peek(&key, now, rate) {
            self.authenticate_dry_run(authed)?;
            return Err(MailboxError::TooManyTries { retry_after });
        }
        let device = self.authenticate(authed)?;
        self.object.mem_limits.borrow_mut().record(key, now, rate);
        self.run_tidied(|_| {}, |tx, ctx| rule(tx, ctx, device))
            .map(|(t, _)| t)
    }

    /// Starting a household not yet here: the rules' verdict first, over an empty storage in memory, so a
    /// start that doesn't check out reserves nothing and stores nothing; then a place in the registry, if there's
    /// room; then the household's tables, made in the same transaction as the start, which keeps them only if it
    /// succeeds. If that transaction fails after all, the place is given back.
    async fn start_fresh(&self, r: &StartRequest) -> Res<MemberList> {
        let now = self.context.moment()?;
        // With no cap, the rules check everything but the count: the signature and the start's shape.
        let uncapped = Config {
            max_households: u64::MAX,
            ..self.context.config.clone()
        };
        MemoryStorage::new().transact(&mut |tx| rules::start(tx, &Ctx::new(now, &uncapped), r))?;
        let registry = self.index("households")?;
        let max = self.context.config.max_households;
        let count = match index::ask(
            &registry,
            &Op::Reserve {
                household: self.household,
                max,
            },
        )
        .await?
        {
            Answer::Reserved { ok: true, before } => before,
            Answer::Reserved { ok: false, .. } => {
                // No room: the rules say so themselves, over an empty storage with no room at all.
                let full = Config {
                    max_households: 0,
                    ..self.context.config.clone()
                };
                return MemoryStorage::new()
                    .transact(&mut |tx| rules::start(tx, &Ctx::new(now, &full), r));
            }
            _ => return Err(failed("the registry answered something else")),
        };
        let result = self
            .run(
                |tx| tx.household_count = Some(count),
                |tx, ctx| {
                    store::make_tables(&self.object.sql).map_err(MailboxError::from)?;
                    rules::start(tx, ctx, r)
                },
            )
            .map(|(t, _)| t);
        if result.is_ok() {
            self.started_total.set(count.saturating_add(1));
        }
        if result.is_err() {
            // Best effort: a household that isn't here shouldn't be counted. If this fails, the count is one
            // too high until the registry is tidied; nothing is let in that shouldn't be.
            let _ = index::ask(
                &registry,
                &Op::Release {
                    household: self.household,
                },
            )
            .await;
        }
        result
    }

    /// A file's bytes go to R2 only once the rules would accept it, under a name never used before and
    /// recorded first as pending (so an object reset mid-upload leaves bytes the next sweep finds), and are
    /// recorded in the transaction that counts them against the household's limit and clears the pending
    /// record. If that transaction is refused after all, the object is deleted.
    async fn put_file(&self, authed: &Authed<PutFile>) -> Res<Done> {
        let device = self.authenticate(authed)?;
        let r = &authed.request;
        let rule = |tx: &mut dyn Tx, ctx: &Ctx| rules::put_file(tx, ctx, device, r);
        if store::file_row(&self.object.sql, &r.address)?.is_some() {
            // Stored already: the rules keep the first, and only ask whether the address is taken.
            return self
                .run_tidied(|tx| tx.putting = Some((r.address, r.file.clone())), rule)
                .map(|(t, _)| t);
        }
        let probe = |tx: &mut DoTx| tx.staged = Some((r.address, String::new()));
        self.verdict(probe, rule)?;
        let since = platform_now();
        let object = self.simple(|_, _| {
            let n = store::next_counter(&self.object.sql, "upload")?;
            let object = format!("{}/{}/{n}", self.household.to_text(), r.address.to_text());
            store::add_pending(&self.object.sql, &object, since)?;
            Ok(object)
        })?;
        self.object.sweep_later(since).await;
        self.bucket()?
            .put(&object, r.file.sealed.clone())
            .custom_metadata(
                [("key_number".to_owned(), r.file.key_number.to_string())]
                    .into_iter()
                    .collect::<std::collections::HashMap<_, _>>(),
            )
            .execute()
            .await
            .map_err(|_| failed("R2 didn't take the file"))?;
        #[cfg(feature = "test-hooks")]
        if self.context.abandon_upload() {
            return Err(failed("stopped after the upload, on purpose"));
        }
        let kept = self
            .run_tidied(|tx| tx.staged = Some((r.address, object.clone())), rule)
            .map(|(t, _)| t);
        if kept.is_err() && self.bucket()?.delete(&object).await.is_ok() {
            let _ = transact(&self.object.state, &mut || {
                Ok(store::clear_pending(&self.object.sql, &object)?)
            });
        }
        kept
    }

    async fn fetch_file(&self, address: &FileAddress, row: &store::FileRow) -> Res<SealedFile> {
        let object = self
            .bucket()?
            .get(&row.object)
            .execute()
            .await
            .map_err(|_| failed("R2 didn't answer"))?;
        let object = object.ok_or_else(|| {
            failed(format!(
                "a file's bytes are missing from R2 ({})",
                address.to_text()
            ))
        })?;
        let body = object
            .body()
            .ok_or_else(|| failed("a file in R2 has no body"))?;
        let sealed = body
            .bytes()
            .await
            .map_err(|_| failed("couldn't read a file from R2"))?;
        if sealed.len() as u64 != row.size || store::sha256(&sealed) != row.sha256 {
            return Err(failed("a file in R2 isn't the one recorded"));
        }
        Ok(SealedFile {
            key_number: row.key_number,
            sealed,
        })
    }

    async fn get_file(&self, authed: &Authed<GetFile>) -> Res<SealedFile> {
        let device = self.authenticate(authed)?;
        let r = &authed.request;
        let fetched = match store::file_row(&self.object.sql, &r.address)? {
            Some(row) => Some((r.address, self.fetch_file(&r.address, &row).await?)),
            None => None,
        };
        // Not tidied first: the bytes were read from R2 for the file as it was, and tidying might drop it.
        self.run(
            |tx| tx.fetched = fetched.clone(),
            |tx, ctx| rules::get_file(tx, ctx, device, r),
        )
        .map(|(t, _)| t)
    }

    /// The ticket is claimed in its index before the rules run, so two households can never both hold it; if
    /// the rules refuse, a claim this request made is let go. After the commit the old ticket is let go.
    async fn set_recovery(
        &self,
        authed: &Authed<homefellow_protocol::mailbox::SetRecoveryRequest>,
    ) -> Res<homefellow_protocol::mailbox::Done> {
        let now = self.context.moment()?;
        let rate = self.context.config.recovery_set_rate();
        if let Err(retry_after) =
            self.object
                .mem_limits
                .borrow()
                .peek(&LimitKey::SetRecovery, now, rate)
        {
            self.authenticate_dry_run(authed)?;
            return Err(MailboxError::TooManyTries { retry_after });
        }
        let device = self.authenticate(authed)?;
        self.object
            .mem_limits
            .borrow_mut()
            .record(LimitKey::SetRecovery, now, rate);
        let r = &authed.request;
        let ticket = r.body.ticket_hash;
        self.with_ticket(ticket, |tx: &mut dyn Tx, ctx: &Ctx| {
            rules::set_recovery(tx, ctx, device, r)
        })
        .await
    }

    /// Runs `rule`, which sets the recovery ticket `ticket` for this household, with the ticket claimed in its index
    /// first (and let go again if the rule refuses).
    async fn with_ticket<T>(
        &self,
        ticket: homefellow_protocol::keys::TicketHash,
        rule: impl Fn(&mut dyn Tx, &Ctx) -> Res<T>,
    ) -> Res<T> {
        // First the verdict, with the ticket's household as it stands, so a refused request claims nothing.
        let index = self.index(&format!("ticket:{}", store::ticket_text(&ticket)))?;
        let Answer::Owner { household: now, .. } = index::ask(&index, &Op::Owner).await? else {
            return Err(failed("the index answered something else"));
        };
        self.verdict(
            |tx| {
                tx.owners.insert(ticket, now);
            },
            &rule,
        )?;
        let Answer::Owner {
            household: owner,
            newly,
        } = index::ask(
            &index,
            &Op::Claim {
                household: self.household,
            },
        )
        .await?
        else {
            return Err(failed("the index answered something else"));
        };
        let result = self.run_tidied(
            |tx| {
                tx.owners.insert(ticket, owner);
            },
            &rule,
        );
        match result {
            Ok((done, changes)) => {
                for (t, h) in changes {
                    let stub = self.index(&format!("ticket:{}", store::ticket_text(&t)))?;
                    let op = match h {
                        Some(household) => Op::Claim { household },
                        None => Op::Unclaim {
                            household: self.household,
                        },
                    };
                    // Best effort: an old ticket left pointing here leads nowhere, since the rules check it
                    // against the household's own recovery before answering a lookup.
                    let _ = index::ask(&stub, &op).await;
                }
                Ok(done)
            }
            Err(e) => {
                if newly {
                    let _ = index::ask(
                        &index,
                        &Op::Unclaim {
                            household: self.household,
                        },
                    )
                    .await;
                }
                Err(e)
            }
        }
    }
}

fn respond(status: u16, body: Vec<u8>) -> Result<Response> {
    let mut res = Response::from_bytes(body)?.with_status(status);
    res.headers_mut().set("Content-Type", "application/json")?;
    Ok(res)
}

fn refuse<T: Serialize>(e: MailboxError) -> Result<Response> {
    let (status, body) = encode::<T>(Err(e));
    respond(status, body)
}

/// Answers a request for a household that isn't here from the rules over an empty storage in memory: whatever
/// it asks, nothing is stored.
fn over_nothing(call: Call, context: &Context) -> (u16, Vec<u8>) {
    let now = match context.moment() {
        Ok(m) => m,
        Err(e) => return encode::<()>(Err(e)),
    };
    let service = MailboxService::new(
        MemoryStorage::new(),
        Arc::new(ManualClock::new(now)),
        context.config.clone(),
    );
    match call {
        Call::Start(_) => encode::<()>(Err(failed("a start is handled elsewhere"))),
        Call::Join(r) => encode(service.join(&r)),
        Call::LookupRecovery(r) => encode(service.lookup_recovery(&r)),
        Call::UseRecovery(r) => encode(service.use_recovery(&r)),
        Call::LeaveInvite(r) => encode(service.leave_invite(&r)),
        Call::Remove(r) => encode(service.remove_device(&r)),
        Call::ReadMembers(r) => encode(service.read_members(&r)),
        Call::CollectKeys(r) => encode(service.collect_keys(&r)),
        Call::Send(r) => encode(service.send_bundle(&r)),
        Call::Collect(r) => encode(service.collect(&r)),
        Call::PutFile(r) => encode(service.put_file(&r)),
        Call::GetFile(r) => encode(service.get_file(&r)),
        Call::SetWake(r) => encode(service.set_wake(&r)),
        Call::SetRecovery(r) => encode(service.set_recovery(&r)),
        Call::Acknowledge(r) => encode(service.acknowledge(&r)),
        Call::ReadMembership(r) => encode(service.read_membership(&r)),
        Call::PutInviteCopy(r) => encode(service.put_invite_copy(&r)),
        Call::GetInviteCopy(r) => encode(service.get_invite_copy(&r)),
        Call::WantCopy(r) => encode(service.want_copy(&r)),
        Call::ReadWanted(r) => encode(service.read_wanted(&r)),
        Call::PutWantedCopy(r) => encode(service.put_wanted_copy(&r)),
        Call::GetWantedCopy(r) => encode(service.get_wanted_copy(&r)),
        Call::WantFile(r) => encode(service.want_file(&r)),
        Call::CancelInvite(r) => encode(service.cancel_invite(&r)),
    }
}

impl Household {
    /// Makes sure an alarm will sweep the pending upload begun at `since`.
    async fn sweep_later(&self, since: i64) {
        self.alarm_by(since.saturating_add(SWEEP_AFTER_MS)).await;
    }

    /// Makes sure an alarm goes off by `at` (ms, the platform's clock).
    async fn alarm_by(&self, at: i64) {
        let storage = self.state.storage();
        if let Ok(set) = storage.get_alarm().await {
            if set.is_none_or(|s| s > at) {
                let _ = storage.set_alarm(alarm_at(at)).await;
            }
        }
    }

    /// Sets an alarm for `at` (ms, the platform's clock) only when no alarm is currently scheduled.
    async fn alarm_if_unset(&self, at: i64) {
        let storage = self.state.storage();
        if let Ok(None) = storage.get_alarm().await {
            let _ = storage.set_alarm(alarm_at(at)).await;
        }
    }

    /// Brings the household's tables up to date, once per object instance.
    fn migrated(&self) -> Res<()> {
        if !self.migrated.get() {
            transact(&self.state, &mut || Ok(store::migrate(&self.sql)?))?;
            self.migrated.set(true);
        }
        Ok(())
    }

    /// What an alarm does: tidies the household a bounded step at a time, sweeps the bytes of dropped files and
    /// of uploads left pending, and sets itself again for when the next thing may go.
    async fn tidy_now(&self, context: Context) -> Res<()> {
        let household = match transact(&self.state, &mut || Ok(store::household_id(&self.sql)?))? {
            Some(h) => h,
            None => return Ok(()),
        };
        let handling = Handling {
            object: self,
            context,
            household,
            writes: Cell::new(0),
            mem_only_nonces: Cell::new(false),
            rings: RefCell::new(Vec::new()),
            pokes: RefCell::new(Vec::new()),
            removed: RefCell::new(Vec::new()),
            started_total: Cell::new(0),
            #[cfg(feature = "test-hooks")]
            sql_rows_written: Cell::new(0),
        };
        let mut next = None;
        for _ in 0..ALARM_STEPS {
            let (tidied, _) =
                handling.run(|_| {}, |tx, ctx| rules::tidy(tx, ctx, &household, true))?;
            next = tidied.next;
            if !tidied.more {
                break;
            }
            next = Some(handling.context.moment()?);
        }
        let more_pending = self.sweep(SWEEP_AFTER_MS).await?;
        if let Some(next) = next {
            let at = next
                .as_millis()
                .max(handling.context.now.saturating_add(ALARM_GAP_MS));
            let _ = self.state.storage().set_alarm(alarm_at(at)).await;
        }
        if more_pending {
            self.alarm_by(platform_now().saturating_add(ALARM_GAP_MS))
                .await;
        } else if let Some(oldest) = store::oldest_pending(&self.sql)? {
            self.sweep_later(oldest).await;
        }
        Ok(())
    }

    /// Rings wake addresses, off the request's path: each a `POST` with no body, in `waitUntil`, its answer and
    /// any failure ignored. Only addresses the relays this mailbox lists still allow. In the test build they're
    /// recorded instead, so no test reaches the network.
    fn ring(&self, context: &Context, addresses: Vec<String>) {
        let addresses: Vec<String> = addresses
            .into_iter()
            .filter(|a| rules::wake_relay_allowed(a, &context.config.wake_relays))
            .collect();
        if addresses.is_empty() {
            return;
        }
        #[cfg(feature = "test-hooks")]
        {
            let _ = transact(&self.state, &mut || {
                Ok(store::record_rings(&self.sql, &addresses)?)
            });
        }
        #[cfg(not(feature = "test-hooks"))]
        {
            let wake_service = self.env.service("WAKE").ok();
            let wake_origin = self
                .env
                .var("WAKE_SERVICE_ORIGIN")
                .ok()
                .map(|v| v.to_string());
            let rings = async move {
                for address in addresses {
                    let mut init = worker::RequestInit::new();
                    init.with_method(worker::Method::Post);
                    if let Ok(req) = Request::new_with_init(&address, &init) {
                        let via_service = wake_service
                            .as_ref()
                            .zip(wake_origin.as_deref())
                            .and_then(|(svc, origin)| {
                                matches_service_origin(&address, origin).then_some(svc)
                            });
                        if let Some(svc) = via_service {
                            let _ = svc.fetch_request(req).await;
                        } else {
                            let _ = worker::Fetch::Request(req).send().await;
                        }
                    }
                }
                Ok(wasm_bindgen::JsValue::UNDEFINED)
            };
            let promise = worker::wasm_bindgen_futures::future_to_promise(rings);
            let _ = self.state.as_raw().wait_until(&promise);
        }
    }

    /// Closes every live watch WebSocket tagged for `device` with `code` and `reason`.
    fn close_device(&self, device: &DeviceId, code: u16, reason: &str) {
        let tag = device_tag(device);
        for ws in self.state.get_websockets_with_tag(&tag) {
            let _ = ws.close(Some(code), Some(reason));
        }
    }

    /// Broadcasts a contentless `"poke"` text frame to every live watcher not excluded by `pokes`.
    /// Each socket receives at most one frame per committed request.
    fn poke_sockets(&self, pokes: &[Option<DeviceId>]) {
        if pokes.is_empty() {
            return;
        }
        for ws in self.state.get_websockets() {
            let tags = self.state.get_tags(&ws);
            let should_poke = pokes.iter().any(|except| match except {
                Some(sender) => {
                    let sender_tag = device_tag(sender);
                    !tags.iter().any(|t| t == &sender_tag)
                }
                None => true,
            });
            if should_poke {
                let _ = ws.send_with_str("poke");
            }
        }
    }

    /// Authenticates and upgrades a `GET /v1/watch` WebSocket connection.
    async fn handle_watch(
        &self,
        req: &Request,
        context: Context,
        household: HouseholdId,
    ) -> Result<Response> {
        if req.method() != Method::Get {
            return refuse::<()>(homefellow_mailbox::wire::bad(
                "watch is a GET WebSocket upgrade",
            ));
        }
        let is_ws = req
            .headers()
            .get("Upgrade")
            .ok()
            .flatten()
            .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
        if !is_ws {
            return refuse::<()>(homefellow_mailbox::wire::bad(
                "watch requires Upgrade: websocket",
            ));
        }
        let header = |name: &str| {
            req.headers()
                .get(name)
                .ok()
                .flatten()
                .ok_or_else(|| homefellow_mailbox::wire::bad(format!("missing header {name}")))
        };
        let watch = match (|| {
            WatchAuth::from_headers(
                &header(HEADER_HOUSEHOLD)?,
                &header(HEADER_DEVICE)?,
                &header(HEADER_AT)?,
                &header(HEADER_NONCE)?,
                &header(HEADER_SIGNATURE)?,
            )
            .map_err(|e| homefellow_mailbox::wire::bad(format!("headers: {e}")))
        })() {
            Ok(w) => w,
            Err(e) => return refuse::<()>(e),
        };
        if watch.household != household {
            return refuse::<()>(failed("routed to the wrong household"));
        }
        let exists = match store::has_household(&self.sql) {
            Ok(e) => e,
            Err(e) => return refuse::<()>(e.into()),
        };
        if !exists {
            return refuse::<()>(MailboxError::UnknownHousehold);
        }
        if let Err(e) = self.migrated() {
            return refuse::<()>(e);
        }
        #[cfg(feature = "test-hooks")]
        if context.reset_mem() {
            self.mem_nonces.borrow_mut().clear();
            self.mem_limits.borrow_mut().clear();
            self.stats_day.set(None);
            *self.cohort_month.borrow_mut() = None;
        }
        // `/v1/watch` MUST persist its nonce in SQLite (`mem_only_nonces = false`) so a captured upgrade
        // cannot be replayed across eviction to evict the device's live socket.
        let now_ms = context.now;
        let handling = Handling {
            object: self,
            context,
            household,
            writes: Cell::new(0),
            mem_only_nonces: Cell::new(false),
            rings: RefCell::new(Vec::new()),
            pokes: RefCell::new(Vec::new()),
            removed: RefCell::new(Vec::new()),
            started_total: Cell::new(0),
            #[cfg(feature = "test-hooks")]
            sql_rows_written: Cell::new(0),
        };
        let now = match handling.context.moment() {
            Ok(m) => m,
            Err(e) => return refuse::<()>(e),
        };
        let watch_key = LimitKey::Watch(watch.auth.device);
        let watch_rate = handling.context.config.watch_upgrade_rate();
        if let Err(retry_after) = self.mem_limits.borrow().peek(&watch_key, now, watch_rate) {
            let prev = handling.mem_only_nonces.replace(true);
            let ctx = Ctx::new(now, &handling.context.config);
            let check = dry_run(&self.state, &mut || {
                let mut tx = handling.tx();
                rules::authenticate_watch(&mut tx, &ctx, &watch)
            });
            handling.mem_only_nonces.set(prev);
            let err = match check {
                Ok(_) => MailboxError::TooManyTries { retry_after },
                Err(e) => e,
            };
            #[allow(unused_mut)]
            let mut res = refuse::<()>(err)?;
            #[cfg(feature = "test-hooks")]
            res.headers_mut().set(
                "homefellow-test-rows-written",
                &handling.sql_rows_written.get().to_string(),
            )?;
            return Ok(res);
        }
        let device = match handling.simple(|tx, ctx| rules::authenticate_watch(tx, ctx, &watch)) {
            Ok(d) => d,
            Err(e) => {
                let (status, body) = encode::<()>(Err(e));
                metrics::emit_refusal(
                    &self.env,
                    now_ms,
                    &metrics::refusal_code(status, &body),
                    WATCH_PATH,
                );
                return respond(status, body);
            }
        };
        let app_version =
            metrics::sanitize_app_version(req.headers().get(HEADER_APP).ok().flatten().as_deref());
        self.mem_limits
            .borrow_mut()
            .record(watch_key, now, watch_rate);
        self.record_metrics(
            now_ms,
            &household,
            Some(("watch_connect", 0, 0)),
            &app_version,
        );
        // Replace any older live watch socket for this same device so a second instance doesn't thrash.
        self.close_device(&device, 4004, "replaced");
        let pair = WebSocketPair::new()?;
        let tag = device_tag(&device);
        self.state.accept_websocket_with_tags(&pair.server, &[&tag]);
        Response::from_websocket(pair.client)
    }

    /// Records anonymous aggregate metrics to Workers Analytics Engine (`METRICS` binding) when bound.
    /// Zero IDs, zero IPs, zero content; writes at most 1 SQLite `meta` row per active household per UTC day.
    fn record_metrics(
        &self,
        now_ms: i64,
        household: &HouseholdId,
        event: Option<(&'static str, u64, u64)>,
        app_version: &str,
    ) {
        let Some(ds) = metrics::dataset(&self.env) else {
            return;
        };
        let cal = metrics::utc_calendar(now_ms);
        if let Some((kind, bytes, total_households)) = event {
            metrics::emit_event(&ds, &cal, kind, app_version, bytes, total_households);
        }
        if self
            .stats_day
            .get()
            .is_some_and(|raw| metrics::unpack_stats_state(raw).0 >= cal.ymd)
        {
            return;
        }
        let prev_raw = match self.stats_day.get() {
            Some(p) => Some(p),
            None => match store::read_meta(&self.sql, metrics::META_STATS_DAY) {
                Ok(p) => p,
                Err(_) => return,
            },
        };
        let Some((prev_ymd, days_in_month, next_packed)) =
            metrics::advance_stats_state(prev_raw, cal.ymd)
        else {
            self.stats_day.set(prev_raw);
            return;
        };
        let cohort_month = {
            let cached = self.cohort_month.borrow().clone();
            match cached {
                Some(m) => m,
                None => {
                    let month = store::started_at_ms(&self.sql)
                        .ok()
                        .flatten()
                        .map(|ms| metrics::utc_calendar(ms).month)
                        .unwrap_or_else(|| cal.month.clone());
                    *self.cohort_month.borrow_mut() = Some(month.clone());
                    month
                }
            }
        };
        let Ok(Some(snap)) = store::household_snapshot(&self.sql, household, cohort_month) else {
            return;
        };
        if store::write_meta(&self.sql, metrics::META_STATS_DAY, next_packed).is_ok() {
            self.stats_day.set(Some(next_packed));
            metrics::emit_pulses(&ds, prev_ymd, days_in_month, &cal, &snap);
        }
    }

    /// Deletes up to one batch (`SWEEP_BATCH`) of uploads pending for at least `age` ms and forgets them;
    /// returns `true` if a full batch was processed (re-arming the alarm in `ALARM_GAP_MS` so remaining
    /// pending uploads drain safely across alarms without risking a single-invocation timeout).
    async fn sweep(&self, age: i64) -> Res<bool> {
        let bucket = self
            .env
            .bucket("FILES")
            .map_err(|_| failed("no files bucket"))?;
        if !store::has_household(&self.sql)? {
            return Ok(false);
        }
        let cutoff = platform_now().saturating_sub(age);
        let objects = store::pending_before(&self.sql, cutoff, SWEEP_BATCH)?;
        let more_pending = objects.len() >= SWEEP_BATCH as usize;
        for object in &objects {
            bucket
                .delete(object)
                .await
                .map_err(|_| failed("R2 didn't delete a file"))?;
            transact(&self.state, &mut || {
                Ok(store::clear_pending(&self.sql, object)?)
            })?;
        }
        if more_pending {
            self.alarm_by(platform_now().saturating_add(ALARM_GAP_MS))
                .await;
        } else if let Some(oldest) = store::oldest_pending(&self.sql)? {
            self.sweep_later(oldest).await;
        }
        Ok(more_pending)
    }
}

#[cfg(any(not(feature = "test-hooks"), test))]
fn matches_service_origin(address: &str, origin: &str) -> bool {
    let origin = origin.trim().trim_end_matches('/');
    !origin.is_empty()
        && address
            .strip_prefix(origin)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn device_tag(device: &DeviceId) -> String {
    format!("dev:{}", device.to_text())
}

impl DurableObject for Household {
    fn new(state: State, env: Env) -> Self {
        if let Ok(pair) = WebSocketRequestResponsePair::new("ping", "pong") {
            state.set_websocket_auto_response(&pair);
        }
        let sql = state.storage().sql();
        Household {
            state,
            env,
            sql,
            one_at_a_time: Mutex::new(()),
            migrated: Cell::new(false),
            mem_nonces: RefCell::new(HashMap::new()),
            mem_limits: RefCell::new(MemLimits::default()),
            stats_day: Cell::new(None),
            cohort_month: RefCell::new(None),
        }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let _turn = self.one_at_a_time.lock().await;
        let context = match Context::for_object(&req, &self.env) {
            Ok(c) => c,
            Err(e) => return refuse::<()>(e),
        };
        let header = |name: &str| req.headers().get(name).ok().flatten();
        let Some(household) = header(HOUSEHOLD_HEADER).and_then(|h| HouseholdId::parse(&h).ok())
        else {
            return refuse::<()>(failed("no household named"));
        };
        let path = req.path();
        if path == WATCH_PATH {
            return self.handle_watch(&req, context, household).await;
        }
        let owner = header(OWNER_HEADER).and_then(|h| HouseholdId::parse(&h).ok());
        let Some(path) = known_path(&path) else {
            return refuse::<()>(homefellow_mailbox::wire::unknown(&path));
        };
        // Cheap pre-body membership gate on large file uploads: reject nonexistent households and
        // non-members before reserving up to 13+ MB or buffering the request body in this DO isolate.
        if path == PutFile::PATH {
            let Some(raw_device) = header(HEADER_DEVICE) else {
                return refuse::<()>(homefellow_mailbox::wire::bad(format!(
                    "missing header {HEADER_DEVICE}"
                )));
            };
            let Ok(device) = DeviceId::parse(&raw_device) else {
                return refuse::<()>(homefellow_mailbox::wire::bad(format!(
                    "headers: unreadable {HEADER_DEVICE}"
                )));
            };
            match store::is_current_member(&self.sql, &household, &device) {
                Ok(None) => return refuse::<()>(MailboxError::UnknownHousehold),
                Ok(Some(false)) => return refuse::<()>(MailboxError::NotAMember),
                Ok(Some(true)) => {}
                Err(e) => return refuse::<()>(e.into()),
            }
        }
        // Room for the body in this isolate's memory before it's read; the front Worker has already refused a
        // body over its path's limit, by its length.
        let limit = body_limit(path, &context.config);
        let length = header("Content-Length")
            .and_then(|l| l.parse::<u64>().ok())
            .unwrap_or(limit)
            .min(limit);
        let _room = match budget::hold(budget::cost(budget::OBJECT_FACTOR, length)).await {
            Ok(h) => h,
            Err(e) => return refuse::<()>(e),
        };
        let body = match req.bytes().await {
            Ok(b) if b.len() as u64 <= limit => b,
            Ok(_) => return refuse::<()>(MailboxError::TooLarge { limit }),
            Err(_) => return refuse::<()>(failed("the request's body broke off")),
        };
        // Read again with the same code as the front Worker, from the same bytes; it routed by what it read.
        let req_bytes = body.len() as u64;
        let app_version =
            metrics::sanitize_app_version(req.headers().get(HEADER_APP).ok().flatten().as_deref());
        let call = Call::parse(path, &|name| req.headers().get(name).ok().flatten(), &body);
        drop(body);
        let call = match call {
            Ok(call) => call,
            Err(e) => return refuse::<()>(e),
        };
        if call.household().is_some_and(|h| h != household)
            && !matches!(call, Call::LookupRecovery(_))
        {
            return refuse::<()>(failed("routed to the wrong household"));
        }
        let exists = match store::has_household(&self.sql) {
            Ok(e) => e,
            Err(e) => return refuse::<()>(e.into()),
        };
        if exists {
            if let Err(e) = self.migrated() {
                return refuse::<()>(e);
            }
        }
        #[cfg(feature = "test-hooks")]
        if context.reset_mem() {
            self.mem_nonces.borrow_mut().clear();
            self.mem_limits.borrow_mut().clear();
            self.stats_day.set(None);
            *self.cohort_month.borrow_mut() = None;
        }
        #[cfg(feature = "test-hooks")]
        if exists && context.alarm_now() {
            if let Err(e) = self.tidy_now(context.clone()).await {
                return refuse::<()>(e);
            }
        }
        if let (true, Some(age)) = (exists, context.sweep_now()) {
            if let Err(e) = self.sweep(age).await {
                return refuse::<()>(e);
            }
        }
        let mem_only_nonces = is_mem_nonce_call(&call);
        let metric_event: Option<(&'static str, u64)> = match &call {
            Call::Start(_) => Some(("start", 0)),
            Call::LeaveInvite(_) => Some(("invite_left", 0)),
            Call::CancelInvite(_) => Some(("invite_cancelled", 0)),
            Call::Join(_) => Some(("join", 0)),
            Call::Remove(_) => Some(("remove", 0)),
            Call::UseRecovery(_) => Some(("recovery_used", 0)),
            Call::WantCopy(_) => Some(("copy_requested", 0)),
            Call::Send(_) => Some(("send", req_bytes)),
            Call::PutFile(r) => Some(("file_put", r.request.file.sealed.len() as u64)),
            Call::GetFile(_) => Some(("file_get", 0)),
            _ => None,
        };
        let now_ms = context.now;
        let handling = Handling {
            object: self,
            context,
            household,
            writes: Cell::new(0),
            mem_only_nonces: Cell::new(mem_only_nonces),
            rings: RefCell::new(Vec::new()),
            pokes: RefCell::new(Vec::new()),
            removed: RefCell::new(Vec::new()),
            started_total: Cell::new(0),
            #[cfg(feature = "test-hooks")]
            sql_rows_written: Cell::new(0),
        };
        let (status, body) = match (exists, call) {
            (true, call) => handling.answer(call, owner).await,
            (false, Call::Start(r)) => encode(handling.start_fresh(&r).await),
            (false, call) => over_nothing(call, &handling.context),
        };
        for removed in handling.removed.take() {
            self.close_device(&removed, 4003, "removed");
        }
        let pokes = handling.pokes.take();
        self.poke_sockets(&pokes);
        let rings = handling.rings.take();
        self.ring(&handling.context, rings);
        // A household that holds anything is tidied by an alarm too, so what's due goes even if nobody asks.
        // Pure reads only arm a 24h safety-net alarm if none is already set, avoiding an alarm write on every poll.
        if status == 200 && (exists || handling.writes.get() > 0) {
            let ev = metric_event.map(|(kind, bytes)| {
                let bytes = if kind == "file_get" {
                    body.len() as u64
                } else {
                    bytes
                };
                (kind, bytes, handling.started_total.get())
            });
            self.record_metrics(now_ms, &household, ev, &app_version);
            if handling.writes.get() > 0 {
                self.alarm_by(platform_now().saturating_add(TIDY_ALARM_MS))
                    .await;
            } else {
                self.alarm_if_unset(platform_now().saturating_add(IDLE_ALARM_MS))
                    .await;
            }
        } else if status >= 400 {
            let code = metrics::refusal_code(status, &body);
            metrics::emit_refusal(&self.env, now_ms, &code, path);
        }
        #[allow(unused_mut)]
        let mut res = respond(status, body)?;
        #[cfg(feature = "test-hooks")]
        res.headers_mut().set(
            "homefellow-test-rows-written",
            &handling.sql_rows_written.get().to_string(),
        )?;
        Ok(res)
    }

    /// Tidies the household (formats section 14) and sweeps the bytes of dropped files, and of uploads left
    /// pending for an hour: an object reset between putting a file's bytes in
    /// R2 and recording them leaves them there, counted against nothing and served to no one.
    async fn alarm(&self) -> Result<Response> {
        let _turn = self.one_at_a_time.lock().await;
        let run = async {
            if !store::has_household(&self.sql)? {
                return Ok(());
            }
            self.migrated()?;
            self.tidy_now(Context::for_alarm(&self.env)?).await
        };
        run.await
            .map_err(|e: MailboxError| worker::Error::RustError(format!("{e:?}")))?;
        Response::empty()
    }

    async fn websocket_message(
        &self,
        ws: WebSocket,
        _message: WebSocketIncomingMessage,
    ) -> Result<()> {
        // Keepalive `"ping"` is auto-answered `"pong"` by the runtime without invoking this handler.
        // Any other client frame is unexpected: close cleanly with policy violation (1008).
        let _ = ws.close(Some(1008), Some("unexpected message"));
        Ok(())
    }

    async fn websocket_close(
        &self,
        ws: WebSocket,
        _code: usize,
        _reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        let _ = ws.close(Some(1000), Some(""));
        Ok(())
    }

    async fn websocket_error(&self, ws: WebSocket, _error: worker::Error) -> Result<()> {
        let _ = ws.close(Some(1011), Some(""));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_origin_matches_only_exact_origin_with_path() {
        assert!(matches_service_origin(
            "https://wake.homefellow.org/w/abc123",
            "https://wake.homefellow.org"
        ));
        assert!(matches_service_origin(
            "https://wake.homefellow.org/w/abc123",
            "https://wake.homefellow.org/"
        ));
        assert!(!matches_service_origin(
            "https://wake.homefellow.org.evil.example/w/abc123",
            "https://wake.homefellow.org"
        ));
        assert!(!matches_service_origin(
            "https://wake.homefellow.org",
            "https://wake.homefellow.org"
        ));
        assert!(!matches_service_origin(
            "https://wake.homefellow.org/w/abc123",
            ""
        ));
    }

    #[test]
    fn mem_limits_tracks_windows_and_resets_after_expiry() {
        let mut limits = MemLimits::default();
        let t0 = Moment::from_millis(1_700_000_000_000).unwrap();
        let rate = (2, 60_000);
        assert!(limits.peek(&LimitKey::SetRecovery, t0, rate).is_ok());
        limits.record(LimitKey::SetRecovery, t0, rate);
        assert!(limits.peek(&LimitKey::SetRecovery, t0, rate).is_ok());
        limits.record(LimitKey::SetRecovery, t0, rate);
        let retry = limits
            .peek(&LimitKey::SetRecovery, t0, rate)
            .expect_err("third try in window must be refused");
        assert_eq!(retry.as_millis(), t0.as_millis() + 60_000);
        // After window passes, allowed again.
        let t1 = Moment::from_millis(t0.as_millis() + 60_000).unwrap();
        assert!(limits.peek(&LimitKey::SetRecovery, t1, rate).is_ok());
    }
}
