//! Live mailbox watch (`GET /v1/watch`) over RFC 6455 WebSockets for the standalone HTTP server.
//!
//! Mirrors the Cloudflare Durable Object watch protocol (`services/mailbox/src/household.rs`) so self-hosted
//! mailboxes and local test/demo harnesses deliver the exact same `<200 ms` hands-free live sync:
//! - Contentless `"poke"` text frames broadcast to every other connected device in the household after commit.
//! - Text `"ping"` answered with text `"pong"`, plus standard RFC 6455 control ping/pong/close handling.
//! - Close code `4003` (`"removed"`) when a device is removed from the household.
//! - Close code `4004` (`"replaced"`) when the same device opens a newer watch socket.
//! - Zero external dependencies and zero `unsafe` code.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use homefellow_protocol::{DeviceId, HouseholdId};

/// RFC 6455 Section 1.3 handshake GUID.
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
/// Maximum incoming frame payload accepted from a watch client (clients only send `"ping"` or Close).
const MAX_FRAME_BYTES: usize = 4096;
/// Idle timeout for a live watch socket (clients send `"ping"` every 50 s).
const IDLE_TIMEOUT: Duration = Duration::from_secs(150);
/// Per-read slice so server shutdown or remote eviction wakes the reader thread promptly.
const READ_SLICE: Duration = Duration::from_millis(500);
/// Write timeout when pushing a `"poke"` or close frame.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

const OPCODE_TEXT: u8 = 0x1;
const OPCODE_CLOSE: u8 = 0x8;
const OPCODE_PING: u8 = 0x9;
const OPCODE_PONG: u8 = 0xA;

/// Computes `Sec-WebSocket-Accept` per RFC 6455 Section 1.3.
pub(crate) fn accept_key(client_key: &str) -> String {
    let mut input = Vec::with_capacity(client_key.len() + WS_GUID.len());
    input.extend_from_slice(client_key.as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    base64_encode(&sha1(&input))
}

/// Validates that `Sec-WebSocket-Key` is a plausible RFC 6455 base64 key (non-empty ASCII, no CRLF).
pub(crate) fn valid_ws_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
}

/// One live watch connection's write half and closed flag.
struct WatchConn {
    id: u64,
    writer: Mutex<TcpStream>,
    closed: AtomicBool,
}

impl WatchConn {
    fn send_text(&self, text: &str) -> bool {
        if self.closed.load(Ordering::Acquire) {
            return false;
        }
        let frame = encode_frame(OPCODE_TEXT, text.as_bytes());
        let Ok(mut stream) = self.writer.lock() else {
            return false;
        };
        let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
        if stream
            .write_all(&frame)
            .and_then(|_| stream.flush())
            .is_err()
        {
            self.closed.store(true, Ordering::Release);
            let _ = stream.shutdown(Shutdown::Both);
            return false;
        }
        true
    }

    fn send_pong(&self, payload: &[u8]) -> bool {
        if self.closed.load(Ordering::Acquire) {
            return false;
        }
        let frame = encode_frame(OPCODE_PONG, payload);
        let Ok(mut stream) = self.writer.lock() else {
            return false;
        };
        let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
        stream
            .write_all(&frame)
            .and_then(|_| stream.flush())
            .is_ok()
    }

    fn close(&self, code: u16, reason: &str) {
        if self.closed.swap(true, Ordering::AcqRel) {
            return;
        }
        let mut payload = Vec::with_capacity(2 + reason.len().min(123));
        payload.extend_from_slice(&code.to_be_bytes());
        payload.extend_from_slice(&reason.as_bytes()[..reason.len().min(123)]);
        let frame = encode_frame(OPCODE_CLOSE, &payload);
        if let Ok(mut stream) = self.writer.lock() {
            let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
            let _ = stream.write_all(&frame);
            let _ = stream.flush();
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

/// Active live-watch connections across all households served by one `MailboxService`.
pub(crate) struct WatchHub {
    next_id: AtomicU64,
    sockets: Mutex<HashMap<(HouseholdId, DeviceId), Arc<WatchConn>>>,
}

impl Default for WatchHub {
    fn default() -> Self {
        WatchHub {
            next_id: AtomicU64::new(1),
            sockets: Mutex::new(HashMap::new()),
        }
    }
}

/// RAII handle that unregisters a watcher when its reader loop exits.
pub(crate) struct WatchRegistration {
    hub: Arc<WatchHub>,
    household: HouseholdId,
    device: DeviceId,
    conn: Arc<WatchConn>,
}

impl Drop for WatchRegistration {
    fn drop(&mut self) {
        self.hub
            .unregister(&self.household, &self.device, self.conn.id);
    }
}

impl WatchHub {
    /// Registers a freshly upgraded socket for `(household, device)`, closing any older socket for
    /// that same device with `4004 "replaced"` first.
    pub(crate) fn register(
        self: &Arc<Self>,
        household: HouseholdId,
        device: DeviceId,
        writer: TcpStream,
    ) -> WatchRegistration {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let conn = Arc::new(WatchConn {
            id,
            writer: Mutex::new(writer),
            closed: AtomicBool::new(false),
        });
        let replaced = {
            let mut map = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            map.insert((household, device), conn.clone())
        };
        if let Some(old) = replaced {
            old.close(4004, "replaced");
        }
        WatchRegistration {
            hub: Arc::clone(self),
            household,
            device,
            conn,
        }
    }

    fn unregister(&self, household: &HouseholdId, device: &DeviceId, conn_id: u64) {
        let mut map = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        if map
            .get(&(*household, *device))
            .is_some_and(|c| c.id == conn_id)
        {
            map.remove(&(*household, *device));
        }
    }

    /// Closes any active watch socket for `(household, device)` with `code` and `reason`.
    pub(crate) fn close_device(
        &self,
        household: &HouseholdId,
        device: &DeviceId,
        code: u16,
        reason: &str,
    ) {
        let conn = {
            let mut map = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            map.remove(&(*household, *device))
        };
        if let Some(c) = conn {
            c.close(code, reason);
        }
    }

    /// Broadcasts one contentless `"poke"` text frame to every watcher in `household` not excluded
    /// by `pokes` (matching `services/mailbox/src/household.rs`).
    pub(crate) fn poke_household(&self, household: &HouseholdId, pokes: &[Option<DeviceId>]) {
        if pokes.is_empty() {
            return;
        }
        let targets: Vec<(DeviceId, Arc<WatchConn>)> = {
            let map = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            map.iter()
                .filter(|((hh, dev), _)| {
                    hh == household
                        && pokes.iter().any(|except| match except {
                            Some(sender) => dev != sender,
                            None => true,
                        })
                })
                .map(|((_, dev), conn)| (*dev, Arc::clone(conn)))
                .collect()
        };
        for (dev, conn) in targets {
            if !conn.send_text("poke") {
                self.unregister(household, &dev, conn.id);
            }
        }
    }

    /// Closes every active watch socket cleanly during server shutdown.
    pub(crate) fn close_all(&self) {
        let all: Vec<Arc<WatchConn>> = {
            let mut map = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            map.drain().map(|(_, c)| c).collect()
        };
        for conn in all {
            conn.close(1001, "going away");
        }
    }
}

/// Runs the server-side RFC 6455 read loop for an authenticated `/v1/watch` connection until the
/// client closes, times out, is evicted (`4003`/`4004`), or the server shuts down.
pub(crate) fn serve_watch_loop(
    mut reader: TcpStream,
    reg: WatchRegistration,
    leftover: &[u8],
    stop: &AtomicBool,
) {
    let _ = reader.set_read_timeout(Some(READ_SLICE));
    let mut buf = leftover.to_vec();
    let mut pos = 0usize;
    let mut last_activity = Instant::now();

    loop {
        if stop.load(Ordering::SeqCst) || reg.conn.closed.load(Ordering::Acquire) {
            break;
        }
        if last_activity.elapsed() > IDLE_TIMEOUT {
            reg.conn.close(1000, "idle");
            break;
        }
        match read_client_frame(&mut reader, &mut buf, &mut pos, stop, &reg.conn.closed) {
            Ok(Some(ClientFrame::Text(text))) => {
                last_activity = Instant::now();
                if text == "ping" {
                    if !reg.conn.send_text("pong") {
                        break;
                    }
                } else {
                    reg.conn.close(1008, "unexpected message");
                    break;
                }
            }
            Ok(Some(ClientFrame::Ping(payload))) => {
                last_activity = Instant::now();
                if !reg.conn.send_pong(&payload) {
                    break;
                }
            }
            Ok(Some(ClientFrame::Pong)) => {
                last_activity = Instant::now();
            }
            Ok(Some(ClientFrame::Close)) => {
                reg.conn.close(1000, "bye");
                break;
            }
            Ok(None) => continue,
            Err(()) => {
                reg.conn.close(1002, "protocol error");
                break;
            }
        }
    }
}

enum ClientFrame {
    Text(String),
    Ping(Vec<u8>),
    Pong,
    Close,
}

fn read_client_frame(
    reader: &mut TcpStream,
    buf: &mut Vec<u8>,
    pos: &mut usize,
    stop: &AtomicBool,
    closed: &AtomicBool,
) -> Result<Option<ClientFrame>, ()> {
    if !ensure_bytes(reader, buf, pos, 2, stop, closed)? {
        return Ok(None);
    }
    let b0 = buf[*pos];
    let b1 = buf[*pos + 1];
    let fin = (b0 & 0x80) != 0;
    let rsv = b0 & 0x70;
    let opcode = b0 & 0x0F;
    let masked = (b1 & 0x80) != 0;
    let len_code = (b1 & 0x7F) as usize;
    // RFC 6455: client->server frames MUST be masked; RSV bits must be 0; watch frames are small & unfragmented.
    if rsv != 0 || !masked || !fin {
        return Err(());
    }
    let (header_len, payload_len) = match len_code {
        0..=125 => (2usize, len_code),
        126 => {
            if !ensure_bytes(reader, buf, pos, 4, stop, closed)? {
                return Ok(None);
            }
            let n = u16::from_be_bytes([buf[*pos + 2], buf[*pos + 3]]) as usize;
            (4usize, n)
        }
        127 => {
            if !ensure_bytes(reader, buf, pos, 10, stop, closed)? {
                return Ok(None);
            }
            let n = u64::from_be_bytes([
                buf[*pos + 2],
                buf[*pos + 3],
                buf[*pos + 4],
                buf[*pos + 5],
                buf[*pos + 6],
                buf[*pos + 7],
                buf[*pos + 8],
                buf[*pos + 9],
            ]);
            if n > MAX_FRAME_BYTES as u64 {
                return Err(());
            }
            (10usize, n as usize)
        }
        _ => return Err(()),
    };
    if payload_len > MAX_FRAME_BYTES {
        return Err(());
    }
    // Control frames must have payload <= 125 bytes.
    if opcode >= 0x8 && payload_len > 125 {
        return Err(());
    }
    let total = header_len + 4 + payload_len;
    if !ensure_bytes(reader, buf, pos, total, stop, closed)? {
        return Ok(None);
    }
    let mask_off = *pos + header_len;
    let mask = [
        buf[mask_off],
        buf[mask_off + 1],
        buf[mask_off + 2],
        buf[mask_off + 3],
    ];
    let data_off = mask_off + 4;
    let mut payload = Vec::with_capacity(payload_len);
    for i in 0..payload_len {
        payload.push(buf[data_off + i] ^ mask[i % 4]);
    }
    *pos += total;
    compact(buf, pos);

    match opcode {
        OPCODE_TEXT => {
            let text = String::from_utf8(payload).map_err(|_| ())?;
            Ok(Some(ClientFrame::Text(text)))
        }
        OPCODE_PING => Ok(Some(ClientFrame::Ping(payload))),
        OPCODE_PONG => Ok(Some(ClientFrame::Pong)),
        OPCODE_CLOSE => Ok(Some(ClientFrame::Close)),
        _ => Err(()),
    }
}

fn ensure_bytes(
    reader: &mut TcpStream,
    buf: &mut Vec<u8>,
    pos: &mut usize,
    need: usize,
    stop: &AtomicBool,
    closed: &AtomicBool,
) -> Result<bool, ()> {
    let mut tmp = [0u8; 1024];
    while buf.len() - *pos < need {
        if stop.load(Ordering::SeqCst) || closed.load(Ordering::Acquire) {
            return Ok(false);
        }
        match reader.read(&mut tmp) {
            Ok(0) => return Err(()),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e)
                if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut =>
            {
                return Ok(false);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(()),
        }
    }
    Ok(true)
}

fn compact(buf: &mut Vec<u8>, pos: &mut usize) {
    if *pos == 0 {
        return;
    }
    if *pos >= buf.len() {
        buf.clear();
        *pos = 0;
    } else if *pos >= 1024 {
        buf.drain(..*pos);
        *pos = 0;
    }
}

/// Encodes one unmasked server->client RFC 6455 frame.
fn encode_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let len = payload.len();
    let mut out = Vec::with_capacity(10 + len);
    out.push(0x80 | (opcode & 0x0F));
    if len <= 125 {
        out.push(len as u8);
    } else if len <= u16::MAX as usize {
        out.push(126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(payload);
    out
}

/// Pure-Rust SHA-1 (RFC 3174) used solely for RFC 6455 `Sec-WebSocket-Accept`.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, chunk) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*chunk);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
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

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6455_accept_key_vector() {
        assert_eq!(
            accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }
}
