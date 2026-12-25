//! A household's home hub reached from away from home through its tunnel (`iroh://` addresses,
//! `homefellow_protocol::hub`): a QUIC connection over iroh to the hub's own endpoint key — direct when it can be,
//! through a relay that sees only ciphertext when it can't — with no port forwarding and no VPN.
//!
//! Each request is one bidirectional stream carrying the same signed request an HTTP client would send, framed
//! with the protocol crate's hard limits, and the hub's sealed answer comes back on it. This device dials with a
//! key of its own made for this process only (never tied to the household's keys); who it is, the hub learns from
//! each request's signature, as over HTTP. One connection per hub is kept while it's used, and made again when it
//! has closed.
//!
//! Its own small async runtime runs the connections; every call blocks the caller until it's answered or times
//! out, as the HTTP client's do.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use homefellow_protocol::hub::{
    decode_tunnel_response_head, encode_tunnel_request, tunnel_head_len, tunnel_response_body_len,
    HubAnswer, HubCall, HubLink, IrohHubAddress, NoAnswer, TunnelRelay, TunnelRequestHead,
    TUNNEL_ALPN,
};
use iroh::endpoint::{presets, Connection, QuicTransportConfig};
use iroh::tls::CaTlsConfig;
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMap, RelayMode, RelayUrl, SecretKey};

/// How long reaching the hub may take: through a relay, a few round trips across the internet.
pub const TUNNEL_CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// How long an unused connection to a hub stays open.
const IDLE_TIMEOUT: Duration = Duration::from_secs(20);

/// The runtime the tunnel's connections run on: two threads, made the first time a hub is reached this way.
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("homefellow-hub-tunnel")
            .build()
            .expect("building the hub tunnel's runtime")
    })
}

/// Runs `f` to its end on the tunnel's runtime, from any thread (one already inside a runtime too).
fn block_on<T: Send>(f: impl std::future::Future<Output = T> + Send) -> T {
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|s| {
            s.spawn(|| runtime().block_on(f))
                .join()
                .expect("the tunnel's call panicked")
        })
    } else {
        runtime().block_on(f)
    }
}

fn no_answer(why: impl Into<String>) -> NoAnswer {
    NoAnswer(why.into())
}

/// The relay a hub's address names, as iroh takes it.
fn relay_mode(relay: &TunnelRelay) -> Result<RelayMode, NoAnswer> {
    match relay.url() {
        None => Ok(RelayMode::Disabled),
        Some(u) => {
            let url: RelayUrl = u
                .parse()
                .map_err(|_| no_answer("the hub's relay isn't an address"))?;
            Ok(RelayMode::Custom(RelayMap::from(url)))
        }
    }
}

/// A household's home hub reached through its tunnel, implementing the protocol crate's `HubLink` for `iroh://`
/// addresses. Cheap to clone: clones share their connections.
#[derive(Clone)]
pub struct IrohHub {
    inner: Arc<Inner>,
    timeout: Duration,
    response_limit: u64,
}

#[derive(Default)]
struct Inner {
    /// One endpoint for each relay a hub's address has named.
    endpoints: tokio::sync::Mutex<HashMap<String, Endpoint>>,
    /// The open connection to each hub.
    connections: Mutex<HashMap<EndpointId, Connection>>,
}

impl std::fmt::Debug for IrohHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IrohHub")
            .field("timeout", &self.timeout)
            .field("response_limit", &self.response_limit)
            .finish_non_exhaustive()
    }
}

impl Default for IrohHub {
    fn default() -> Self {
        IrohHub::new(crate::DEFAULT_HUB_TIMEOUT)
    }
}

impl IrohHub {
    /// A client with a timeout on every call (reaching the hub included).
    pub fn new(timeout: Duration) -> Self {
        IrohHub {
            inner: Arc::new(Inner::default()),
            timeout,
            response_limit: crate::DEFAULT_HUB_RESPONSE_LIMIT,
        }
    }

    /// Sets the largest answer this client reads.
    pub fn with_response_limit(mut self, bytes: u64) -> Self {
        self.response_limit = bytes;
        self
    }
}

/// What one call may take.
#[derive(Clone, Copy)]
struct Bounds {
    timeout: Duration,
    response_limit: u64,
}

impl Inner {
    /// The endpoint for `relay`, bound the first time it's needed with a key made for this process only.
    async fn endpoint(&self, relay: &TunnelRelay) -> Result<Endpoint, NoAnswer> {
        let name = relay.url().unwrap_or("none").to_owned();
        let mut endpoints = self.endpoints.lock().await;
        if let Some(e) = endpoints.get(&name) {
            return Ok(e.clone());
        }
        let transport = QuicTransportConfig::builder()
            .max_idle_timeout(Some(
                IDLE_TIMEOUT
                    .try_into()
                    .map_err(|_| no_answer("the idle timeout"))?,
            ))
            .build();
        let endpoint = Endpoint::builder(presets::Minimal)
            .secret_key(SecretKey::generate())
            .transport_config(transport)
            .relay_mode(relay_mode(relay)?)
            .ca_tls_config(CaTlsConfig::embedded())
            .bind()
            .await
            .map_err(|e| no_answer(format!("starting iroh: {e}")))?;
        endpoints.insert(name, endpoint.clone());
        Ok(endpoint)
    }

    /// The open connection to the hub at `address` (when `reuse` allows one), or a new one; and whether it was
    /// one kept from before.
    async fn connection(
        &self,
        address: &IrohHubAddress,
        reuse: bool,
        timeout: Duration,
    ) -> Result<(Connection, bool), NoAnswer> {
        let id = EndpointId::from_bytes(&address.endpoint)
            .map_err(|_| no_answer("the hub's address isn't a key"))?;
        if reuse {
            let kept = self
                .connections
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .get(&id)
                .filter(|c| c.close_reason().is_none())
                .cloned();
            if let Some(c) = kept {
                return Ok((c, true));
            }
        }
        let endpoint = self.endpoint(&address.relay).await?;
        let mut target = EndpointAddr::new(id);
        if let Some(u) = address.relay.url() {
            let url: RelayUrl = u
                .parse()
                .map_err(|_| no_answer("the hub's relay isn't an address"))?;
            target = target.with_relay_url(url);
        }
        for a in &address.addrs {
            target = target.with_ip_addr(*a);
        }
        let conn = tokio::time::timeout(
            timeout.min(TUNNEL_CONNECT_TIMEOUT),
            endpoint.connect(target, TUNNEL_ALPN),
        )
        .await
        .map_err(|_| no_answer("the hub couldn't be reached in time"))?
        .map_err(|e| no_answer(format!("couldn't reach the hub: {e}")))?;
        self.connections
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id, conn.clone());
        Ok((conn, false))
    }

    /// One request on a new stream of `conn`, and its answer.
    async fn exchange(
        conn: &Connection,
        frame: &[u8],
        response_limit: u64,
    ) -> Result<HubAnswer, NoAnswer> {
        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| no_answer(format!("the tunnel closed: {e}")))?;
        let cut = |e: &dyn std::fmt::Display| no_answer(format!("the tunnel was cut: {e}"));
        send.write_all(frame).await.map_err(|e| cut(&e))?;
        send.finish().map_err(|e| cut(&e))?;
        let mut prefix = [0u8; 4];
        recv.read_exact(&mut prefix).await.map_err(|e| cut(&e))?;
        let n = tunnel_head_len(prefix).map_err(|e| no_answer(e.to_string()))?;
        let mut head = vec![0u8; n];
        recv.read_exact(&mut head).await.map_err(|e| cut(&e))?;
        let head = decode_tunnel_response_head(&head).map_err(|e| no_answer(e.to_string()))?;
        let mut len = [0u8; 8];
        recv.read_exact(&mut len).await.map_err(|e| cut(&e))?;
        let len = tunnel_response_body_len(len, response_limit)
            .map_err(|_| no_answer("the hub's answer is larger than this device reads"))?;
        let mut body = vec![0u8; len as usize];
        recv.read_exact(&mut body).await.map_err(|e| cut(&e))?;
        Ok(HubAnswer {
            status: head.status,
            headers: head
                .headers
                .into_iter()
                .map(|(n, v)| (n.to_ascii_lowercase(), v))
                .collect(),
            body,
        })
    }

    async fn send(
        &self,
        address: &IrohHubAddress,
        frame: &[u8],
        b: Bounds,
    ) -> Result<HubAnswer, NoAnswer> {
        // A kept connection may have gone quiet underneath (the phone changed networks): one more try on a new
        // one. A request that failed on a new connection isn't tried again.
        let late = || no_answer("the hub didn't answer in time");
        let (conn, kept) = self.connection(address, true, b.timeout).await?;
        match tokio::time::timeout(b.timeout, Self::exchange(&conn, frame, b.response_limit)).await
        {
            Ok(Ok(answer)) => return Ok(answer),
            Ok(Err(e)) if !kept => return Err(e),
            Ok(Err(_)) => {}
            Err(_) => return Err(late()),
        }
        let (conn, _) = self.connection(address, false, b.timeout).await?;
        tokio::time::timeout(b.timeout, Self::exchange(&conn, frame, b.response_limit))
            .await
            .map_err(|_| late())?
    }
}

impl HubLink for IrohHub {
    fn send(&self, call: &HubCall<'_>) -> Result<HubAnswer, NoAnswer> {
        let address = IrohHubAddress::parse(call.hub_url)
            .ok_or_else(|| no_answer("not a home hub's tunnel address (iroh://…)"))?;
        let head = TunnelRequestHead {
            method: call.method.to_owned(),
            target: call.target.to_owned(),
            headers: call
                .headers
                .iter()
                .map(|(n, v)| ((*n).to_owned(), v.clone()))
                .collect(),
        };
        let frame =
            encode_tunnel_request(&head, call.body).map_err(|e| no_answer(e.to_string()))?;
        let inner = self.inner.clone();
        let bounds = Bounds {
            timeout: self.timeout,
            response_limit: self.response_limit,
        };
        block_on(async move { inner.send(&address, &frame, bounds).await })
    }
}
