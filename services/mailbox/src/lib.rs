//! The mailbox on Cloudflare. The front Worker reads each request with the plain server's code
//! (`homefellow_mailbox::wire`), refusing what it can before reading a body, applies the rate limits that
//! count by source, and hands the request to its household's Durable Object ([`household`]), which runs the
//! rules in crates/mailbox over its SQLite database. What can't belong to one household is in [`index`].
#![forbid(unsafe_code)]

mod budget;
mod context;
mod household;
mod index;
mod metrics;
mod store;

use futures_util::StreamExt;
use homefellow_mailbox::rules;
use homefellow_mailbox::wire::{bad, body_limit, encode, known_path, unknown, Call};
use homefellow_mailbox::{MemoryStorage, Storage};
use homefellow_protocol::mailbox::{
    JoinRequest, LookupRecovery, PutFile, Request as _, RequestAuth, StartRequest,
    UseRecoveryRequest, WatchAuth, HEADER_APP, HEADER_AT, HEADER_DEVICE, HEADER_HOUSEHOLD,
    HEADER_NONCE, HEADER_PROTOCOL, HEADER_SIGNATURE, METHOD, WATCH_PATH,
};
use homefellow_protocol::{HouseholdId, MailboxError};
use serde::Deserialize;
use worker::{event, Env, Headers, Method, Request, RequestInit, Response, Result};

use context::Context;
use household::{HOUSEHOLD_HEADER, OWNER_HEADER};
use index::{Answer, Op};

pub use household::Household;
pub use index::Index;

/// Cloudflare `[[ratelimits]]` binding for unsigned endpoints (`/v1/start`, `/v1/join`, `/v1/recovery/*`).
const EDGE_UNSIGNED_BINDING: &str = "EDGE_UNSIGNED";
/// Cloudflare `[[ratelimits]]` binding for signed endpoints and `/v1/watch`.
const EDGE_SIGNED_BINDING: &str = "EDGE_SIGNED";
/// Cloudflare `[[ratelimits]]` binding for `/v1/file/put` (tighter cap to blunt large-body upload floods).
const EDGE_FILE_PUT_BINDING: &str = "EDGE_FILE_PUT";
/// Period (ms) matching the `period = 60` `[[ratelimits]]` configuration in `wrangler.toml`.
const EDGE_PERIOD_MS: i64 = 60_000;

/// Checks an optional Cloudflare `[[ratelimits]]` edge binding before reading bodies or waking Durable
/// Objects. Fails open when the binding isn't configured (e.g. local integration tests) or errors transiently.
async fn edge_limit(
    env: &Env,
    binding: &str,
    key: &str,
    now_ms: i64,
    period_ms: i64,
) -> std::result::Result<(), MailboxError> {
    let Ok(limiter) = env.rate_limiter(binding) else {
        return Ok(());
    };
    match limiter.limit(key.to_owned()).await {
        Ok(outcome) if !outcome.success => {
            let retry_after =
                homefellow_protocol::Moment::from_millis(now_ms.saturating_add(period_ms.max(1)))
                    .map_err(|_| failed("a time outside the moments allowed"))?;
            Err(MailboxError::TooManyTries { retry_after })
        }
        _ => Ok(()),
    }
}

fn failed(message: impl Into<String>) -> MailboxError {
    MailboxError::Transport {
        message: message.into(),
    }
}

fn respond(status: u16, body: Vec<u8>) -> Result<Response> {
    let mut res = Response::from_bytes(body)?.with_status(status);
    res.headers_mut().set("Content-Type", "application/json")?;
    Ok(res)
}

fn refuse(e: MailboxError) -> Result<Response> {
    let retry_after = match &e {
        MailboxError::Maintenance {
            retry_after_secs, ..
        } => *retry_after_secs,
        _ => None,
    };
    let (status, body) = encode::<()>(Err(e));
    let mut res = respond(status, body)?;
    if let Some(secs) = retry_after {
        res.headers_mut().set("Retry-After", &secs.to_string())?;
    }
    Ok(res)
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: worker::Context) -> Result<Response> {
    let raw_path = req.path();
    let label_path = known_path(&raw_path).unwrap_or_else(|| {
        if raw_path == WATCH_PATH {
            WATCH_PATH
        } else {
            "/unknown"
        }
    });
    match front(req, &env).await {
        Ok(res) => Ok(res),
        Err(e) => {
            let res = refuse(e)?;
            let status = res.status_code();
            if status >= 400 {
                // Edge-level refusal (rate limit, gate, malformed body, etc.) before reaching a DO.
                let code = match status {
                    429 => "too_many_tries",
                    413 => "too_large",
                    426 => "upgrade_required",
                    503 => "maintenance",
                    404 => "unknown_path",
                    400 => "bad_request",
                    _ => "edge_refusal",
                };
                metrics::emit_refusal(&env, context::platform_now(), code, label_path);
            }
            Ok(res)
        }
    }
}

/// The paths whose requests aren't signed by a member: they carry their own signatures in the body, or none.
fn unsigned(path: &str) -> bool {
    [
        StartRequest::PATH,
        JoinRequest::PATH,
        LookupRecovery::PATH,
        UseRecoveryRequest::PATH,
    ]
    .contains(&path)
}

/// The size a request says its body is, refused if unreadable.
fn claimed_length(req: &Request) -> std::result::Result<Option<u64>, MailboxError> {
    match req.headers().get("Content-Length").ok().flatten() {
        Some(l) => l
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| bad("an unreadable Content-Length")),
        None => Ok(None),
    }
}

/// Reads the body, refusing it as too large before reading past `limit`, whether or not its length was said
/// up front.
async fn read_body(
    req: &mut Request,
    limit: u64,
    claimed: Option<u64>,
) -> std::result::Result<Vec<u8>, MailboxError> {
    let too_large = MailboxError::TooLarge { limit };
    if claimed.is_some_and(|l| l > limit) {
        if let Ok(mut stream) = req.stream() {
            drain(&mut stream).await;
        }
        return Err(too_large);
    }
    let mut body = Vec::new();
    let Ok(mut stream) = req.stream() else {
        return Ok(body);
    };
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| failed("the request's body broke off"))?;
        if (body.len() as u64).saturating_add(chunk.len() as u64) > limit {
            drain(&mut stream).await;
            return Err(too_large);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// In the test build only, reads what's left of a refused body and throws it away: `wrangler dev` reads an
/// unread body itself after the answer, and exits if the client has gone first. A deployed Worker never reads
/// a refused body.
async fn drain(stream: &mut worker::ByteStream) {
    #[cfg(feature = "test-hooks")]
    while let Some(Ok(_)) = stream.next().await {}
    #[cfg(not(feature = "test-hooks"))]
    let _ = stream;
}

/// From a file's request, only the household it's for. Its other fields, the file above all, are skipped
/// without being decoded or kept.
#[derive(Deserialize)]
struct FileHousehold {
    household: HouseholdId,
}

async fn front(mut req: Request, env: &Env) -> std::result::Result<Response, MailboxError> {
    let to_response = |r: Result<Response>| r.map_err(|_| failed("couldn't write the answer"));
    let path = req.path();
    // Live watch WebSocket upgrade (`GET /v1/watch` with `Upgrade: websocket`).
    if path == WATCH_PATH {
        return front_watch(&req, env).await;
    }
    // The same order as the plain server: the method, the path, then the size, all before the body is read.
    if req.method().to_string() != METHOD {
        return to_response(refuse(bad("every request is a POST")));
    }
    let Some(path) = known_path(&path) else {
        return to_response(refuse(unknown(&path)));
    };
    let (context, source) = Context::for_request(&req, env)?;
    let protocol_header = req.headers().get(HEADER_PROTOCOL).ok().flatten();
    context.config.check_gate(protocol_header.as_deref())?;
    let edge_binding = if unsigned(path) {
        EDGE_UNSIGNED_BINDING
    } else if path == PutFile::PATH {
        EDGE_FILE_PUT_BINDING
    } else {
        EDGE_SIGNED_BINDING
    };
    edge_limit(env, edge_binding, &source, context.now, EDGE_PERIOD_MS).await?;
    // Only a file's request may be large; every other path's limit is small.
    let limit = body_limit(path, &context.config);
    let claimed = claimed_length(&req)?;
    if claimed.is_some_and(|l| l > limit) {
        if let Ok(mut stream) = req.stream() {
            drain(&mut stream).await;
        }
        return Err(MailboxError::TooLarge { limit });
    }
    if path == PutFile::PATH && claimed.is_none() {
        return Err(bad("bodies are sent with a Content-Length"));
    }
    if !unsigned(path) {
        // A signed request without readable signature headers is ALWAYS refused before its body is read,
        // whether or not Content-Length was declared.
        let header = |name: &str| {
            req.headers()
                .get(name)
                .ok()
                .flatten()
                .ok_or_else(|| bad(format!("missing header {name}")))
        };
        RequestAuth::from_headers(
            &header(HEADER_DEVICE)?,
            &header(HEADER_AT)?,
            &header(HEADER_NONCE)?,
            &header(HEADER_SIGNATURE)?,
        )
        .map_err(|e| bad(format!("headers: {e}")))?;
    }
    // Room for the body in this isolate's memory, before it's read.
    let expected = claimed.unwrap_or(limit).min(limit);
    let room = budget::hold(budget::cost(budget::FRONT_FACTOR, expected)).await?;
    let body = read_body(&mut req, limit, claimed).await?;
    let header = |name: &str| req.headers().get(name).ok().flatten();
    let mut owner = None;
    let household = if path == PutFile::PATH {
        match serde_json::from_slice::<FileHousehold>(&body) {
            Ok(f) => f.household,
            // Not a file's request after all: the full reading says exactly what's wrong.
            Err(_) => {
                return Err(Call::parse(path, &header, &body)
                    .err()
                    .unwrap_or_else(|| bad("body: not a file's request")))
            }
        }
    } else {
        let call = Call::parse(path, &header, &body)?;
        match &call {
            Call::Start(_) => {
                rate(env, &context, "start", &source, context.config.start_rate()).await?
            }
            Call::Join(_) => {
                rate(env, &context, "join", &source, context.config.join_rate()).await?
            }
            Call::UseRecovery(_) => {
                rate(
                    env,
                    &context,
                    "recovery",
                    &source,
                    context.config.recovery_rate(),
                )
                .await?
            }
            Call::LookupRecovery(r) => {
                rate(
                    env,
                    &context,
                    "recovery",
                    &source,
                    context.config.recovery_rate(),
                )
                .await?;
                let stub = index::stub(
                    env,
                    context.namespace(),
                    &format!("ticket:{}", store::ticket_text(&r.ticket_hash)),
                )?;
                let Answer::Owner { household, .. } = index::ask(&stub, &Op::Owner).await? else {
                    return Err(failed("the index answered something else"));
                };
                match household {
                    Some(h) => owner = Some(h),
                    // No household to ask: the rules answer over an empty storage, which knows no ticket.
                    None => {
                        let r = r.clone();
                        let answer =
                            MemoryStorage::new().transact(&mut |tx| rules::lookup_recovery(tx, &r));
                        let (status, body) = encode(answer);
                        return to_response(respond(status, body));
                    }
                }
            }
            _ => {}
        }
        owner
            .or(call.household())
            .ok_or_else(|| failed("no household to send it to"))?
    };
    // From here the object counts the copy passed on to it.
    let passed_on = js_sys::Uint8Array::from(&body[..]);
    drop(body);
    drop(room);
    forward(env, &context, household, owner, path, &req, passed_on).await
}

/// Validates and forwards a `GET /v1/watch` WebSocket upgrade to the household's Durable Object.
async fn front_watch(req: &Request, env: &Env) -> std::result::Result<Response, MailboxError> {
    if req.method() != Method::Get {
        return Err(bad("watch is a GET WebSocket upgrade"));
    }
    let is_ws = req
        .headers()
        .get("Upgrade")
        .ok()
        .flatten()
        .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
    if !is_ws {
        return Err(bad("watch requires Upgrade: websocket"));
    }
    let (context, source) = Context::for_request(req, env)?;
    let protocol_header = req.headers().get(HEADER_PROTOCOL).ok().flatten();
    context.config.check_gate(protocol_header.as_deref())?;
    edge_limit(
        env,
        EDGE_SIGNED_BINDING,
        &source,
        context.now,
        EDGE_PERIOD_MS,
    )
    .await?;
    let header = |name: &str| {
        req.headers()
            .get(name)
            .ok()
            .flatten()
            .ok_or_else(|| bad(format!("missing header {name}")))
    };
    let watch = WatchAuth::from_headers(
        &header(HEADER_HOUSEHOLD)?,
        &header(HEADER_DEVICE)?,
        &header(HEADER_AT)?,
        &header(HEADER_NONCE)?,
        &header(HEADER_SIGNATURE)?,
    )
    .map_err(|e| bad(format!("headers: {e}")))?;

    let headers = Headers::new();
    let set = |name: &str, value: &str| {
        headers
            .set(name, value)
            .map_err(|_| failed("couldn't write a header"))
    };
    for (name, value) in context.headers()? {
        set(name, &value)?;
    }
    set("Upgrade", "websocket")?;
    set(HOUSEHOLD_HEADER, &watch.household.to_text())?;
    for name in [
        HEADER_HOUSEHOLD,
        HEADER_DEVICE,
        HEADER_AT,
        HEADER_NONCE,
        HEADER_SIGNATURE,
        HEADER_APP,
    ] {
        if let Some(v) = req.headers().get(name).ok().flatten() {
            set(name, &v)?;
        }
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers);
    let inner = Request::new_with_init(&format!("https://household.internal{WATCH_PATH}"), &init)
        .map_err(|_| failed("couldn't make the request"))?;
    let namespace = env
        .durable_object("HOUSEHOLD")
        .map_err(|_| failed("no household binding"))?;
    let stub = namespace
        .id_from_name(&watch.household.to_text())
        .and_then(|id| id.get_stub())
        .map_err(|_| failed("no household object"))?;
    stub.fetch_with_request(inner)
        .await
        .map_err(|_| failed("the household didn't answer"))
}

/// Counts one try from `source` at `kind`, or refuses it with when to try again.
async fn rate(
    env: &Env,
    context: &Context,
    kind: &str,
    source: &str,
    (attempts, window): (u32, i64),
) -> std::result::Result<(), MailboxError> {
    let stub = index::stub(env, context.namespace(), &format!("rate:{kind}:{source}"))?;
    match index::ask(
        &stub,
        &Op::Rate {
            at: context.now,
            attempts,
            window,
        },
    )
    .await?
    {
        Answer::Rate { retry_after: None } => Ok(()),
        Answer::Rate {
            retry_after: Some(ms),
        } => {
            let retry_after = homefellow_protocol::Moment::from_millis(ms)
                .map_err(|_| failed("a time outside the moments allowed"))?;
            Err(MailboxError::TooManyTries { retry_after })
        }
        _ => Err(failed("the index answered something else")),
    }
}

/// Hands the request to its household's object, with only the headers it needs.
async fn forward(
    env: &Env,
    context: &Context,
    household: HouseholdId,
    owner: Option<HouseholdId>,
    path: &str,
    req: &Request,
    body: js_sys::Uint8Array,
) -> std::result::Result<Response, MailboxError> {
    let headers = Headers::new();
    let set = |name: &str, value: &str| {
        headers
            .set(name, value)
            .map_err(|_| failed("couldn't write a header"))
    };
    for (name, value) in context.headers()? {
        set(name, &value)?;
    }
    set(HOUSEHOLD_HEADER, &household.to_text())?;
    if let Some(o) = owner {
        set(OWNER_HEADER, &o.to_text())?;
    }
    for name in [
        HEADER_DEVICE,
        HEADER_AT,
        HEADER_NONCE,
        HEADER_SIGNATURE,
        HEADER_APP,
    ] {
        if let Some(v) = req.headers().get(name).ok().flatten() {
            set(name, &v)?;
        }
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(body.into()));
    let inner = Request::new_with_init(&format!("https://household.internal{path}"), &init)
        .map_err(|_| failed("couldn't make the request"))?;
    let namespace = env
        .durable_object("HOUSEHOLD")
        .map_err(|_| failed("no household binding"))?;
    let stub = namespace
        .id_from_name(&household.to_text())
        .and_then(|id| id.get_stub())
        .map_err(|_| failed("no household object"))?;
    stub.fetch_with_request(inner)
        .await
        .map_err(|_| failed("the household didn't answer"))
}
