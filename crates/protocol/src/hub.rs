//! A household device's requests to the household's always-on home hub, and the hub's sealed answers: the one
//! wire format both halves use, the hub (`crates/node`) and every device that asks it (`crates/core`), so the two
//! can never drift. Plain LAN HTTP is then private and the hub's own (no certificates on the LAN), and a device a
//! grown-up removes loses the hub the moment the household moves to a new key.
//!
//! **A request** carries the mailbox's four headers (`Homefellow-Device`, `Homefellow-At`, `Homefellow-Nonce`,
//! `Homefellow-Signature`) and is signed with the device's Ed25519 key over
//!
//! ```text
//! homefellow/v1/hub-request\n<method>\n<path and query, as sent>\n<the hub's device id>\n<at>\n<nonce, hex>\n<SHA-256 of the body, hex>
//! ```
//!
//! (the context line is part of the signed bytes): under `homefellow/v1/hub-request` rather than the mailbox's
//! `homefellow/v1/request`, and with the hub's own device id inside, so a request signed for the mailbox never
//! passes at a hub, nor one signed for another hub. The hub checks the device is on the household's member list
//! now, the signature against the key the list has for it, the time within [`MAX_SKEW_MS`] of its own clock
//! either way (refusing a stale one with its own time in [`HEADER_HUB_TIME`]), and that it hasn't seen the nonce
//! from that device within the window.
//!
//! **An answer** is sealed with XChaCha20-Poly1305 under a key derived with HKDF-SHA-256 from the household's
//! newest key and the label `homefellow/v1/hub-response`, as a sealed file is sealed under a household key: the
//! body is the 24-byte nonce then the sealed bytes, the [`HEADER_KEY`] header names the household key's number,
//! and the content type is [`SEALED_CONTENT_TYPE`]. What's sealed is the answer's own content type, a newline,
//! then its bytes. Bound in as associated data:
//!
//! ```text
//! homefellow/v1/hub-response\n<hub id>\n<device id>\n<method>\n<path and query>\n<request nonce, hex>
//! ```
//!
//! so an answer opens only as the answer to the request it was made for, from that hub.
//!
//! **A request's body**, when it has one (an Ask question), is sealed the same way under the label
//! `homefellow/v1/hub-request-body`, bound to the hub, the device, the method and the path and query, and the
//! request is signed over the sealed bytes ([`seal_hub_request_body`]): nothing the household says leaves the
//! device readable, even on plain LAN HTTP.
//!
//! [`HubLink`] is how a device reaches a hub: one blocking request ([`HubCall`]) that an HTTP client
//! (`homefellow_mailbox_client::HttpHub`) or the hub's tunnel over iroh (`IrohHub`) carries, as the
//! [`crate::Mailbox`] trait is how it reaches its mailbox.
//!
//! **The tunnel** lets a device away from home reach the hub with no port forwarding and no VPN: a QUIC connection
//! over iroh to the hub's own endpoint key (direct when it can be, through a relay that sees only ciphertext when
//! it can't), speaking ALPN [`TUNNEL_ALPN`]. Each request is one bidirectional stream carrying the same signed
//! request an HTTP client would send, framed with hard size limits ([`encode_tunnel_request`]), and its answer, the
//! same sealed answer ([`encode_tunnel_response_head`]). A hub's tunnel address is `iroh://<endpoint id>` with
//! optional relay and direct-address hints ([`IrohHubAddress`]).

use std::fmt;
use std::net::SocketAddr;

use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use ed25519_dalek::Signer as _;
use hkdf::Hkdf;
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use serde::{Deserialize, Serialize};

use crate::ids::DeviceId;
use crate::keys::{DeviceSigningKey, HouseholdKey, KeyRing, VerifyingKey};
use crate::mailbox::{HEADER_AT, HEADER_DEVICE, HEADER_NONCE, HEADER_SIGNATURE};
use crate::value::Moment;

/// The context every request to a hub is signed under: the first line of the signed bytes.
pub const REQUEST_CONTEXT: &str = "homefellow/v1/hub-request";
/// The HKDF label of the key answers are sealed with, and the first line of their associated data.
pub const RESPONSE_LABEL: &str = "homefellow/v1/hub-response";
/// The HKDF label of the key a request's body is sealed with, and the first line of its associated data.
pub const REQUEST_BODY_LABEL: &str = "homefellow/v1/hub-request-body";
/// How far a request's time may be from the hub's clock: five minutes either way, as at the mailbox.
pub const MAX_SKEW_MS: i64 = 5 * 60 * 1000;
/// A sealed answer's content type.
pub const SEALED_CONTENT_TYPE: &str = "application/vnd.homefellow.hub-sealed";
/// The header naming the household key a sealed answer is sealed under.
pub const HEADER_KEY: &str = "Homefellow-Key";
/// The header carrying the hub's time when a request is refused as stale, so a device can correct for its clock.
pub const HEADER_HUB_TIME: &str = "Homefellow-Hub-Time";
/// The bytes of a sealed answer's nonce, ahead of the sealed bytes.
pub const SEALED_NONCE_BYTES: usize = 24;

/// A request signed for a hub, with what's needed to open its answer.
#[derive(Clone, PartialEq, Eq)]
pub struct SignedHubRequest {
    /// The signing device.
    pub device: DeviceId,
    /// The hub it's for.
    pub hub: DeviceId,
    /// Its method.
    pub method: String,
    /// Its path and query, exactly as sent.
    pub target: String,
    /// When it was signed.
    pub at: Moment,
    /// Its 16 random bytes.
    pub nonce: [u8; 16],
    /// The signature.
    pub signature: [u8; 64],
}

impl fmt::Debug for SignedHubRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedHubRequest")
            .field("device", &self.device)
            .field("hub", &self.hub)
            .field("method", &self.method)
            .field("target", &self.target)
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl SignedHubRequest {
    /// The four headers to send it with: device, time, nonce, signature.
    pub fn headers(&self) -> [(&'static str, String); 4] {
        [
            (HEADER_DEVICE, self.device.to_text()),
            (HEADER_AT, self.at.to_text()),
            (HEADER_NONCE, hex::encode(self.nonce)),
            (
                HEADER_SIGNATURE,
                base64::engine::general_purpose::STANDARD.encode(self.signature),
            ),
        ]
    }
}

/// The bytes a request to the hub `hub` is signed over, the context line first.
pub fn request_message(
    method: &str,
    target: &str,
    hub: &DeviceId,
    at: Moment,
    nonce: &[u8; 16],
    body: &[u8],
) -> Vec<u8> {
    format!(
        "{REQUEST_CONTEXT}\n{method}\n{target}\n{}\n{}\n{}\n{}",
        hub.to_text(),
        at.to_text(),
        hex::encode(nonce),
        hex::encode(Sha256::digest(body))
    )
    .into_bytes()
}

/// Signs a request to the hub `hub` as `device` at `at` (the device's clock, corrected as for the mailbox).
/// `target` is the path and query exactly as they'll be sent.
pub fn sign_hub_request(
    device: DeviceId,
    key: &DeviceSigningKey,
    hub: DeviceId,
    method: &str,
    target: &str,
    body: &[u8],
    at: Moment,
) -> SignedHubRequest {
    let mut nonce = [0u8; 16];
    OsRng.fill_bytes(&mut nonce);
    let signing = ed25519_dalek::SigningKey::from_bytes(&key.to_secret_bytes());
    let signature = signing
        .sign(&request_message(method, target, &hub, at, &nonce, body))
        .to_bytes();
    SignedHubRequest {
        device,
        hub,
        method: method.to_owned(),
        target: target.to_owned(),
        at,
        nonce,
        signature,
    }
}

/// Checks a request's signature against the key the member list has for its device: strict, refusing weak keys
/// and malleable signatures. Whether the device still belongs, the clock and the nonce are the hub's to check.
#[allow(clippy::too_many_arguments)]
pub fn verify_hub_signature(
    key: &VerifyingKey,
    method: &str,
    target: &str,
    hub: &DeviceId,
    at: Moment,
    nonce: &[u8; 16],
    body: &[u8],
    signature: &[u8; 64],
) -> Result<(), crate::Error> {
    let key = ed25519_dalek::VerifyingKey::from_bytes(&key.to_bytes())
        .map_err(|_| crate::Error::WeakKey)?;
    if key.is_weak() {
        return Err(crate::Error::WeakKey);
    }
    key.verify_strict(
        &request_message(method, target, hub, at, nonce, body),
        &ed25519_dalek::Signature::from_bytes(signature),
    )
    .map_err(|_| crate::Error::BadSignature)
}

/// Why an answer couldn't be sealed or opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SealError {
    /// The hub holds no household key yet.
    NoKey,
    /// The device doesn't hold the key it was sealed under (removed before the household moved on to it?).
    UnknownKey(u32),
    /// It doesn't open: changed on the way, sealed for another request, or not the hub's.
    CannotOpen,
}

impl fmt::Display for SealError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SealError::NoKey => f.write_str("the hub holds no household key yet"),
            SealError::UnknownKey(n) => write!(f, "household key {n} isn't held here"),
            SealError::CannotOpen => f.write_str("the hub's answer doesn't open"),
        }
    }
}

impl std::error::Error for SealError {}

fn derived_key(household_key: &[u8; 32], label: &str) -> Zeroizing<[u8; 32]> {
    let mut out = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(None, household_key)
        .expand(label.as_bytes(), out.as_mut())
        .expect("32 bytes is a valid length");
    out
}

/// Seals `content_type`, a newline, then `body` under the key `label` derives from `key`: the 24-byte nonce, then
/// the sealed bytes.
fn seal_under(
    key: &HouseholdKey,
    label: &str,
    aad: &[u8],
    content_type: &str,
    body: &[u8],
) -> Result<Vec<u8>, SealError> {
    let sealing = derived_key(key.secret_bytes(), label);
    let mut plain = Zeroizing::new(Vec::with_capacity(content_type.len() + 1 + body.len()));
    plain.extend_from_slice(content_type.as_bytes());
    plain.push(b'\n');
    plain.extend_from_slice(body);
    let mut nonce = [0u8; SEALED_NONCE_BYTES];
    OsRng.fill_bytes(&mut nonce);
    let cipher = XChaCha20Poly1305::new(Key::from_slice(sealing.as_ref()));
    let sealed = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: &plain, aad })
        .map_err(|_| SealError::CannotOpen)?;
    let mut out = Vec::with_capacity(SEALED_NONCE_BYTES + sealed.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens what [`seal_under`] sealed: its content type and its bytes.
fn open_under(
    key: &HouseholdKey,
    label: &str,
    aad: &[u8],
    sealed: &[u8],
) -> Result<HubResponse, SealError> {
    if sealed.len() < SEALED_NONCE_BYTES {
        return Err(SealError::CannotOpen);
    }
    let (nonce, rest) = sealed.split_at(SEALED_NONCE_BYTES);
    let sealing = derived_key(key.secret_bytes(), label);
    let cipher = XChaCha20Poly1305::new(Key::from_slice(sealing.as_ref()));
    let plain = Zeroizing::new(
        cipher
            .decrypt(XNonce::from_slice(nonce), Payload { msg: rest, aad })
            .map_err(|_| SealError::CannotOpen)?,
    );
    let split = plain
        .iter()
        .position(|b| *b == b'\n')
        .ok_or(SealError::CannotOpen)?;
    let content_type = std::str::from_utf8(&plain[..split])
        .map_err(|_| SealError::CannotOpen)?
        .to_owned();
    Ok(HubResponse {
        content_type,
        body: Zeroizing::new(plain[split + 1..].to_vec()),
    })
}

fn response_aad(
    hub: &DeviceId,
    device: &DeviceId,
    method: &str,
    target: &str,
    nonce: &[u8; 16],
) -> Vec<u8> {
    format!(
        "{RESPONSE_LABEL}\n{}\n{}\n{method}\n{target}\n{}",
        hub.to_text(),
        device.to_text(),
        hex::encode(nonce)
    )
    .into_bytes()
}

/// What a sealed answer answers: the request's device, method, path and query, and nonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerTo<'a> {
    /// The device that asked.
    pub device: &'a DeviceId,
    /// The request's method.
    pub method: &'a str,
    /// Its path and query, as sent.
    pub target: &'a str,
    /// Its nonce.
    pub nonce: &'a [u8; 16],
}

/// A sealed answer: the household key's number and the sealed body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    /// The household key it's sealed under (`Homefellow-Key`).
    pub key_number: u32,
    /// The nonce, then the sealed bytes.
    pub body: Vec<u8>,
}

/// Seals `body` (of `content_type`) as the hub `hub`'s answer to a request, under the household's newest key.
pub fn seal_hub_response(
    keys: &KeyRing,
    hub: &DeviceId,
    request: AnswerTo<'_>,
    content_type: &str,
    body: &[u8],
) -> Result<Sealed, SealError> {
    let key = keys.current().ok_or(SealError::NoKey)?;
    let aad = response_aad(
        hub,
        request.device,
        request.method,
        request.target,
        request.nonce,
    );
    Ok(Sealed {
        key_number: key.number(),
        body: seal_under(key, RESPONSE_LABEL, &aad, content_type, body)?,
    })
}

/// What a sealed answer (or a sealed request body) opened to.
pub struct HubResponse {
    /// The answer's own content type: `application/json`, `image/webp`, …
    pub content_type: String,
    /// Its bytes.
    pub body: Zeroizing<Vec<u8>>,
}

impl fmt::Debug for HubResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HubResponse")
            .field("content_type", &self.content_type)
            .field("bytes", &self.body.len())
            .finish()
    }
}

/// Opens the hub's sealed answer to `request`: `key_number` from its `Homefellow-Key` header, `sealed` its
/// body. Fails for an answer to another request, from another hub, changed on the way, or sealed under a key
/// this device doesn't hold.
pub fn unseal_hub_response(
    keys: &KeyRing,
    request: &SignedHubRequest,
    key_number: u32,
    sealed: &[u8],
) -> Result<HubResponse, SealError> {
    let key = keys
        .get(key_number)
        .map_err(|_| SealError::UnknownKey(key_number))?;
    let aad = response_aad(
        &request.hub,
        &request.device,
        &request.method,
        &request.target,
        &request.nonce,
    );
    open_under(key, RESPONSE_LABEL, &aad, sealed)
}

/// The bytes a sealed request body's key number takes, ahead of its nonce.
const BODY_KEY_BYTES: usize = 4;

fn request_body_aad(hub: &DeviceId, device: &DeviceId, method: &str, target: &str) -> Vec<u8> {
    format!(
        "{REQUEST_BODY_LABEL}\n{}\n{}\n{method}\n{target}",
        hub.to_text(),
        device.to_text()
    )
    .into_bytes()
}

/// Seals a request's body (of `content_type`) for the hub `hub`, from `device`, under the household's newest key:
/// the key's number (4 bytes, big-endian), the 24-byte nonce, then the sealed content type, a newline and the bytes.
/// Bound in as associated data:
///
/// ```text
/// homefellow/v1/hub-request-body\n<hub id>\n<device id>\n<method>\n<path and query>
/// ```
///
/// The request is then signed over these bytes, so its signature covers the key number too. It's sent with the
/// content type [`SEALED_CONTENT_TYPE`].
pub fn seal_hub_request_body(
    keys: &KeyRing,
    hub: &DeviceId,
    device: &DeviceId,
    method: &str,
    target: &str,
    content_type: &str,
    body: &[u8],
) -> Result<Vec<u8>, SealError> {
    let key = keys.current().ok_or(SealError::NoKey)?;
    let aad = request_body_aad(hub, device, method, target);
    let sealed = seal_under(key, REQUEST_BODY_LABEL, &aad, content_type, body)?;
    let mut out = Vec::with_capacity(BODY_KEY_BYTES + sealed.len());
    out.extend_from_slice(&key.number().to_be_bytes());
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens a request's sealed body at the hub `hub`: from `device`, for that method and path and query. Fails for a
/// body sealed for another hub, device or request, changed on the way, or under a key the hub doesn't hold.
pub fn open_hub_request_body(
    keys: &KeyRing,
    hub: &DeviceId,
    device: &DeviceId,
    method: &str,
    target: &str,
    sealed: &[u8],
) -> Result<HubResponse, SealError> {
    if sealed.len() < BODY_KEY_BYTES {
        return Err(SealError::CannotOpen);
    }
    let (number, rest) = sealed.split_at(BODY_KEY_BYTES);
    let number = u32::from_be_bytes(number.try_into().map_err(|_| SealError::CannotOpen)?);
    let key = keys
        .get(number)
        .map_err(|_| SealError::UnknownKey(number))?;
    let aad = request_body_aad(hub, device, method, target);
    open_under(key, REQUEST_BODY_LABEL, &aad, rest)
}

/// What came back from one request to a hub.
#[derive(Clone, PartialEq, Eq)]
pub struct HubAnswer {
    /// The HTTP status.
    pub status: u16,
    /// The headers, their names in lower case.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl fmt::Debug for HubAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HubAnswer")
            .field("status", &self.status)
            .field("headers", &self.headers)
            .field("bytes", &self.body.len())
            .finish()
    }
}

impl HubAnswer {
    /// A header's value, by its name in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Why nothing came back from a hub: no connection, a timeout, an answer too large to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoAnswer(pub String);

impl fmt::Display for NoAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the hub didn't answer: {}", self.0)
    }
}

impl std::error::Error for NoAnswer {}

/// One request to a hub, as a [`HubLink`] carries it: the hub's address as the device was given it, then exactly
/// what was signed.
#[derive(Clone, Copy)]
pub struct HubCall<'a> {
    /// The hub's address: `http://…`, `https://…` or `iroh://…` (checked, with no trailing `/`).
    pub hub_url: &'a str,
    /// `GET` or `POST`.
    pub method: &'a str,
    /// The path and query, exactly as signed.
    pub target: &'a str,
    /// The headers: the four signed ones, and a content type with a body.
    pub headers: &'a [(&'static str, String)],
    /// The body (sealed, when there is one).
    pub body: &'a [u8],
}

impl fmt::Debug for HubCall<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HubCall")
            .field("hub_url", &self.hub_url)
            .field("method", &self.method)
            .field("target", &self.target)
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// How a device reaches a hub: one blocking request. It must not follow redirects (a signed request goes only
/// where the device sent it) nor use a proxy, and it bounds how much of an answer it reads. Any status is an
/// answer; only no answer at all is an error. An address it can't carry (an `iroh://` one to an HTTP client) is
/// no answer.
pub trait HubLink: Send + Sync {
    /// Sends `call` to the hub at `call.hub_url`.
    fn send(&self, call: &HubCall<'_>) -> Result<HubAnswer, NoAnswer>;
}

// ----- The tunnel -----

/// The ALPN a hub's tunnel speaks over iroh.
pub const TUNNEL_ALPN: &[u8] = b"homefellow/hub/1";
/// The scheme of a hub's tunnel address.
pub const IROH_SCHEME: &str = "iroh://";
/// The relay a tunnel address that names none is reached through: Homefellow's own (services/relay), the same as
/// side by side's.
pub const DEFAULT_TUNNEL_RELAY: &str = "https://relay.homefellow.org";
/// The largest head of a tunnel frame (a request's method, path and headers, or an answer's status and headers),
/// in bytes.
pub const MAX_TUNNEL_HEAD_BYTES: usize = 16 * 1024;
/// The largest request body carried through the tunnel: an Ask question with its earlier turns, sealed.
pub const MAX_TUNNEL_REQUEST_BODY_BYTES: usize = 64 * 1024;
/// The largest answer carried through the tunnel: a print-size original, sealed.
pub const MAX_TUNNEL_RESPONSE_BODY_BYTES: u64 = 256 * 1024 * 1024;
/// The most headers in a head.
pub const MAX_TUNNEL_HEADERS: usize = 32;
/// The most direct-address hints a tunnel address carries.
pub const MAX_TUNNEL_ADDRS: usize = 8;
/// The longest tunnel address, in bytes.
pub const MAX_TUNNEL_ADDRESS_BYTES: usize = 2048;

/// Why a tunnel frame was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunnelFrameError {
    /// A head longer than [`MAX_TUNNEL_HEAD_BYTES`].
    HeadTooLarge,
    /// A body longer than its limit.
    BodyTooLarge,
    /// A head that doesn't read, or holds what a request or answer can't.
    BadHead(&'static str),
}

impl fmt::Display for TunnelFrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TunnelFrameError::HeadTooLarge => f.write_str("a tunnel frame's head is too large"),
            TunnelFrameError::BodyTooLarge => f.write_str("a tunnel frame's body is too large"),
            TunnelFrameError::BadHead(why) => {
                write!(f, "a tunnel frame's head doesn't read: {why}")
            }
        }
    }
}

impl std::error::Error for TunnelFrameError {}

/// A request's head in the tunnel: what an HTTP request line and headers would carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelRequestHead {
    /// `GET` or `POST`.
    pub method: String,
    /// The path and query, exactly as signed.
    pub target: String,
    /// The headers, as sent: the four signed ones, and a content type with a body.
    pub headers: Vec<(String, String)>,
}

/// An answer's head in the tunnel: its status and headers (the content type, and `Homefellow-Key` or
/// `Homefellow-Hub-Time` when there is one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelResponseHead {
    /// The HTTP status.
    pub status: u16,
    /// The headers.
    pub headers: Vec<(String, String)>,
}

fn header_ok(name: &str, value: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && value.len() <= 4096
        && value.bytes().all(|b| b == b' ' || b.is_ascii_graphic())
}

impl TunnelRequestHead {
    /// Checks it holds what a request to a hub can: a method of capital letters, a path and query of visible ASCII
    /// starting with `/`, and at most [`MAX_TUNNEL_HEADERS`] plain headers.
    pub fn check(&self) -> Result<(), TunnelFrameError> {
        if self.method.is_empty()
            || self.method.len() > 16
            || !self.method.bytes().all(|b| b.is_ascii_uppercase())
        {
            return Err(TunnelFrameError::BadHead("the method"));
        }
        if !self.target.starts_with('/')
            || self.target.len() > 4096
            || !self.target.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(TunnelFrameError::BadHead("the path"));
        }
        if self.headers.len() > MAX_TUNNEL_HEADERS
            || !self.headers.iter().all(|(n, v)| header_ok(n, v))
        {
            return Err(TunnelFrameError::BadHead("the headers"));
        }
        Ok(())
    }
}

impl TunnelResponseHead {
    /// Checks it holds what an answer can: a status from 100 to 599 and at most [`MAX_TUNNEL_HEADERS`] plain headers.
    pub fn check(&self) -> Result<(), TunnelFrameError> {
        if !(100..=599).contains(&self.status) {
            return Err(TunnelFrameError::BadHead("the status"));
        }
        if self.headers.len() > MAX_TUNNEL_HEADERS
            || !self.headers.iter().all(|(n, v)| header_ok(n, v))
        {
            return Err(TunnelFrameError::BadHead("the headers"));
        }
        Ok(())
    }
}

fn head_bytes(head: &impl Serialize) -> Result<Vec<u8>, TunnelFrameError> {
    let json = serde_json::to_vec(head).map_err(|_| TunnelFrameError::BadHead("unwritable"))?;
    if json.len() > MAX_TUNNEL_HEAD_BYTES {
        return Err(TunnelFrameError::HeadTooLarge);
    }
    Ok(json)
}

/// A request as it goes down a tunnel stream: the head's length (4 bytes, big-endian), the head as JSON, the
/// body's length (4 bytes, big-endian), then the body. The device then finishes its side of the stream.
pub fn encode_tunnel_request(
    head: &TunnelRequestHead,
    body: &[u8],
) -> Result<Vec<u8>, TunnelFrameError> {
    head.check()?;
    if body.len() > MAX_TUNNEL_REQUEST_BODY_BYTES {
        return Err(TunnelFrameError::BodyTooLarge);
    }
    let json = head_bytes(head)?;
    let mut out = Vec::with_capacity(8 + json.len() + body.len());
    out.extend_from_slice(&(json.len() as u32).to_be_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(body);
    Ok(out)
}

/// A head's length, from its 4-byte prefix: refused past [`MAX_TUNNEL_HEAD_BYTES`] before anything is read.
pub fn tunnel_head_len(prefix: [u8; 4]) -> Result<usize, TunnelFrameError> {
    let n = u32::from_be_bytes(prefix) as usize;
    if n == 0 {
        return Err(TunnelFrameError::BadHead("empty"));
    }
    if n > MAX_TUNNEL_HEAD_BYTES {
        return Err(TunnelFrameError::HeadTooLarge);
    }
    Ok(n)
}

/// A request body's length, from its 4-byte prefix: refused past [`MAX_TUNNEL_REQUEST_BODY_BYTES`].
pub fn tunnel_request_body_len(prefix: [u8; 4]) -> Result<usize, TunnelFrameError> {
    let n = u32::from_be_bytes(prefix) as usize;
    if n > MAX_TUNNEL_REQUEST_BODY_BYTES {
        return Err(TunnelFrameError::BodyTooLarge);
    }
    Ok(n)
}

/// Reads and checks a request's head.
pub fn decode_tunnel_request_head(json: &[u8]) -> Result<TunnelRequestHead, TunnelFrameError> {
    if json.len() > MAX_TUNNEL_HEAD_BYTES {
        return Err(TunnelFrameError::HeadTooLarge);
    }
    let head: TunnelRequestHead =
        serde_json::from_slice(json).map_err(|_| TunnelFrameError::BadHead("not a request"))?;
    head.check()?;
    Ok(head)
}

/// An answer's start as it goes up a tunnel stream: the head's length (4 bytes, big-endian), the head as JSON, then
/// the body's length (8 bytes, big-endian). The body follows, then the hub finishes the stream.
pub fn encode_tunnel_response_head(
    head: &TunnelResponseHead,
    body_len: u64,
) -> Result<Vec<u8>, TunnelFrameError> {
    head.check()?;
    if body_len > MAX_TUNNEL_RESPONSE_BODY_BYTES {
        return Err(TunnelFrameError::BodyTooLarge);
    }
    let json = head_bytes(head)?;
    let mut out = Vec::with_capacity(12 + json.len());
    out.extend_from_slice(&(json.len() as u32).to_be_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&body_len.to_be_bytes());
    Ok(out)
}

/// Reads and checks an answer's head.
pub fn decode_tunnel_response_head(json: &[u8]) -> Result<TunnelResponseHead, TunnelFrameError> {
    if json.len() > MAX_TUNNEL_HEAD_BYTES {
        return Err(TunnelFrameError::HeadTooLarge);
    }
    let head: TunnelResponseHead =
        serde_json::from_slice(json).map_err(|_| TunnelFrameError::BadHead("not an answer"))?;
    head.check()?;
    Ok(head)
}

/// An answer body's length, from its 8-byte prefix: refused past `limit` (at most
/// [`MAX_TUNNEL_RESPONSE_BODY_BYTES`]) before anything is read.
pub fn tunnel_response_body_len(prefix: [u8; 8], limit: u64) -> Result<u64, TunnelFrameError> {
    let n = u64::from_be_bytes(prefix);
    if n > limit.min(MAX_TUNNEL_RESPONSE_BODY_BYTES) {
        return Err(TunnelFrameError::BodyTooLarge);
    }
    Ok(n)
}

/// Which relay a tunnel address names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunnelRelay {
    /// Homefellow's relay ([`DEFAULT_TUNNEL_RELAY`]): no `relay=` in the address.
    Default,
    /// Another relay: `relay=<https://…>` (`http://` only on this computer, for tests).
    Url(String),
    /// No relay, direct addresses only: `relay=none`.
    Disabled,
}

impl TunnelRelay {
    /// The relay's address, if there is one.
    pub fn url(&self) -> Option<&str> {
        match self {
            TunnelRelay::Default => Some(DEFAULT_TUNNEL_RELAY),
            TunnelRelay::Url(u) => Some(u),
            TunnelRelay::Disabled => None,
        }
    }

    /// From a relay's address as `node.toml` or an address gives it: `none` (or `off`) for none, Homefellow's own
    /// for the default.
    pub fn parse(text: &str) -> Option<TunnelRelay> {
        let t = text.trim();
        match t {
            "none" | "off" => Some(TunnelRelay::Disabled),
            u if u == DEFAULT_TUNNEL_RELAY => Some(TunnelRelay::Default),
            u if relay_url_ok(u) => Some(TunnelRelay::Url(u.to_owned())),
            _ => None,
        }
    }
}

/// A relay's address: `https://` with a host, or `http://` on this computer only (a test relay); visible ASCII.
fn relay_url_ok(u: &str) -> bool {
    if u.len() > 512 || !u.bytes().all(|b| b.is_ascii_graphic()) || u.contains(['?', '#']) {
        return false;
    }
    let (rest, secure) = match (u.strip_prefix("https://"), u.strip_prefix("http://")) {
        (Some(r), _) => (r, true),
        (None, Some(r)) => (r, false),
        _ => return false,
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    if host.is_empty() {
        return false;
    }
    secure || matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// A hub's tunnel address:
///
/// ```text
/// iroh://<endpoint id: 64 hex>[?relay=<url>|none][&addr=<ip:port>]…
/// ```
///
/// The endpoint id is the hub's iroh public key: stable for as long as the hub keeps its tunnel key. With no
/// `relay=`, Homefellow's relay; `addr=` hints (at most [`MAX_TUNNEL_ADDRS`]) are tried first, directly. Values are
/// percent-encoded where they must be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrohHubAddress {
    /// The hub's iroh endpoint id (an Ed25519 public key).
    pub endpoint: [u8; 32],
    /// The relay to reach it through.
    pub relay: TunnelRelay,
    /// Direct addresses to try first.
    pub addrs: Vec<SocketAddr>,
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b':' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

impl IrohHubAddress {
    /// Reads a tunnel address, refusing another scheme, an endpoint id that isn't a public key, or an invalid
    /// relay or address value. Unknown query hints and extra `relay` fallbacks are ignored for forward
    /// compatibility so newer hubs can advertise additional hints without breaking older clients.
    pub fn parse(text: &str) -> Option<IrohHubAddress> {
        let text = text.trim();
        if text.len() > MAX_TUNNEL_ADDRESS_BYTES || !text.bytes().all(|b| b.is_ascii_graphic()) {
            return None;
        }
        let rest = text.strip_prefix(IROH_SCHEME)?;
        let (id, query) = match rest.split_once('?') {
            Some((id, q)) => (id, Some(q)),
            None => (rest, None),
        };
        let id = id.trim_end_matches('/');
        if id.len() != 64 || id.contains('#') {
            return None;
        }
        let mut endpoint = [0u8; 32];
        hex::decode_to_slice(id, &mut endpoint).ok()?;
        ed25519_dalek::VerifyingKey::from_bytes(&endpoint).ok()?;
        let mut relay = None;
        let mut addrs = Vec::new();
        for pair in query
            .unwrap_or_default()
            .split('&')
            .filter(|p| !p.is_empty())
        {
            let (k, v) = pair.split_once('=')?;
            let v = percent_decode(v)?;
            match k {
                "relay" => {
                    let parsed = TunnelRelay::parse(&v)?;
                    if relay.is_none() {
                        relay = Some(parsed);
                    }
                }
                "addr" => {
                    let parsed = v.parse().ok()?;
                    if addrs.len() < MAX_TUNNEL_ADDRS {
                        addrs.push(parsed);
                    }
                }
                _ => {}
            }
        }
        Some(IrohHubAddress {
            endpoint,
            relay: relay.unwrap_or(TunnelRelay::Default),
            addrs,
        })
    }

    /// The endpoint id as text: 64 lower-case hex digits, as iroh writes it.
    pub fn endpoint_text(&self) -> String {
        hex::encode(self.endpoint)
    }

    /// The address as text, the relay first and then each direct address.
    pub fn to_text(&self) -> String {
        let mut out = format!("{IROH_SCHEME}{}", self.endpoint_text());
        let mut sep = '?';
        match &self.relay {
            TunnelRelay::Default => {}
            TunnelRelay::Url(u) => {
                out.push_str(&format!("{sep}relay={}", percent_encode(u)));
                sep = '&';
            }
            TunnelRelay::Disabled => {
                out.push_str(&format!("{sep}relay=none"));
                sep = '&';
            }
        }
        for a in self.addrs.iter().take(MAX_TUNNEL_ADDRS) {
            out.push_str(&format!("{sep}addr={}", percent_encode(&a.to_string())));
            sep = '&';
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::HouseholdKey;

    fn now() -> Moment {
        Moment::parse("2026-11-28T09:30:00.000Z").unwrap()
    }

    #[test]
    fn the_signed_bytes_start_with_the_context_line_and_name_the_hub() {
        let hub = DeviceId::random();
        let m = request_message("GET", "/api/v1/photos/albums", &hub, now(), &[7; 16], b"");
        let text = String::from_utf8(m).unwrap();
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(lines[0], REQUEST_CONTEXT);
        assert_eq!(lines[1], "GET");
        assert_eq!(lines[2], "/api/v1/photos/albums");
        assert_eq!(lines[3], hub.to_text());
        assert_eq!(lines[4], now().to_text());
        assert_eq!(lines[5], hex::encode([7u8; 16]));
        assert_eq!(lines[6], hex::encode(Sha256::digest(b"")));
    }

    #[test]
    fn a_signature_verifies_only_for_its_own_hub_and_request() {
        let (device, key, hub) = (
            DeviceId::random(),
            DeviceSigningKey::generate(),
            DeviceId::random(),
        );
        let t = "/api/v1/photos/feed?album=a1";
        let s = sign_hub_request(device, &key, hub, "GET", t, b"", now());
        let v = key.verifying_key();
        verify_hub_signature(&v, "GET", t, &hub, s.at, &s.nonce, b"", &s.signature).unwrap();
        let other = DeviceId::random();
        assert!(
            verify_hub_signature(&v, "GET", t, &other, s.at, &s.nonce, b"", &s.signature).is_err()
        );
        assert!(
            verify_hub_signature(&v, "GET", "/x", &hub, s.at, &s.nonce, b"", &s.signature).is_err()
        );
        let stranger = DeviceSigningKey::generate().verifying_key();
        assert!(
            verify_hub_signature(&stranger, "GET", t, &hub, s.at, &s.nonce, b"", &s.signature)
                .is_err()
        );
        assert_eq!(s.headers()[0], (HEADER_DEVICE, device.to_text()));
    }

    #[test]
    fn an_answer_opens_only_for_its_request_and_with_its_key() {
        let (device, key, hub) = (
            DeviceId::random(),
            DeviceSigningKey::generate(),
            DeviceId::random(),
        );
        let signed = sign_hub_request(device, &key, hub, "GET", "/a", b"", now());
        let keys: KeyRing = [HouseholdKey::generate(1), HouseholdKey::generate(2)]
            .into_iter()
            .collect();
        let to = AnswerTo {
            device: &device,
            method: "GET",
            target: "/a",
            nonce: &signed.nonce,
        };
        let sealed = seal_hub_response(&keys, &hub, to, "image/webp", b"pixels").unwrap();
        assert_eq!(sealed.key_number, 2);
        let opened = unseal_hub_response(&keys, &signed, 2, &sealed.body).unwrap();
        assert_eq!(opened.content_type, "image/webp");
        assert_eq!(&opened.body[..], b"pixels");
        let other = sign_hub_request(device, &key, hub, "GET", "/a", b"", now());
        assert_eq!(
            unseal_hub_response(&keys, &other, 2, &sealed.body).unwrap_err(),
            SealError::CannotOpen
        );
        assert_eq!(
            unseal_hub_response(&keys, &signed, 1, &sealed.body).unwrap_err(),
            SealError::CannotOpen
        );
        assert_eq!(
            unseal_hub_response(&keys, &signed, 3, &sealed.body).unwrap_err(),
            SealError::UnknownKey(3)
        );
        assert_eq!(
            seal_hub_response(&KeyRing::new(), &hub, to, "a/b", b"").unwrap_err(),
            SealError::NoKey
        );
    }
    #[test]
    fn a_request_body_opens_only_at_its_hub_for_its_request() {
        let (device, hub) = (DeviceId::random(), DeviceId::random());
        let keys: KeyRing = [HouseholdKey::generate(1), HouseholdKey::generate(2)]
            .into_iter()
            .collect();
        let t = "/api/v1/ask/jobs";
        let sealed = seal_hub_request_body(
            &keys,
            &hub,
            &device,
            "POST",
            t,
            "application/json",
            br#"{"question":"What is the Millers' address?"}"#,
        )
        .unwrap();
        assert_eq!(&sealed[..4], &2u32.to_be_bytes(), "the newest key, named");
        assert!(!sealed.windows(7).any(|w| w == b"Millers"));
        let opened = open_hub_request_body(&keys, &hub, &device, "POST", t, &sealed).unwrap();
        assert_eq!(opened.content_type, "application/json");
        assert!(opened.body.starts_with(b"{\"question\""));
        let other = DeviceId::random();
        for (h, d, m, target) in [
            (&other, &device, "POST", t),
            (&hub, &other, "POST", t),
            (&hub, &device, "GET", t),
            (&hub, &device, "POST", "/api/v1/ask/jobs/x"),
        ] {
            assert_eq!(
                open_hub_request_body(&keys, h, d, m, target, &sealed).unwrap_err(),
                SealError::CannotOpen
            );
        }
        let mut renumbered = sealed.clone();
        renumbered[3] = 1;
        assert!(open_hub_request_body(&keys, &hub, &device, "POST", t, &renumbered).is_err());
        renumbered[3] = 9;
        assert_eq!(
            open_hub_request_body(&keys, &hub, &device, "POST", t, &renumbered).unwrap_err(),
            SealError::UnknownKey(9)
        );
        assert!(open_hub_request_body(&keys, &hub, &device, "POST", t, b"ab").is_err());
        // An answer's key never opens a request's body: the labels differ.
        let to = AnswerTo {
            device: &device,
            method: "POST",
            target: t,
            nonce: &[0; 16],
        };
        let answer = seal_hub_response(&keys, &hub, to, "application/json", b"{}").unwrap();
        let mut as_body = 2u32.to_be_bytes().to_vec();
        as_body.extend_from_slice(&answer.body);
        assert!(open_hub_request_body(&keys, &hub, &device, "POST", t, &as_body).is_err());
    }

    #[test]
    fn tunnel_frames_round_trip_within_their_limits() {
        let head = TunnelRequestHead {
            method: "POST".into(),
            target: "/api/v1/ask/jobs".into(),
            headers: vec![
                ("Homefellow-Device".into(), DeviceId::random().to_text()),
                ("Content-Type".into(), SEALED_CONTENT_TYPE.into()),
            ],
        };
        let frame = encode_tunnel_request(&head, b"sealed").unwrap();
        let n = tunnel_head_len(frame[..4].try_into().unwrap()).unwrap();
        assert_eq!(decode_tunnel_request_head(&frame[4..4 + n]).unwrap(), head);
        let m = tunnel_request_body_len(frame[4 + n..8 + n].try_into().unwrap()).unwrap();
        assert_eq!(&frame[8 + n..], b"sealed");
        assert_eq!(m, 6);

        let answer = TunnelResponseHead {
            status: 200,
            headers: vec![("Homefellow-Key".into(), "2".into())],
        };
        let start = encode_tunnel_response_head(&answer, 1234).unwrap();
        let n = tunnel_head_len(start[..4].try_into().unwrap()).unwrap();
        assert_eq!(
            decode_tunnel_response_head(&start[4..4 + n]).unwrap(),
            answer
        );
        assert_eq!(
            tunnel_response_body_len(start[4 + n..].try_into().unwrap(), u64::MAX).unwrap(),
            1234
        );
        assert_eq!(
            tunnel_response_body_len(1234u64.to_be_bytes(), 1000).unwrap_err(),
            TunnelFrameError::BodyTooLarge
        );

        // What a misbehaving peer might send is refused before it's read.
        assert_eq!(
            tunnel_head_len((MAX_TUNNEL_HEAD_BYTES as u32 + 1).to_be_bytes()).unwrap_err(),
            TunnelFrameError::HeadTooLarge
        );
        assert!(tunnel_head_len([0; 4]).is_err());
        assert_eq!(
            tunnel_request_body_len((MAX_TUNNEL_REQUEST_BODY_BYTES as u32 + 1).to_be_bytes())
                .unwrap_err(),
            TunnelFrameError::BodyTooLarge
        );
        assert_eq!(
            tunnel_response_body_len(u64::MAX.to_be_bytes(), u64::MAX).unwrap_err(),
            TunnelFrameError::BodyTooLarge
        );
        assert_eq!(
            encode_tunnel_request(&head, &vec![0; MAX_TUNNEL_REQUEST_BODY_BYTES + 1]).unwrap_err(),
            TunnelFrameError::BodyTooLarge
        );
        for bad in [
            TunnelRequestHead {
                method: "get".into(),
                ..head.clone()
            },
            TunnelRequestHead {
                target: "api".into(),
                ..head.clone()
            },
            TunnelRequestHead {
                target: "/a b".into(),
                ..head.clone()
            },
            TunnelRequestHead {
                headers: vec![("Bad Name".into(), "x".into())],
                ..head.clone()
            },
            TunnelRequestHead {
                headers: vec![("X".into(), "line\r\nbreak".into())],
                ..head.clone()
            },
            TunnelRequestHead {
                headers: vec![("X".into(), "y".into()); MAX_TUNNEL_HEADERS + 1],
                ..head.clone()
            },
        ] {
            assert!(encode_tunnel_request(&bad, b"").is_err(), "{bad:?}");
            let json = serde_json::to_vec(&bad).unwrap();
            assert!(decode_tunnel_request_head(&json).is_err(), "{bad:?}");
        }
        assert!(
            decode_tunnel_request_head(br#"{"method":"GET","target":"/","headers":[],"x":1}"#)
                .is_err()
        );
        assert!(decode_tunnel_request_head(b"not json").is_err());
        assert!(encode_tunnel_response_head(
            &TunnelResponseHead {
                status: 42,
                headers: vec![]
            },
            0
        )
        .is_err());
    }

    #[test]
    fn tunnel_addresses_read_and_write_back() {
        let key = DeviceSigningKey::generate().verifying_key().to_bytes();
        let id = hex::encode(key);
        let plain = IrohHubAddress::parse(&format!("iroh://{id}")).unwrap();
        assert_eq!(plain.endpoint, key);
        assert_eq!(plain.relay, TunnelRelay::Default);
        assert!(plain.addrs.is_empty());
        assert_eq!(plain.to_text(), format!("iroh://{id}"));
        assert_eq!(plain.relay.url(), Some(DEFAULT_TUNNEL_RELAY));
        assert_eq!(
            IrohHubAddress::parse(&format!(" iroh://{}/ ", id.to_uppercase())).unwrap(),
            plain
        );

        let full = IrohHubAddress {
            endpoint: key,
            relay: TunnelRelay::Url("https://relay.example".into()),
            addrs: vec![
                "192.0.2.20:7423".parse().unwrap(),
                "[2001:db8::20]:7423".parse().unwrap(),
            ],
        };
        let text = full.to_text();
        assert_eq!(
            text,
            format!("iroh://{id}?relay=https://relay.example&addr=192.0.2.20:7423&addr=%5B2001:db8::20%5D:7423")
        );
        assert_eq!(IrohHubAddress::parse(&text).unwrap(), full);
        let direct = IrohHubAddress {
            relay: TunnelRelay::Disabled,
            ..full.clone()
        };
        assert_eq!(IrohHubAddress::parse(&direct.to_text()).unwrap(), direct);
        assert_eq!(
            IrohHubAddress::parse(&format!("iroh://{id}?relay=http://127.0.0.1:3340"))
                .unwrap()
                .relay,
            TunnelRelay::Url("http://127.0.0.1:3340".into())
        );
        assert_eq!(
            IrohHubAddress::parse(&format!("iroh://{id}?relay={DEFAULT_TUNNEL_RELAY}"))
                .unwrap()
                .relay,
            TunnelRelay::Default
        );

        let not_a_key = hex::encode(
            (0u8..=255)
                .map(|b| [b; 32])
                .find(|k| ed25519_dalek::VerifyingKey::from_bytes(k).is_err())
                .expect("some bytes aren't a public key"),
        );
        for bad in [
            String::new(),
            format!("http://{id}"),
            "iroh://".to_owned(),
            format!("iroh://{}", &id[..60]),
            format!("iroh://{not_a_key}"),
            format!("iroh://{id}?relay=http://relay.example"),
            format!("iroh://{id}?relay=ftp://relay.example"),
            format!("iroh://{id}?relay=https://relay.example&relay=ftp://bad.example"),
            format!("iroh://{id}?addr=hub.local:7423"),
            format!("iroh://{id}?addr"),
            format!("iroh://{id}?addr=%zz"),
            format!("iroh://{id} x"),
        ] {
            assert_eq!(IrohHubAddress::parse(&bad), None, "{bad}");
        }
        // Unknown query hints and fallback relay parameters are tolerated for forward compatibility.
        let tolerant = IrohHubAddress::parse(&format!(
            "iroh://{id}?colour=blue&relay=https://relay-a.example&relay=https://relay-b.example&addr=192.168.1.4:7423"
        ))
        .expect("unknown hints and fallback relays must parse");
        assert_eq!(
            tolerant.relay,
            TunnelRelay::Url("https://relay-a.example".into())
        );
        assert_eq!(tolerant.addrs.len(), 1);
        assert_eq!(TunnelRelay::parse("off"), Some(TunnelRelay::Disabled));
        assert!(TunnelRelay::parse("http://[::1]:3340").is_some());
        assert_eq!(TunnelRelay::parse("https://"), None);
    }
}
