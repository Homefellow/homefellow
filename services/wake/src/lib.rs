//! The wake relay. Three requests:
//!
//! | Request | Answer |
//! |---|---|
//! | `POST /w/<wake id>`, from a mailbox, no body | 204, the same whatever the id, after the same work. The push, if any, follows. |
//! | `POST /v1/register`, from a device | 200 `{"wake": "<origin>/w/<wake id>"}`, or a refusal |
//! | `POST /v1/unregister`, from a device | 204 once it reads |
//!
//! The registrations are in 256 shards ([`shard`]), each a Durable Object with SQLite; [`tally`] counts them
//! all; registrations from one source are limited by [`limit`]. The shapes are `homefellow-wake-client`'s.
//! Nothing on a ring's path writes to the log.
#![forbid(unsafe_code)]

mod apns;
mod bucket;
mod config;
mod ids;
mod limit;
mod metrics;
mod push;
mod shard;
mod store;
mod tally;

use futures_util::StreamExt;
use homefellow_wake_client::{
    Problem, PushAddress, Refusal, RegisterReply, RegisterRequest, UnregisterRequest,
    REGISTER_PATH, UNREGISTER_PATH, WAKE_PATH_PREFIX,
};
use worker::{console_log, event, Env, Request, Response, Result};

use config::Config;
use ids::{shard_name, shard_of, WakeId};
use shard::{Answer, Op, Setting};

pub use limit::Limit;
pub use shard::Shard;
pub use tally::Tally;

/// The largest registration or removal read.
const MAX_BODY: usize = 4096;
/// Cloudflare `[[ratelimits]]` binding for public `POST /w/<id>` rings (skipped on Service Binding calls,
/// which arrive without `CF-Connecting-IP`).
const EDGE_RING_BINDING: &str = "EDGE_RING";
/// Cloudflare `[[ratelimits]]` binding for `POST /v1/register` and `POST /v1/unregister`.
const EDGE_REGISTER_BINDING: &str = "EDGE_REGISTER";
/// Period (seconds) matching `period = 60` in `wrangler.toml`.
const EDGE_PERIOD_SECS: u64 = 60;

/// Returns the caller's edge rate-limit key (IPv4 address or IPv6 /48) when `CF-Connecting-IP` is present.
/// Internal Worker-to-Worker Service Binding calls carry no `CF-Connecting-IP` header and return `None`.
fn edge_key(req: &Request) -> Option<String> {
    let ip = req
        .headers()
        .get("CF-Connecting-IP")
        .ok()
        .flatten()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;
    let (source, source_48) = limit::source_of(&ip);
    Some(source_48.unwrap_or(source))
}

/// Checks an optional Cloudflare `[[ratelimits]]` binding. Returns `true` when allowed (or when the binding
/// isn't configured, e.g. local tests, or errors transiently).
async fn edge_allowed(env: &Env, binding: &str, key: String) -> bool {
    let Ok(limiter) = env.rate_limiter(binding) else {
        return true;
    };
    match limiter.limit(key).await {
        Ok(outcome) => outcome.success,
        Err(_) => true,
    }
}

/// One request's context: the limits, the namespace in front of every object's name (always empty when
/// deployed), the sources it counts as, and (test build only) the time it happens at.
struct Context {
    config: Config,
    namespace: String,
    source: String,
    source_48: Option<String>,
    at: Option<i64>,
}

impl Context {
    fn setting(&self, shard: u8) -> Setting {
        Setting {
            config: self.config.clone(),
            shard,
            ns: self.namespace.clone(),
        }
    }
}

fn context(req: &Request, env: &Env) -> std::result::Result<Context, Refusal> {
    let config = match env.var(config::CONFIG_VAR) {
        Ok(v) => {
            let (cfg, unknown) =
                Config::parse_with_unknown(&v.to_string()).map_err(|_| Refusal::Unavailable)?;
            if !unknown.is_empty() {
                worker::console_warn!(
                    "wake config: ignoring unknown key(s): {}",
                    unknown.join(", ")
                );
            }
            cfg
        }
        Err(_) => Config::default(),
    };
    let ip = req
        .headers()
        .get("CF-Connecting-IP")
        .ok()
        .flatten()
        .unwrap_or_default();
    let (source, source_48) = limit::source_of(&ip);
    let context = Context {
        config,
        namespace: String::new(),
        source,
        source_48,
        at: None,
    };
    #[cfg(feature = "test-hooks")]
    return test_hooks::apply(req, context);
    #[cfg(not(feature = "test-hooks"))]
    Ok(context)
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: worker::Context) -> Result<Response> {
    let path = req.path();
    let post = req.method() == worker::Method::Post;
    if let Some(id) = path.strip_prefix(WAKE_PATH_PREFIX) {
        if !post {
            return Ok(Response::empty()?.with_status(405));
        }
        // Only rate-limit public requests (which always carry `CF-Connecting-IP` from Cloudflare's edge).
        // Internal Service Binding calls from `homefellow-mailbox` omit `CF-Connecting-IP` and bypass this
        // IP cap while still respecting each wake id's per-shard burst/interval bucket.
        if let Some(key) = edge_key(&req) {
            if !edge_allowed(&env, EDGE_RING_BINDING, key).await {
                let mut res = Response::empty()?.with_status(429);
                res.headers_mut()
                    .set("Retry-After", &EDGE_PERIOD_SECS.to_string())?;
                return Ok(res);
            }
        }
        #[allow(unused_variables)]
        let work = ring(&req, &env, id).await;
        #[allow(unused_mut)]
        let mut res = Response::empty()?.with_status(204);
        #[cfg(feature = "test-hooks")]
        res.headers_mut().set("wake-test-work", &work.join(","))?;
        return Ok(res);
    }
    #[cfg(feature = "test-hooks")]
    if let Some(res) = test_hooks::route(&mut req, &env, &path).await {
        return res;
    }
    if !post {
        return Ok(Response::empty()?.with_status(
            if path == REGISTER_PATH || path == UNREGISTER_PATH {
                405
            } else {
                404
            },
        ));
    }
    let answer = match path.as_str() {
        REGISTER_PATH | UNREGISTER_PATH => {
            let key = edge_key(&req).unwrap_or_else(|| "unknown".to_owned());
            if !edge_allowed(&env, EDGE_REGISTER_BINDING, key).await {
                Err(Refusal::TooManyTries {
                    retry_after_secs: EDGE_PERIOD_SECS,
                })
            } else if path == REGISTER_PATH {
                register(&mut req, &env).await
            } else {
                unregister(&mut req, &env).await.map(|_| None)
            }
        }
        _ => return Ok(Response::empty()?.with_status(404)),
    };
    match answer {
        Ok(Some(reply)) => Response::from_json(&reply),
        Ok(None) => Ok(Response::empty()?.with_status(204)),
        Err(refusal) => {
            let code = match &refusal {
                Refusal::BadRequest { .. } => "bad_request",
                Refusal::TopicNotServed => "topic_not_served",
                Refusal::PlatformNotServed => "platform_not_served",
                Refusal::TooManyTries { .. } => "too_many_tries",
                Refusal::Full => "full",
                Refusal::Unavailable => "unavailable",
            };
            metrics::emit_refusal(&env, store::now(), code, &path);
            let mut res = Response::from_json(&refusal)?.with_status(refusal.status());
            if let Refusal::TooManyTries { retry_after_secs } = refusal {
                res.headers_mut()
                    .set("Retry-After", &retry_after_secs.to_string())?;
            }
            Ok(res)
        }
    }
}

fn shard_stub(
    env: &Env,
    context: &Context,
    shard: u8,
) -> std::result::Result<worker::Stub, Refusal> {
    env.durable_object("SHARD")
        .and_then(|ns| ns.get_by_name(&shard_name(&context.namespace, shard)))
        .map_err(|_| Refusal::Unavailable)
}

/// A mailbox rang. For any id of the right shape, the same work: one call to its shard, which answers every
/// ring the same and pushes, if it will, after answering. Writes nothing to the log. Returns the work done, for
/// the test build to compare.
async fn ring(req: &Request, env: &Env, id: &str) -> Vec<String> {
    let mut work = Vec::new();
    let (Some(id), Ok(context)) = (WakeId::parse(id), context(req, env)) else {
        return work;
    };
    let Ok(stub) = shard_stub(env, &context, id.shard()) else {
        return work;
    };
    work.push("shard".to_owned());
    let op = Op::Ring {
        id: id.as_str().to_owned(),
        setting: context.setting(id.shard()),
        at: context.at,
    };
    if let Ok(Answer::Rung { work: done }) = shard::ask(&stub, &op).await {
        work.extend(done);
    }
    work
}

/// Reads a request's JSON, refusing a body over [`MAX_BODY`] before reading past it.
async fn body<T: serde::de::DeserializeOwned>(
    req: &mut Request,
) -> std::result::Result<T, Refusal> {
    let claimed = req
        .headers()
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|l| l.trim().parse::<u64>().ok());
    let bytes = read_limited(req, MAX_BODY, claimed)
        .await
        .ok_or(Refusal::BadRequest {
            problem: Problem::TooLarge,
        })?;
    serde_json::from_slice(&bytes).map_err(|_| Refusal::BadRequest {
        problem: Problem::NotJson,
    })
}

/// Counts one registration or removal against one source's bucket.
async fn take_from(
    env: &Env,
    name: String,
    interval: i64,
    burst: u32,
) -> std::result::Result<(), Refusal> {
    let stub = env
        .durable_object("LIMIT")
        .and_then(|ns| ns.get_by_name(&name))
        .map_err(|_| Refusal::Unavailable)?;
    match limit::take(
        &stub,
        &limit::Take {
            interval,
            burst,
            peek: false,
        },
    )
    .await
    {
        Ok(limit::Taken {
            retry_after_ms: None,
            ..
        }) => Ok(()),
        Ok(limit::Taken {
            retry_after_ms: Some(ms),
            ..
        }) => {
            console_log!("register: too many from one source");
            let secs = u64::try_from(ms.max(1)).unwrap_or(1).div_ceil(1000);
            Err(Refusal::TooManyTries {
                retry_after_secs: secs,
            })
        }
        Err(_) => Err(Refusal::Unavailable),
    }
}

/// Counts one registration or removal from the request's source: its IPv4 address or IPv6 /64, and its /48.
async fn count_source(env: &Env, context: &Context) -> std::result::Result<(), Refusal> {
    let c = &context.config;
    take_from(
        env,
        format!("{}source64:{}", context.namespace, context.source),
        c.registration_refill_ms,
        c.registrations_burst,
    )
    .await?;
    if let Some(s48) = &context.source_48 {
        take_from(
            env,
            format!("{}source48:{s48}", context.namespace),
            c.registration_refill_48_ms,
            c.registrations_burst_48,
        )
        .await?;
    }
    Ok(())
}

/// Whether this relay pushes to `push`.
fn served(config: &Config, push: &PushAddress) -> std::result::Result<(), Refusal> {
    match push {
        PushAddress::Apns {
            environment, topic, ..
        } => {
            let environment_ok = *environment
                == homefellow_wake_client::ApnsEnvironment::Production
                || config.sandbox;
            if environment_ok && config.topics.iter().any(|t| t == topic) {
                Ok(())
            } else {
                Err(Refusal::TopicNotServed)
            }
        }
        PushAddress::Fcm { .. } => Err(Refusal::PlatformNotServed),
    }
}

async fn register(
    req: &mut Request,
    env: &Env,
) -> std::result::Result<Option<RegisterReply>, Refusal> {
    let context = context(req, env)?;
    let request: RegisterRequest = body(req).await?;
    request
        .push
        .check()
        .map_err(|problem| Refusal::BadRequest { problem })?;
    if let Err(refusal) = served(&context.config, &request.push) {
        console_log!("register: not served here");
        return Err(refusal);
    }
    count_source(env, &context).await?;
    let tally = tally::stub(env, &context.namespace).map_err(|_| Refusal::Unavailable)?;
    let total = tally::ask(&tally, &tally::Op::Total)
        .await
        .map_err(|_| Refusal::Unavailable)?
        .after;
    let full = total >= context.config.max_registrations;
    let shard = shard_of(&request.push);
    let mut random = [0u8; 32];
    getrandom::getrandom(&mut random).map_err(|_| Refusal::Unavailable)?;
    let fresh = WakeId::new(shard, random);
    // An address from another shard can't be this push address's: it's just not renewed.
    let current = request
        .current
        .as_deref()
        .and_then(WakeId::from_address)
        .filter(|c| c.shard() == shard);
    let push_for_metrics = request.push.clone();
    let op = Op::Register {
        push: request.push,
        current: current.map(|c| c.as_str().to_owned()),
        fresh: fresh.as_str().to_owned(),
        full,
        setting: context.setting(shard),
        at: context.at,
    };
    let stub = shard_stub(env, &context, shard)?;
    match shard::ask(&stub, &op).await {
        Ok(Answer::Registered { id, renewed }) => {
            console_log!("register: {}", if renewed { "renewed" } else { "new" });
            let active_total = if renewed {
                total
            } else {
                total.saturating_add(1)
            };
            metrics::emit_registration(
                env,
                context.at.unwrap_or_else(store::now),
                if renewed { "renew" } else { "register" },
                &push_for_metrics,
                active_total,
            );
            let origin = req
                .url()
                .map_err(|_| Refusal::Unavailable)?
                .origin()
                .ascii_serialization();
            Ok(Some(RegisterReply {
                wake: format!("{origin}{WAKE_PATH_PREFIX}{id}"),
            }))
        }
        Ok(Answer::Full) => {
            console_log!("register: refused, full");
            Err(Refusal::Full)
        }
        _ => Err(Refusal::Unavailable),
    }
}

async fn unregister(req: &mut Request, env: &Env) -> std::result::Result<(), Refusal> {
    let context = context(req, env)?;
    let request: UnregisterRequest = body(req).await?;
    request
        .push
        .check()
        .map_err(|problem| Refusal::BadRequest { problem })?;
    count_source(env, &context).await?;
    // Whether or not anything matched, the answer is the same.
    let Some(id) =
        WakeId::from_address(&request.wake).filter(|id| id.shard() == shard_of(&request.push))
    else {
        return Ok(());
    };
    let stub = shard_stub(env, &context, id.shard())?;
    let push_for_metrics = request.push.clone();
    let op = Op::Unregister {
        id: id.as_str().to_owned(),
        push: request.push,
        setting: context.setting(id.shard()),
    };
    shard::ask(&stub, &op)
        .await
        .map_err(|_| Refusal::Unavailable)?;
    metrics::emit_registration(
        env,
        context.at.unwrap_or_else(store::now),
        "unregister",
        &push_for_metrics,
        0,
    );
    console_log!("unregister: done");
    Ok(())
}

/// The body, unless it is (or says it is) longer than `limit`: never read past it.
async fn read_limited(req: &mut Request, limit: usize, claimed: Option<u64>) -> Option<Vec<u8>> {
    let Ok(mut stream) = req.stream() else {
        return Some(Vec::new());
    };
    if claimed.is_some_and(|l| l > limit as u64) {
        drain(&mut stream).await;
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.ok()?;
        if body.len().saturating_add(chunk.len()) > limit {
            drain(&mut stream).await;
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(body)
}

/// In the test build only, reads what's left of a refused body and throws it away: `wrangler dev` reads an
/// unread body itself after the answer, and exits if the client has gone first. A deployed Worker never reads a
/// refused body.
async fn drain(stream: &mut worker::ByteStream) {
    #[cfg(feature = "test-hooks")]
    while let Some(Ok(_)) = stream.next().await {}
    #[cfg(not(feature = "test-hooks"))]
    let _ = stream;
}

#[cfg(feature = "test-hooks")]
mod test_hooks {
    //! Compiled only into the build `wrangler.local.toml` runs for check.sh.

    use super::*;

    /// The namespace (and source) a request counts in, so each test has its own shards, tally and limits.
    const NAMESPACE: &str = "wake-test-namespace";
    /// The limits, as JSON.
    const CONFIG: &str = "wake-test-config";
    /// The time the request happens at (ms), for the shards.
    const NOW: &str = "wake-test-now";

    pub(super) fn apply(
        req: &Request,
        mut context: Context,
    ) -> std::result::Result<Context, Refusal> {
        let header = |name: &str| req.headers().get(name).ok().flatten();
        if let Some(ns) = header(NAMESPACE) {
            context.namespace = format!("{ns}/");
            // Locally no CF-Connecting-IP is set unless a test sets one: without it, the namespace is the source.
            if header("CF-Connecting-IP").is_none() {
                context.source = ns;
                context.source_48 = None;
            }
        }
        if let Some(config) = header(CONFIG) {
            context.config = Config::parse(&config).map_err(|_| Refusal::Unavailable)?;
        }
        if let Some(at) = header(NOW) {
            context.at = Some(at.parse().map_err(|_| Refusal::Unavailable)?);
        }
        Ok(context)
    }

    #[derive(serde::Deserialize)]
    struct SweepAt {
        shard: u8,
        at: i64,
    }

    /// `POST /test/sweep` `{"shard": n, "at": ms}`: runs shard n's alarm work now, as if at `at`.
    /// `POST /test/limit-rows`: how many rows this namespace's source-limit object holds.
    pub(super) async fn route(
        req: &mut Request,
        env: &Env,
        path: &str,
    ) -> Option<Result<Response>> {
        let context = context(req, env).ok()?;
        match path {
            "/test/sweep" => {
                let s: SweepAt = body(req).await.ok()?;
                let stub = shard_stub(env, &context, s.shard).ok()?;
                let ok = shard::ask(
                    &stub,
                    &Op::Sweep {
                        setting: context.setting(s.shard),
                        at: s.at,
                    },
                )
                .await
                .is_ok();
                Some(Ok(Response::empty().ok()?.with_status(if ok {
                    204
                } else {
                    500
                })))
            }
            "/test/limit-rows" => {
                let name = format!("{}source64:{}", context.namespace, context.source);
                let stub = env
                    .durable_object("LIMIT")
                    .and_then(|ns| ns.get_by_name(&name))
                    .ok()?;
                let taken = limit::take(
                    &stub,
                    &limit::Take {
                        interval: 1,
                        burst: 1,
                        peek: true,
                    },
                )
                .await
                .ok()?;
                Some(Response::from_json(
                    &serde_json::json!({ "rows": taken.rows }),
                ))
            }
            _ => None,
        }
    }
}
