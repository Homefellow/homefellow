//! Webhooks: signed JSON sent when something happens in the household — an item added to a list or ticked, a
//! chore ticked, a to-do added or done, the address book changed.
//!
//! After each completed sync the loop runs [`Webhooks::tick_hook`]: it reads the household's log past a cursor (kept in
//! this device's own settings as `hub.webhooks.after`), turns each new entry's changes into events, and queues
//! one delivery per webhook that wants the event. The first time, the cursor starts at the end (no history is
//! sent), and a flood of entries at once (a copy of the household loaded) is skipped over and said in the log.
//!
//! One thread sends: a `POST` of the JSON with `X-Homefellow-Event`, `X-Homefellow-Delivery` (its id) and
//! `X-Homefellow-Signature-256: sha256=<hex>`, the HMAC-SHA256 of the body under the webhook's secret. A 2xx
//! answer is delivered; anything else is tried again (four tries in all, 1, 4 and 16 seconds apart). The latest
//! deliveries are in the console's health. Webhooks leave the hub in plain JSON to the address given: keep it on
//! the LAN, or use https.

mod cursor;
mod events;

use cursor::Cursor;

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use hmac::{Hmac, Mac};
use homefellow_core::{Device, SyncError};
use homefellow_protocol::{Moment, Value};
use rand_core::{OsRng, RngCore};
use serde_json::Value as Json;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::config::{read_secret, NodeConfig};
use crate::connectors::{DeliveryHealth, WebhookHealth, WebhooksHealth};
use crate::context::HubContext;
use crate::supervisor::{Tick, TickHook};
use crate::NodeResult;

/// The device setting holding the last log row looked at.
pub const CURSOR_SETTING: &str = "hub.webhooks.after";
/// More new entries than this at once are skipped over, not sent.
pub const MAX_NEW_ENTRIES: i64 = 500;
/// The most deliveries waiting; past it the oldest is let go.
pub const MAX_QUEUE: usize = 1000;
/// The latest deliveries kept for the console.
pub const RECENT: usize = 50;
/// How many times a delivery is tried.
pub const MAX_TRIES: u32 = 4;
/// How long one try may take.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);
/// The wait before the first retry; each after waits four times longer.
const RETRY_BASE: Duration = Duration::from_secs(1);

struct Hook {
    name: String,
    url: String,
    secret: Zeroizing<String>,
    // Event to a keyed identifier for this exact subscription.
    events: BTreeMap<String, String>,
}

struct Delivery {
    hook: usize,
    event: String,
    id: String,
    // Opaque local position and keyed comparison only. The queue never
    // holds the household, the entry ID, a row ID, a name or the JSON.
    position: i64,
    slot: usize,
    signature: String,
    tries: u32,
    due: Instant,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Delivery>,
    stop: bool,
}

struct Shared {
    hooks: Vec<Hook>,
    queue: Mutex<Queue>,
    wake: Condvar,
    ctx: Arc<HubContext>,
    stopped: AtomicBool,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn push(&self, d: Delivery) {
        let mut q = self.lock();
        if q.stop {
            return;
        }
        let overflow = (q.waiting.len() >= MAX_QUEUE)
            .then(|| q.waiting.pop_front())
            .flatten();
        q.waiting.push_back(d);
        drop(q);
        if let Some(old) = overflow {
            self.record(
                &old,
                None,
                Some("let go: too many deliveries waiting".into()),
            );
        }
        self.wake.notify_all();
    }

    fn record(&self, d: &Delivery, status: Option<u16>, error: Option<String>) {
        let ok = error.is_none();
        let entry = DeliveryHealth {
            at: Moment::now().to_text(),
            webhook: self.hooks[d.hook].name.clone(),
            event: d.event.clone(),
            delivery: d.id.clone(),
            status,
            attempts: d.tries,
            ok,
            error,
        };
        if !ok {
            log_line!(
                "warn",
                "webhook {} ({}) wasn't delivered: {}",
                entry.webhook,
                entry.event,
                entry.error.as_deref().unwrap_or_default()
            );
        }
        self.ctx.health().update(|h| {
            if let Some(w) = h.connectors.webhooks.as_mut() {
                if ok {
                    w.delivered += 1;
                } else {
                    w.failed += 1;
                }
                w.recent.insert(0, entry);
                w.recent.truncate(RECENT);
            }
        });
    }
}

/// The webhooks' sender, on its own thread.
pub struct Webhooks {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Webhooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Webhooks")
            .field("hooks", &self.shared.hooks.len())
            .finish_non_exhaustive()
    }
}

impl Webhooks {
    /// Forget discontinued subscriptions before the hub syncs, even when
    /// none remain. An unreadable secret still prevents startup.
    pub fn configure(
        cfg: &NodeConfig,
        ctx: Arc<HubContext>,
        device: &mut Device,
    ) -> NodeResult<Option<Webhooks>> {
        let mut hooks = Vec::new();
        for w in &cfg.webhooks {
            let secret = read_secret(&w.secret_file, &format!("webhook {:?}", w.name))?;
            hooks.push(Hook {
                name: w.name.clone(),
                url: w.url.clone(),
                events: w
                    .events
                    .iter()
                    .map(|event| {
                        let input = serde_json::to_vec(&(
                            "webhook-subscription-v1",
                            &w.name,
                            &w.url,
                            event,
                        ))
                        .expect("serializing subscription strings");
                        (event.clone(), signature(&secret, &input))
                    })
                    .collect(),
                secret,
            });
        }
        Cursor::restrict(device.store_mut(), &hooks).map_err(SyncError::from)?;
        if hooks.is_empty() {
            return Ok(None);
        }
        ctx.health().update(|h| {
            h.connectors.webhooks = Some(WebhooksHealth {
                hooks: cfg
                    .webhooks
                    .iter()
                    .map(|w| WebhookHealth {
                        name: w.name.clone(),
                        events: w.events.clone(),
                    })
                    .collect(),
                ..WebhooksHealth::default()
            })
        });
        let shared = Arc::new(Shared {
            hooks,
            queue: Mutex::new(Queue::default()),
            wake: Condvar::new(),
            ctx,
            stopped: AtomicBool::new(false),
        });
        let thread = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("webhooks".into())
                .spawn(move || send_loop(&shared))
                .map_err(|e| crate::NodeError::io("starting the webhooks", e))?
        };
        Ok(Some(Webhooks {
            shared,
            thread: Some(thread),
        }))
    }

    /// What the loop runs after each tick: finds what's new in the household and queues its deliveries.
    pub fn tick_hook(&self) -> TickHook {
        let shared = self.shared.clone();
        Box::new(move |device: &mut Device, tick: &Tick| {
            // Never establish a new subscription's start on a partial read.
            if shared.stopped.load(Ordering::SeqCst)
                || !matches!(tick, Tick::CaughtUp)
                || !matches!(device.waiting_for_copy(), Ok(false))
            {
                return;
            }
            if let Err(e) = look(&shared, device) {
                log_line!("warn", "webhooks: looking at what's new: {e}");
            }
        })
    }

    /// Stops sending (what's queued is let go).
    pub fn stop(mut self) {
        self.shut_down();
    }

    fn shut_down(&mut self) {
        self.shared.stopped.store(true, Ordering::SeqCst);
        self.shared.lock().stop = true;
        self.shared.wake.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Webhooks {
    fn drop(&mut self) {
        self.shut_down();
    }
}

// ----- finding what's new -----

fn number(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => Some(*n),
        Value::Text(t) => t.parse().ok(),
        _ => None,
    }
}

/// Reads the log past the cursor, and queues what the webhooks want.
fn look(shared: &Shared, device: &mut Device) -> Result<(), homefellow_core::CoreError> {
    let store = device.store();
    let max = number(
        store
            .query(r#"SELECT MAX(rowid) FROM "log""#, &[])?
            .first()
            .and_then(|r| r.first()),
    )
    .unwrap_or(0);
    let previous = Cursor::load(store)?;
    let access = store.device_access()?;
    if !access.active_node() {
        return Cursor::clear(device.store_mut());
    }
    let current = Cursor::at(max, access.revision(), &shared.hooks);
    let Some(prior) = previous.filter(|c| c.scope == current.scope && c.position <= max) else {
        // First start, different copy or rebuilt log. Never send the history.
        return current.save(device.store_mut());
    };
    let cursor = prior.position;
    if cursor == max {
        return if prior == current {
            Ok(())
        } else {
            current.save(device.store_mut())
        };
    }
    let new = number(
        store
            .query(
                r#"SELECT COUNT(*) FROM "log" WHERE rowid > ?1"#,
                &[Value::Number(cursor)],
            )?
            .first()
            .and_then(|r| r.first()),
    )
    .unwrap_or(0);
    if new > MAX_NEW_ENTRIES {
        log_line!(
            "info",
            "webhooks: {new} changes arrived at once (a copy of the household); not sending them"
        );
        return current.save(device.store_mut());
    }
    let rows = store.query(
        r#"SELECT rowid FROM "log" WHERE rowid > ?1 AND rowid <= ?2 ORDER BY rowid"#,
        &[Value::Number(cursor), Value::Number(max)],
    )?;
    let mut out = VecDeque::new();
    for r in &rows {
        let Some(position) = number(r.first()) else {
            continue;
        };
        for mut event in events::at(store, position, None)? {
            for (hook, h) in shared.hooks.iter().enumerate() {
                if !h
                    .events
                    .get(event.name)
                    .is_some_and(|id| prior.includes(id))
                {
                    continue;
                }
                let id = delivery_id();
                event.body["delivery"] = Json::String(id.clone());
                let Ok(body) = serde_json::to_vec(&event.body) else {
                    continue;
                };
                if out.len() == MAX_QUEUE {
                    out.pop_front();
                }
                out.push_back(Delivery {
                    hook,
                    event: event.name.to_owned(),
                    id,
                    position,
                    slot: event.slot,
                    signature: signature(&h.secret, &body),
                    tries: 0,
                    due: Instant::now(),
                });
            }
        }
    }
    current.save(device.store_mut())?;
    for d in out {
        shared.push(d);
    }
    Ok(())
}

fn delivery_id() -> String {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    hex::encode(b)
}

// ----- sending -----

/// The body's signature: `sha256=<hex HMAC-SHA256(secret, body)>`.
pub fn signature(secret: &str, body: &[u8]) -> String {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

// Only send the bytes we originally signed. A failed lookup, changed
// payload or withdrawn access retires this event without sending headers.
fn prepare(shared: &Shared, d: &Delivery) -> Option<Vec<u8>> {
    let mut event = shared
        .ctx
        .read(|store| {
            events::recheck(store, d.position, d.slot).map_err(|e| crate::NodeError::Sync(e.into()))
        })
        .ok()??;
    if event.name != d.event {
        return None;
    }
    event.body["delivery"] = Json::String(d.id.clone());
    let body = serde_json::to_vec(&event.body).ok()?;
    (signature(&shared.hooks[d.hook].secret, &body) == d.signature).then_some(body)
}

fn send_loop(shared: &Shared) {
    let agent = crate::http::client(SEND_TIMEOUT, false);
    loop {
        let mut d = {
            let mut q = shared.lock();
            loop {
                if q.stop {
                    return;
                }
                let now = Instant::now();
                let soonest = q
                    .waiting
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, d)| d.due)
                    .map(|(i, d)| (i, d.due));
                match soonest {
                    Some((i, due)) if due <= now => {
                        break q.waiting.remove(i).expect("found above");
                    }
                    Some((_, due)) => {
                        q = shared
                            .wake
                            .wait_timeout(q, due - now)
                            .unwrap_or_else(|p| p.into_inner())
                            .0;
                    }
                    None => {
                        q = shared.wake.wait(q).unwrap_or_else(|p| p.into_inner());
                    }
                }
            }
        };
        let Some(body) = prepare(shared, &d) else {
            continue;
        };
        if shared.stopped.load(Ordering::SeqCst) || shared.ctx.control().is_shutting_down() {
            return;
        }
        d.tries += 1;
        let hook = &shared.hooks[d.hook];
        let headers = [
            ("Content-Type", "application/json".to_owned()),
            ("X-Homefellow-Event", d.event.clone()),
            ("X-Homefellow-Delivery", d.id.clone()),
            ("X-Homefellow-Signature-256", d.signature.clone()),
        ];
        let result = crate::http::fetch(&agent, "POST", &hook.url, &headers, Some(body), 64 * 1024);
        let (status, error) = match result {
            Ok(f) if (200..300).contains(&f.status) => (Some(f.status), None),
            Ok(f) => (Some(f.status), Some(format!("answered {}", f.status))),
            // An address can hold a secret (a Home Assistant webhook's id): it's never said.
            Err(e) => (None, Some(e.replace(&hook.url, "the webhook's address"))),
        };
        match error {
            None => shared.record(&d, status, None),
            Some(e) if d.tries >= MAX_TRIES || shared.stopped.load(Ordering::SeqCst) => {
                shared.record(&d, status, Some(e))
            }
            Some(_) => {
                d.due = Instant::now() + RETRY_BASE * 4u32.pow(d.tries - 1);
                shared.push(d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_are_hmac_sha256_of_the_body() {
        // RFC 4231 test case 2.
        assert_eq!(
            signature("Jefe", b"what do ya want for nothing?"),
            "sha256=5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_ne!(signature("other", b"x"), signature("secret", b"x"));
    }
}
