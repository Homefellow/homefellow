//! Direct device-to-device pairing and transfer over iroh, with Homefellow's relay as fallback
//! (docs/formats.md section 16).
//!
//! One carrier for every platform (iOS, Android, Mac, Linux):
//! - Ephemeral iroh Ed25519 key per pairing session (discarded when stopped; never tied to household identity).
//! - No third-party n0 discovery lookup: the QR code carries direct LAN `ip:port` hints plus the relay URL
//!   (defaulting to `https://relay.homefellow.org`).
//! - Before `hello` is sent, the dialer proves it holds the QR code's 16-byte secret via an HMAC-SHA256 knock
//!   bound to both iroh endpoint ids. Wrong or idle connections are dropped without revealing anything.
//! - Inside the stream, the 7-frame protocol carries JSON `say` messages and resumable SHA-256-checked files.
//!
//! Uses a minimal iroh endpoint configuration (`presets::Minimal`, `CaTlsConfig::embedded`, short keep-alive).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;

use iroh::endpoint::{presets, Connection, QuicTransportConfig, RecvStream, SendStream};
use iroh::tls::CaTlsConfig;
use iroh::{Endpoint, RelayMap, RelayMode, SecretKey};
use rand_core::{OsRng, RngCore};
use serde_json::Value as Json;
use tokio::runtime::Runtime;
use tokio::sync::{Mutex, Notify, Semaphore};

pub mod code;
pub mod wire;

pub use code::{qr_matrix, NearCode, QrMatrix, RelayChoice, DEFAULT_RELAY_URL};
pub use wire::{clean_temp, partial_path, ALPN};

/// Keep-alive keeps the QUIC channel open while a person reads the 6-digit code and chooses "Whose is this?".
const KEEP_ALIVE: Duration = Duration::from_secs(2);
/// Idle timeout detects a vanished peer without dropping a paused human.
const IDLE_TIMEOUT: Duration = Duration::from_secs(15);
/// Maximum concurrent incoming connections trying to knock at once.
const MAX_CONCURRENT_KNOCKS: usize = 8;
/// How long an incoming connection has to open its stream and pass the knock.
const KNOCK_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a listener waits on startup for initial relay/address readiness.
const ONLINE_WAIT: Duration = Duration::from_secs(2);
/// Error code sent on QUIC connection close when the knock doesn't match.
const KNOCK_REJECT_CODE: u32 = 1;

/// Shared lightweight Tokio runtime for iroh networking across FFI calls.
pub fn runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("homefellow-near")
            .build()
            .expect("building homefellow-near runtime")
    })
}

/// Why a side-by-side operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NearError {
    InvalidCode,
    NotFound,
    NoOneCame,
    WrongCode,
    Cut { have: u64 },
    Damaged,
    Refused { why: String },
    Declined,
    OtherSide { why: String },
    Failed { message: String },
}

impl NearError {
    pub fn refused(why: impl Into<String>) -> Self {
        Self::Refused { why: why.into() }
    }
}

impl std::fmt::Display for NearError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCode => f.write_str("invalid pairing code"),
            Self::NotFound => f.write_str("other device not found"),
            Self::NoOneCame => f.write_str("no device connected in time"),
            Self::WrongCode => f.write_str("pairing code did not match"),
            Self::Cut { have } => write!(f, "connection cut after {have} bytes"),
            Self::Damaged => f.write_str("received file did not match hash"),
            Self::Refused { why } => write!(f, "refused: {why}"),
            Self::Declined => f.write_str("declined"),
            Self::OtherSide { why } => write!(f, "other side: {why}"),
            Self::Failed { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for NearError {}

/// A whole, SHA-256-verified file received over a [`NearLink`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearReceived {
    pub path: String,
    pub label: String,
    pub sha256: String,
}

/// Options for binding a pairing endpoint.
#[derive(Debug, Clone)]
pub struct EndpointOptions {
    pub relay: RelayChoice,
    /// When true (unit tests), bind loopback only and put loopback hints in the code.
    pub loopback_only: bool,
    /// When true (relay testing), disable IP transports so traffic must use the relay.
    pub relay_only: bool,
    /// Optional custom TLS config for test relays (`CaTlsConfig::insecure_skip_verify()`).
    pub relay_tls: Option<CaTlsConfig>,
}

impl Default for EndpointOptions {
    fn default() -> Self {
        Self {
            relay: RelayChoice::Default,
            loopback_only: false,
            relay_only: false,
            relay_tls: None,
        }
    }
}

async fn bind_endpoint(
    secret: SecretKey,
    alpns: Vec<Vec<u8>>,
    opts: &EndpointOptions,
) -> Result<Endpoint, NearError> {
    let transport = QuicTransportConfig::builder()
        .keep_alive_interval(KEEP_ALIVE)
        .max_idle_timeout(Some(IDLE_TIMEOUT.try_into().map_err(|e| {
            NearError::Failed {
                message: format!("idle timeout: {e}"),
            }
        })?))
        .build();
    let mut builder = Endpoint::builder(presets::Minimal)
        .secret_key(secret)
        .alpns(alpns)
        .transport_config(transport);
    builder = match &opts.relay {
        RelayChoice::Default => {
            let url = code::parse_relay_url(DEFAULT_RELAY_URL)?;
            builder.relay_mode(RelayMode::Custom(RelayMap::from(url)))
        }
        RelayChoice::Custom(u) => {
            let url = code::parse_relay_url(u)?;
            builder.relay_mode(RelayMode::Custom(RelayMap::from(url)))
        }
        RelayChoice::Disabled => builder.relay_mode(RelayMode::Disabled),
    };
    if opts.loopback_only {
        builder = builder
            .bind_addr(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))
            .map_err(|e| NearError::Failed {
                message: format!("binding loopback: {e}"),
            })?;
    }
    if opts.relay_only {
        builder = builder.clear_ip_transports();
    }
    builder = builder.ca_tls_config(opts.relay_tls.clone().unwrap_or_else(CaTlsConfig::embedded));
    builder.bind().await.map_err(|e| NearError::Failed {
        message: format!("starting iroh: {e}"),
    })
}

/// The device showing its QR code and waiting for a member device to connect.
pub struct NearListener {
    /// Kept until handed off to an accepted `NearLink` or closed by `stop()`/`Drop`.
    endpoint: StdMutex<Option<Endpoint>>,
    code: NearCode,
    cancel: Arc<Notify>,
    stopped: AtomicBool,
}

impl NearListener {
    /// Starts listening with a fresh ephemeral iroh key and 16-byte secret.
    pub fn start(opts: EndpointOptions) -> Result<Self, NearError> {
        runtime().block_on(Self::start_async(opts))
    }

    pub async fn start_async(opts: EndpointOptions) -> Result<Self, NearError> {
        let key = SecretKey::generate();
        let mut secret = [0u8; 16];
        OsRng.fill_bytes(&mut secret);
        let endpoint = bind_endpoint(key, vec![ALPN.to_vec()], &opts).await?;
        if !matches!(opts.relay, RelayChoice::Disabled) {
            let _ = tokio::time::timeout(ONLINE_WAIT, endpoint.online()).await;
        }
        let addr = endpoint.addr();
        let addrs = if opts.relay_only {
            Vec::new()
        } else {
            code::useful_addrs(addr.ip_addrs().copied(), opts.loopback_only)
        };
        let code = NearCode {
            key: endpoint.id(),
            secret,
            addrs,
            relay: opts.relay,
        };
        Ok(Self {
            endpoint: StdMutex::new(Some(endpoint)),
            code,
            cancel: Arc::new(Notify::new()),
            stopped: AtomicBool::new(false),
        })
    }

    pub fn code_text(&self) -> String {
        self.code.encode()
    }

    pub fn code(&self) -> &NearCode {
        &self.code
    }

    pub fn secret(&self) -> [u8; 16] {
        self.code.secret
    }

    /// Waits up to `timeout` for a connecting device that presents the valid knock.
    pub fn accept(&self, timeout: Duration) -> Result<NearLink, NearError> {
        runtime().block_on(self.accept_async(timeout))
    }

    pub async fn accept_async(&self, timeout: Duration) -> Result<NearLink, NearError> {
        if self.stopped.load(Ordering::SeqCst) {
            return Err(NearError::NoOneCame);
        }
        let Some(endpoint) = self
            .endpoint
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        else {
            return Err(NearError::NoOneCame);
        };
        let local_id = endpoint.id();
        let secret = self.code.secret;
        let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_KNOCKS));
        let (tx, mut rx) = tokio::sync::mpsc::channel::<(Connection, SendStream, RecvStream)>(1);
        let accept_ep = endpoint.clone();
        let cancel = self.cancel.clone();

        let accept_loop = tokio::spawn(async move {
            loop {
                let incoming = tokio::select! {
                    _ = cancel.notified() => break,
                    inc = accept_ep.accept() => match inc {
                        Some(inc) => inc,
                        None => break,
                    }
                };
                let Ok(permit) = sem.clone().try_acquire_owned() else {
                    drop(incoming);
                    continue;
                };
                let tx = tx.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    let res = tokio::time::timeout(KNOCK_TIMEOUT, async {
                        let conn = incoming.await.ok()?;
                        let remote_id = conn.remote_id();
                        let (mut send, mut recv) = conn.accept_bi().await.ok()?;
                        let mut tag = [0u8; 32];
                        recv.read_exact(&mut tag).await.ok()?;
                        if !wire::verify_knock(&secret, &remote_id, &local_id, &tag) {
                            conn.close(KNOCK_REJECT_CODE.into(), b"knock");
                            return None;
                        }
                        send.write_all(&[0u8]).await.ok()?;
                        Some((conn, send, recv))
                    })
                    .await;
                    if let Ok(Some(ready)) = res {
                        let _ = tx.send(ready).await;
                    }
                });
            }
        });

        let outcome = tokio::select! {
            _ = self.cancel.notified() => Err(NearError::NoOneCame),
            _ = tokio::time::sleep(timeout) => Err(NearError::NoOneCame),
            found = rx.recv() => match found {
                Some((conn, send, recv)) => {
                    // Hand off endpoint ownership to `NearLink` so a later `listener.stop()` or drop never closes it.
                    let handed = self.endpoint.lock().unwrap_or_else(|e| e.into_inner()).take();
                    match handed {
                        Some(ep) => Ok(NearLink::new(ep, conn, send, recv)),
                        None => {
                            conn.close(0u32.into(), b"stopped");
                            Err(NearError::NoOneCame)
                        }
                    }
                }
                None => Err(NearError::NoOneCame),
            }
        };
        accept_loop.abort();
        outcome
    }

    /// Stops listening and wakes any blocked `accept`. Does not close an endpoint already handed off to a `NearLink`.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.cancel.notify_waiters();
        if let Some(ep) = self
            .endpoint
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            runtime().spawn(async move {
                ep.close().await;
            });
        }
    }
}

impl Drop for NearListener {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Dials a device showing `code_text`, proves possession of its secret, and returns the open channel.
pub fn connect(
    code_text: &str,
    timeout: Duration,
    relay_only: bool,
) -> Result<NearLink, NearError> {
    connect_with_tls(code_text, timeout, relay_only, None)
}

pub fn connect_with_tls(
    code_text: &str,
    timeout: Duration,
    relay_only: bool,
    relay_tls: Option<CaTlsConfig>,
) -> Result<NearLink, NearError> {
    runtime().block_on(connect_async(code_text, timeout, relay_only, relay_tls))
}

pub async fn connect_async(
    code_text: &str,
    timeout: Duration,
    relay_only: bool,
    relay_tls: Option<CaTlsConfig>,
) -> Result<NearLink, NearError> {
    let parsed = NearCode::parse(code_text)?;
    let opts = EndpointOptions {
        relay: parsed.relay.clone(),
        loopback_only: false,
        relay_only,
        relay_tls,
    };
    let endpoint = bind_endpoint(SecretKey::generate(), vec![], &opts).await?;
    let target = parsed.endpoint_addr(relay_only)?;
    let dialer_id = endpoint.id();
    let listener_id = parsed.key;

    let res = tokio::time::timeout(timeout, async {
        let conn = endpoint
            .connect(target, ALPN)
            .await
            .map_err(|_| NearError::NotFound)?;
        let (mut send, mut recv) = conn.open_bi().await.map_err(|_| NearError::NotFound)?;
        let tag = wire::knock_tag(&parsed.secret, &dialer_id, &listener_id);
        send.write_all(&tag)
            .await
            .map_err(|_| NearError::WrongCode)?;
        let mut ack = [0u8; 1];
        match recv.read_exact(&mut ack).await {
            Ok(()) if ack[0] == 0 => Ok(NearLink::new(endpoint.clone(), conn, send, recv)),
            _ => Err(NearError::WrongCode),
        }
    })
    .await;

    match res {
        Ok(Ok(link)) => Ok(link),
        Ok(Err(e)) => {
            endpoint.close().await;
            Err(e)
        }
        Err(_) => {
            endpoint.close().await;
            Err(NearError::NotFound)
        }
    }
}

/// An open, authenticated pairing channel between two devices.
pub struct NearLink {
    endpoint: Endpoint,
    conn: Connection,
    send: Mutex<SendStream>,
    recv: Mutex<RecvStream>,
    closed: AtomicBool,
}

impl NearLink {
    fn new(endpoint: Endpoint, conn: Connection, send: SendStream, recv: RecvStream) -> Self {
        Self {
            endpoint,
            conn,
            send: Mutex::new(send),
            recv: Mutex::new(recv),
            closed: AtomicBool::new(false),
        }
    }

    /// Sends a JSON `say` message (must be a JSON object with a `"kind"` string).
    pub fn send_say(&self, json: &str) -> Result<(), NearError> {
        runtime().block_on(async {
            let mut send = self.send.lock().await;
            wire::write_frame(&mut send, &wire::Frame::Say(json.to_owned())).await
        })
    }

    /// Waits for a JSON `say` message of `expected_kind`. Maps `"no"` to `Declined` and `"failed"` to `OtherSide`.
    pub fn recv_say(&self, expected_kind: &str) -> Result<String, NearError> {
        runtime().block_on(async {
            let mut recv = self.recv.lock().await;
            match wire::read_frame(&mut recv).await? {
                wire::Frame::Say(text) => {
                    let j: Json =
                        serde_json::from_str(&text).map_err(|_| NearError::refused("framing"))?;
                    match j.get("kind").and_then(Json::as_str) {
                        Some(k) if k == expected_kind => Ok(text),
                        Some("no") => Err(NearError::Declined),
                        Some("failed") => Err(NearError::OtherSide {
                            why: j.get("why").and_then(Json::as_str).unwrap_or("").to_owned(),
                        }),
                        _ => Err(NearError::refused("framing")),
                    }
                }
                wire::Frame::Refused(why) => Err(NearError::Refused { why }),
                _ => Err(NearError::refused("framing")),
            }
        })
    }

    /// Sends one file from `path`, resuming from where the receiver already holds.
    pub fn send_file<F>(
        &self,
        path: &Path,
        total: u64,
        sha256_hex: &str,
        label: &str,
        cut_after: Option<u64>,
        progress: F,
    ) -> Result<(), NearError>
    where
        F: FnMut(u64, u64),
    {
        let sha: [u8; 32] = hex::decode(sha256_hex)
            .map_err(|_| NearError::Failed {
                message: "bad sha256 hex".into(),
            })?
            .try_into()
            .map_err(|_| NearError::Failed {
                message: "sha256 must be 32 bytes".into(),
            })?;
        runtime().block_on(async {
            let mut send = self.send.lock().await;
            let mut recv = self.recv.lock().await;
            wire::send_file(
                &mut send, &mut recv, path, total, sha, label, cut_after, progress,
            )
            .await
        })
    }

    /// Receives one file into `temp_dir`, checking `max_total` before writing and verifying SHA-256.
    pub fn receive_file<F>(
        &self,
        temp_dir: &Path,
        max_total: u64,
        progress: F,
    ) -> Result<NearReceived, NearError>
    where
        F: FnMut(u64, u64, &str),
    {
        runtime().block_on(async {
            let mut send = self.send.lock().await;
            let mut recv = self.recv.lock().await;
            wire::receive_file(&mut send, &mut recv, temp_dir, max_total, progress).await
        })
    }

    /// `"direct"` when a direct IP path is selected, `"relay"` when relayed, or `"none"`.
    pub fn transport_kind(&self) -> String {
        for p in self.conn.paths().iter() {
            if p.is_selected() {
                return if p.is_relay() { "relay" } else { "direct" }.to_owned();
            }
        }
        "none".to_owned()
    }

    /// Finishes the send stream so buffered frames flush cleanly when idle, then closes the connection and endpoint.
    /// Never blocks on a concurrent `recv_say` / `send_file` / `receive_file`: if a stream is currently in use,
    /// closes the connection immediately to unblock it without deadlocking.
    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(mut send) = self.send.try_lock() {
            let _ = send.finish();
            // Only wait briefly for peer ack when no concurrent reader is blocked waiting to be cancelled.
            if let Ok(_recv) = self.recv.try_lock() {
                runtime().block_on(async {
                    let _ = tokio::time::timeout(Duration::from_millis(300), send.stopped()).await;
                });
            }
        }
        self.conn.close(0u32.into(), b"done");
        let ep = self.endpoint.clone();
        runtime().spawn(async move {
            ep.close().await;
        });
    }

    /// Abruptly drops the connection without waiting for in-flight frames (used to simulate a cut link in tests).
    #[cfg(test)]
    fn abort_for_test(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        self.conn.close(2u32.into(), b"cut");
        let ep = self.endpoint.clone();
        runtime().spawn(async move {
            ep.close().await;
        });
    }
}

impl Drop for NearLink {
    fn drop(&mut self) {
        if !self.closed.swap(true, Ordering::SeqCst) {
            self.conn.close(0u32.into(), b"drop");
            let ep = self.endpoint.clone();
            runtime().spawn(async move {
                ep.close().await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn code_round_trips_and_rejects_bad_input() {
        let key = SecretKey::generate().public();
        let code = NearCode {
            key,
            secret: [7u8; 16],
            addrs: vec!["192.168.1.20:54321".parse().unwrap()],
            relay: RelayChoice::Default,
        };
        let encoded = code.encode();
        assert!(encoded.starts_with("hfnear2:"));
        assert!(
            encoded.len() < 180,
            "code should stay compact for QR: {} chars",
            encoded.len()
        );
        assert_eq!(NearCode::parse(&encoded).unwrap(), code);
        assert_eq!(NearCode::parse(&format!("  {encoded}\n")).unwrap(), code);

        assert_eq!(
            NearCode::parse("hfnear1:hf-abcdefgh:AAAA"),
            Err(NearError::InvalidCode)
        );
        assert_eq!(
            NearCode::parse("https://example.com/join"),
            Err(NearError::InvalidCode)
        );
        assert_eq!(
            NearCode::parse("hfnear2:not-base64!!!"),
            Err(NearError::InvalidCode)
        );
    }

    #[test]
    fn qr_matrix_builds_for_a_code() {
        let key = SecretKey::generate().public();
        let code = NearCode {
            key,
            secret: [3u8; 16],
            addrs: vec!["192.168.1.42:49152".parse().unwrap()],
            relay: RelayChoice::Default,
        };
        let m = qr_matrix(&code.encode()).unwrap();
        assert!(m.size >= 29 && m.size <= 65);
        assert_eq!(m.modules.len(), (m.size * m.size) as usize);
    }

    #[test]
    fn direct_loopback_say_and_file_with_resume() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("copy.sealed");
        let payload: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::File::create(&src)
            .unwrap()
            .write_all(&payload)
            .unwrap();
        let sha_hex = hex::encode(runtime().block_on(wire::hash_file(&src)).unwrap());

        let recv_dir = dir.path().join("recv");

        // Attempt 1: cut after 131072 bytes so a partial file stays on disk.
        let listener1 = NearListener::start(EndpointOptions {
            relay: RelayChoice::Disabled,
            loopback_only: true,
            ..Default::default()
        })
        .unwrap();
        let code1 = listener1.code_text();
        let recv_dir1 = recv_dir.clone();
        let t1 = std::thread::spawn(move || {
            let link = listener1.accept(Duration::from_secs(10)).unwrap();
            assert_eq!(link.transport_kind(), "direct");
            link.send_say(r#"{"kind":"hello","hello":"abc"}"#).unwrap();
            let err = link
                .receive_file(&recv_dir1, 10_000_000, |_, _, _| {})
                .unwrap_err();
            link.close();
            err
        });

        let client1 = connect(&code1, Duration::from_secs(10), false).unwrap();
        let heard = client1.recv_say("hello").unwrap();
        assert!(heard.contains("\"abc\""));
        let send_err = client1
            .send_file(
                &src,
                payload.len() as u64,
                &sha_hex,
                "The Riveras",
                Some(131_072),
                |_, _| {},
            )
            .unwrap_err();
        // Let the chunks sent before the cut arrive before abruptly dropping the connection.
        std::thread::sleep(Duration::from_millis(100));
        client1.abort_for_test();
        assert!(matches!(send_err, NearError::Cut { have } if have >= 131_072));
        let recv_err = t1.join().unwrap();
        assert!(matches!(recv_err, NearError::Cut { have } if have >= 131_072));
        assert!(partial_path(&recv_dir, &sha_hex).exists());

        // Attempt 2: resumes from partial file and completes with matching SHA-256.
        let listener2 = NearListener::start(EndpointOptions {
            relay: RelayChoice::Disabled,
            loopback_only: true,
            ..Default::default()
        })
        .unwrap();
        let code2 = listener2.code_text();
        let first_have = Arc::new(AtomicU64::new(u64::MAX));
        let first_have_c = first_have.clone();
        let recv_dir2 = recv_dir.clone();
        let t2 = std::thread::spawn(move || {
            let link = listener2.accept(Duration::from_secs(10)).unwrap();
            let rec = link
                .receive_file(&recv_dir2, 10_000_000, |have, _, _| {
                    let _ = first_have_c.compare_exchange(
                        u64::MAX,
                        have,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    );
                })
                .unwrap();
            link.close();
            rec
        });

        let client2 = connect(&code2, Duration::from_secs(10), false).unwrap();
        client2
            .send_file(
                &src,
                payload.len() as u64,
                &sha_hex,
                "The Riveras",
                None,
                |_, _| {},
            )
            .unwrap();
        client2.close();

        let rec = t2.join().unwrap();
        assert_eq!(rec.sha256, sha_hex);
        assert_eq!(rec.label, "The Riveras");
        assert!(
            first_have.load(Ordering::SeqCst) >= 131_072,
            "should resume from partial"
        );
        assert_eq!(std::fs::read(&rec.path).unwrap(), payload);
    }

    #[test]
    fn wrong_secret_is_dropped_and_right_device_still_connects() {
        let listener = NearListener::start(EndpointOptions {
            relay: RelayChoice::Disabled,
            loopback_only: true,
            ..Default::default()
        })
        .unwrap();
        let good_code = listener.code_text();
        let mut bad = listener.code().clone();
        bad.secret[0] ^= 0xff;
        let bad_code = bad.encode();

        let t = std::thread::spawn(move || {
            let link = listener.accept(Duration::from_secs(10)).unwrap();
            link.send_say(r#"{"kind":"hello","ok":true}"#).unwrap();
            link.close();
        });

        let bad_err = connect(&bad_code, Duration::from_secs(5), false)
            .err()
            .unwrap();
        assert_eq!(bad_err, NearError::WrongCode);

        let good = connect(&good_code, Duration::from_secs(5), false).unwrap();
        let msg = good.recv_say("hello").unwrap();
        assert!(msg.contains("\"ok\":true"));
        good.close();
        t.join().unwrap();
    }

    #[test]
    fn relay_only_transfer_works_through_local_relay() {
        let (_relay_map, relay_url, _relay) =
            runtime().block_on(async { iroh::test_utils::run_relay_server().await.unwrap() });
        let tls = CaTlsConfig::insecure_skip_verify();

        let listener = NearListener::start(EndpointOptions {
            relay: RelayChoice::Custom(relay_url.to_string()),
            loopback_only: false,
            relay_only: true,
            relay_tls: Some(tls.clone()),
        })
        .unwrap();
        let code = listener.code_text();
        assert!(
            listener.code().addrs.is_empty(),
            "relay_only has no direct hints"
        );

        let t = std::thread::spawn(move || {
            let link = listener.accept(Duration::from_secs(15)).unwrap();
            assert_eq!(link.transport_kind(), "relay");
            link.send_say(r#"{"kind":"hello","via":"relay"}"#).unwrap();
            let reply = link.recv_say("nonce").unwrap();
            link.close();
            reply
        });

        let client = connect_with_tls(&code, Duration::from_secs(15), true, Some(tls)).unwrap();
        assert_eq!(client.transport_kind(), "relay");
        let hello = client.recv_say("hello").unwrap();
        assert!(hello.contains("\"relay\""));
        client
            .send_say(r#"{"kind":"nonce","nonce":"AAAA"}"#)
            .unwrap();
        client.close();

        let reply = t.join().unwrap();
        assert!(reply.contains("\"AAAA\""));
    }

    #[test]
    fn close_while_recv_say_blocked_does_not_deadlock() {
        let listener = NearListener::start(EndpointOptions {
            relay: RelayChoice::Disabled,
            loopback_only: true,
            ..Default::default()
        })
        .unwrap();
        let code = listener.code_text();
        let server_thread = std::thread::spawn(move || {
            let link = listener.accept(Duration::from_secs(10)).unwrap();
            // Keep link open until client closes.
            let _ = link.recv_say("never");
            link.close();
        });

        let client = Arc::new(connect(&code, Duration::from_secs(10), false).unwrap());
        let reader_client = client.clone();
        let reader = std::thread::spawn(move || reader_client.recv_say("hello"));

        // Give reader a moment to enter `recv_say` and lock `recv`.
        std::thread::sleep(Duration::from_millis(50));
        let started = std::time::Instant::now();
        client.close();
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "close() deadlocked or stalled: {:?}",
            started.elapsed()
        );
        let err = reader.join().unwrap().unwrap_err();
        assert!(
            matches!(err, NearError::Cut { .. }),
            "expected Cut, got {err:?}"
        );
        server_thread.join().unwrap();
    }

    #[test]
    fn listener_stop_and_drop_do_not_close_accepted_link() {
        let listener = NearListener::start(EndpointOptions {
            relay: RelayChoice::Disabled,
            loopback_only: true,
            ..Default::default()
        })
        .unwrap();
        let code = listener.code_text();
        let server_thread = std::thread::spawn(move || {
            let link = listener.accept(Duration::from_secs(10)).unwrap();
            // Stopping and dropping the listener AFTER accept must NOT kill the accepted link's endpoint!
            listener.stop();
            drop(listener);
            link.send_say(r#"{"kind":"hello","ok":true}"#).unwrap();
            let reply = link.recv_say("ack").unwrap();
            link.close();
            reply
        });

        let client = connect(&code, Duration::from_secs(10), false).unwrap();
        let hello = client.recv_say("hello").unwrap();
        assert!(hello.contains("\"ok\":true"));
        client.send_say(r#"{"kind":"ack","done":true}"#).unwrap();
        client.close();
        let reply = server_thread.join().unwrap();
        assert!(reply.contains("\"done\":true"));
    }

    #[test]
    fn code_parse_bounds_and_relay_url_validation() {
        // Huge input rejected before allocation.
        let huge = format!("hfnear2:{}", "A".repeat(100_000));
        assert_eq!(NearCode::parse(&huge), Err(NearError::InvalidCode));
        let huge_ws = " ".repeat(100_000);
        assert_eq!(NearCode::parse(&huge_ws), Err(NearError::InvalidCode));

        // Non-loopback http:// relay URLs are rejected; loopback http:// and https:// are allowed.
        assert!(code::parse_relay_url("https://relay.homefellow.org").is_ok());
        assert!(code::parse_relay_url("http://127.0.0.1:3340").is_ok());
        assert!(code::parse_relay_url("http://localhost:3340").is_ok());
        assert!(code::parse_relay_url("http://[::1]:3340").is_ok());
        assert_eq!(
            code::parse_relay_url("http://relay.example.com"),
            Err(NearError::InvalidCode)
        );
        assert_eq!(
            code::parse_relay_url("http://192.168.1.10:3340"),
            Err(NearError::InvalidCode)
        );
    }

    #[test]
    fn send_file_rejects_have_greater_than_total() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("small.bin");
        let payload = b"hello world";
        std::fs::write(&src, payload).unwrap();
        let sha = runtime().block_on(wire::hash_file(&src)).unwrap();

        let listener = NearListener::start(EndpointOptions {
            relay: RelayChoice::Disabled,
            loopback_only: true,
            ..Default::default()
        })
        .unwrap();
        let code = listener.code_text();
        let server_thread = std::thread::spawn(move || {
            let link = listener.accept(Duration::from_secs(10)).unwrap();
            runtime().block_on(async {
                let mut send = link.send.lock().await;
                let mut recv = link.recv.lock().await;
                let _offer = wire::read_frame(&mut recv).await.unwrap();
                // Malicious/buggy receiver claims have > total.
                wire::write_frame(
                    &mut send,
                    &wire::Frame::Ready {
                        have: (payload.len() as u64) + 100,
                    },
                )
                .await
                .unwrap();
                let frame = wire::read_frame(&mut recv).await.unwrap();
                assert!(
                    matches!(frame, wire::Frame::Refused(ref why) if why == "framing"),
                    "expected Refused(framing), got {frame:?}"
                );
            });
            link.close();
        });

        let client = connect(&code, Duration::from_secs(10), false).unwrap();
        let err = client
            .send_file(
                &src,
                payload.len() as u64,
                &hex::encode(sha),
                "test",
                None,
                |_, _| {},
            )
            .unwrap_err();
        assert_eq!(
            err,
            NearError::Refused {
                why: "framing".into()
            }
        );
        client.close();
        server_thread.join().unwrap();
    }
}
