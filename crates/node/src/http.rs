//! The hub's two small HTTP servers (the console and the hub's API) share this: one request per connection, a
//! thread per connection up to a limit, a deadline for each request, and nothing read past a set size — the same
//! shape as the mailbox's own server. And the one blocking client the connectors use to reach Immich, calendar
//! feeds and webhooks.

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::{NodeError, NodeResult};

/// How much of a request a server reads, and how long it waits.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The request line and headers, in bytes.
    pub max_head_bytes: usize,
    /// How many headers.
    pub max_headers: usize,
    /// The body, in bytes.
    pub max_body_bytes: usize,
    /// How many connections are served at once; more are dropped.
    pub max_connections: usize,
    /// How long one read or write may wait.
    pub io_timeout: Duration,
    /// How long reading a whole request may take.
    pub deadline: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_head_bytes: 16 * 1024,
            max_headers: 64,
            max_body_bytes: 8 * 1024,
            max_connections: 16,
            io_timeout: Duration::from_secs(5),
            deadline: Duration::from_secs(10),
        }
    }
}

pub use homefellow_protocol::hub_auth::{form_decode, parse_query, path_decode, Request};

/// A response's body: bytes, or a file of a known length.
pub enum Body {
    /// Bytes in memory.
    Bytes(Vec<u8>),
    /// A file, sent as it is read.
    File(std::fs::File, u64),
}

/// A response.
pub struct Response {
    /// The status code.
    pub status: u16,
    /// Headers besides the length and the security headers every response carries.
    pub headers: Vec<(&'static str, String)>,
    /// The body.
    pub body: Body,
}

impl Response {
    /// A response with a body of `content_type`.
    pub fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Response {
        Response {
            status,
            headers: vec![("Content-Type", content_type.to_owned())],
            body: Body::Bytes(body.into()),
        }
    }
    /// Plain text, with a newline.
    pub fn text(status: u16, body: &str) -> Response {
        Response::new(status, "text/plain; charset=utf-8", format!("{body}\n"))
    }
    /// JSON.
    pub fn json(status: u16, v: &impl serde::Serialize) -> Response {
        let body = serde_json::to_vec_pretty(v).unwrap_or_else(|_| b"{}".to_vec());
        Response::new(status, "application/json", body)
    }
    /// `{"error": message}` with the status.
    pub fn error(status: u16, message: &str) -> Response {
        Response::json(status, &serde_json::json!({ "error": message }))
    }
    /// The same with one more header.
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Response {
        self.headers.push((name, value.into()));
        self
    }
    /// The body's bytes, when in memory (for tests).
    pub fn bytes(&self) -> Option<&[u8]> {
        match &self.body {
            Body::Bytes(b) => Some(b),
            Body::File(..) => None,
        }
    }
}

/// The reason phrase for a status.
pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        303 => "See Other",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        409 => "Conflict",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Internal Server Error",
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Reads one request within `limits`, or the status to refuse it with.
pub fn read_request(stream: &mut impl Read, limits: &Limits) -> Result<Request, u16> {
    let started = Instant::now();
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if started.elapsed() > limits.deadline {
            return Err(408);
        }
        let n = stream.read(&mut chunk).map_err(|_| 408u16)?;
        if n == 0 {
            return Err(400);
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > limits.max_head_bytes {
            return Err(431);
        }
    };
    if head_end > limits.max_head_bytes {
        return Err(431);
    }
    let head = std::str::from_utf8(&buf[..head_end]).map_err(|_| 400u16)?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Err(400);
    };
    if !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(400);
    }
    let mut headers = Vec::new();
    for line in lines {
        if headers.len() >= limits.max_headers {
            return Err(431);
        }
        let (name, value) = line.split_once(':').ok_or(400u16)?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    if headers
        .iter()
        .any(|(n, v)| n == "transfer-encoding" && !v.eq_ignore_ascii_case("identity"))
    {
        // Only a body with a length is read.
        return Err(411);
    }
    let length: usize = match headers.iter().find(|(n, _)| n == "content-length") {
        Some((_, v)) => v.parse().map_err(|_| 400u16)?,
        None => 0,
    };
    if length > limits.max_body_bytes {
        return Err(413);
    }
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < length {
        if started.elapsed() > limits.deadline {
            return Err(408);
        }
        let n = stream.read(&mut chunk).map_err(|_| 408u16)?;
        if n == 0 {
            return Err(400);
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, parse_query(q)),
        None => (target, Vec::new()),
    };
    Ok(Request {
        method: method.to_owned(),
        target: target.to_owned(),
        path: path.to_owned(),
        query,
        headers,
        body,
    })
}

/// Text percent-encoded for a URL's path or query (everything but unreserved characters).
pub fn encode(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// The headers every response from the hub carries.
const SECURITY_HEADERS: &str = "Connection: close\r\nCache-Control: no-store\r\n\
     X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\n\
     Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; \
     frame-ancestors 'none'\r\n";

/// Writes a response, whole.
pub fn write_response(stream: &mut impl Write, r: Response) -> std::io::Result<()> {
    let length = match &r.body {
        Body::Bytes(b) => b.len() as u64,
        Body::File(_, n) => *n,
    };
    let mut head = format!("HTTP/1.1 {} {}\r\n", r.status, reason(r.status));
    for (n, v) in &r.headers {
        // A value is ours or checked text; a line break in one would start another header.
        let v: String = v.chars().filter(|c| *c != '\r' && *c != '\n').collect();
        let _ = write!(head, "{n}: {v}\r\n");
    }
    let _ = write!(head, "Content-Length: {length}\r\n{SECURITY_HEADERS}\r\n");
    stream.write_all(head.as_bytes())?;
    match r.body {
        Body::Bytes(b) => stream.write_all(&b)?,
        Body::File(mut f, _) => {
            std::io::copy(&mut f, stream)?;
        }
    }
    stream.flush()
}

/// What answers a request.
pub type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync>;

/// A running server. Stops when [`Server::stop`] is called or it's dropped.
pub struct Server {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    acceptor: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Server {
    /// Listens on `bind` and answers each request with `handler`. `what` names it in errors and threads.
    pub fn start(bind: &str, what: &str, limits: Limits, handler: Handler) -> NodeResult<Server> {
        let listener = TcpListener::bind(bind)
            .map_err(|e| NodeError::io(format!("listening for the {what} on {bind}"), e))?;
        let addr = listener
            .local_addr()
            .map_err(|e| NodeError::io(format!("reading the {what}'s address"), e))?;
        let stop = Arc::new(AtomicBool::new(false));
        let active = Arc::new(AtomicUsize::new(0));
        let acceptor = {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name(what.to_owned())
                .spawn(move || {
                    for conn in listener.incoming() {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        let Ok(stream) = conn else { continue };
                        if active.fetch_add(1, Ordering::SeqCst) >= limits.max_connections {
                            active.fetch_sub(1, Ordering::SeqCst);
                            continue;
                        }
                        let slot = Slot(active.clone());
                        let handler = handler.clone();
                        let _ = std::thread::Builder::new().spawn(move || {
                            let _slot = slot;
                            serve(&limits, &handler, stream);
                        });
                    }
                })
                .map_err(|e| NodeError::io(format!("starting the {what}"), e))?
        };
        Ok(Server {
            addr,
            stop,
            acceptor: Some(acceptor),
        })
    }

    /// Where it listens.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stops taking connections.
    pub fn stop(mut self) {
        self.shut_down();
    }

    fn shut_down(&mut self) {
        let Some(acceptor) = self.acceptor.take() else {
            return;
        };
        self.stop.store(true, Ordering::SeqCst);
        let wake = match self.addr {
            SocketAddr::V4(a) if a.ip().is_unspecified() => {
                SocketAddr::from(([127, 0, 0, 1], a.port()))
            }
            SocketAddr::V6(a) if a.ip().is_unspecified() => {
                SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, a.port()))
            }
            a => a,
        };
        let _ = TcpStream::connect_timeout(&wake, Duration::from_secs(1));
        let _ = acceptor.join();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shut_down();
    }
}

fn serve(limits: &Limits, handler: &Handler, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(limits.io_timeout));
    let _ = stream.set_write_timeout(Some(limits.io_timeout.max(Duration::from_secs(30))));
    let response = match read_request(&mut stream, limits) {
        Ok(req) => handler(&req),
        Err(status) => Response::text(status, reason(status)),
    };
    let _ = write_response(&mut stream, response);
    let _ = stream.shutdown(Shutdown::Write);
}

// ----- the client -----

/// The connectors' HTTP client: a timeout on every call, statuses as answers (not errors), no proxy from the
/// environment, a few redirects followed only where asked, and methods such as CalDAV's `REPORT` allowed.
pub fn client(timeout: Duration, follow_redirects: bool) -> ureq::Agent {
    #[cfg(target_vendor = "apple")]
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier);
    #[cfg(not(target_vendor = "apple"))]
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::WebPki);
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .max_redirects(if follow_redirects { 5 } else { 0 })
        .max_redirects_will_error(false)
        .proxy(None)
        .allow_non_standard_methods(true)
        .user_agent(format!("homefellow-hub/{}", crate::VERSION))
        .tls_config(tls.build())
        .build();
    ureq::Agent::new_with_config(config)
}

/// A response the client read: status, the headers named, and the body up to a limit.
#[derive(Debug, Clone)]
pub struct Fetched {
    /// The status.
    pub status: u16,
    /// Headers, names in lower case.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Fetched {
    /// A header's value.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Sends a request and reads the answer whole, up to `limit` bytes. An error is the transport's, said without
/// the request's headers (which may hold a key).
pub fn fetch(
    agent: &ureq::Agent,
    method: &str,
    url: &str,
    headers: &[(&str, String)],
    body: Option<Vec<u8>>,
    limit: u64,
) -> Result<Fetched, String> {
    let method = ureq::http::Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
    let mut builder = ureq::http::Request::builder().method(method).uri(url);
    for (n, v) in headers {
        builder = builder.header(*n, v.as_str());
    }
    let result = match body {
        Some(b) => builder
            .body(b)
            .map_err(|e| e.to_string())
            .and_then(|r| agent.run(r).map_err(transport)),
        None => builder
            .body(())
            .map_err(|e| e.to_string())
            .and_then(|r| agent.run(r).map_err(transport)),
    };
    let mut response = result?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(n, v)| Some((n.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_owned())))
        .collect();
    let body = response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => format!("the answer was larger than {limit} bytes"),
            e => transport(e),
        })?;
    Ok(Fetched {
        status,
        headers,
        body,
    })
}

fn transport(e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "no answer in time".to_owned(),
        ureq::Error::Io(e) => format!("couldn't connect: {e}"),
        ureq::Error::HostNotFound => "the host wasn't found".to_owned(),
        ureq::Error::ConnectionFailed => "couldn't connect".to_owned(),
        e => e.to_string(),
    }
}

/// The base64 of `user:password`, for HTTP Basic.
pub fn basic_auth(user: &str, password: &str) -> String {
    use base64::Engine as _;
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_read_with_their_query_and_limits() {
        let raw =
            b"GET /api/v1/photos/feed?album=a%20b&x=1 HTTP/1.1\r\nHost: hub\r\nX-Thing: y\r\n\r\n";
        let r = read_request(&mut &raw[..], &Limits::default()).unwrap();
        assert_eq!(r.method, "GET");
        assert_eq!(r.target, "/api/v1/photos/feed?album=a%20b&x=1");
        assert_eq!(r.path, "/api/v1/photos/feed");
        assert_eq!(r.param("album"), Some("a b"));
        assert_eq!(r.header("x-thing"), Some("y"));
        let big = b"POST / HTTP/1.1\r\nContent-Length: 999999\r\n\r\n";
        assert_eq!(
            read_request(&mut &big[..], &Limits::default()).unwrap_err(),
            413
        );
        let chunked = b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n";
        assert!(read_request(&mut &chunked[..], &Limits::default()).is_err());
        let bad = b"GET nowhere HTTP/1.1\r\n\r\n";
        assert_eq!(
            read_request(&mut &bad[..], &Limits::default()).unwrap_err(),
            400
        );
    }

    #[test]
    fn values_decode_and_encode() {
        assert_eq!(form_decode("a+b%2Fc%3D%3d"), "a b/c==");
        assert_eq!(form_decode("100%"), "100%");
        assert_eq!(form_decode("%zz"), "%zz");
        assert_eq!(path_decode("Back%20to+school"), "Back to+school");
        assert_eq!(encode("a b/ç"), "a%20b%2F%C3%A7");
    }

    #[test]
    fn a_header_value_cant_start_another() {
        let mut out = Vec::new();
        write_response(
            &mut out,
            Response::text(200, "ok").with("X-Evil", "a\r\nSet-Cookie: x"),
        )
        .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("X-Evil: aSet-Cookie: x\r\n"));
        assert!(!text.contains("\r\nSet-Cookie"));
    }
}
