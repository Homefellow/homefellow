//! Household devices' requests to the hub, signed with their device keys; the hub's answers, sealed under the
//! household key. Plain LAN HTTP is then private and the hub's own (no certificates on the LAN), and a device a
//! grown-up removes loses the hub the moment the household moves to a new key.
//!
//! The wire format itself — what a request is signed over (`homefellow/v1/hub-request`, with the hub's own device
//! id inside), how an answer is sealed (`homefellow/v1/hub-response`, HKDF-SHA-256 from the household's newest key,
//! XChaCha20-Poly1305, bound to its request) — is `crate::hub`, shared with every device that asks
//! the hub (`homefellow_core`'s `Device::hub_photo_albums` and the rest), so the two halves can never drift. This
//! module is the hub's half: it checks a request ([`verify_request`]) and seals its answer ([`seal_response`]).
//!
//! The hub checks the device is on the household's member list now (`MemberList::current_member`), the
//! signature against the key the list has for it, the time within five minutes of its own clock either way, and
//! that it hasn't seen the nonce from that device within the window. A missing, malformed, stale, replayed or
//! wrongly signed request is `401`; a device that isn't (or is no longer) one of the household's is `403`.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Mutex;

use crate::hub::{seal_hub_response, verify_hub_signature, AnswerTo};
use crate::mailbox::{HEADER_AT, HEADER_DEVICE, HEADER_NONCE, HEADER_SIGNATURE};
use crate::{DeviceId, KeyRing, MemberList, Moment};

pub use crate::hub::{
    sign_hub_request, unseal_hub_response, HubResponse, SealError, Sealed, SignedHubRequest,
    HEADER_HUB_TIME, HEADER_KEY, MAX_SKEW_MS, REQUEST_CONTEXT, RESPONSE_LABEL, SEALED_CONTENT_TYPE,
};

/// One request: its method, its target as sent (path and query, what a signature covers), the path and query
/// apart, headers with lower-case names, and the body.
#[derive(Debug, Clone)]
pub struct Request {
    /// `GET`, `POST`, …
    pub method: String,
    /// The path and query exactly as sent.
    pub target: String,
    /// The path, before any `?`.
    pub path: String,
    /// The query's pairs, decoded.
    pub query: Vec<(String, String)>,
    /// The headers, names in lower case.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Request {
    /// A header's value.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
    /// A query parameter's value.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// A query string's pairs, decoded.
pub fn parse_query(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) => (form_decode(k), form_decode(v)),
            None => (form_decode(pair), String::new()),
        })
        .collect()
}

/// A form or query value: `+` is a space, `%XX` a byte.
pub fn form_decode(v: &str) -> String {
    decode(v, true)
}

/// A path segment: `%XX` a byte (and `+` itself).
pub fn path_decode(v: &str) -> String {
    decode(v, false)
}

fn decode(v: &str, plus_is_space: bool) -> String {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = v.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' if plus_is_space => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(hi), Some(lo)) => {
                    out.push(hi << 4 | lo);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The most nonces kept for one device inside the window; past that its requests wait (`429`).
pub const MAX_NONCES_PER_DEVICE: usize = 20_000;

/// Why a request to the hub was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Missing, malformed, wrongly signed, stale or replayed: `401`.
    Unauthenticated(&'static str),
    /// Signed at a time too far from the hub's clock (with the hub's time): `401`.
    Stale(Moment),
    /// Not one of the household's devices now: `403`.
    NotAMember,
    /// Too many requests from one device inside the window: `429`.
    TooMany,
}

impl Refusal {
    /// The HTTP status it's answered with.
    pub fn status(&self) -> u16 {
        match self {
            Refusal::Unauthenticated(_) | Refusal::Stale(_) => 401,
            Refusal::NotAMember => 403,
            Refusal::TooMany => 429,
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unauthenticated(why) => f.write_str(why),
            Refusal::Stale(_) => f.write_str(
                "the request's time is more than five minutes from the hub's; correct for the hub's time \
                 (Homefellow-Hub-Time) and sign it again",
            ),
            Refusal::NotAMember => f.write_str("this device isn't one of the household's"),
            Refusal::TooMany => f.write_str("too many requests from this device; wait a moment"),
        }
    }
}

/// A request the hub checked: who sent it, and what its answer is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    /// The device.
    pub device: DeviceId,
    /// The request's method.
    pub method: String,
    /// Its path and query.
    pub target: String,
    /// Its nonce.
    pub nonce: [u8; 16],
}

/// One device's nonces seen within the window, each with when its request was signed (milliseconds).
type Seen = VecDeque<([u8; 16], i64)>;

/// The nonces of requests seen within the window, per device: a request is good once.
#[derive(Debug, Default)]
pub struct NonceCache {
    seen: Mutex<HashMap<DeviceId, Seen>>,
}

impl NonceCache {
    /// Records `nonce` from `device`, signed at `at_ms`, if it's new; refuses a repeat. Nonces whose request can
    /// no longer pass the clock check are let go.
    fn record(
        &self,
        device: &DeviceId,
        nonce: [u8; 16],
        at_ms: i64,
        now_ms: i64,
    ) -> Result<(), Refusal> {
        let mut seen = self.seen.lock().unwrap_or_else(|p| p.into_inner());
        let list = seen.entry(*device).or_default();
        list.retain(|(_, at)| *at >= now_ms - MAX_SKEW_MS);
        if list.iter().any(|(n, _)| *n == nonce) {
            return Err(Refusal::Unauthenticated(
                "this request was already made once (its nonce was seen); sign it again",
            ));
        }
        if list.len() >= MAX_NONCES_PER_DEVICE {
            return Err(Refusal::TooMany);
        }
        list.push_back((nonce, at_ms));
        Ok(())
    }
}

fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.header(&name.to_ascii_lowercase())
}

/// Checks a request to the hub `hub` against the household's member list at `now`: signed by a device that
/// belongs now, for this hub, in time, and not seen before.
pub fn verify_request(
    req: &Request,
    hub: &DeviceId,
    members: &MemberList,
    now: Moment,
    nonces: &NonceCache,
) -> Result<Verified, Refusal> {
    use base64::Engine as _;
    let missing = Refusal::Unauthenticated(
        "this needs a request signed by one of the household's devices (Homefellow-Device, -At, -Nonce, \
         -Signature)",
    );
    let (Some(device), Some(at), Some(nonce), Some(signature)) = (
        header(req, HEADER_DEVICE),
        header(req, HEADER_AT),
        header(req, HEADER_NONCE),
        header(req, HEADER_SIGNATURE),
    ) else {
        return Err(missing);
    };
    let malformed = || Refusal::Unauthenticated("the request's signature headers don't read");
    let device = DeviceId::parse(device).map_err(|_| malformed())?;
    let at = Moment::parse(at).map_err(|_| malformed())?;
    let mut n = [0u8; 16];
    hex::decode_to_slice(nonce, &mut n).map_err(|_| malformed())?;
    let sig: [u8; 64] = base64::engine::general_purpose::STANDARD
        .decode(signature)
        .ok()
        .and_then(|s| s.try_into().ok())
        .ok_or_else(malformed)?;
    // The key the list has for the device, removed or not: a removed device's good signature is told it no
    // longer belongs, and nobody else learns who does.
    let member = members.get(&device).ok_or(Refusal::NotAMember)?;
    match verify_hub_signature(
        &member.signing_key,
        &req.method,
        &req.target,
        hub,
        at,
        &n,
        &req.body,
        &sig,
    ) {
        Ok(()) => {}
        Err(crate::Error::WeakKey) => return Err(Refusal::NotAMember),
        Err(_) => {
            return Err(Refusal::Unauthenticated(
                "the signature doesn't check out for this hub (signed for another hub or the mailbox, or \
                 changed on the way)",
            ))
        }
    }
    members
        .current_member(&device)
        .map_err(|_| Refusal::NotAMember)?;
    let skew = now.as_millis() - at.as_millis();
    if !(-MAX_SKEW_MS..=MAX_SKEW_MS).contains(&skew) {
        return Err(Refusal::Stale(now));
    }
    nonces.record(&device, n, at.as_millis(), now.as_millis())?;
    Ok(Verified {
        device,
        method: req.method.clone(),
        target: req.target.clone(),
        nonce: n,
    })
}

/// Seals `body` (of `content_type`) as the hub `hub`'s answer to `request`, under the household's newest key.
pub fn seal_response(
    keys: &KeyRing,
    hub: &DeviceId,
    request: &Verified,
    content_type: &str,
    body: &[u8],
) -> Result<Sealed, SealError> {
    seal_hub_response(
        keys,
        hub,
        AnswerTo {
            device: &request.device,
            method: &request.method,
            target: &request.target,
            nonce: &request.nonce,
        },
        content_type,
        body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mailbox::RequestAuth;
    use crate::{DeviceSigningKey, HouseholdId, HouseholdKey, Member, SealingSecretKey};

    struct Device {
        id: DeviceId,
        key: DeviceSigningKey,
    }

    fn device() -> Device {
        Device {
            id: DeviceId::random(),
            key: DeviceSigningKey::generate(),
        }
    }

    fn member(d: &Device, removed: bool) -> Member {
        Member {
            device: d.id,
            signing_key: d.key.verifying_key(),
            sealing_key: SealingSecretKey::generate().public_key(),
            adult: false,
            joined_at: 1,
            removed_at: removed.then_some(5),
        }
    }

    fn list(members: Vec<Member>) -> MemberList {
        MemberList {
            household: HouseholdId::random(),
            version: 1,
            key_number: 1,
            key_changed_at: 1,
            as_of: 1,
            used_invites: Default::default(),
            members,
            recovery: None,
        }
    }

    fn request(signed: &SignedHubRequest, body: &[u8]) -> Request {
        let (path, query) = match signed.target.split_once('?') {
            Some((p, q)) => (p.to_owned(), parse_query(q)),
            None => (signed.target.clone(), Vec::new()),
        };
        Request {
            method: signed.method.clone(),
            target: signed.target.clone(),
            path,
            query,
            headers: signed
                .headers()
                .iter()
                .map(|(n, v)| (n.to_ascii_lowercase(), v.clone()))
                .collect(),
            body: body.to_vec(),
        }
    }

    fn now() -> Moment {
        Moment::parse("2026-11-28T09:30:00.000Z").unwrap()
    }

    #[test]
    fn a_signed_request_passes_once_and_its_answer_opens_only_for_it() {
        let (phone, hub) = (device(), device());
        let members = list(vec![member(&phone, false), member(&hub, false)]);
        let nonces = NonceCache::default();
        let target = "/api/v1/photos/feed?album=a1";
        let signed = sign_hub_request(phone.id, &phone.key, hub.id, "GET", target, b"", now());
        let verified =
            verify_request(&request(&signed, b""), &hub.id, &members, now(), &nonces).unwrap();
        assert_eq!(verified.device, phone.id);
        assert_eq!(
            verify_request(&request(&signed, b""), &hub.id, &members, now(), &nonces).unwrap_err(),
            Refusal::Unauthenticated(
                "this request was already made once (its nonce was seen); sign it again"
            ),
            "a replay"
        );

        let keys: KeyRing = [HouseholdKey::generate(1), HouseholdKey::generate(2)]
            .into_iter()
            .collect();
        let sealed =
            seal_response(&keys, &hub.id, &verified, "application/json", b"{\"ok\":1}").unwrap();
        assert_eq!(sealed.key_number, 2, "the newest key");
        assert!(!sealed.body.windows(6).any(|w| w == b"\"ok\":1"));
        let opened = unseal_hub_response(&keys, &signed, sealed.key_number, &sealed.body).unwrap();
        assert_eq!(opened.content_type, "application/json");
        assert_eq!(&opened.body[..], b"{\"ok\":1}");

        // Not for another request, nor changed on the way, nor without the key.
        let other = sign_hub_request(phone.id, &phone.key, hub.id, "GET", target, b"", now());
        assert_eq!(
            unseal_hub_response(&keys, &other, 2, &sealed.body).unwrap_err(),
            SealError::CannotOpen
        );
        let mut changed = sealed.body.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(unseal_hub_response(&keys, &signed, 2, &changed).is_err());
        let old: KeyRing = [HouseholdKey::from_bytes(
            1,
            keys.get(1).unwrap().secret_bytes(),
        )]
        .into_iter()
        .collect();
        assert_eq!(
            unseal_hub_response(&old, &signed, 2, &sealed.body).unwrap_err(),
            SealError::UnknownKey(2)
        );
    }

    #[test]
    fn signatures_for_the_mailbox_another_hub_or_another_body_are_refused() {
        let (phone, hub, other_hub) = (device(), device(), device());
        let members = list(vec![member(&phone, false)]);
        let nonces = NonceCache::default();
        let target = "/api/v1/photos/albums";
        let unauthenticated =
            |r: Result<Verified, Refusal>| matches!(r, Err(Refusal::Unauthenticated(_)));

        let for_other = sign_hub_request(
            phone.id,
            &phone.key,
            other_hub.id,
            "GET",
            target,
            b"",
            now(),
        );
        assert!(unauthenticated(verify_request(
            &request(&for_other, b""),
            &hub.id,
            &members,
            now(),
            &nonces
        )));

        let auth = RequestAuth::sign(phone.id, &phone.key, "GET", target, b"", now());
        let mut req = request(
            &sign_hub_request(phone.id, &phone.key, hub.id, "GET", target, b"", now()),
            b"",
        );
        req.headers = auth
            .to_headers()
            .iter()
            .map(|(n, v)| (n.to_ascii_lowercase(), v.clone()))
            .collect();
        assert!(unauthenticated(verify_request(
            &req,
            &hub.id,
            &members,
            now(),
            &nonces
        )));

        let signed = sign_hub_request(phone.id, &phone.key, hub.id, "POST", target, b"a", now());
        assert!(unauthenticated(verify_request(
            &request(&signed, b"b"),
            &hub.id,
            &members,
            now(),
            &nonces
        )));
        let mut moved = request(&signed, b"a");
        moved.target = "/api/v1/photos/feed".into();
        assert!(unauthenticated(verify_request(
            &moved,
            &hub.id,
            &members,
            now(),
            &nonces
        )));

        let mut bare = request(&signed, b"a");
        bare.headers.clear();
        assert!(unauthenticated(verify_request(
            &bare,
            &hub.id,
            &members,
            now(),
            &nonces
        )));
    }

    #[test]
    fn strangers_removed_devices_and_stale_requests_are_refused() {
        let (phone, removed, stranger, hub) = (device(), device(), device(), device());
        let members = list(vec![member(&phone, false), member(&removed, true)]);
        let nonces = NonceCache::default();
        let t = "/api/v1/photos/albums";
        for (d, want) in [(&removed, 403), (&stranger, 403)] {
            let s = sign_hub_request(d.id, &d.key, hub.id, "GET", t, b"", now());
            let r = verify_request(&request(&s, b""), &hub.id, &members, now(), &nonces);
            assert_eq!(r.unwrap_err().status(), want);
        }
        let early = now().plus_millis(-MAX_SKEW_MS - 1).unwrap();
        let s = sign_hub_request(phone.id, &phone.key, hub.id, "GET", t, b"", early);
        assert_eq!(
            verify_request(&request(&s, b""), &hub.id, &members, now(), &nonces).unwrap_err(),
            Refusal::Stale(now())
        );
        let edge = now().plus_millis(-MAX_SKEW_MS).unwrap();
        let s = sign_hub_request(phone.id, &phone.key, hub.id, "GET", t, b"", edge);
        verify_request(&request(&s, b""), &hub.id, &members, now(), &nonces).unwrap();
    }

    #[test]
    fn nonces_are_let_go_once_their_request_could_no_longer_pass() {
        let cache = NonceCache::default();
        let d = DeviceId::random();
        let t0 = now().as_millis();
        cache.record(&d, [1; 16], t0, t0).unwrap();
        assert!(cache.record(&d, [1; 16], t0, t0 + 1000).is_err());
        cache.record(&d, [2; 16], t0, t0 + 1000).unwrap();
        // Ten minutes on, the first can't pass the clock check anyway: it's let go.
        let later = t0 + 2 * MAX_SKEW_MS + 1;
        cache.record(&d, [3; 16], later, later).unwrap();
        assert_eq!(cache.seen.lock().unwrap()[&d].len(), 1);
    }
}
