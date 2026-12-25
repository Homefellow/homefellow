//! The tunnel (`[tunnel]`): household devices away from home reach the hub's photos and Ask over iroh, with no port
//! forwarding and no VPN. The hub listens on an iroh endpoint whose key it keeps sealed with its other keys
//! ([`crate::keystore::HubItem::TunnelKey`]), so its address, `iroh://<endpoint id>`, stays the same across
//! restarts. A phone dials that key: directly when it can, else through the relay, which carries only QUIC's
//! ciphertext, end to end with the hub's key.
//!
//! Each request is one bidirectional stream carrying the same signed request a phone sends over HTTP, framed with
//! hard size limits (`homefellow_protocol::hub`, ALPN `homefellow/hub/1`), and goes through the same handlers as
//! the API's ([`crate::api::route_device`]): the same signature, member-list, clock and nonce checks (the nonces
//! shared with the API's, so a request seen on the LAN can't be made again here), and the same sealed answers. Only
//! what household devices sign for is reached this way, photos and Ask; never the console, the token API, the MCP
//! server or `/healthz`. At most `max_concurrent` requests are answered at once; more wait for a turn.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use homefellow_protocol::hub::{
    decode_tunnel_request_head, encode_tunnel_response_head, tunnel_head_len,
    tunnel_request_body_len, IrohHubAddress, TunnelRelay, TunnelResponseHead, TUNNEL_ALPN,
};
use iroh::endpoint::{presets, Connection, QuicTransportConfig, RecvStream, SendStream};
use iroh::tls::CaTlsConfig;
use iroh::{Endpoint, RelayMap, RelayMode, RelayUrl, SecretKey};
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, Semaphore};
use zeroize::Zeroizing;

use crate::api::ApiState;
use crate::config::TunnelConfig;
use crate::http::{parse_query, Body, Request, Response};
use crate::{NodeError, NodeResult};

/// How long a stream has to bring its whole request.
const REQUEST_DEADLINE: Duration = Duration::from_secs(10);
/// How long sending one answer may take: a print-size original through a relay.
const ANSWER_DEADLINE: Duration = Duration::from_secs(300);
/// How long sending a refusal or an error may take: a few hundred bytes, so a peer that won't read it can't hold
/// one of the tunnel's request slots for the answer deadline.
const REFUSAL_DEADLINE: Duration = Duration::from_secs(5);
/// How long an idle connection stays open.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// The most connections kept at once; more are refused.
const MAX_CONNECTIONS: usize = 64;
/// How long starting waits for the relay, so the address can be shown.
const ONLINE_WAIT: Duration = Duration::from_secs(3);

/// What the tunnel reports, for the console and `homefellow-node status`: its address and how it's used.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelHealth {
    /// The hub's tunnel address: the one to give a phone. Stays the same across restarts.
    pub address: String,
    /// The same with this run's direct addresses as hints, for a phone on the same network (they change).
    #[serde(default)]
    pub local_address: Option<String>,
    /// Requests answered since starting.
    pub requests: u64,
    /// Requests refused (not signed, not a member's, stale, replayed, not a route the tunnel reaches).
    pub refused: u64,
}

/// The relay `[tunnel]` names, as an address writes it: the first of `relay_urls`, or Homefellow's.
fn relay_choice(cfg: &TunnelConfig) -> TunnelRelay {
    cfg.relay_urls
        .first()
        .and_then(|u| TunnelRelay::parse(u))
        .unwrap_or(TunnelRelay::Default)
}

/// The relays as iroh takes them.
fn relay_mode(cfg: &TunnelConfig) -> NodeResult<RelayMode> {
    let bad =
        |u: &str| NodeError::Config(format!("tunnel.relay_urls: {u:?} isn't a relay's address"));
    let urls: Vec<String> = if cfg.relay_urls.is_empty() {
        vec![homefellow_protocol::hub::DEFAULT_TUNNEL_RELAY.to_owned()]
    } else {
        cfg.relay_urls.clone()
    };
    if matches!(relay_choice(cfg), TunnelRelay::Disabled) {
        return Ok(RelayMode::Disabled);
    }
    let mut parsed = Vec::with_capacity(urls.len());
    for u in &urls {
        parsed.push(u.trim().parse::<RelayUrl>().map_err(|_| bad(u))?);
    }
    Ok(RelayMode::Custom(parsed.into_iter().collect::<RelayMap>()))
}

/// The hub's tunnel address for its key and `[tunnel]`: the endpoint id, and the relay when it isn't Homefellow's.
pub fn address_for(secret: &[u8; 32], cfg: &TunnelConfig) -> IrohHubAddress {
    let id = SecretKey::from_bytes(secret).public();
    IrohHubAddress {
        endpoint: *id.as_bytes(),
        relay: relay_choice(cfg),
        addrs: Vec::new(),
    }
}

/// The running tunnel. Stops when [`TunnelServer::stop`] is called.
pub struct TunnelServer {
    endpoint: Endpoint,
    address: IrohHubAddress,
    local: IrohHubAddress,
    cancel: Arc<Notify>,
    accept: Option<tokio::task::JoinHandle<()>>,
}

impl std::fmt::Debug for TunnelServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TunnelServer")
            .field("address", &self.address.to_text())
            .finish_non_exhaustive()
    }
}

impl TunnelServer {
    /// Listens on iroh with the hub's tunnel key `secret`, answering household devices' requests with `state` (the
    /// API's, shared).
    pub fn start(
        cfg: &TunnelConfig,
        secret: &Zeroizing<[u8; 32]>,
        state: Arc<ApiState>,
    ) -> NodeResult<TunnelServer> {
        let rt = homefellow_near::runtime();
        let key = SecretKey::from_bytes(secret);
        let address = address_for(secret, cfg);
        let bind = match &cfg.bind {
            Some(b) => Some(crate::config::parse_bind("tunnel.bind", b)?),
            None => None,
        };
        let relay = relay_mode(cfg)?;
        let relayed = !matches!(relay, RelayMode::Disabled);
        let endpoint = rt.block_on(async {
            let transport = QuicTransportConfig::builder()
                .max_idle_timeout(Some(
                    IDLE_TIMEOUT
                        .try_into()
                        .map_err(|_| NodeError::Config("the tunnel's idle timeout".into()))?,
                ))
                .build();
            let mut builder = Endpoint::builder(presets::Minimal)
                .secret_key(key)
                .alpns(vec![TUNNEL_ALPN.to_vec()])
                .transport_config(transport)
                .relay_mode(relay)
                .ca_tls_config(CaTlsConfig::embedded());
            if let Some(addr) = bind {
                builder = builder
                    .bind_addr(addr)
                    .map_err(|e| NodeError::Config(format!("tunnel.bind: {e}")))?;
            }
            let endpoint = builder
                .bind()
                .await
                .map_err(|e| NodeError::Config(format!("starting the tunnel: {e}")))?;
            if relayed {
                let _ = tokio::time::timeout(ONLINE_WAIT, endpoint.online()).await;
            }
            Ok::<Endpoint, NodeError>(endpoint)
        })?;
        let loopback = bind.is_some_and(|b| b.ip().is_loopback());
        let addrs: Vec<SocketAddr> =
            homefellow_near::code::useful_addrs(endpoint.addr().ip_addrs().copied(), loopback);
        let local = IrohHubAddress {
            addrs: addrs
                .into_iter()
                .take(homefellow_protocol::hub::MAX_TUNNEL_ADDRS)
                .collect(),
            ..address.clone()
        };
        let cancel = Arc::new(Notify::new());
        let accept = rt.spawn(accept_loop(
            endpoint.clone(),
            state.clone(),
            cancel.clone(),
            cfg.max_concurrent.max(1),
        ));
        state.ctx.health().update(|h| {
            h.connectors.tunnel = Some(TunnelHealth {
                address: address.to_text(),
                local_address: Some(local.to_text()),
                requests: 0,
                refused: 0,
            })
        });
        Ok(TunnelServer {
            endpoint,
            address,
            local,
            cancel,
            accept: Some(accept),
        })
    }

    /// The hub's tunnel address: the one to give a phone.
    pub fn address(&self) -> String {
        self.address.to_text()
    }

    /// The same with this run's direct addresses as hints.
    pub fn local_address(&self) -> String {
        self.local.to_text()
    }

    /// Stops taking connections and closes the ones open.
    pub fn stop(mut self) {
        self.cancel.notify_waiters();
        let rt = homefellow_near::runtime();
        if let Some(a) = self.accept.take() {
            a.abort();
        }
        let endpoint = self.endpoint.clone();
        rt.block_on(async move {
            let _ = tokio::time::timeout(Duration::from_secs(2), endpoint.close()).await;
        });
    }
}

async fn accept_loop(
    endpoint: Endpoint,
    state: Arc<ApiState>,
    cancel: Arc<Notify>,
    max_concurrent: usize,
) {
    let connections = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let requests = Arc::new(Semaphore::new(max_concurrent));
    loop {
        let incoming = tokio::select! {
            _ = cancel.notified() => break,
            inc = endpoint.accept() => match inc {
                Some(i) => i,
                None => break,
            },
        };
        let Ok(permit) = connections.clone().try_acquire_owned() else {
            incoming.refuse();
            continue;
        };
        let (state, requests) = (state.clone(), requests.clone());
        tokio::spawn(async move {
            let _permit = permit;
            let Ok(conn) = incoming.await else {
                return;
            };
            serve_connection(conn, state, requests).await;
        });
    }
}

/// Answers each stream of one connection, each in its turn for a request permit.
async fn serve_connection(conn: Connection, state: Arc<ApiState>, requests: Arc<Semaphore>) {
    while let Ok((send, recv)) = conn.accept_bi().await {
        let Ok(permit) = requests.clone().acquire_owned().await else {
            return;
        };
        let state = state.clone();
        tokio::spawn(async move {
            let _permit = permit;
            serve_stream(send, recv, state).await;
        });
    }
}

/// Reads one request, refusing what's too large before it's read.
async fn read_request(recv: &mut RecvStream) -> Result<Request, u16> {
    let mut prefix = [0u8; 4];
    recv.read_exact(&mut prefix).await.map_err(|_| 400u16)?;
    let n = tunnel_head_len(prefix).map_err(|_| 431u16)?;
    let mut head = vec![0u8; n];
    recv.read_exact(&mut head).await.map_err(|_| 400u16)?;
    let head = decode_tunnel_request_head(&head).map_err(|_| 400u16)?;
    recv.read_exact(&mut prefix).await.map_err(|_| 400u16)?;
    let m = tunnel_request_body_len(prefix).map_err(|_| 413u16)?;
    let mut body = vec![0u8; m];
    recv.read_exact(&mut body).await.map_err(|_| 400u16)?;
    let (path, query) = match head.target.split_once('?') {
        Some((p, q)) => (p.to_owned(), parse_query(q)),
        None => (head.target.clone(), Vec::new()),
    };
    Ok(Request {
        method: head.method,
        target: head.target,
        path,
        query,
        headers: head
            .headers
            .into_iter()
            .map(|(n, v)| (n.to_ascii_lowercase(), v))
            .collect(),
        body,
    })
}

async fn serve_stream(mut send: SendStream, mut recv: RecvStream, state: Arc<ApiState>) {
    let read = tokio::time::timeout(REQUEST_DEADLINE, read_request(&mut recv)).await;
    let response = match read {
        Ok(Ok(req)) => {
            let handler_state = state.clone();
            tokio::task::spawn_blocking(move || crate::api::route_device(&handler_state, &req))
                .await
                .unwrap_or_else(|_| Response::error(500, "the hub couldn't answer that"))
        }
        Ok(Err(status)) => Response::error(status, crate::http::reason(status)),
        Err(_) => Response::error(408, crate::http::reason(408)),
    };
    let refused = matches!(response.status, 400..=499);
    state.ctx.health().update(|h| {
        if let Some(t) = h.connectors.tunnel.as_mut() {
            t.requests += 1;
            if refused {
                t.refused += 1;
            }
        }
    });
    let deadline = write_deadline(response.status);
    let _ = tokio::time::timeout(deadline, write_response(&mut send, response)).await;
}

/// How long writing an answer with `status` may take: an answer's full time, a refusal's or an error's short one.
fn write_deadline(status: u16) -> Duration {
    if status >= 400 {
        REFUSAL_DEADLINE
    } else {
        ANSWER_DEADLINE
    }
}

async fn write_response(send: &mut SendStream, response: Response) -> Result<(), ()> {
    let body = match response.body {
        Body::Bytes(b) => b,
        // The API's routes answer from memory; a file is never sent through the tunnel.
        Body::File(..) => Vec::new(),
    };
    let head = TunnelResponseHead {
        status: response.status,
        headers: response
            .headers
            .iter()
            .map(|(n, v)| ((*n).to_owned(), v.clone()))
            .collect(),
    };
    let start = encode_tunnel_response_head(&head, body.len() as u64).map_err(|_| ())?;
    send.write_all(&start).await.map_err(|_| ())?;
    send.write_all(&body).await.map_err(|_| ())?;
    send.finish().map_err(|_| ())?;
    // Wait for the phone to have read it all before the stream goes.
    let _ = send.stopped().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_and_errors_get_a_short_deadline_to_be_written() {
        assert_eq!(write_deadline(200), ANSWER_DEADLINE);
        assert_eq!(write_deadline(202), ANSWER_DEADLINE);
        assert_eq!(write_deadline(304), ANSWER_DEADLINE);
        for status in [400, 401, 403, 404, 408, 413, 429, 431, 500, 503] {
            assert_eq!(write_deadline(status), REFUSAL_DEADLINE, "{status}");
        }
        assert!(REFUSAL_DEADLINE <= Duration::from_secs(5));
    }

    #[test]
    fn the_address_is_the_keys_and_names_a_relay_only_when_it_isnt_homefellows() {
        let secret = Zeroizing::new([7u8; 32]);
        let id = SecretKey::from_bytes(&secret).public().to_string();
        let cfg = TunnelConfig::default();
        assert_eq!(address_for(&secret, &cfg).to_text(), format!("iroh://{id}"));
        let custom = TunnelConfig {
            relay_urls: vec!["https://relay.example".into()],
            ..TunnelConfig::default()
        };
        assert_eq!(
            address_for(&secret, &custom).to_text(),
            format!("iroh://{id}?relay=https://relay.example")
        );
        let direct = TunnelConfig {
            relay_urls: vec!["none".into()],
            ..TunnelConfig::default()
        };
        assert_eq!(
            address_for(&secret, &direct).to_text(),
            format!("iroh://{id}?relay=none")
        );
        assert!(matches!(relay_mode(&direct).unwrap(), RelayMode::Disabled));
        assert!(matches!(relay_mode(&cfg).unwrap(), RelayMode::Custom(_)));
        // The protocol's default relay is side by side's.
        assert_eq!(
            homefellow_protocol::hub::DEFAULT_TUNNEL_RELAY,
            homefellow_near::DEFAULT_RELAY_URL
        );
    }
}
