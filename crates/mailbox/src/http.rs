//! The mailbox over plain HTTP: each request's fixed path, a `POST` of its JSON, mapped to the same rules.
//!
//! A small reader of its own over `TcpListener`, so nothing is ever sized from what a client claims: the head is
//! read up to a fixed size, a body only once its `Content-Length` is within the configured limit and the method
//! and path are known, and every socket has read and write timeouts and a deadline for the whole request. One
//! request per connection (`Connection: close`). A thread per connection, up to a configured number at once.
//! Logs say which path, the status and how long it took, never a body, a header or an address.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use homefellow_protocol::mailbox::{
    WatchAuth, HEADER_AT, HEADER_DEVICE, HEADER_HOUSEHOLD, HEADER_NONCE, HEADER_PROTOCOL,
    HEADER_SIGNATURE, METHOD, WATCH_METHOD, WATCH_PATH,
};
use homefellow_protocol::{Mailbox, MailboxError};

pub use crate::wire::status_of;
use crate::wire::{bad, encode, known_path, reason, unknown, Call};

use crate::service::MailboxService;
use crate::storage::Storage;
use crate::ws::{self, WatchHub};

/// The most a request's head (request line and headers) may take.
const MAX_HEAD_BYTES: usize = 16 * 1024;
/// The most headers a request may have.
const MAX_HEADERS: usize = 64;
/// After answering, how much of an unread body is read and thrown away so the client sees the answer rather
/// than a reset, and for how long at most.
const DISCARD_BYTES: u64 = 64 * 1024;
const DISCARD_FOR: Duration = Duration::from_millis(200);

/// A running server. Stops when `stop` is called or it is dropped.
pub struct Server {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    active: Arc<AtomicUsize>,
    watchers: Arc<WatchHub>,
    acceptor: Option<JoinHandle<()>>,
    wait_for: Duration,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

/// Whether the server writes a line per request to standard error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logging {
    /// One line per request: path, status, milliseconds.
    On,
    /// Nothing, for tests.
    Off,
}

/// Counts a connection while it is served, even if its thread panics.
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Server {
    /// Serves `service` on `listener`, with the HTTP limits in its `Config`.
    pub fn start<S: Storage + 'static>(
        listener: TcpListener,
        service: Arc<MailboxService<S>>,
        logging: Logging,
    ) -> io::Result<Server> {
        let addr = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let active = Arc::new(AtomicUsize::new(0));
        let max = service.config().http_max_connections.max(1);
        let wait_for = Duration::from_millis(service.config().http_request_ms.saturating_add(1000));
        let watchers = Arc::clone(service.watchers());
        let acceptor = {
            let (stop, active) = (stop.clone(), active.clone());
            std::thread::spawn(move || {
                for conn in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = conn else { continue };
                    // Over the limit, the connection is closed at once rather than queued.
                    if active.fetch_add(1, Ordering::SeqCst) >= max {
                        active.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                    let slot = Slot(active.clone());
                    let service = service.clone();
                    let stop_conn = stop.clone();
                    let spawned = std::thread::Builder::new().spawn(move || {
                        let _slot = slot;
                        serve_connection(&service, stream, logging, &stop_conn);
                    });
                    // If no thread could be made, the closure (and its slot) was dropped with the error.
                    drop(spawned);
                }
            })
        };
        Ok(Server {
            addr,
            stop,
            active,
            watchers,
            acceptor: Some(acceptor),
            wait_for,
        })
    }

    /// Where it listens.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stops taking connections, and waits (up to one request's deadline) for those being served.
    pub fn stop(mut self) {
        self.shut_down();
    }

    fn shut_down(&mut self) {
        let Some(acceptor) = self.acceptor.take() else {
            return;
        };
        self.stop.store(true, Ordering::SeqCst);
        self.watchers.close_all();
        // Wake the acceptor with a connection of our own.
        let wake = match self.addr.ip() {
            IpAddr::V4(ip) if ip.is_unspecified() => {
                SocketAddr::new(Ipv4Addr::LOCALHOST.into(), self.addr.port())
            }
            IpAddr::V6(ip) if ip.is_unspecified() => {
                SocketAddr::new(Ipv6Addr::LOCALHOST.into(), self.addr.port())
            }
            _ => self.addr,
        };
        let _ = TcpStream::connect_timeout(&wake, Duration::from_secs(1));
        let _ = acceptor.join();
        let until = Instant::now() + self.wait_for;
        while self.active.load(Ordering::SeqCst) > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shut_down();
    }
}

/// Why a request couldn't be answered with a refusal: the connection went quiet, closed or failed.
struct Gone;

/// A request as read: either a signed/unsigned POST with JSON body or a `GET /v1/watch` WebSocket upgrade.
enum Incoming {
    Post {
        path: &'static str,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    Watch {
        headers: Vec<(String, String)>,
        leftover: Vec<u8>,
    },
}

fn find_header(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.clone())
}

/// Reads into `buf` once, waiting no longer than the I/O timeout or the request's deadline.
fn read_some(
    stream: &mut TcpStream,
    buf: &mut [u8],
    deadline: Instant,
    io_timeout: Duration,
) -> Result<usize, Gone> {
    let left = deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or(Gone)?;
    stream
        .set_read_timeout(Some(left.min(io_timeout)))
        .map_err(|_| Gone)?;
    loop {
        match stream.read(buf) {
            Ok(0) => return Err(Gone),
            Ok(n) => return Ok(n),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(Gone),
        }
    }
}

fn find_end_of_head(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

/// Reads one request, refusing what it can before reading a body: a head too big, an unknown method or path,
/// a body that isn't plainly sized, or one over the limit.
fn read_request(
    stream: &mut TcpStream,
    config: &crate::Config,
    deadline: Instant,
    io_timeout: Duration,
) -> Result<Result<Incoming, MailboxError>, Gone> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(end) = find_end_of_head(&buf) {
            break end;
        }
        if buf.len() > MAX_HEAD_BYTES {
            return Ok(Err(bad("the request's head is too long")));
        }
        let n = read_some(stream, &mut chunk, deadline, io_timeout)?;
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = match std::str::from_utf8(&buf[..head_end]) {
        Ok(h) => h,
        Err(_) => return Ok(Err(bad("the request's head is not text"))),
    };
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target, version) = (
        first.next().unwrap_or(""),
        first.next().unwrap_or(""),
        first.next().unwrap_or(""),
    );
    if !version.starts_with("HTTP/1.") || first.next().is_some() {
        return Ok(Err(bad("not an HTTP/1 request")));
    }
    let is_watch = target == WATCH_PATH;
    let post_path = if is_watch {
        if method != WATCH_METHOD {
            return Ok(Err(bad("watch is a GET WebSocket upgrade")));
        }
        None
    } else {
        if method != METHOD {
            return Ok(Err(bad("every request is a POST")));
        }
        let Some(path) = known_path(target) else {
            return Ok(Err(unknown(target)));
        };
        Some(path)
    };
    let mut headers = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        if headers.len() >= MAX_HEADERS {
            return Ok(Err(bad("too many headers")));
        }
        let Some((name, value)) = line.split_once(':') else {
            return Ok(Err(bad("a header without a colon")));
        };
        headers.push((name.trim().to_owned(), value.trim().to_owned()));
    }
    let protocol_header = headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(HEADER_PROTOCOL))
        .map(|(_, v)| v.as_str());
    if let Err(e) = config.check_gate(protocol_header) {
        return Ok(Err(e));
    }
    if is_watch {
        let leftover = buf[head_end..].to_vec();
        return Ok(Ok(Incoming::Watch { headers, leftover }));
    }
    let path = post_path.expect("post path checked above");
    if headers
        .iter()
        .any(|(n, _)| n.eq_ignore_ascii_case("transfer-encoding"))
    {
        return Ok(Err(bad("bodies are sent with a Content-Length")));
    }
    let mut length: Option<u64> = None;
    for (_, v) in headers
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case("content-length"))
    {
        let parsed = (!v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            .then(|| v.parse::<u64>().ok())
            .flatten();
        match (parsed, length) {
            (None, _) => return Ok(Err(bad("an unreadable Content-Length"))),
            (Some(n), Some(m)) if n != m => return Ok(Err(bad("two different Content-Lengths"))),
            (Some(n), _) => length = Some(n),
        }
    }
    let length = length.unwrap_or(0);
    // Each path has its own limit: only a file is large.
    let body_limit = crate::wire::body_limit(path, config);
    if length > body_limit {
        return Ok(Err(MailboxError::TooLarge { limit: body_limit }));
    }
    // Within the limit, so this allocation is bounded by configuration, not by the client.
    let length = length as usize;
    let mut body = Vec::with_capacity(length);
    body.extend_from_slice(&buf[head_end..buf.len().min(head_end.saturating_add(length))]);
    while body.len() < length {
        let want = (length - body.len()).min(chunk.len());
        let n = read_some(stream, &mut chunk[..want], deadline, io_timeout)?;
        body.extend_from_slice(&chunk[..n]);
    }
    Ok(Ok(Incoming::Post {
        path,
        headers,
        body,
    }))
}

fn serve_connection<S: Storage>(
    service: &MailboxService<S>,
    mut stream: TcpStream,
    logging: Logging,
    stop: &AtomicBool,
) {
    let started = Instant::now();
    let config = service.config();
    let io_timeout = Duration::from_millis(config.http_io_timeout_ms.max(1));
    let deadline = started + Duration::from_millis(config.http_request_ms.max(1));
    if stream.set_write_timeout(Some(io_timeout)).is_err() || stream.set_nodelay(true).is_err() {
        return;
    }
    let source = stream
        .peer_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "unknown".into());
    let Ok(read) = read_request(&mut stream, config, deadline, io_timeout) else {
        return;
    };
    let (shown, (status, body), retry_after) = match read {
        Ok(Incoming::Watch { headers, leftover }) => match upgrade_watch(service, &headers) {
            Ok((household, device, accept)) => {
                let Ok(writer) = stream.try_clone() else {
                    return;
                };
                let head = format!(
                        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
                    );
                if stream
                    .write_all(head.as_bytes())
                    .and_then(|_| stream.flush())
                    .is_err()
                {
                    return;
                }
                let reg = service.watchers().register(household, device, writer);
                if logging == Logging::On {
                    eprintln!("{WATCH_PATH} 101 {}ms", started.elapsed().as_millis());
                }
                ws::serve_watch_loop(stream, reg, &leftover, stop);
                return;
            }
            Err(e) => (WATCH_PATH, encode::<()>(Err(e)), None),
        },
        Ok(Incoming::Post {
            path,
            headers,
            body,
        }) => (path, answer(service, path, &headers, &body, &source), None),
        Err(e) => {
            let retry_after = match &e {
                MailboxError::Maintenance {
                    retry_after_secs, ..
                } => *retry_after_secs,
                _ => None,
            };
            ("other", encode::<()>(Err(e)), retry_after)
        }
    };
    if logging == Logging::On {
        eprintln!("{shown} {status} {}ms", started.elapsed().as_millis());
    }
    let retry_header = retry_after
        .map(|secs| format!("Retry-After: {secs}\r\n"))
        .unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\n{retry_header}Content-Length: {}\r\nConnection: close\r\n\r\n",
        reason(status),
        body.len()
    );
    if stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(&body))
        .and_then(|_| stream.flush())
        .is_err()
    {
        return;
    }
    // A refused request may leave a body unread; read a little of it, briefly, so closing doesn't reset the
    // connection before the client has read the answer. Bounded in bytes and time, never sized from the client.
    let _ = stream.shutdown(Shutdown::Write);
    if stream.set_read_timeout(Some(DISCARD_FOR)).is_ok() {
        let _ = io::copy(&mut (&mut stream).take(DISCARD_BYTES), &mut io::sink());
    }
}

fn upgrade_watch<S: Storage>(
    service: &MailboxService<S>,
    headers: &[(String, String)],
) -> Result<
    (
        homefellow_protocol::HouseholdId,
        homefellow_protocol::DeviceId,
        String,
    ),
    MailboxError,
> {
    let is_ws =
        find_header(headers, "upgrade").is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
    if !is_ws {
        return Err(bad("watch requires Upgrade: websocket"));
    }
    let key = find_header(headers, "sec-websocket-key")
        .ok_or_else(|| bad("missing header Sec-WebSocket-Key"))?;
    if !ws::valid_ws_key(&key) {
        return Err(bad("invalid Sec-WebSocket-Key"));
    }
    if let Some(ver) = find_header(headers, "sec-websocket-version") {
        if ver.trim() != "13" {
            return Err(bad("watch requires Sec-WebSocket-Version: 13"));
        }
    }
    let req_header = |name: &str| {
        find_header(headers, name).ok_or_else(|| bad(format!("missing header {name}")))
    };
    let watch = WatchAuth::from_headers(
        &req_header(HEADER_HOUSEHOLD)?,
        &req_header(HEADER_DEVICE)?,
        &req_header(HEADER_AT)?,
        &req_header(HEADER_NONCE)?,
        &req_header(HEADER_SIGNATURE)?,
    )
    .map_err(|e| bad(format!("headers: {e}")))?;
    let (household, device) = service.authenticate_watch(&watch)?;
    Ok((household, device, ws::accept_key(&key)))
}

fn answer<S: Storage>(
    service: &MailboxService<S>,
    path: &'static str,
    headers: &[(String, String)],
    body: &[u8],
    source: &str,
) -> (u16, Vec<u8>) {
    let call = match Call::parse(path, &|name| find_header(headers, name), body) {
        Ok(call) => call,
        Err(e) => return encode::<()>(Err(e)),
    };
    match call {
        Call::Start(r) => encode(service.start_from(source, &r)),
        Call::Join(r) => encode(service.join_from(source, &r)),
        Call::LookupRecovery(r) => encode(service.lookup_recovery_from(source, &r)),
        Call::UseRecovery(r) => encode(service.use_recovery_from(source, &r)),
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
