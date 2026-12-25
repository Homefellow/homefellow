//! Blocking RFC 6455 WebSocket client for live mailbox watch (`GET /v1/watch`).
//!
//! Used by the home hub (`crates/node`) and integration tests. Zero async runtime, zero new third-party
//! crates: uses standard `TcpStream` (wrapped in `rustls` + Mozilla roots for `wss://`), never follows
//! redirects, verifies `Sec-WebSocket-Accept`, and enforces strict frame-size limits.

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use rand_core::RngCore as _;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

/// Maximum incoming WebSocket frame payload accepted on `/v1/watch` (pokes are 4 bytes `"poke"`).
const MAX_FRAME_BYTES: usize = 4096;
/// Maximum HTTP upgrade response header size.
const MAX_HEADER_BYTES: usize = 16 * 1024;
/// RFC 6455 Section 1.3 handshake GUID.
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// One event received on a live watch WebSocket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchEvent {
    /// Server sent a contentless `"poke"` — run `sync()` now.
    Poke,
    /// Server (or Cloudflare edge auto-response) answered `"pong"` to our `"ping"`.
    Pong,
    /// The socket closed (with RFC 6455 close code and UTF-8 reason if sent).
    Closed { code: Option<u16>, reason: String },
}

/// Why establishing the WebSocket connection failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchConnectError {
    /// The server answered with a non-101 HTTP status (e.g. `400` on an older mailbox, `401`/`403`/`409` on auth).
    HttpStatus(u16),
    /// Network, TLS, URL, or protocol error.
    Io(String),
}

impl std::fmt::Display for WatchConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WatchConnectError::HttpStatus(code) => write!(f, "HTTP {code}"),
            WatchConnectError::Io(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for WatchConnectError {}

enum Transport {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Transport {
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            Transport::Plain(s) => s.set_read_timeout(timeout),
            Transport::Tls(s) => s.sock.set_read_timeout(timeout),
        }
    }

    fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            Transport::Plain(s) => s.set_write_timeout(timeout),
            Transport::Tls(s) => s.sock.set_write_timeout(timeout),
        }
    }
}

impl Read for Transport {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Transport::Plain(s) => s.read(buf),
            Transport::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Transport {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Transport::Plain(s) => s.write(buf),
            Transport::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Transport::Plain(s) => s.flush(),
            Transport::Tls(s) => s.flush(),
        }
    }
}

/// An open live-watch WebSocket stream.
pub struct WatchStream {
    stream: Transport,
    /// Leftover bytes already read from the socket (e.g. frames arriving right behind the 101 headers).
    buf: Vec<u8>,
    pos: usize,
}

struct ParsedWsUrl<'a> {
    tls: bool,
    host: &'a str,
    port: u16,
    host_header: String,
    path: &'a str,
}

fn parse_ws_url(url: &str) -> Result<ParsedWsUrl<'_>, WatchConnectError> {
    let (tls, rest) = if let Some(r) = url.strip_prefix("wss://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("ws://") {
        (false, r)
    } else {
        return Err(WatchConnectError::Io(
            "watch URL must start with wss:// or ws://".into(),
        ));
    };
    if rest.contains('\r') || rest.contains('\n') {
        return Err(WatchConnectError::Io(
            "invalid control character in URL".into(),
        ));
    }
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err(WatchConnectError::Io(
            "invalid authority in watch URL".into(),
        ));
    }
    let default_port = if tls { 443 } else { 80 };
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let end = bracketed
            .find(']')
            .ok_or_else(|| WatchConnectError::Io("unclosed IPv6 host".into()))?;
        let host = &bracketed[..end];
        let after = &bracketed[end + 1..];
        let port = if let Some(p) = after.strip_prefix(':') {
            p.parse::<u16>()
                .map_err(|_| WatchConnectError::Io("invalid port".into()))?
        } else if after.is_empty() {
            default_port
        } else {
            return Err(WatchConnectError::Io("invalid IPv6 authority".into()));
        };
        (host, port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        let port = p
            .parse::<u16>()
            .map_err(|_| WatchConnectError::Io("invalid port".into()))?;
        (h, port)
    } else {
        (authority, default_port)
    };
    if host.is_empty() {
        return Err(WatchConnectError::Io("empty host".into()));
    }
    Ok(ParsedWsUrl {
        tls,
        host,
        port,
        host_header: authority.to_owned(),
        path,
    })
}

impl WatchStream {
    /// Connects to `url` (`wss://` or `ws://`), sends `headers`, performs the RFC 6455 handshake, and
    /// returns the open stream. Never follows HTTP redirects.
    pub fn connect(
        url: &str,
        headers: &[(String, String)],
        timeout: Duration,
    ) -> Result<Self, WatchConnectError> {
        let parsed = parse_ws_url(url)?;
        let addrs: Vec<_> = (parsed.host, parsed.port)
            .to_socket_addrs()
            .map_err(|e| WatchConnectError::Io(format!("resolve: {e}")))?
            .collect();
        if addrs.is_empty() {
            return Err(WatchConnectError::Io("no addresses resolved".into()));
        }
        let mut last_err = None;
        let mut tcp = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, timeout) {
                Ok(s) => {
                    tcp = Some(s);
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        let tcp = tcp.ok_or_else(|| {
            WatchConnectError::Io(format!(
                "connect: {}",
                last_err.map(|e| e.to_string()).unwrap_or_default()
            ))
        })?;
        let _ = tcp.set_nodelay(true);
        tcp.set_read_timeout(Some(timeout))
            .map_err(|e| WatchConnectError::Io(format!("timeout: {e}")))?;
        tcp.set_write_timeout(Some(timeout))
            .map_err(|e| WatchConnectError::Io(format!("timeout: {e}")))?;

        let mut transport = if parsed.tls {
            let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let cfg = ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth();
            let server_name = ServerName::try_from(parsed.host.to_owned())
                .map_err(|_| WatchConnectError::Io("invalid TLS server name".into()))?;
            let conn = ClientConnection::new(Arc::new(cfg), server_name)
                .map_err(|e| WatchConnectError::Io(format!("TLS init: {e}")))?;
            Transport::Tls(Box::new(StreamOwned::new(conn, tcp)))
        } else {
            Transport::Plain(tcp)
        };

        let mut key_bytes = [0u8; 16];
        rand_core::OsRng.fill_bytes(&mut key_bytes);
        let ws_key = base64::engine::general_purpose::STANDARD.encode(key_bytes);

        let mut req = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n",
            parsed.path, parsed.host_header, ws_key
        );
        for (name, value) in headers {
            if name.contains('\r')
                || name.contains('\n')
                || value.contains('\r')
                || value.contains('\n')
            {
                return Err(WatchConnectError::Io("invalid header value".into()));
            }
            req.push_str(&format!("{name}: {value}\r\n"));
        }
        req.push_str("\r\n");
        transport
            .write_all(req.as_bytes())
            .and_then(|_| transport.flush())
            .map_err(|e| WatchConnectError::Io(format!("handshake write: {e}")))?;

        let mut raw = Vec::new();
        let mut chunk = [0u8; 1024];
        let header_end = loop {
            if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                break i;
            }
            if raw.len() >= MAX_HEADER_BYTES {
                return Err(WatchConnectError::Io("handshake response too large".into()));
            }
            let n = transport
                .read(&mut chunk)
                .map_err(|e| WatchConnectError::Io(format!("handshake read: {e}")))?;
            if n == 0 {
                return Err(WatchConnectError::Io(
                    "connection closed during handshake".into(),
                ));
            }
            raw.extend_from_slice(&chunk[..n]);
        };

        let head = String::from_utf8_lossy(&raw[..header_end]);
        let mut lines = head.split("\r\n");
        let status_line = lines.next().unwrap_or("");
        let status = status_line
            .split(' ')
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| WatchConnectError::Io("malformed HTTP status line".into()))?;
        if status != 101 {
            return Err(WatchConnectError::HttpStatus(status));
        }

        let mut has_upgrade = false;
        let mut accept_val = None;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let k = k.trim();
                let v = v.trim();
                if k.eq_ignore_ascii_case("upgrade") && v.eq_ignore_ascii_case("websocket") {
                    has_upgrade = true;
                } else if k.eq_ignore_ascii_case("sec-websocket-accept") {
                    accept_val = Some(v.to_owned());
                }
            }
        }
        if !has_upgrade {
            return Err(WatchConnectError::Io(
                "missing Upgrade: websocket in 101 response".into(),
            ));
        }
        let expected_accept = ws_accept(&ws_key);
        if accept_val.as_deref() != Some(expected_accept.as_str()) {
            return Err(WatchConnectError::Io("invalid Sec-WebSocket-Accept".into()));
        }

        let leftover = raw[header_end + 4..].to_vec();
        Ok(WatchStream {
            stream: transport,
            buf: leftover,
            pos: 0,
        })
    }

    /// Sets the read timeout on the underlying socket (`None` blocks until data arrives).
    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)
    }

    /// Sets the write timeout on the underlying socket.
    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_write_timeout(timeout)
    }

    /// Sends a masked client text frame.
    pub fn send_text(&mut self, text: &str) -> io::Result<()> {
        self.send_frame(0x1, text.as_bytes())
    }

    /// Sends the `"ping"` text keepalive that Cloudflare's edge answers with `"pong"` without waking the DO.
    pub fn send_ping(&mut self) -> io::Result<()> {
        self.send_text("ping")
    }

    /// Sends a normal close frame (1000).
    pub fn close(&mut self) -> io::Result<()> {
        let code = 1000u16.to_be_bytes();
        self.send_frame(0x8, &code)
    }

    /// Reads the next event. Returns `Ok(None)` if the read timeout elapsed with no complete frame.
    pub fn next_event(&mut self) -> io::Result<Option<WatchEvent>> {
        let mut fragmented: Option<Vec<u8>> = None;
        loop {
            let head = match self.read_exact_or_timeout(2)? {
                Some(b) => b,
                None => return Ok(None),
            };
            let fin = (head[0] & 0x80) != 0;
            let opcode = head[0] & 0x0F;
            let masked = (head[1] & 0x80) != 0;
            if masked {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "server sent masked WebSocket frame",
                ));
            }
            let len_code = head[1] & 0x7F;
            let payload_len: usize = match len_code {
                0..=125 => usize::from(len_code),
                126 => {
                    let b = self.read_exact_blocking(2)?;
                    usize::from(u16::from_be_bytes([b[0], b[1]]))
                }
                127 => {
                    let b = self.read_exact_blocking(8)?;
                    let n = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                    usize::try_from(n).unwrap_or(usize::MAX)
                }
                _ => unreachable!(),
            };
            if payload_len > MAX_FRAME_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "WebSocket frame too large",
                ));
            }
            let payload = if payload_len == 0 {
                Vec::new()
            } else {
                self.read_exact_blocking(payload_len)?
            };

            match opcode {
                0x1 => {
                    // Text frame
                    if fin {
                        if let Some(ev) = handle_text(&payload) {
                            return Ok(Some(ev));
                        }
                    } else {
                        fragmented = Some(payload);
                    }
                }
                0x0 => {
                    // Continuation frame
                    if let Some(mut acc) = fragmented.take() {
                        if acc.len().saturating_add(payload.len()) > MAX_FRAME_BYTES {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "fragmented frame too large",
                            ));
                        }
                        acc.extend_from_slice(&payload);
                        if fin {
                            if let Some(ev) = handle_text(&acc) {
                                return Ok(Some(ev));
                            }
                        } else {
                            fragmented = Some(acc);
                        }
                    }
                }
                0x8 => {
                    // Close frame
                    let (code, reason) = if payload.len() >= 2 {
                        let code = u16::from_be_bytes([payload[0], payload[1]]);
                        let reason = String::from_utf8_lossy(&payload[2..]).into_owned();
                        (Some(code), reason)
                    } else {
                        (None, String::new())
                    };
                    let _ = self.close();
                    return Ok(Some(WatchEvent::Closed { code, reason }));
                }
                0x9 => {
                    // RFC 6455 Ping -> reply Pong
                    self.send_frame(0xA, &payload)?;
                }
                0xA | 0x2 => {
                    // RFC 6455 Pong or binary frame: ignore
                }
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("unknown WebSocket opcode {opcode}"),
                    ));
                }
            }
        }
    }

    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> io::Result<()> {
        let mut frame = Vec::with_capacity(14 + payload.len());
        frame.push(0x80 | (opcode & 0x0F));
        let len = payload.len();
        if len <= 125 {
            frame.push(0x80 | (len as u8));
        } else if len <= 65_535 {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
        let mut mask = [0u8; 4];
        rand_core::OsRng.fill_bytes(&mut mask);
        frame.extend_from_slice(&mask);
        for (i, b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i & 3]);
        }
        self.stream.write_all(&frame)?;
        self.stream.flush()
    }

    /// Reads exactly `n` bytes, returning `Ok(None)` if the read times out BEFORE any byte of this frame arrives.
    fn read_exact_or_timeout(&mut self, n: usize) -> io::Result<Option<Vec<u8>>> {
        if self.buf.len() - self.pos >= n {
            let out = self.buf[self.pos..self.pos + n].to_vec();
            self.pos += n;
            self.compact();
            return Ok(Some(out));
        }
        let mut out = Vec::with_capacity(n);
        if self.pos < self.buf.len() {
            out.extend_from_slice(&self.buf[self.pos..]);
            self.buf.clear();
            self.pos = 0;
        }
        while out.len() < n {
            let mut tmp = [0u8; 1024];
            let need = (n - out.len()).min(tmp.len());
            match self.stream.read(&mut tmp[..need]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "WebSocket stream closed",
                    ));
                }
                Ok(k) => out.extend_from_slice(&tmp[..k]),
                Err(e)
                    if (e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut)
                        && out.is_empty() =>
                {
                    return Ok(None);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(Some(out))
    }

    fn read_exact_blocking(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut out = Vec::with_capacity(n);
        let avail = (self.buf.len() - self.pos).min(n);
        if avail > 0 {
            out.extend_from_slice(&self.buf[self.pos..self.pos + avail]);
            self.pos += avail;
            self.compact();
        }
        while out.len() < n {
            let mut tmp = [0u8; 2048];
            let need = (n - out.len()).min(tmp.len());
            match self.stream.read(&mut tmp[..need]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "WebSocket stream closed mid-frame",
                    ));
                }
                Ok(k) => out.extend_from_slice(&tmp[..k]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    fn compact(&mut self) {
        if self.pos == self.buf.len() {
            self.buf.clear();
            self.pos = 0;
        }
    }
}

fn handle_text(bytes: &[u8]) -> Option<WatchEvent> {
    match bytes {
        b"poke" => Some(WatchEvent::Poke),
        b"pong" => Some(WatchEvent::Pong),
        _ => None,
    }
}

/// Computes `Sec-WebSocket-Accept` per RFC 6455 Section 1.3 (`base64(SHA-1(key || GUID))`).
fn ws_accept(key: &str) -> String {
    let mut input = Vec::with_capacity(key.len() + WS_GUID.len());
    input.extend_from_slice(key.as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    let digest = sha1(&input);
    base64::engine::general_purpose::STANDARD.encode(digest)
}

/// Minimal RFC 3174 SHA-1 used exclusively for RFC 6455's `Sec-WebSocket-Accept` handshake header.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 80];
    for chunk in msg.as_chunks::<64>().0 {
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6455_accept_vector() {
        assert_eq!(
            ws_accept("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn parses_ws_and_wss_urls() {
        let p = parse_ws_url("wss://mailbox.homefellow.org/v1/watch").unwrap();
        assert!(p.tls);
        assert_eq!(p.host, "mailbox.homefellow.org");
        assert_eq!(p.port, 443);
        assert_eq!(p.path, "/v1/watch");

        let p = parse_ws_url("ws://127.0.0.1:8790/v1/watch").unwrap();
        assert!(!p.tls);
        assert_eq!(p.host, "127.0.0.1");
        assert_eq!(p.port, 8790);
        assert_eq!(p.path, "/v1/watch");

        let p = parse_ws_url("ws://[::1]:8790/v1/watch").unwrap();
        assert_eq!(p.host, "::1");
        assert_eq!(p.port, 8790);

        assert!(parse_ws_url("https://mailbox.homefellow.org/v1/watch").is_err());
        assert!(parse_ws_url("wss://user@mailbox.homefellow.org/v1/watch").is_err());
    }
}
