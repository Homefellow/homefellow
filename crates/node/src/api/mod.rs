//! The hub's API: one small HTTP server (`[api] bind`), off unless `[api] enabled = true`.
//!
//! | Request | Who may ask | Answer |
//! |---|---|---|
//! | `GET /healthz` | anyone | `200 ok` |
//! | `GET /api/v1/photos/…` | a device of the household, its request signed ([`crate::hub_auth`]); people and search not a family screen | sealed photos, people and search ([`photos`]) |
//! | `POST /api/v1/ask/jobs`, `GET /api/v1/ask/jobs[/<id>]` | a device of the household, its request signed and its question sealed | sealed questions and answers ([`ask`]) |
//! | `GET /api/v1/{today,home,lists,todos,contacts}` | a token allowed `read:…` | JSON ([`rest`]) |
//! | `POST /api/v1/lists/…`, `POST /api/v1/todos…` | a token allowed `write:…`, and `[writes]` on | JSON ([`rest`]) |
//! | `POST /mcp` | a token allowed `read:mcp` | MCP over JSON-RPC 2.0 ([`mcp`]) |
//!
//! The tunnel ([`crate::tunnel`]) answers through [`route_device`]: only the routes household devices sign for
//! (photos and Ask), never `/healthz`, the token API or the MCP server; the same nonces are remembered either way,
//! so a request seen on the LAN can't be made again through the tunnel.
//!
//! Tokens are printed once by `homefellow-node api-token`; `node.toml` keeps each one's salted SHA-256 (under a
//! context of its own, so a console token's hash is never an API token's), its name and its scopes. A write needs
//! the token's scope, the hub's own `[writes]` guardrail, and a grown-up's say (`device_settings.node_write_*`).

pub mod ask;
pub mod mcp;
pub mod photos;
pub mod rest;

use std::net::SocketAddr;
use std::sync::Arc;

use rand_core::{OsRng, RngCore};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use homefellow_protocol::{DeviceId, KeyRing};

use crate::ask::AskJobs;
use crate::config::{ApiTokenConfig, NodeConfig, WritesConfig};
use crate::connectors::immich::ImmichBridge;
use crate::connectors::{ApiHealth, TokenHealth};
use crate::context::HubContext;
use crate::http::{Limits, Request, Response, Server};
use crate::hub_auth::{
    self, NonceCache, Refusal, Verified, HEADER_HUB_TIME, HEADER_KEY, SEALED_CONTENT_TYPE,
};
use crate::NodeResult;

const HASH_PREFIX: &str = "sha256";
const HASH_CONTEXT: &[u8] = b"homefellow-node/api-token/v1\n";
/// What every API token starts with, so one is easy to spot (and to keep out of logs).
pub const TOKEN_PREFIX: &str = "hfapi_";
/// The largest request body the API reads: an MCP call or a few list items.
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// A new API token and the hash `node.toml` keeps for it (`sha256:<salt>:<hash>`).
pub fn new_token() -> (Zeroizing<String>, String) {
    let mut raw = [0u8; 24];
    OsRng.fill_bytes(&mut raw);
    let token = Zeroizing::new(format!("{TOKEN_PREFIX}{}", hex::encode(raw)));
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let hash = hash_token(&token, &salt);
    (token, hash)
}

fn digest(token: &str, salt: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(HASH_CONTEXT);
    h.update(salt);
    h.update(token.as_bytes());
    h.finalize().into()
}

/// A token's salted hash, as `node.toml` keeps it.
pub fn hash_token(token: &str, salt: &[u8]) -> String {
    format!(
        "{HASH_PREFIX}:{}:{}",
        hex::encode(salt),
        hex::encode(digest(token, salt))
    )
}

fn parse_hash(stored: &str) -> Option<(Vec<u8>, [u8; 32])> {
    let mut parts = stored.trim().split(':');
    let (Some(HASH_PREFIX), Some(salt), Some(hash), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let salt = hex::decode(salt).ok().filter(|s| s.len() >= 16)?;
    let mut h = [0u8; 32];
    hex::decode_to_slice(hash, &mut h).ok()?;
    Some((salt, h))
}

/// Whether `stored` is a token hash this build reads.
pub fn is_token_hash(stored: &str) -> bool {
    parse_hash(stored).is_some()
}

/// Whether `token` is the one `stored` was made from, compared in constant time.
pub fn verify_token(token: &str, stored: &str) -> bool {
    let Some((salt, want)) = parse_hash(stored) else {
        return false;
    };
    digest(token.trim(), &salt).ct_eq(&want).into()
}

/// What the API works with.
pub struct ApiState {
    /// The household, the keys, the loop.
    pub ctx: Arc<HubContext>,
    /// The tokens it takes.
    pub tokens: Vec<ApiTokenConfig>,
    /// What the hub may write.
    pub writes: WritesConfig,
    /// The Immich photo bridge, when it runs.
    pub photos: Option<Arc<ImmichBridge>>,
    /// Ask on the hub, when it runs.
    pub ask: Option<Arc<AskJobs>>,
    /// The household devices' request nonces seen lately, over HTTP and the tunnel alike.
    pub nonces: NonceCache,
}

impl ApiState {
    /// The state `node.toml` gives, over `ctx`.
    pub fn from_config(
        cfg: &NodeConfig,
        ctx: Arc<HubContext>,
        photos: Option<Arc<ImmichBridge>>,
    ) -> ApiState {
        ApiState {
            ctx,
            tokens: cfg.api_tokens.clone(),
            writes: cfg.writes,
            photos,
            ask: None,
            nonces: NonceCache::default(),
        }
    }

    /// The same, answering Ask's questions with `ask`.
    pub fn with_ask(mut self, ask: Option<Arc<AskJobs>>) -> ApiState {
        self.ask = ask;
        self
    }

    fn refused(&self) {
        self.ctx.health().update(|h| {
            if let Some(a) = h.connectors.api.as_mut() {
                a.refused += 1;
            }
        });
    }
}

/// A request one of the household's devices signed, checked ([`hub_auth::verify_request`]): who sent it, what its
/// answer is bound to, and the hub's own id and the household keys its answer is sealed with.
pub struct Signed {
    /// The device, and what the answer is bound to.
    pub verified: Verified,
    /// The hub's own device id.
    pub hub: DeviceId,
    /// The household keys the hub holds.
    pub keys: KeyRing,
}

/// Checks a request signed by one of the household's devices: `503` while the hub isn't in a household; `401`
/// (with the hub's time, for a stale one), `403` or `429` saying briefly why it's refused.
pub fn verify_signed(state: &ApiState, req: &Request) -> Result<Signed, Response> {
    let ctx = &state.ctx;
    let (members, hub, keys) = match (ctx.members(), ctx.device_id(), ctx.key_ring()) {
        (Ok(Some(m)), Ok(h), Ok(k)) if k.current().is_some() => (m, h, k),
        _ => {
            return Err(Response::error(
                503,
                "the hub isn't part of a household yet",
            ))
        }
    };
    match hub_auth::verify_request(req, &hub, &members, ctx.now(), &state.nonces) {
        Ok(verified) => Ok(Signed {
            verified,
            hub,
            keys,
        }),
        Err(refusal) => {
            state.refused();
            let mut r = Response::error(refusal.status(), &refusal.to_string());
            if let Refusal::Stale(now) = refusal {
                r = r.with(HEADER_HUB_TIME, now.to_text());
            }
            if refusal.status() == 401 {
                r = r.with("WWW-Authenticate", "Homefellow-Signature");
            }
            Err(r)
        }
    }
}

/// `body` (of `content_type`) sealed as the answer to `signed`, with `status`; `503` if it can't be.
pub fn sealed_answer(signed: &Signed, status: u16, content_type: &str, body: &[u8]) -> Response {
    match hub_auth::seal_response(
        &signed.keys,
        &signed.hub,
        &signed.verified,
        content_type,
        body,
    ) {
        Ok(sealed) => Response::new(status, SEALED_CONTENT_TYPE, sealed.body)
            .with(HEADER_KEY, sealed.key_number.to_string()),
        Err(e) => Response::error(503, &e.to_string()),
    }
}

/// Which of the hub's writes a request asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteKind {
    /// Adding to a list, ticking an item.
    Lists,
    /// Adding a to-do, marking one done.
    Todos,
}

/// The token a request carries (`Authorization: Bearer <token>`), if it's one of the hub's and is allowed
/// `scope`. A missing or wrong token is `401`; one that isn't allowed is `403`.
pub fn authorize<'a>(
    state: &'a ApiState,
    req: &Request,
    scope: &str,
) -> Result<&'a ApiTokenConfig, Response> {
    let given = req
        .header("authorization")
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(|t| Zeroizing::new(t.trim().to_owned()));
    let Some(given) = given else {
        state.refused();
        return Err(
            Response::error(401, "an API token is needed (Authorization: Bearer …)")
                .with("WWW-Authenticate", "Bearer"),
        );
    };
    // Every token is checked, so the time taken doesn't say which one matched.
    let mut found = None;
    for t in &state.tokens {
        if verify_token(&given, &t.hash) && found.is_none() {
            found = Some(t);
        }
    }
    let Some(token) = found else {
        state.refused();
        return Err(
            Response::error(401, "that isn't one of this hub's API tokens")
                .with("WWW-Authenticate", "Bearer error=\"invalid_token\""),
        );
    };
    if !token.scopes.iter().any(|s| s == scope) {
        state.refused();
        return Err(Response::error(
            403,
            &format!("this token isn't allowed {scope}; make one that is with `homefellow-node api-token`"),
        ));
    }
    Ok(token)
}

/// Whether the hub may make this kind of write: its own guardrail (`[writes]`) and a grown-up's say
/// (`device_settings.node_write_*`). A hub the household doesn't know as its home hub (a grown-up said it isn't
/// one: `node = false`) writes nothing through the API, failing closed. `403` saying which to turn on if not; the
/// household's door refuses it anyway.
pub fn writes_allowed(state: &ApiState, kind: WriteKind) -> Result<(), Response> {
    let (on, name) = match kind {
        WriteKind::Lists => (state.writes.lists, "lists"),
        WriteKind::Todos => (state.writes.todos, "todos"),
    };
    if !on {
        state.refused();
        return Err(Response::error(
            403,
            &format!(
                "this hub doesn't write {name}; set [writes] {name} = true in node.toml and restart it"
            ),
        ));
    }
    let household = match state.ctx.household_writes() {
        Ok(h) => h,
        Err(_) => {
            return Err(Response::error(
                503,
                "the hub can't read the household just now",
            ))
        }
    };
    let Some(household) = household else {
        state.refused();
        return Err(Response::error(
            403,
            &format!(
                "the household doesn't know this hub as its home hub, so it writes no {name}; a grown-up makes it \
                 the home hub on their phone (Settings, then Devices)"
            ),
        ));
    };
    let allowed = match kind {
        WriteKind::Lists => household.lists,
        WriteKind::Todos => household.todos,
    };
    if allowed {
        return Ok(());
    }
    state.refused();
    Err(Response::error(
        403,
        &format!(
            "a grown-up hasn't let this hub write {name} yet; they turn it on for the home hub on their phone \
             (Settings, then Devices)"
        ),
    ))
}

/// A JSON body, or `400` saying what's wrong with it.
pub fn json_body<T: DeserializeOwned>(req: &Request) -> Result<T, Response> {
    if let Some(ct) = req.header("content-type") {
        if !ct.starts_with("application/json") {
            return Err(Response::error(
                415,
                "send JSON (Content-Type: application/json)",
            ));
        }
    }
    serde_json::from_slice(&req.body)
        .map_err(|e| Response::error(400, &format!("the body isn't what's expected: {e}")))
}

/// The running API. Stops when [`ApiServer::stop`] is called or it's dropped.
pub struct ApiServer {
    server: Server,
    state: Arc<ApiState>,
}

impl std::fmt::Debug for ApiServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiServer")
            .field("server", &self.server)
            .finish_non_exhaustive()
    }
}

impl ApiServer {
    /// Listens on `bind` and serves the API.
    pub fn start(bind: &str, state: ApiState) -> NodeResult<ApiServer> {
        ApiServer::start_shared(bind, Arc::new(state))
    }

    /// Listens on `bind` and serves the API with `state`, shared with the tunnel (and so its nonces).
    pub fn start_shared(bind: &str, state: Arc<ApiState>) -> NodeResult<ApiServer> {
        let tokens = state
            .tokens
            .iter()
            .map(|t| TokenHealth {
                name: t.name.clone(),
                scopes: t.scopes.clone(),
            })
            .collect();
        let writes = state.writes;
        let limits = Limits {
            max_body_bytes: MAX_BODY_BYTES,
            max_connections: 32,
            ..Limits::default()
        };
        let handler = {
            let state = state.clone();
            Arc::new(move |req: &Request| route(&state, req))
        };
        let server = Server::start(bind, "hub API", limits, handler)?;
        let addr = server.addr().to_string();
        state.ctx.health().update(|h| {
            h.connectors.writes.set_local(writes);
            h.connectors.api = Some(ApiHealth {
                bind: addr,
                tokens,
                requests: 0,
                refused: 0,
            });
        });
        Ok(ApiServer { server, state })
    }

    /// Where it listens.
    pub fn addr(&self) -> SocketAddr {
        self.server.addr()
    }

    /// What it works with, for the tunnel to share.
    pub fn state(&self) -> &Arc<ApiState> {
        &self.state
    }

    /// Stops taking connections.
    pub fn stop(self) {
        self.server.stop();
    }
}

fn route(state: &ApiState, req: &Request) -> Response {
    state.ctx.health().update(|h| {
        if let Some(a) = h.connectors.api.as_mut() {
            a.requests += 1;
        }
    });
    let path = req.path.as_str();
    if path == "/healthz" {
        return match req.method.as_str() {
            "GET" | "HEAD" => Response::text(200, "ok"),
            _ => Response::text(405, "Method Not Allowed").with("Allow", "GET"),
        };
    }
    if let Some(answer) = device_routes(state, req) {
        return answer;
    }
    if path == "/mcp" {
        return mcp::route(state, req);
    }
    if path.starts_with("/api/v1/") {
        return rest::route(state, req);
    }
    Response::error(404, "there's nothing here")
}

/// The routes household devices sign for, if `req` is for one.
fn device_routes(state: &ApiState, req: &Request) -> Option<Response> {
    let path = req.path.as_str();
    if path.starts_with("/api/v1/photos/") {
        return Some(photos::route(state, req));
    }
    if path == "/api/v1/ask/jobs" || path.starts_with("/api/v1/ask/jobs/") {
        return Some(ask::route(state, req));
    }
    None
}

/// Answers a request that came through the tunnel: only the routes household devices sign for (photos and Ask);
/// anything else is `404`, as if it weren't there.
pub fn route_device(state: &ApiState, req: &Request) -> Response {
    device_routes(state, req).unwrap_or_else(|| {
        Response::error(
            404,
            "only the household's photos and Ask are reached through the tunnel",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_tokens_check_against_their_own_salted_hash_only() {
        let (token, hash) = new_token();
        assert!(token.starts_with(TOKEN_PREFIX));
        assert!(is_token_hash(&hash));
        assert!(!hash.contains(token.as_str()));
        assert!(verify_token(&token, &hash));
        assert!(!verify_token("hfapi_wrong", &hash));
        // A console token's hash, made under the console's context, never passes as an API token's.
        let salt = [7u8; 16];
        let console = crate::ops::hash_token(&token, &salt);
        assert!(is_token_hash(&console), "the same shape");
        assert!(!verify_token(&token, &console));
        assert!(verify_token(&token, &hash_token(&token, &salt)));
    }
}
