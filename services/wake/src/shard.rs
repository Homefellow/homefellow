//! One shard of the registrations: a Durable Object with its own SQLite database, found by name
//! (`shard:<two hex>`). A push address and every wake id made for it live in the same shard ([`crate::ids`]), so
//! each operation is one transaction here.
//!
//! | Column | Holds |
//! |---|---|
//! | `wake` | The SHA-256 of the wake id, never the id |
//! | `push_key` | The SHA-256 of the platform and token: one registration per push address |
//! | `platform`, `environment`, `topic`, `token` | Where to push |
//! | `made`, `renewed`, `rung` | The day it was made, last renewed by its device, last pushed to (ms at 00:00 UTC) |
//! | `due`, `tries` | When a ring held back, or a push Apple refused for a while, will be pushed; how often it was refused |
//!
//! The days are only to the day: enough to remove what's idle, and no timeline of a household's activity.
//!
//! **A ring does the same work whatever its id,** before its answer: one read of the registration, and the
//! rate limit in memory. Everything that differs (the push, holding a ring for later, noting the day) is done
//! after the answer has gone, so a mailbox can't tell a live address from a dead one by how long it waits.
//!
//! Each ring's rate limit ([`crate::bucket`]) is kept in the object's memory, not its database: a ring then
//! writes nothing, and rows written are what a ring would cost most. An object leaves memory only after more
//! than a minute with no request at all, by which time any address's burst (3 at one per 20 s) has refilled
//! anyway; a deploy or a move resets it early, which lets one more burst through, no more.
//!
//! The alarm sends the pushes that are due, and removes registrations idle for longer than the configuration
//! says. Nothing on a ring's path logs; the alarm logs one summary a day of what the shard did, with no address.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use homefellow_wake_client::{ApnsEnvironment, PushAddress};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;
use worker::{
    console_log, durable_object, DurableObject, Env, Method, Request, RequestInit, Response,
    Result, SqlStorage, State, Stub,
};

use crate::apns::{self, Outcome};
use crate::bucket;
use crate::config::{Config, DAY_MS};
use crate::ids::{push_key, WakeId};
use crate::metrics;
use crate::push;
use crate::store::{self, exec, int, rows, text, transact, StoreError};
use crate::tally;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS registration (
    wake TEXT PRIMARY KEY,
    push_key TEXT NOT NULL UNIQUE,
    platform TEXT NOT NULL,
    environment TEXT,
    topic TEXT,
    token TEXT NOT NULL,
    made INTEGER NOT NULL,
    renewed INTEGER NOT NULL,
    rung INTEGER,
    due INTEGER,
    tries INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS registration_due ON registration (due) WHERE due IS NOT NULL;
CREATE TABLE IF NOT EXISTS setting (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL);
";

/// The idle sweep runs at least this often while the shard holds anything.
const SWEEP_EVERY_MS: i64 = DAY_MS;
/// The most pushes one alarm sends; any more wait for the next, a moment later.
const PUSHES_PER_ALARM: i64 = 200;
/// The most rate limits held in memory before they're all let go: far above any shard's cap.
const MAX_RATES: usize = 100_000;

/// `ms` to the day.
fn day(ms: i64) -> i64 {
    ms.saturating_sub(ms.rem_euclid(DAY_MS))
}

/// What a shard is told with every operation, and keeps for its alarm: the limits, which shard it is, and the
/// namespace in front of the tally's name (always empty when deployed).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Setting {
    pub config: Config,
    pub shard: u8,
    pub ns: String,
}

/// What a shard is asked.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Register `push`, renewing `current` if it is still this push address's; otherwise, unless the relay is
    /// `full`, under the new id `fresh`.
    Register {
        push: PushAddress,
        current: Option<String>,
        fresh: String,
        full: bool,
        setting: Setting,
        at: Option<i64>,
    },
    /// A mailbox rang `id`.
    Ring {
        id: String,
        setting: Setting,
        at: Option<i64>,
    },
    /// The device removes `id`, registered for `push`.
    Unregister {
        id: String,
        push: PushAddress,
        setting: Setting,
    },
    /// Run the alarm's work now, as if at `at`. Only the test build's front sends it.
    Sweep { setting: Setting, at: i64 },
}

/// What a shard answers.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    /// Registered, under `id`; `renewed` if it is the id the device already had.
    Registered { id: String, renewed: bool },
    /// No room: the relay or this shard is full. The two aren't told apart.
    Full,
    /// To every ring, whatever became of it. In the test build, the work done before answering.
    Rung { work: Vec<String> },
    /// Done.
    Done,
}

/// One registration as stored.
#[derive(Debug, Clone, Deserialize)]
struct Row {
    wake: String,
    push_key: String,
    platform: String,
    environment: Option<String>,
    topic: Option<String>,
    token: String,
    rung: Option<i64>,
    due: Option<i64>,
    tries: i64,
}

/// The columns a push address is stored in: platform, environment, topic, token.
pub fn columns(push: &PushAddress) -> (&'static str, Option<&'static str>, Option<&str>, &str) {
    match push {
        PushAddress::Apns {
            token,
            environment,
            topic,
        } => ("apns", Some(environment.as_str()), Some(topic), token),
        PushAddress::Fcm { token } => ("fcm", None, None, token),
    }
}

/// The push address stored in these columns, if they read as one.
pub fn from_columns(
    platform: &str,
    environment: Option<&str>,
    topic: Option<&str>,
    token: &str,
) -> Option<PushAddress> {
    let push = match (platform, environment, topic) {
        ("apns", Some(e), Some(topic)) => {
            let environment = match e {
                "production" => ApnsEnvironment::Production,
                "sandbox" => ApnsEnvironment::Sandbox,
                _ => return None,
            };
            PushAddress::Apns {
                token: token.to_owned(),
                environment,
                topic: topic.to_owned(),
            }
        }
        ("fcm", None, None) => PushAddress::Fcm {
            token: token.to_owned(),
        },
        _ => return None,
    };
    push.check().ok().map(|_| push)
}

impl Row {
    fn push(&self) -> Option<PushAddress> {
        from_columns(
            &self.platform,
            self.environment.as_deref(),
            self.topic.as_deref(),
            &self.token,
        )
    }

    fn tries(&self) -> u32 {
        u32::try_from(self.tries).unwrap_or(u32::MAX)
    }
}

#[derive(Deserialize)]
struct Count {
    n: i64,
}

#[derive(Deserialize)]
struct Json {
    json: String,
}

#[derive(Deserialize)]
struct Due {
    due: Option<i64>,
}

/// What the shard did since its last summary. In memory only: a summary after the object left memory counts
/// only since then.
#[derive(Debug, Default)]
struct Counts {
    delivered: Cell<u64>,
    held: Cell<u64>,
    retried: Cell<u64>,
    removed: Cell<u64>,
    dropped: Cell<u64>,
    last_summary: Cell<i64>,
}

/// What the shard's work, now and after its answers, needs: shared, so deferred work can hold it.
struct Core {
    storage: JsValue,
    sql: SqlStorage,
    env: Env,
    ready: Cell<bool>,
    /// Each registration's ring rate limit, by its stored id.
    rates: RefCell<HashMap<String, i64>>,
    counts: Counts,
}

/// Work to do after the answer has gone.
enum Later {
    Nothing,
    /// Push to this registration now.
    Push(Row),
    /// Hold a ring for this registration until `at`.
    Hold(String, i64),
}

/// One shard.
#[durable_object]
pub struct Shard {
    state: State,
    core: Rc<Core>,
}

fn now_or(at: Option<i64>) -> i64 {
    #[cfg(feature = "test-hooks")]
    if let Some(at) = at {
        return at;
    }
    let _ = at;
    store::now()
}

impl Core {
    fn schema(&self) -> std::result::Result<(), StoreError> {
        if !self.ready.get() {
            store::schema(&self.sql, SCHEMA)?;
            self.ready.set(true);
        }
        Ok(())
    }

    fn keep(&self, setting: &Setting) -> std::result::Result<(), StoreError> {
        let json = serde_json::to_string(setting).map_err(|_| StoreError)?;
        exec(
            &self.sql,
            "INSERT OR REPLACE INTO setting (id, json) VALUES (1, ?)",
            vec![text(&json)],
        )
    }

    fn kept(&self) -> Option<Setting> {
        let found: Vec<Json> =
            rows(&self.sql, "SELECT json FROM setting WHERE id = 1", vec![]).ok()?;
        found
            .first()
            .and_then(|j| serde_json::from_str::<Setting>(&j.json).ok())
            .filter(|s| s.config.clone().checked().is_ok())
    }

    fn count(&self) -> std::result::Result<u64, StoreError> {
        let held: Vec<Count> = rows(&self.sql, "SELECT COUNT(*) AS n FROM registration", vec![])?;
        Ok(held.first().map_or(0, |c| u64::try_from(c.n).unwrap_or(0)))
    }

    /// Takes one ring from the registration `stored`'s rate limit, or says when one will be allowed.
    fn take(&self, stored: &str, now: i64, config: &Config) -> std::result::Result<(), i64> {
        let mut rates = self.rates.borrow_mut();
        let tat = rates.get(stored).copied().unwrap_or(0);
        let tat = bucket::take(tat, now, config.ring_interval_ms, config.ring_burst)?;
        if rates.len() >= MAX_RATES && !rates.contains_key(stored) {
            rates.clear();
        }
        rates.insert(stored.to_owned(), tat);
        Ok(())
    }

    fn register(&self, op: &Op) -> std::result::Result<Answer, StoreError> {
        let Op::Register {
            push,
            current,
            fresh,
            full,
            setting,
            at,
        } = op
        else {
            return Err(StoreError);
        };
        let (sql, now) = (&self.sql, now_or(*at));
        self.keep(setting)?;
        let key = hex::encode(push_key(push));
        let (platform, environment, topic, token) = columns(push);
        let nullable = |v: Option<&str>| v.map_or(worker::SqlStorageValue::Null, text);
        let existing = rows::<Row>(
            sql,
            "SELECT * FROM registration WHERE push_key = ?",
            vec![text(&key)],
        )?
        .into_iter()
        .next();
        if let (Some(row), Some(current)) = (&existing, current.as_deref().and_then(WakeId::parse))
        {
            if row.wake == current.stored() {
                exec(
                    sql,
                    "UPDATE registration SET renewed = ?, environment = ?, topic = ? WHERE wake = ?",
                    vec![int(day(now)), nullable(environment), nullable(topic), text(&row.wake)],
                )?;
                return Ok(Answer::Registered {
                    id: current.as_str().to_owned(),
                    renewed: true,
                });
            }
        }
        // Full: only a renewal gets through, so the answer doesn't say whether this token is registered.
        if *full {
            return Ok(Answer::Full);
        }
        // The same for this shard's cap, counting the token's own registration if it has one: otherwise a
        // registered token could rotate where a new one couldn't, and the answer would say which it was.
        let held = self.count()?;
        if held >= setting.config.shard_cap {
            console_log!("alert: a shard is full (shard_cap)");
            return Ok(Answer::Full);
        }
        let others = held.saturating_sub(u64::from(existing.is_some()));
        let fresh = WakeId::parse(fresh).ok_or(StoreError)?;
        if let Some(row) = &existing {
            self.rates.borrow_mut().remove(&row.wake);
        }
        exec(
            sql,
            "DELETE FROM registration WHERE push_key = ?",
            vec![text(&key)],
        )?;
        exec(
            sql,
            "INSERT INTO registration (wake, push_key, platform, environment, topic, token, made, renewed, rung, due, tries)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULL, NULL, 0)",
            vec![text(&fresh.stored()), text(&key), text(platform), nullable(environment), nullable(topic), text(token), int(day(now)), int(day(now))],
        )?;
        if setting
            .config
            .crossed(others, others.saturating_add(1), setting.config.shard_cap)
        {
            console_log!(
                "alert: a shard is near full ({}% of shard_cap)",
                setting.config.alert_percent
            );
        }
        Ok(Answer::Registered {
            id: fresh.as_str().to_owned(),
            renewed: false,
        })
    }

    /// A ring's work before its answer: the same for every id. Returns what to do after.
    fn ring(
        &self,
        id: &str,
        setting: &Setting,
        now: i64,
    ) -> std::result::Result<Later, StoreError> {
        let stored = WakeId::parse(id).map(|id| id.stored()).unwrap_or_default();
        let Some(row) = rows::<Row>(
            &self.sql,
            "SELECT * FROM registration WHERE wake = ?",
            vec![text(&stored)],
        )?
        .into_iter()
        .next() else {
            return Ok(Later::Nothing);
        };
        Ok(match self.take(&row.wake, now, &setting.config) {
            Ok(()) => Later::Push(row),
            Err(at) if row.due.is_none() => Later::Hold(row.wake, at),
            Err(_) => Later::Nothing,
        })
    }

    /// Holds a push for `stored` until `at`: for a ring, or earlier if one is held already; for a retry
    /// (`tries`), at `at`, noting the tries so far.
    async fn hold(&self, stored: &str, at: i64, tries: Option<u32>) {
        let r = transact(&self.storage, &mut || match tries {
            // A retry replaces whatever was due: the push that was due has just been tried.
            Some(t) => exec(
                &self.sql,
                "UPDATE registration SET due = ?, tries = ? WHERE wake = ?",
                vec![int(at), int(i64::from(t)), text(stored)],
            ),
            None => exec(
                &self.sql,
                "UPDATE registration SET due = MIN(COALESCE(due, ?), ?) WHERE wake = ?",
                vec![int(at), int(at), text(stored)],
            ),
        });
        if r.is_ok() {
            let _ = store::alarm_by(&self.storage, at).await;
        }
    }

    /// Removes the registration `stored` (for push key `key`), and tells the tally.
    async fn remove(&self, stored: &str, key: &str, setting: &Setting) {
        self.rates.borrow_mut().remove(stored);
        let n = transact(&self.storage, &mut || {
            exec(
                &self.sql,
                "DELETE FROM registration WHERE wake = ? AND push_key = ?",
                vec![text(stored), text(key)],
            )?;
            self.count()
        });
        if let Ok(n) = n {
            self.report(setting, n).await;
        }
    }

    /// Tells the tally this shard holds `n`, and alerts if the relay just came near full.
    async fn report(&self, setting: &Setting, n: u64) {
        let Ok(stub) = tally::stub(&self.env, &setting.ns) else {
            return;
        };
        if let Ok(t) = tally::ask(
            &stub,
            &tally::Op::Report {
                shard: setting.shard,
                n,
            },
        )
        .await
        {
            if setting
                .config
                .crossed(t.before, t.after, setting.config.max_registrations)
            {
                console_log!(
                    "alert: registrations are near full ({}% of max_registrations)",
                    setting.config.alert_percent
                );
            }
        }
    }

    /// Pushes to `row` now, unless sending is paused, and deals with Apple's answer: removed if dead, held and
    /// tried again later if refused for a while, the day noted if delivered.
    async fn push(&self, row: Row, setting: &Setting, now: i64) {
        let config = &setting.config;
        if let Some(until) = apns::breaker(&setting.ns, |b| b.paused(now)) {
            self.counts
                .held
                .set(self.counts.held.get().saturating_add(1));
            metrics::emit_ring(&self.env, now, &row.platform, "held");
            self.hold(&row.wake, until, None).await;
            return;
        }
        let Some(address) = row.push() else { return };
        let outcome = push::deliver(&self.env, config, &address).await;
        // Time spent waiting for Apple must not consume the pause or retry delay.
        let answered_at = store::now().max(now);
        if apns::breaker(&setting.ns, |b| b.note(&outcome, answered_at, config)) {
            // At most once per pause per copy, and never with an address in it.
            console_log!(
                "alert: sending paused for {} s: apple answered {}",
                config.pause_ms / 1000,
                describe(&outcome)
            );
        }
        match &outcome {
            Outcome::Delivered => {
                self.counts
                    .delivered
                    .set(self.counts.delivered.get().saturating_add(1));
                metrics::emit_ring(&self.env, now, &row.platform, "delivered");
                if row.due.is_some() || row.tries != 0 {
                    let _ = transact(&self.storage, &mut || {
                        exec(
                            &self.sql,
                            "UPDATE registration SET rung = ?, due = CASE WHEN due <= ? THEN NULL ELSE due END, tries = 0 WHERE wake = ?",
                            vec![int(day(now)), int(now), text(&row.wake)],
                        )
                    });
                } else if row.rung != Some(day(now)) {
                    let _ = transact(&self.storage, &mut || {
                        exec(
                            &self.sql,
                            "UPDATE registration SET rung = ? WHERE wake = ?",
                            vec![int(day(now)), text(&row.wake)],
                        )
                    });
                }
            }
            Outcome::Dead { .. } => {
                self.counts
                    .removed
                    .set(self.counts.removed.get().saturating_add(1));
                metrics::emit_ring(&self.env, now, &row.platform, "dead");
                self.remove(&row.wake, &row.push_key, setting).await;
            }
            o if o.retryable() => match apns::retry_delay(row.tries(), config) {
                Some(delay) => {
                    self.counts
                        .retried
                        .set(self.counts.retried.get().saturating_add(1));
                    metrics::emit_ring(&self.env, now, &row.platform, "retried");
                    let paused = apns::breaker(&setting.ns, |b| b.paused(answered_at)).unwrap_or(0);
                    let at = answered_at.saturating_add(delay).max(paused);
                    self.hold(&row.wake, at, Some(row.tries().saturating_add(1)))
                        .await;
                }
                None => {
                    self.counts
                        .dropped
                        .set(self.counts.dropped.get().saturating_add(1));
                    metrics::emit_ring(&self.env, now, &row.platform, "dropped");
                    let _ = transact(&self.storage, &mut || {
                        exec(
                            &self.sql,
                            "UPDATE registration SET due = NULL, tries = 0 WHERE wake = ?",
                            vec![text(&row.wake)],
                        )
                    });
                }
            },
            _ => {
                self.counts
                    .dropped
                    .set(self.counts.dropped.get().saturating_add(1));
                metrics::emit_ring(&self.env, now, &row.platform, "dropped");
            }
        }
    }

    /// The alarm's work at `now`: idle registrations removed, then the pushes that are due.
    async fn sweep(&self, now: i64) -> std::result::Result<(), StoreError> {
        self.schema()?;
        let Some(setting) = self.kept() else {
            return Ok(());
        };
        let config = &setting.config;
        let cutoff = day(now.saturating_sub(config.idle_ms));
        let (swept, n) = transact(&self.storage, &mut || {
            let before = self.count()?;
            exec(
                &self.sql,
                "DELETE FROM registration WHERE MAX(renewed, COALESCE(rung, 0)) < ?",
                vec![int(cutoff)],
            )?;
            let after = self.count()?;
            Ok((before.saturating_sub(after), after))
        })?;
        if swept > 0 {
            self.counts
                .removed
                .set(self.counts.removed.get().saturating_add(swept));
            self.report(&setting, n).await;
        }
        let due: Vec<Row> = rows(
            &self.sql,
            "SELECT * FROM registration WHERE due IS NOT NULL AND due <= ? ORDER BY due LIMIT ?",
            vec![int(now), int(PUSHES_PER_ALARM)],
        )?;
        for row in due {
            match self.take(&row.wake, now, config) {
                Ok(()) => self.push(row, &setting, now).await,
                Err(at) => {
                    let _ = transact(&self.storage, &mut || {
                        exec(
                            &self.sql,
                            "UPDATE registration SET due = ? WHERE wake = ?",
                            vec![int(at), text(&row.wake)],
                        )
                    });
                }
            }
        }
        self.summary(now);
        Ok(())
    }

    /// Once a day, one line of what the shard did, if anything.
    fn summary(&self, now: i64) {
        let c = &self.counts;
        if now.saturating_sub(c.last_summary.get()) < DAY_MS {
            return;
        }
        let all = [
            c.delivered.take(),
            c.held.take(),
            c.retried.take(),
            c.removed.take(),
            c.dropped.take(),
        ];
        c.last_summary.set(now);
        if all.iter().any(|n| *n > 0) {
            let [delivered, held, retried, removed, dropped] = all;
            console_log!("shard summary: delivered {delivered}, held {held}, retried {retried}, removed {removed}, dropped {dropped}");
        }
    }

    /// When the alarm should go off next, if the shard holds anything.
    fn next_alarm(&self, now: i64) -> std::result::Result<Option<i64>, StoreError> {
        if self.count()? == 0 {
            return Ok(None);
        }
        let due: Vec<Due> = rows(
            &self.sql,
            "SELECT MIN(due) AS due FROM registration",
            vec![],
        )?;
        let sweep = now.saturating_add(SWEEP_EVERY_MS);
        Ok(Some(
            due.first()
                .and_then(|d| d.due)
                .map_or(sweep, |d| d.min(sweep)),
        ))
    }
}

/// Apple's answer as a log may say it: a status and a plain reason, nothing else.
fn describe(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Failed { status, reason } | Outcome::Dead { status, reason } => {
            format!("{status} {reason}")
        }
        Outcome::Delivered => "200".to_owned(),
        Outcome::NotServed => "not served".to_owned(),
    }
}

impl DurableObject for Shard {
    fn new(state: State, env: Env) -> Self {
        let sql = state.storage().sql();
        let storage = store::raw_storage(&state);
        let core = Core {
            storage,
            sql,
            env,
            ready: Cell::new(false),
            rates: RefCell::new(HashMap::new()),
            counts: Counts::default(),
        };
        Shard {
            state,
            core: Rc::new(core),
        }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let body = req.bytes().await?;
        let Ok(op) = serde_json::from_slice::<Op>(&body) else {
            return Ok(Response::empty()?.with_status(400));
        };
        let core = &self.core;
        if core.schema().is_err() {
            return Ok(Response::empty()?.with_status(500));
        }
        let answer = match &op {
            Op::Ring { id, setting, at } => {
                #[cfg(feature = "test-hooks")]
                let _ = store::take_work();
                let now = now_or(*at);
                let later = match core.ring(id, setting, now) {
                    Ok(l) => l,
                    Err(_) => return Ok(Response::empty()?.with_status(500)),
                };
                #[cfg(feature = "test-hooks")]
                let work = store::take_work().into_iter().map(str::to_owned).collect();
                #[cfg(not(feature = "test-hooks"))]
                let work = Vec::new();
                // Everything that differs between ids happens after the answer has gone.
                let (core, setting) = (self.core.clone(), setting.clone());
                self.state.wait_until(async move {
                    worker::Delay::from(Duration::ZERO).await;
                    match later {
                        Later::Nothing => {
                            metrics::emit_ring(&core.env, now, "", "unknown");
                        }
                        Later::Push(row) => core.push(row, &setting, now).await,
                        Later::Hold(stored, at) => {
                            core.counts
                                .held
                                .set(core.counts.held.get().saturating_add(1));
                            metrics::emit_ring(&core.env, now, "", "held");
                            let _ = transact(&core.storage, &mut || core.keep(&setting));
                            core.hold(&stored, at, None).await;
                        }
                    }
                });
                Answer::Rung { work }
            }
            Op::Register { setting, .. } => {
                let registered = transact(&core.storage, &mut || {
                    let answer = core.register(&op)?;
                    Ok((answer, core.count()?))
                });
                let Ok((answer, n)) = registered else {
                    return Ok(Response::empty()?.with_status(500));
                };
                if matches!(answer, Answer::Registered { renewed: false, .. }) {
                    core.report(setting, n).await;
                }
                let _ = store::alarm_by(&core.storage, store::now().saturating_add(SWEEP_EVERY_MS))
                    .await;
                answer
            }
            Op::Unregister { id, push, setting } => {
                if let Some(id) = WakeId::parse(id) {
                    let found = rows::<Row>(
                        &core.sql,
                        "SELECT * FROM registration WHERE wake = ? AND push_key = ?",
                        vec![text(&id.stored()), text(&hex::encode(push_key(push)))],
                    );
                    if let Ok(Some(row)) = found.map(|r| r.into_iter().next()) {
                        core.remove(&row.wake, &row.push_key, setting).await;
                    }
                }
                Answer::Done
            }
            Op::Sweep { setting, at } => {
                #[cfg(feature = "test-hooks")]
                {
                    let _ = transact(&core.storage, &mut || core.keep(setting));
                    if core.sweep(*at).await.is_err() {
                        return Ok(Response::empty()?.with_status(500));
                    }
                }
                #[cfg(not(feature = "test-hooks"))]
                let _ = (setting, at);
                Answer::Done
            }
        };
        Response::from_json(&answer)
    }

    /// Pushes the rings held back that are now due, and removes idle registrations.
    async fn alarm(&self) -> Result<Response> {
        let now = store::now();
        self.core
            .sweep(now)
            .await
            .map_err(|_| worker::Error::RustError("shard: the alarm's work failed".into()))?;
        if let Ok(Some(at)) = self.core.next_alarm(store::now()) {
            let _ = store::set_alarm(&self.core.storage, at).await;
        }
        Response::empty()
    }
}

/// Asks the shard `stub` to do `op`.
pub async fn ask(stub: &Stub, op: &Op) -> std::result::Result<Answer, StoreError> {
    let body = serde_json::to_string(op).map_err(|_| StoreError)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_body(Some(body.into()));
    let req = Request::new_with_init("https://shard.internal/", &init).map_err(|_| StoreError)?;
    let mut res = stub.fetch_with_request(req).await.map_err(|_| StoreError)?;
    if res.status_code() != 200 {
        return Err(StoreError);
    }
    res.json().await.map_err(|_| StoreError)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_addresses_read_back_from_their_columns_on_every_platform() {
        let pushes = [
            PushAddress::Apns {
                token: "ab".repeat(32),
                environment: ApnsEnvironment::Production,
                topic: "org.homefellow.app".into(),
            },
            PushAddress::Apns {
                token: "cd".repeat(40),
                environment: ApnsEnvironment::Sandbox,
                topic: "org.homefellow.app".into(),
            },
            PushAddress::Fcm {
                token: "dQw4w9WgXcQ:APA91bH".into(),
            },
        ];
        for push in pushes {
            let (platform, environment, topic, token) = columns(&push);
            assert_eq!(
                from_columns(platform, environment, topic, token),
                Some(push.clone())
            );
        }
    }

    #[test]
    fn columns_that_dont_read_are_no_address() {
        let token = "ab".repeat(32);
        assert_eq!(
            from_columns("apns", Some("staging"), Some("org.homefellow.app"), &token),
            None
        );
        assert_eq!(
            from_columns("apns", None, Some("org.homefellow.app"), &token),
            None
        );
        assert_eq!(from_columns("fcm", Some("production"), None, "t"), None);
        assert_eq!(from_columns("other", None, None, "t"), None);
        assert_eq!(
            from_columns(
                "apns",
                Some("production"),
                Some("org.homefellow.app"),
                "short"
            ),
            None
        );
    }

    #[test]
    fn days_are_whole_days() {
        assert_eq!(day(0), 0);
        assert_eq!(day(DAY_MS - 1), 0);
        assert_eq!(day(DAY_MS), DAY_MS);
        assert_eq!(day(1_795_000_123_456) % DAY_MS, 0);
        let _ = day(i64::MIN);
        let _ = day(i64::MAX);
    }

    #[test]
    fn ops_and_answers_read_back() {
        let setting = Setting {
            config: Config::default(),
            shard: 7,
            ns: String::new(),
        };
        let op = Op::Ring {
            id: "00".repeat(33),
            setting,
            at: None,
        };
        let back: Op = serde_json::from_str(&serde_json::to_string(&op).unwrap()).unwrap();
        assert!(matches!(back, Op::Ring { .. }));
        // Every ring is answered with the same bytes in a deployed build.
        assert_eq!(
            serde_json::to_string(&Answer::Rung { work: Vec::new() }).unwrap(),
            r#"{"answer":"rung","work":[]}"#
        );
    }
}
