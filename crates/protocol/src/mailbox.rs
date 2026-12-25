//! The mailbox's requests (formats section 11): request and response types, how a request is authenticated,
//! sealed files, and the `Mailbox` trait an HTTP client and an in-process mailbox both implement.
//!
//! Every request is an HTTP `POST` of the request as canonical JSON to its `PATH`; the response is JSON.
//! Requests other than starting, joining and using recovery carry a `RequestAuth` in three headers.

use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::bundle::{Bundle, StampedBundle};
use crate::canonical;
use crate::ids::{DeviceId, HouseholdId, RowId};
use crate::keys::TicketHash;
use crate::keys::{
    DeviceSigningKey, FileAddress, HouseholdKey, KeyRing, SealedHouseholdKey, Signature,
    VerifyingKey,
};
use crate::membership::{
    Admission, Authorisation, Join, Member, MemberList, Remove, SealedWelcome, SetRecovery, Signed,
    Start, UseRecovery,
};
use crate::value::Moment;
use crate::{b64, Error};

/// The HTTP method of every request.
pub const METHOD: &str = "POST";
/// The HTTP method of the live watch WebSocket upgrade.
pub const WATCH_METHOD: &str = "GET";
/// The path of the live watch WebSocket upgrade.
pub const WATCH_PATH: &str = "/v1/watch";
/// Header carrying the household id for `GET /v1/watch` (kept out of URLs).
pub const HEADER_HOUSEHOLD: &str = "Homefellow-Household";
/// Header carrying the signing device's id.
pub const HEADER_DEVICE: &str = "Homefellow-Device";
/// Header carrying when the request was signed, as a UTC moment.
pub const HEADER_AT: &str = "Homefellow-At";
/// Header carrying the request's signature, base64.
pub const HEADER_SIGNATURE: &str = "Homefellow-Signature";
/// Advisory header carrying the mailbox wire protocol version this client speaks (`1`).
pub const HEADER_PROTOCOL: &str = "Homefellow-Protocol";
/// Advisory header carrying the client app version (e.g. `0.1.0`).
pub const HEADER_APP: &str = "Homefellow-App";
/// The current mailbox wire protocol version.
pub const PROTOCOL_VERSION: u32 = 1;
/// How far a request's time may be from the mailbox's clock: five minutes either way.
pub const MAX_REQUEST_SKEW_MS: i64 = 5 * 60 * 1000;

const REQUEST_CONTEXT: &str = "homefellow/v1/request";

/// Header carrying the request's random nonce, hex.
pub const HEADER_NONCE: &str = "Homefellow-Nonce";

/// What authenticates a request: the device, when it signed by the mailbox's clock as best it knows it, a
/// random nonce so that two otherwise identical requests differ, and a signature over the method, the path,
/// that time, the nonce and the SHA-256 of the body. Mutating requests and `/v1/watch` upgrades are
/// single-use with persisted nonces; idempotent read-only requests on hibernating Workers enforce nonces
/// in memory between evictions and rely on the signature plus ±5 minute freshness window across evictions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestAuth {
    /// The signing device.
    pub device: DeviceId,
    /// When it signed.
    pub at: Moment,
    /// 16 random bytes.
    #[serde(with = "b64::array")]
    pub nonce: [u8; 16],
    /// The signature.
    pub signature: Signature,
}

/// SHA-256 digest of a raw HTTP request body, used to verify `RequestAuth` without re-serialising the parsed
/// request struct.
pub fn body_digest(body: &[u8]) -> [u8; 32] {
    Sha256::digest(body).into()
}

fn auth_bytes_digest(
    method: &str,
    path: &str,
    at: Moment,
    nonce: &[u8; 16],
    digest: &[u8; 32],
) -> Vec<u8> {
    format!(
        "{method}\n{path}\n{}\n{}\n{}",
        at.to_text(),
        hex::encode(nonce),
        hex::encode(digest)
    )
    .into_bytes()
}

fn auth_bytes(method: &str, path: &str, at: Moment, nonce: &[u8; 16], body: &[u8]) -> Vec<u8> {
    auth_bytes_digest(method, path, at, nonce, &body_digest(body))
}

impl RequestAuth {
    /// Signs a request's method, path and body as `device` at `at` (from `ClockOffset::now` when the device has
    /// been told the mailbox's time).
    pub fn sign(
        device: DeviceId,
        key: &DeviceSigningKey,
        method: &str,
        path: &str,
        body: &[u8],
        at: Moment,
    ) -> Self {
        let mut nonce = [0u8; 16];
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut nonce);
        Self::sign_with_nonce(device, key, method, path, body, at, nonce)
    }

    pub(crate) fn sign_with_nonce(
        device: DeviceId,
        key: &DeviceSigningKey,
        method: &str,
        path: &str,
        body: &[u8],
        at: Moment,
        nonce: [u8; 16],
    ) -> Self {
        let signature = key.sign(REQUEST_CONTEXT, &auth_bytes(method, path, at, &nonce, body));
        RequestAuth {
            device,
            at,
            nonce,
            signature,
        }
    }
    /// Checks the signature with the device's key from the member list, then that it was made within five
    /// minutes of the mailbox's `now`, either way. A request outside the window is refused with the mailbox's
    /// time, so the device can correct for its clock and try again. Checking the nonce is unused is the
    /// mailbox's part.
    pub fn verify(
        &self,
        key: &VerifyingKey,
        method: &str,
        path: &str,
        body: &[u8],
        now: Moment,
    ) -> Result<(), Error> {
        self.verify_digest(key, method, path, &body_digest(body), now)
    }

    /// Like [`RequestAuth::verify`], taking a precomputed SHA-256 digest of the raw request body bytes.
    pub fn verify_digest(
        &self,
        key: &VerifyingKey,
        method: &str,
        path: &str,
        digest: &[u8; 32],
        now: Moment,
    ) -> Result<(), Error> {
        key.verify(
            REQUEST_CONTEXT,
            &auth_bytes_digest(method, path, self.at, &self.nonce, digest),
            &self.signature,
        )?;
        // Moments lie within years 0000-9999, so this difference can't overflow.
        let skew = now.as_millis() - self.at.as_millis();
        if !(-MAX_REQUEST_SKEW_MS..=MAX_REQUEST_SKEW_MS).contains(&skew) {
            return Err(Error::StaleRequest { mailbox_time: now });
        }
        Ok(())
    }
    /// The four header values: device, time, nonce, signature.
    pub fn to_headers(&self) -> [(&'static str, String); 4] {
        [
            (HEADER_DEVICE, self.device.to_text()),
            (HEADER_AT, self.at.to_text()),
            (HEADER_NONCE, hex::encode(self.nonce)),
            (HEADER_SIGNATURE, b64::encode(&self.signature.0)),
        ]
    }
    /// Reads the four header values back.
    pub fn from_headers(
        device: &str,
        at: &str,
        nonce: &str,
        signature: &str,
    ) -> Result<Self, Error> {
        let sig: [u8; 64] = b64::decode(signature)?
            .try_into()
            .map_err(|_| Error::format("a signature is 64 bytes"))?;
        let mut n = [0u8; 16];
        hex::decode_to_slice(nonce, &mut n)
            .map_err(|_| Error::format("a nonce is 16 bytes in hex"))?;
        Ok(RequestAuth {
            device: DeviceId::parse(device)?,
            at: Moment::parse(at)?,
            nonce: n,
            signature: Signature(sig),
        })
    }
}

/// How far this device's clock is from the mailbox's, learned from a `StaleRequest` refusal. Kept apart from
/// the entry clock: it only decides the time a request is signed with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClockOffset {
    millis: i64,
}

impl ClockOffset {
    /// Learns the offset from the mailbox's time in a refusal, read when the refusal arrived (`local_now`).
    pub fn learn(&mut self, mailbox_time: Moment, local_now: Moment) {
        self.millis = mailbox_time.as_millis() - local_now.as_millis();
    }
    /// The mailbox's time as best this device knows it.
    pub fn now(&self, local_now: Moment) -> Result<Moment, Error> {
        local_now.plus_millis(self.millis)
    }
    /// Signs a request with the corrected time.
    pub fn sign<R: Request>(
        &self,
        request: R,
        device: DeviceId,
        key: &DeviceSigningKey,
        local_now: Moment,
    ) -> Result<Authed<R>, Error> {
        Authed::sign(request, device, key, self.now(local_now)?)
    }
    /// Signs a `GET /v1/watch` WebSocket upgrade with the corrected time.
    pub fn sign_watch(
        &self,
        household: HouseholdId,
        device: DeviceId,
        key: &DeviceSigningKey,
        local_now: Moment,
    ) -> Result<WatchAuth, Error> {
        Ok(WatchAuth::sign(
            household,
            device,
            key,
            self.now(local_now)?,
        ))
    }
}

/// Authentication for a `GET /v1/watch` WebSocket upgrade. The household travels in `Homefellow-Household`
/// (never in the URL) and its canonical text is hashed as the body in `RequestAuth`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchAuth {
    /// The household to watch.
    pub household: HouseholdId,
    /// Who is connecting, and their signature over `("GET", "/v1/watch", at, nonce, household_text)`.
    pub auth: RequestAuth,
}

impl WatchAuth {
    /// Signs a `GET /v1/watch` upgrade for `household` as `device` at `at`.
    pub fn sign(
        household: HouseholdId,
        device: DeviceId,
        key: &DeviceSigningKey,
        at: Moment,
    ) -> Self {
        let payload = household.to_text();
        let auth = RequestAuth::sign(
            device,
            key,
            WATCH_METHOD,
            WATCH_PATH,
            payload.as_bytes(),
            at,
        );
        WatchAuth { household, auth }
    }

    /// Checks the signature and freshness against `key` and `now`, rebuilding the payload strictly from the
    /// parsed `HouseholdId`.
    pub fn verify(&self, key: &VerifyingKey, now: Moment) -> Result<(), Error> {
        let payload = self.household.to_text();
        self.auth
            .verify(key, WATCH_METHOD, WATCH_PATH, payload.as_bytes(), now)
    }

    /// The five header values: household, device, time, nonce, signature.
    pub fn to_headers(&self) -> [(&'static str, String); 5] {
        let [d, a, n, s] = self.auth.to_headers();
        [(HEADER_HOUSEHOLD, self.household.to_text()), d, a, n, s]
    }

    /// Reads the five header values back.
    pub fn from_headers(
        household: &str,
        device: &str,
        at: &str,
        nonce: &str,
        signature: &str,
    ) -> Result<Self, Error> {
        Ok(WatchAuth {
            household: HouseholdId::parse(household)?,
            auth: RequestAuth::from_headers(device, at, nonce, signature)?,
        })
    }
}

/// One of the mailbox's requests: where it goes and what comes back.
pub trait Request: Serialize + DeserializeOwned {
    /// Its path, under the mailbox's address.
    const PATH: &'static str;
    /// What the mailbox answers.
    type Response: Serialize + DeserializeOwned;
    /// The request body: canonical JSON, so the body hash is the same on both sides. Fails for a request
    /// that can't be written canonically, such as one holding a number beyond 2^53 - 1.
    fn body(&self) -> Result<Vec<u8>, Error> {
        canonical::to_vec(self)
    }
}

/// A request with its authentication.
#[derive(Debug, Clone)]
pub struct Authed<R> {
    /// The request.
    pub request: R,
    /// Who sent it, and their signature.
    pub auth: RequestAuth,
    /// Precomputed SHA-256 of the raw HTTP request bytes when parsed off the wire, so `verify` checks the
    /// exact received body without re-serialising large payloads (such as 10 MB `PutFile` bodies).
    body_digest: Option<[u8; 32]>,
}

impl<R: PartialEq> PartialEq for Authed<R> {
    fn eq(&self, other: &Self) -> bool {
        self.request == other.request && self.auth == other.auth
    }
}

impl<R: Eq> Eq for Authed<R> {}

impl<R> Authed<R> {
    /// Pairs a request with its authentication, verifying against the request's canonical body.
    pub fn new(request: R, auth: RequestAuth) -> Self {
        Authed {
            request,
            auth,
            body_digest: None,
        }
    }

    /// Pairs a parsed wire request with its authentication and the SHA-256 digest of the raw bytes received.
    pub fn with_digest(request: R, auth: RequestAuth, digest: [u8; 32]) -> Self {
        Authed {
            request,
            auth,
            body_digest: Some(digest),
        }
    }
}

impl<R: Request> Authed<R> {
    /// Signs `request` as `device` at `at`.
    pub fn sign(
        request: R,
        device: DeviceId,
        key: &DeviceSigningKey,
        at: Moment,
    ) -> Result<Self, Error> {
        let auth = RequestAuth::sign(device, key, METHOD, R::PATH, &request.body()?, at);
        Ok(Authed {
            request,
            auth,
            body_digest: None,
        })
    }
    /// Checks the signature with the sending device's key (looked up on the member list by `auth.device`), then
    /// its freshness. Uses the raw-body digest when parsed off the wire, otherwise canonical JSON of `request`.
    pub fn verify(&self, key: &VerifyingKey, now: Moment) -> Result<&R, Error> {
        match self.body_digest {
            Some(digest) => self
                .auth
                .verify_digest(key, METHOD, R::PATH, &digest, now)?,
            None => self
                .auth
                .verify(key, METHOD, R::PATH, &self.request.body()?, now)?,
        }
        Ok(&self.request)
    }
}

/// An empty answer: the request was done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {}

/// A file sealed under a household key, with the file's id bound in so it can't be passed off as another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedFile {
    /// Which household key sealed it.
    pub key_number: u32,
    /// The nonce, then the sealed contents.
    #[serde(with = "b64")]
    pub sealed: Vec<u8>,
}

fn file_aad(file: &RowId) -> Vec<u8> {
    format!("homefellow/v1/file\n{}", file.to_text()).into_bytes()
}

impl SealedFile {
    /// Seals a file's contents under `key`. `file` is its id, `RowId::file(contents)`.
    pub fn seal(contents: &[u8], file: &RowId, key: &HouseholdKey) -> Self {
        SealedFile {
            key_number: key.number(),
            sealed: key.seal(&file_aad(file), contents),
        }
    }
    /// Opens it and checks the contents are the file named.
    pub fn open(&self, file: &RowId, keys: &KeyRing) -> Result<Zeroizing<Vec<u8>>, Error> {
        let plain = keys
            .get(self.key_number)?
            .open(&file_aad(file), &self.sealed)?;
        if RowId::file(&plain) != *file {
            return Err(Error::CannotOpen);
        }
        Ok(plain)
    }
}

/// Start a household: the first device's keys, signed by it. Not authenticated: there's no list yet.
pub type StartRequest = Signed<Start>;
impl Request for Signed<Start> {
    const PATH: &'static str = "/v1/start";
    type Response = MemberList;
}

/// Join with a ticket. Not authenticated: the device isn't on the list until this succeeds.
///
/// A join can be asked again, for when the answer was lost: a repeat with the same ticket and the same keys
/// (device id, signing key, sealing key) gets the same answer, the same `SealedWelcome` bytes, until that
/// device has made its first signed request or the invite expires. A different device on that ticket gets
/// `MailboxError::TicketUsed`.
pub type JoinRequest = Signed<Join>;
impl Request for Signed<Join> {
    const PATH: &'static str = "/v1/join";
    type Response = JoinResponse;
}

/// What a joining device gets back. For a repeat of the same join the mailbox returns the same stored
/// `welcome` bytes; `members` is the list as it stands then, which may have moved on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinResponse {
    /// The welcome package, to open with the wrap key from the code: exactly the bytes the inviter left.
    pub welcome: SealedWelcome,
    /// The member list with the new device on it.
    pub members: MemberList,
}

/// Leave an invite: the sealed welcome package and the signed authorisation, which holds the ticket's hash, the
/// invite key's public half and the member list's version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaveInvite {
    /// Signed by an adult's device.
    pub authorisation: Signed<Authorisation>,
    /// The welcome package.
    pub welcome: SealedWelcome,
}
impl LeaveInvite {
    /// The member list's version it names. It is kept once, inside the signed authorisation, so the request
    /// and the authorisation can't disagree.
    pub fn list_version(&self) -> u64 {
        self.authorisation.body.list_version
    }
}

impl Request for LeaveInvite {
    const PATH: &'static str = "/v1/invite";
    type Response = Done;
}

/// Remove a device: changes the list and moves the key number on, in one step. Removing an adult's device carries a
/// new recovery code (`recovery`), applied first and together with the removal, or not at all (formats section 9).
/// On the wire, the signed removal's fields with `recovery` beside them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveRequest {
    /// The signed removal, made against the list the change of code (if any) leaves.
    #[serde(flatten)]
    pub remove: Signed<Remove>,
    /// The new recovery code, for an adult's device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<Box<SetRecoveryRequest>>,
}
impl Request for RemoveRequest {
    const PATH: &'static str = "/v1/remove";
    type Response = MemberList;
}
impl std::ops::Deref for RemoveRequest {
    type Target = Signed<Remove>;
    fn deref(&self) -> &Signed<Remove> {
        &self.remove
    }
}
impl From<Signed<Remove>> for RemoveRequest {
    fn from(remove: Signed<Remove>) -> Self {
        RemoveRequest {
            remove,
            recovery: None,
        }
    }
}

/// Read the member list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadMembers {
    /// The household.
    pub household: HouseholdId,
}
impl Request for ReadMembers {
    const PATH: &'static str = "/v1/members";
    type Response = MemberList;
}

/// Collect the household keys sealed to the asking device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectKeys {
    /// The household.
    pub household: HouseholdId,
}
impl Request for CollectKeys {
    const PATH: &'static str = "/v1/keys";
    type Response = CollectedKeys;
}

/// Household keys sealed to one device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectedKeys {
    /// Each key, sealed to the asking device's sealing key.
    pub keys: Vec<SealedHouseholdKey>,
}

/// Send a bundle. Sending the same bundle twice gets the same number back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendBundle {
    /// The bundle; its household is the household.
    pub bundle: Bundle,
}
impl Request for SendBundle {
    const PATH: &'static str = "/v1/send";
    type Response = Receipt;
}

/// The mailbox's receipt for a bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    /// Its number in the household's count.
    #[serde(deserialize_with = "canonical::count")]
    pub number: u64,
    /// When it was received.
    pub received: Moment,
}

/// Collect everything after a number in the household's count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectAfter {
    /// The household.
    pub household: HouseholdId,
    /// The last number already collected; 0 for everything.
    #[serde(deserialize_with = "canonical::count")]
    pub after: u64,
    /// Optional piggybacked acknowledgement through this number (same rules as `/v1/ack`).
    /// Omitted on the wire when `None` so older mailboxes compute the exact same canonical JSON hash.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "canonical::opt_count"
    )]
    pub ack_through: Option<u64>,
}
impl Request for CollectAfter {
    const PATH: &'static str = "/v1/collect";
    type Response = Collected;
}

/// What came after: bundles and membership changes in one order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collected {
    /// In number order, with no gaps.
    pub items: Vec<Delivery>,
    /// Whether the mailbox has more after the last item: ask again from there.
    pub more: bool,
    /// Whether any copy or file is currently wanted from this device (lets clients skip `/v1/wanted`
    /// when `Some(false)`). Presence (`Some(_)`) also signals support for `CollectAfter.ack_through`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_wanted: Option<bool>,
    /// Devices holding back the queue (never acknowledged), matching `Wanted.holding_back`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holding_back: Option<Vec<HoldingBack>>,
}

/// One numbered item in the household's count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivery {
    /// Its number, from 1.
    #[serde(deserialize_with = "canonical::count")]
    pub number: u64,
    /// When the mailbox received it.
    pub received: Moment,
    /// What it is.
    pub item: DeliveryItem,
}

/// What a numbered item is. Membership changes take numbers from the same count as bundles.
#[derive(Debug, Clone, PartialEq, Eq)]
// Wire messages handled one at a time; boxing would only make them clumsier to build and match.
#[allow(clippy::large_enum_variant)]
pub enum DeliveryItem {
    /// A bundle.
    Bundle { bundle: Bundle },
    /// The household was started by this device.
    Started { member: Member },
    /// A device joined, by invite or by recovery, with what every device needs to check it (`verify_join`).
    Joined {
        member: Member,
        admission: Admission,
    },
    /// A device was removed, the key number moved on, and the invites still waiting were cancelled. Checked
    /// with `verify_removal`.
    Removed {
        remove: Signed<Remove>,
        cancelled_invites: Vec<TicketHash>,
    },
    /// An adult's device set or changed the recovery key. Checked with `verify_set_recovery`. The words for each
    /// adult's device travel beside the signed change, not in it, so an earlier build still checks it.
    RecoverySet {
        set: Signed<SetRecovery>,
        words_for: Vec<crate::membership::SealedWords>,
    },
    /// A bundle whose format version is newer than this build understands. Kept raw so older clients fail closed
    /// and prompt for an update instead of failing JSON deserialisation or deadlocking sequence numbers.
    UnsupportedBundle {
        version: u32,
        raw: serde_json::Value,
    },
    /// A delivery `type` introduced by a newer protocol revision. Kept raw so older clients fail closed and
    /// prompt for an update instead of crashing `/v1/collect` or `/v1/membership`.
    Unknown {
        kind: String,
        raw: serde_json::Value,
    },
}

impl DeliveryItem {
    /// Whether this item requires a newer build to understand and must halt collection/recovery rather than be
    /// skipped.
    pub fn is_unsupported(&self) -> bool {
        matches!(
            self,
            DeliveryItem::Unknown { .. } | DeliveryItem::UnsupportedBundle { .. }
        )
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
enum KnownDeliveryItem {
    Bundle {
        bundle: Bundle,
    },
    Started {
        member: Member,
    },
    Joined {
        member: Member,
        admission: Admission,
    },
    Removed {
        remove: Signed<Remove>,
        cancelled_invites: Vec<TicketHash>,
    },
    RecoverySet {
        set: Signed<SetRecovery>,
        #[serde(default)]
        words_for: Vec<crate::membership::SealedWords>,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum KnownDeliveryItemRef<'a> {
    Bundle {
        bundle: &'a Bundle,
    },
    Started {
        member: &'a Member,
    },
    Joined {
        member: &'a Member,
        admission: &'a Admission,
    },
    Removed {
        remove: &'a Signed<Remove>,
        cancelled_invites: &'a [TicketHash],
    },
    RecoverySet {
        set: &'a Signed<SetRecovery>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        words_for: &'a Vec<crate::membership::SealedWords>,
    },
}

impl Serialize for DeliveryItem {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            DeliveryItem::Bundle { bundle } => {
                KnownDeliveryItemRef::Bundle { bundle }.serialize(serializer)
            }
            DeliveryItem::Started { member } => {
                KnownDeliveryItemRef::Started { member }.serialize(serializer)
            }
            DeliveryItem::Joined { member, admission } => {
                KnownDeliveryItemRef::Joined { member, admission }.serialize(serializer)
            }
            DeliveryItem::Removed {
                remove,
                cancelled_invites,
            } => KnownDeliveryItemRef::Removed {
                remove,
                cancelled_invites,
            }
            .serialize(serializer),
            DeliveryItem::RecoverySet { set, words_for } => {
                KnownDeliveryItemRef::RecoverySet { set, words_for }.serialize(serializer)
            }
            DeliveryItem::UnsupportedBundle { raw, .. } | DeliveryItem::Unknown { raw, .. } => {
                raw.serialize(serializer)
            }
        }
    }
}

impl<'de> Deserialize<'de> for DeliveryItem {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = serde_json::Value::deserialize(deserializer)?;
        let kind = raw
            .get("type")
            .and_then(|v| v.as_str())
            .ok_or_else(|| serde::de::Error::missing_field("type"))?;
        match kind {
            "bundle" => {
                if let Some(v) = raw
                    .get("bundle")
                    .and_then(|b| b.get("version"))
                    .and_then(|v| v.as_u64())
                {
                    if v > u64::from(crate::bundle::BUNDLE_FORMAT) {
                        return Ok(DeliveryItem::UnsupportedBundle {
                            version: u32::try_from(v).unwrap_or(u32::MAX),
                            raw,
                        });
                    }
                }
                let known: KnownDeliveryItem =
                    serde_json::from_value(raw).map_err(serde::de::Error::custom)?;
                Ok(match known {
                    KnownDeliveryItem::Bundle { bundle } => DeliveryItem::Bundle { bundle },
                    _ => unreachable!(),
                })
            }
            "started" | "joined" | "removed" | "recovery_set" => {
                let known: KnownDeliveryItem =
                    serde_json::from_value(raw).map_err(serde::de::Error::custom)?;
                Ok(match known {
                    KnownDeliveryItem::Bundle { bundle } => DeliveryItem::Bundle { bundle },
                    KnownDeliveryItem::Started { member } => DeliveryItem::Started { member },
                    KnownDeliveryItem::Joined { member, admission } => {
                        DeliveryItem::Joined { member, admission }
                    }
                    KnownDeliveryItem::Removed {
                        remove,
                        cancelled_invites,
                    } => DeliveryItem::Removed {
                        remove,
                        cancelled_invites,
                    },
                    KnownDeliveryItem::RecoverySet { set, words_for } => {
                        DeliveryItem::RecoverySet { set, words_for }
                    }
                })
            }
            other => Ok(DeliveryItem::Unknown {
                kind: other.to_owned(),
                raw,
            }),
        }
    }
}

impl Delivery {
    /// The item as a stamped bundle, if it is one.
    pub fn as_stamped_bundle(&self) -> Option<StampedBundle> {
        match &self.item {
            DeliveryItem::Bundle { bundle } => Some(StampedBundle {
                number: self.number,
                received: self.received,
                bundle: bundle.clone(),
            }),
            _ => None,
        }
    }
}

/// Store a sealed file at its address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PutFile {
    /// The household.
    pub household: HouseholdId,
    /// `KeyRing::file_address` of the file id (always key 1).
    pub address: FileAddress,
    /// The sealed file.
    pub file: SealedFile,
}
impl Request for PutFile {
    const PATH: &'static str = "/v1/file/put";
    type Response = Done;
}

/// Fetch a sealed file by its address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetFile {
    /// The household.
    pub household: HouseholdId,
    /// `KeyRing::file_address` of the file id (always key 1).
    pub address: FileAddress,
}
impl Request for GetFile {
    const PATH: &'static str = "/v1/file/get";
    type Response = SealedFile;
}

/// Set how to wake this device: its wake address (formats section 18), an `https://` URL the mailbox POSTs to with
/// an empty body when it stores something for the household; empty clears it. See `wake_address_ok`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetWake {
    /// The household.
    pub household: HouseholdId,
    /// The device to wake; the same as the one signing.
    pub device: DeviceId,
    /// The wake address, opaque to the mailbox.
    pub address: String,
}
impl Request for SetWake {
    const PATH: &'static str = "/v1/wake";
    type Response = Done;
}

// ----- the queue (formats section 14) -----

/// A day, in milliseconds.
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// The grace period's default: three days after every device has stored an item.
pub const DEFAULT_GRACE_MS: i64 = 3 * DAY_MS;
/// The limit's default: thirty days after the mailbox received an item, stored by everyone or not.
pub const DEFAULT_LIMIT_MS: i64 = 30 * DAY_MS;
/// How long a wanted copy, an invite's copy and their answers are kept: a day.
pub const COPY_TTL_MS: i64 = DAY_MS;
/// The most bytes one part of a copy at the mailbox holds.
pub const MAX_COPY_PART: usize = 1024 * 1024;
/// The default most a copy at the mailbox may be.
pub const DEFAULT_MAX_COPY_AT_MAILBOX: u64 = 64 * 1024 * 1024;
/// The longest wake address.
pub const MAX_WAKE_ADDRESS: usize = 512;

/// The operator's settings for how long the mailbox keeps bundles and files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueSettings {
    /// How long an item is kept after every device that belongs has stored it.
    pub grace_ms: i64,
    /// How long after it was received an item is kept at most; `None`: keep everything.
    pub limit_ms: Option<i64>,
}

impl Default for QueueSettings {
    fn default() -> Self {
        QueueSettings {
            grace_ms: DEFAULT_GRACE_MS,
            limit_ms: Some(DEFAULT_LIMIT_MS),
        }
    }
}

impl QueueSettings {
    /// Nothing is ever dropped: a family's own mailbox that keeps the history.
    pub fn keep_everything() -> Self {
        QueueSettings {
            grace_ms: DEFAULT_GRACE_MS,
            limit_ms: None,
        }
    }
    /// Whether a bundle or file may be dropped `now`: one `received` at that moment, stored by every device that
    /// belongs since `stored_by_all` (none while some device hasn't), and `pinned` while a waiting copy's position
    /// is below it. Past the limit it goes whatever else holds.
    pub fn may_drop(
        &self,
        received: Moment,
        stored_by_all: Option<Moment>,
        pinned: bool,
        now: Moment,
    ) -> bool {
        let Some(limit) = self.limit_ms else {
            return false;
        };
        // Moments lie within years 0000-9999, so these differences can't overflow.
        if now.as_millis() - received.as_millis() >= limit {
            return true;
        }
        !pinned && stored_by_all.is_some_and(|t| now.as_millis() - t.as_millis() >= self.grace_ms)
    }
}

/// Say how far this device has stored: the last number in the household's count it holds, durably. Collecting
/// doesn't move a device's position; only this does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acknowledge {
    /// The household.
    pub household: HouseholdId,
    /// The last number stored. Lower than the device's position changes nothing.
    #[serde(deserialize_with = "canonical::count")]
    pub through: u64,
}
impl Request for Acknowledge {
    const PATH: &'static str = "/v1/ack";
    type Response = Done;
}

/// Read only the membership changes after a number. Never `too_far_behind`: membership changes are never dropped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadMembership {
    /// The household.
    pub household: HouseholdId,
    /// The last number already read; 0 for all.
    #[serde(deserialize_with = "canonical::count")]
    pub after: u64,
}
impl Request for ReadMembership {
    const PATH: &'static str = "/v1/membership";
    type Response = Collected;
}

// ----- copies at the mailbox (formats section 16) -----

/// One part of a copy at the mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyPart {
    /// Its place, from 0.
    pub index: u32,
    /// Whether it's the last.
    pub last: bool,
    /// At most `MAX_COPY_PART` bytes of the copy.
    #[serde(with = "b64")]
    pub part: Vec<u8>,
}

impl CopyPart {
    /// Refuses a part over `MAX_COPY_PART`.
    pub fn check(&self) -> Result<(), Error> {
        if self.part.len() > MAX_COPY_PART {
            return Err(Error::TooLarge {
                size: self.part.len(),
                limit: MAX_COPY_PART,
            });
        }
        Ok(())
    }
}

/// Leave one part of an invite's copy. Only the device that left the invite, while it waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PutInviteCopy {
    /// The household.
    pub household: HouseholdId,
    /// The invite it goes with.
    pub ticket_hash: TicketHash,
    /// The part.
    #[serde(flatten)]
    pub part: CopyPart,
}
impl Request for PutInviteCopy {
    const PATH: &'static str = "/v1/copy/invite/put";
    type Response = Done;
}

/// Fetch one part of the copy left with the invite this device joined with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetInviteCopy {
    /// The household.
    pub household: HouseholdId,
    /// The part's place.
    pub index: u32,
}
impl Request for GetInviteCopy {
    const PATH: &'static str = "/v1/copy/invite/get";
    type Response = CopyPart;
}

/// Say this device wants a copy. Asked again while one waits, the same request comes back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantCopy {
    /// The household.
    pub household: HouseholdId,
    /// What the device is missing: `[first, last]` pairs in order, at most `MAX_WANT_GAPS`. A device answers only
    /// if it holds an entry numbered in one of them.
    #[serde(default)]
    pub gaps: Vec<[u64; 2]>,
}

/// The most `[first, last]` pairs a copy request names.
pub const MAX_WANT_GAPS: usize = 256;

/// Whether gaps are well formed: pairs in order, each first at most its last, none touching the next, at most
/// `MAX_WANT_GAPS`, and no number 0.
pub fn gaps_ok(gaps: &[[u64; 2]]) -> bool {
    gaps.len() <= MAX_WANT_GAPS
        && gaps
            .iter()
            .all(|[a, b]| *a >= 1 && a <= b && crate::canonical::is_safe_count(*b))
        && gaps.windows(2).all(|w| w[0][1].saturating_add(1) < w[1][0])
}

/// Cancel an invite this device left that hasn't been used (a side-by-side transfer that failed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelInvite {
    /// The household.
    pub household: HouseholdId,
    /// The invite.
    pub ticket_hash: TicketHash,
}
impl Request for CancelInvite {
    const PATH: &'static str = "/v1/invite/cancel";
    type Response = Done;
}
impl Request for WantCopy {
    const PATH: &'static str = "/v1/copy/want";
    type Response = CopyWanted;
}

/// A copy request: its id (random, made by the mailbox), the device that asked, and when it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyWanted {
    /// The request.
    pub request: RowId,
    /// The device that asked. Absent in the answer to the asking device itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// When it goes, answered or not.
    pub expires: Moment,
    /// What the asking device is missing (as in `WantCopy`), so a device can tell whether it can help.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<[u64; 2]>,
}

/// What's wanted: the copy requests this device may answer, and the files wanted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wanted {
    /// Copy requests still waiting, none of them this device's own and none answered yet.
    pub copies: Vec<CopyWanted>,
    /// Files wanted.
    pub files: Vec<FileAddress>,
    /// Each device that belongs and has never said how far it has stored, and since when: it holds back the queue.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holding_back: Vec<HoldingBack>,
}

/// A device holding back the queue: it has never acknowledged (formats section 14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldingBack {
    /// The device.
    pub device: DeviceId,
    /// Since when: when it joined.
    pub since: Moment,
}

/// Ask what's wanted. A device asks with each round of collecting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadWanted {
    /// The household.
    pub household: HouseholdId,
}
impl Request for ReadWanted {
    const PATH: &'static str = "/v1/wanted";
    type Response = Wanted;
}

/// Leave one part of an answer to a copy request. The first answer whose last part arrives is the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PutWantedCopy {
    /// The household.
    pub household: HouseholdId,
    /// The request answered.
    pub request: RowId,
    /// The part.
    #[serde(flatten)]
    pub part: CopyPart,
}
impl Request for PutWantedCopy {
    const PATH: &'static str = "/v1/copy/answer";
    type Response = Done;
}

/// Fetch one part of the answer to this device's copy request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetWantedCopy {
    /// The household.
    pub household: HouseholdId,
    /// The request.
    pub request: RowId,
    /// The part's place.
    pub index: u32,
}
impl Request for GetWantedCopy {
    const PATH: &'static str = "/v1/copy/get";
    type Response = CopyPart;
}

/// Say a file is wanted: a device that couldn't find it at the mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantFile {
    /// The household.
    pub household: HouseholdId,
    /// The file's address.
    pub address: FileAddress,
}
impl Request for WantFile {
    const PATH: &'static str = "/v1/file/want";
    type Response = Done;
}

/// Whether a wake address is one: empty (clears it), or `https://` and a host, at most `MAX_WAKE_ADDRESS` bytes,
/// with no spaces or control characters.
pub fn wake_address_ok(address: &str) -> bool {
    address.is_empty()
        || (address.len() <= MAX_WAKE_ADDRESS
            && address
                .strip_prefix("https://")
                .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
            && !address.chars().any(|c| c.is_whitespace() || c.is_control()))
}

/// Set recovery: the signed change (the recovery key's public half, the ticket's hash, and the household keys
/// sealed to it), with the words for each adult's device beside it (formats section 9). On the wire, the signed
/// change's fields with `words_for` beside them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetRecoveryRequest {
    /// The signed change.
    #[serde(flatten)]
    pub set: Signed<SetRecovery>,
    /// The words for each adult's device, each in a sealed box to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words_for: Vec<crate::membership::SealedWords>,
}
impl Request for SetRecoveryRequest {
    const PATH: &'static str = "/v1/recovery/set";
    type Response = Done;
}
impl std::ops::Deref for SetRecoveryRequest {
    type Target = Signed<SetRecovery>;
    fn deref(&self) -> &Signed<SetRecovery> {
        &self.set
    }
}
impl From<Signed<SetRecovery>> for SetRecoveryRequest {
    fn from(set: Signed<SetRecovery>) -> Self {
        SetRecoveryRequest {
            set,
            words_for: Vec::new(),
        }
    }
}

/// Whether the boxes beside a change of recovery key are shaped right: each for a current adult's device on `list`,
/// at most one each, none too large. (What's in a box is checked by opening it.)
pub fn words_for_ok(
    list: &MemberList,
    words_for: &[crate::membership::SealedWords],
    except: Option<DeviceId>,
) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    words_for.iter().all(|w| {
        Some(w.device) != except
            && list.current_member(&w.device).is_ok_and(|m| m.adult)
            && seen.insert(w.device)
            && w.sealed.len() <= 1024
    })
}

/// Recovery's first step: which household a recovery ticket is for. Not authenticated: no device is left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookupRecovery {
    /// The recovery ticket's hash.
    pub ticket_hash: TicketHash,
}
impl Request for LookupRecovery {
    const PATH: &'static str = "/v1/recovery/lookup";
    type Response = RecoveryLookup;
}

/// The household a recovery ticket is for, and the member list's version, which the recovering device signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryLookup {
    /// The household.
    pub household: HouseholdId,
    /// The member list's current version.
    #[serde(deserialize_with = "canonical::count")]
    pub list_version: u64,
}

/// Use recovery: admits a new adult device on the recovery ticket. Not authenticated: no device is left.
pub type UseRecoveryRequest = Signed<UseRecovery>;
impl Request for Signed<UseRecovery> {
    const PATH: &'static str = "/v1/recovery/use";
    type Response = RecoveryResponse;
}

/// What a recovering device gets back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryResponse {
    /// The household it recovered.
    pub household: HouseholdId,
    /// The member list with the new device on it.
    pub members: MemberList,
    /// Every household key, sealed to the recovery key.
    pub keys: Vec<SealedHouseholdKey>,
}

/// Why the mailbox refused a request, or why it couldn't be reached. Serialised as `{"error": "...", ...}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum MailboxError {
    /// The request doesn't follow the format.
    BadRequest { message: String },
    /// A signature, on the request or inside it, doesn't verify.
    BadSignature,
    /// The request's time is more than five minutes from the mailbox's clock, or its nonce was used already.
    /// Says what the mailbox's clock reads: learn it with `ClockOffset::learn` and sign again.
    StaleRequest { mailbox_time: Moment },
    /// The device isn't on the member list, or has been removed.
    NotAMember,
    /// A child's device asked to change who belongs.
    ChildDevice,
    /// The bundle was sealed with an older key: collect the new key, seal again and resend.
    StaleKey { current: u32 },
    /// A membership request named an old version of the list: read it again and redo.
    StaleList { current: u64 },
    /// No such household, or no recovery set for that ticket.
    UnknownHousehold,
    /// The household already exists.
    AlreadyExists,
    /// No invite has that ticket: never left, or cancelled by a change of key. The two are one refusal, so a
    /// mailbox reveals nothing about which.
    UnknownTicket,
    /// The ticket was used already.
    TicketUsed,
    /// The invite has expired.
    Expired,
    /// Over a size limit.
    TooLarge { limit: u64 },
    /// No file at that address.
    NotFound,
    /// The household's storage is full.
    Full,
    /// A bundle's entry numbers don't carry on from the last one stored for that device (a gap or an overlap).
    /// Says the last number stored, 0 if none, so a device that never got its answer sends only what's missing.
    NumbersDontCarryOn {
        #[serde(deserialize_with = "canonical::count")]
        last_stored: u64,
    },
    /// A different bundle under numbers already stored for that device (`Bundle::fingerprint` differs). Unlike
    /// `NumbersDontCarryOn`, resending can't fix it: the device's history has forked.
    DifferentBundle,
    /// Too many tries, such as recovery lookups or uses from one place: try again after `retry_after`. The
    /// mailbox was reached; this is not a transport failure.
    TooManyTries { retry_after: Moment },
    /// The mailbox couldn't be reached or answered with something unreadable. Safe to retry.
    Transport { message: String },
    /// Collecting after a number the mailbox no longer holds everything after: it holds every bundle after
    /// `held_after`. Get a copy at or past it, load it, and collect after the copy's position.
    TooFarBehind {
        #[serde(deserialize_with = "canonical::count")]
        held_after: u64,
        /// The household's last number, so the device can bound the claim: `held_after` is never past it.
        #[serde(default, deserialize_with = "canonical::count")]
        last: u64,
    },
    /// A request this mailbox doesn't know (an older mailbox). Only this refusal says so; over HTTP, a 404.
    UnknownRequest {
        /// The request's path.
        path: String,
    },
    /// The mailbox requires a newer client protocol or app version (HTTP 426).
    UpgradeRequired {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_version: Option<String>,
        #[serde(default)]
        message: String,
    },
    /// The mailbox is temporarily paused for maintenance (HTTP 503 with `maintenance` tag or `Retry-After`).
    Maintenance {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_after_secs: Option<u64>,
        #[serde(default)]
        message: String,
    },
    /// The mailbox reports the household has been closed or retired (HTTP 410 `household_gone`). Strictly
    /// advisory: an untrusted mailbox never causes a device to delete local data.
    HouseholdGone,
    /// The mailbox answered with HTTP 2xx, but the response body wasn't readable as the expected JSON. Kept
    /// distinct from `Transport` so a format mismatch doesn't look like "offline" forever.
    UnreadableResponse { message: String },
    /// A structured `{"error": "..."}` refusal tag introduced by a newer mailbox that this build doesn't know.
    Unknown {
        #[serde(default)]
        status: u16,
        code: String,
        #[serde(default)]
        message: String,
    },
}

/// Parses an HTTP `Retry-After` delta-seconds header value, if present and numeric.
pub fn parse_retry_after(header: &str) -> Option<u64> {
    header.trim().parse::<u64>().ok()
}

/// Decodes a non-2xx HTTP response from a mailbox into a [`MailboxError`].
///
/// Inspects the JSON body's `"error"` tag first so HTTP status codes shared across multiple refusals
/// (such as `410` for `ticket_used`, `expired`, `too_far_behind`, and `household_gone`, or `503` for
/// `transport` and `maintenance`) never collide. Falls back to the HTTP status only when the body carries
/// no structured `"error"` tag.
pub fn parse_http_error(
    status: u16,
    path: &str,
    body: &[u8],
    retry_after_secs: Option<u64>,
) -> MailboxError {
    if let Ok(mut err) = serde_json::from_slice::<MailboxError>(body) {
        if let MailboxError::Maintenance {
            retry_after_secs: ref mut ra,
            ..
        } = err
        {
            if ra.is_none() {
                *ra = retry_after_secs;
            }
        }
        return err;
    }
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(body) {
        if let Some(code) = val.get("error").and_then(|v| v.as_str()) {
            let message = val
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned();
            return MailboxError::Unknown {
                status,
                code: code.to_owned(),
                message,
            };
        }
    }
    match status {
        404 => MailboxError::UnknownRequest {
            path: path.to_owned(),
        },
        426 => MailboxError::UpgradeRequired {
            min_version: None,
            message: "this app needs an update to talk to this mailbox".into(),
        },
        503 if retry_after_secs.is_some() => MailboxError::Maintenance {
            retry_after_secs,
            message: "mailbox unavailable for maintenance".into(),
        },
        _ => MailboxError::Transport {
            message: format!("status {status}"),
        },
    }
}

impl fmt::Display for MailboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MailboxError::BadRequest { message } => write!(f, "bad request: {message}"),
            MailboxError::BadSignature => f.write_str("bad signature"),
            MailboxError::StaleRequest { mailbox_time } => write!(
                f,
                "request time is off; the mailbox's clock reads {mailbox_time}"
            ),
            MailboxError::NotAMember => f.write_str("not a member"),
            MailboxError::ChildDevice => f.write_str("a child's device can't change who belongs"),
            MailboxError::StaleKey { current } => write!(f, "stale key; current is {current}"),
            MailboxError::StaleList { current } => {
                write!(f, "stale member list; current is {current}")
            }
            MailboxError::UnknownHousehold => f.write_str("unknown household"),
            MailboxError::AlreadyExists => f.write_str("already exists"),
            MailboxError::UnknownTicket => f.write_str("unknown ticket"),
            MailboxError::TicketUsed => f.write_str("ticket already used"),
            MailboxError::Expired => f.write_str("invite expired"),
            MailboxError::TooLarge { limit } => write!(f, "too large; the limit is {limit}"),
            MailboxError::NotFound => f.write_str("not found"),
            MailboxError::Full => f.write_str("storage full"),
            MailboxError::NumbersDontCarryOn { last_stored } => {
                write!(
                    f,
                    "entry numbers don't carry on; the last stored is {last_stored}"
                )
            }
            MailboxError::DifferentBundle => {
                f.write_str("a different bundle is stored under those numbers")
            }
            MailboxError::TooManyTries { retry_after } => {
                write!(f, "too many tries; try again after {retry_after}")
            }
            MailboxError::Transport { message } => {
                write!(f, "couldn't reach the mailbox: {message}")
            }
            MailboxError::TooFarBehind { held_after, last } => {
                write!(f, "too far behind; the mailbox holds everything after {held_after} (its last is {last})")
            }
            MailboxError::UnknownRequest { path } => {
                write!(f, "{path} isn't a request this mailbox knows")
            }
            MailboxError::UpgradeRequired {
                min_version,
                message,
            } => {
                if !message.is_empty() {
                    f.write_str(message)
                } else if let Some(v) = min_version {
                    write!(f, "update Homefellow to at least {v}")
                } else {
                    f.write_str("update Homefellow to keep syncing")
                }
            }
            MailboxError::Maintenance { message, .. } => {
                if !message.is_empty() {
                    f.write_str(message)
                } else {
                    f.write_str("the mailbox is down for maintenance")
                }
            }
            MailboxError::HouseholdGone => {
                f.write_str("the mailbox no longer holds this household")
            }
            MailboxError::UnreadableResponse { message } => {
                write!(f, "unreadable mailbox answer: {message}")
            }
            MailboxError::Unknown {
                status,
                code,
                message,
            } => {
                if message.is_empty() {
                    write!(f, "mailbox refused with {code} (status {status})")
                } else {
                    write!(f, "mailbox refused with {code}: {message}")
                }
            }
        }
    }
}

impl std::error::Error for MailboxError {}

impl From<Error> for MailboxError {
    fn from(e: Error) -> Self {
        match e {
            Error::BadSignature => MailboxError::BadSignature,
            Error::StaleRequest { mailbox_time } => MailboxError::StaleRequest { mailbox_time },
            Error::NotAMember => MailboxError::NotAMember,
            Error::TooLarge { limit, .. } => MailboxError::TooLarge {
                limit: limit as u64,
            },
            other => MailboxError::BadRequest {
                message: other.to_string(),
            },
        }
    }
}

/// The mailbox, one method per request. An HTTP client and an in-process mailbox both implement it, so the
/// core's tests can run several devices and a mailbox in one process. Blocking: the core calls it from a
/// background thread.
pub trait Mailbox {
    /// Start a household.
    fn start(&self, request: &StartRequest) -> Result<MemberList, MailboxError>;
    /// Join with a ticket; returns the welcome package.
    fn join(&self, request: &JoinRequest) -> Result<JoinResponse, MailboxError>;
    /// Leave an invite.
    fn leave_invite(&self, request: &Authed<LeaveInvite>) -> Result<Done, MailboxError>;
    /// Remove a device.
    fn remove_device(&self, request: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError>;
    /// Read the member list.
    fn read_members(&self, request: &Authed<ReadMembers>) -> Result<MemberList, MailboxError>;
    /// Collect household keys sealed to this device.
    fn collect_keys(&self, request: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError>;
    /// Send a bundle.
    fn send_bundle(&self, request: &Authed<SendBundle>) -> Result<Receipt, MailboxError>;
    /// Collect bundles and membership changes after a number.
    fn collect(&self, request: &Authed<CollectAfter>) -> Result<Collected, MailboxError>;
    /// Store a sealed file.
    fn put_file(&self, request: &Authed<PutFile>) -> Result<Done, MailboxError>;
    /// Fetch a sealed file.
    fn get_file(&self, request: &Authed<GetFile>) -> Result<SealedFile, MailboxError>;
    /// Set how to wake this device.
    fn set_wake(&self, request: &Authed<SetWake>) -> Result<Done, MailboxError>;
    /// Set recovery.
    fn set_recovery(&self, request: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError>;
    /// Recovery's first step: which household a recovery ticket is for.
    fn lookup_recovery(&self, request: &LookupRecovery) -> Result<RecoveryLookup, MailboxError>;
    /// Use recovery to admit a new device.
    fn use_recovery(&self, request: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError>;

    // The queue and copies (formats sections 14 to 17). A mailbox from before them refuses each as a bad request,
    // which is what these defaults say, and a device carries on as if no copy were there.

    /// Say how far this device has stored.
    fn acknowledge(&self, request: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        let _ = request;
        Err(not_supported(Acknowledge::PATH))
    }
    /// Read only the membership changes after a number.
    fn read_membership(&self, request: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        let _ = request;
        Err(not_supported(ReadMembership::PATH))
    }
    /// Leave one part of an invite's copy.
    fn put_invite_copy(&self, request: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        let _ = request;
        Err(not_supported(PutInviteCopy::PATH))
    }
    /// Fetch one part of the invite's copy.
    fn get_invite_copy(&self, request: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        let _ = request;
        Err(not_supported(GetInviteCopy::PATH))
    }
    /// Say this device wants a copy.
    fn want_copy(&self, request: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        let _ = request;
        Err(not_supported(WantCopy::PATH))
    }
    /// What's wanted of this device.
    fn read_wanted(&self, request: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        let _ = request;
        Err(not_supported(ReadWanted::PATH))
    }
    /// Leave one part of an answer to a copy request.
    fn put_wanted_copy(&self, request: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        let _ = request;
        Err(not_supported(PutWantedCopy::PATH))
    }
    /// Fetch one part of the answer to this device's copy request.
    fn get_wanted_copy(&self, request: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        let _ = request;
        Err(not_supported(GetWantedCopy::PATH))
    }
    /// Say a file is wanted.
    fn want_file(&self, request: &Authed<WantFile>) -> Result<Done, MailboxError> {
        let _ = request;
        Err(not_supported(WantFile::PATH))
    }
    /// Cancel an invite this device left.
    fn cancel_invite(&self, request: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        let _ = request;
        Err(not_supported(CancelInvite::PATH))
    }
}

/// What a mailbox from before a request answers it with.
pub fn not_supported(path: &str) -> MailboxError {
    MailboxError::UnknownRequest {
        path: path.to_owned(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::membership::tests::Phone;
    use crate::membership::{DeviceKeys, InviteCode};
    use crate::{Entry, Value};
    use serde_json::Value as Json;

    fn now() -> Moment {
        Moment::parse("2026-12-02T19:10:44.031Z").unwrap()
    }

    fn round_trip<T: Serialize + DeserializeOwned + PartialEq + fmt::Debug>(t: &T) {
        let json = serde_json::to_vec(t).unwrap();
        assert_eq!(&serde_json::from_slice::<T>(&json).unwrap(), t);
    }

    #[test]
    fn request_auth_binds_method_path_body_time_and_nonce() {
        let sam = Phone::new();
        let req = ReadMembers {
            household: HouseholdId::random(),
        };
        let authed = Authed::sign(req.clone(), sam.id, &sam.sign, now()).unwrap();
        let key = sam.sign.verifying_key();
        assert!(authed.verify(&key, now()).is_ok());
        assert!(authed
            .verify(&key, now().plus_millis(MAX_REQUEST_SKEW_MS).unwrap())
            .is_ok());
        assert!(authed
            .verify(&key, now().plus_millis(-MAX_REQUEST_SKEW_MS).unwrap())
            .is_ok());
        assert!(authed
            .verify(&Phone::new().sign.verifying_key(), now())
            .is_err());
        let body = req.body().unwrap();
        assert!(authed
            .auth
            .verify(&key, METHOD, ReadMembers::PATH, &body, now())
            .is_ok());
        assert!(authed
            .auth
            .verify(&key, METHOD, CollectKeys::PATH, &body, now())
            .is_err());
        assert!(authed
            .auth
            .verify(&key, "GET", ReadMembers::PATH, &body, now())
            .is_err());
        assert!(authed
            .auth
            .verify(&key, METHOD, ReadMembers::PATH, b"{}", now())
            .is_err());
        let mut other_nonce = authed.auth.clone();
        other_nonce.nonce[0] ^= 1;
        assert!(other_nonce
            .verify(&key, METHOD, ReadMembers::PATH, &body, now())
            .is_err());
        // Two signings of the same request differ, so the mailbox can refuse a replay without refusing a repeat.
        assert_ne!(
            Authed::sign(req, sam.id, &sam.sign, now())
                .unwrap()
                .auth
                .nonce,
            authed.auth.nonce
        );
        let [(_, d), (_, a), (_, n), (_, s)] = authed.auth.to_headers();
        assert_eq!(
            RequestAuth::from_headers(&d, &a, &n, &s).unwrap(),
            authed.auth
        );
    }

    #[test]
    fn request_auth_known_answer() {
        let key = DeviceSigningKey::from_secret_bytes(&[0x5a; 32]);
        let device = DeviceId::parse("7f3a0000000000000000000000000001").unwrap();
        let req = CollectAfter {
            household: HouseholdId::parse("48000000000000000000000000000001").unwrap(),
            after: 412,
            ack_through: None,
        };
        let body = req.body().unwrap();
        assert_eq!(
            String::from_utf8(body.clone()).unwrap(),
            r#"{"after":412,"household":"48000000000000000000000000000001"}"#
        );
        let a = RequestAuth::sign_with_nonce(
            device,
            &key,
            METHOD,
            CollectAfter::PATH,
            &body,
            now(),
            [7; 16],
        );
        assert_eq!(
            hex::encode(a.signature.0),
            "58c703a08dd5040aeaeda139803f7c5e16c21d343f88dab828b3340c2186c8f71014861c10ff48c47d2aff765dc8c054fe90bffd5299b0e634321822ba502202"
        );
    }

    #[test]
    fn a_day_ahead_device_learns_the_mailboxs_time_and_retries() {
        // The review's probe: a device a day ahead was refused with no way forward.
        let sam = Phone::new();
        let mailbox_now = Moment::from_millis(1_000_000_000).unwrap();
        let local_now = mailbox_now.plus_millis(86_400_000).unwrap();
        let req = ReadMembers {
            household: HouseholdId::random(),
        };
        let first = Authed::sign(req.clone(), sam.id, &sam.sign, local_now).unwrap();
        let refusal = first
            .verify(&sam.sign.verifying_key(), mailbox_now)
            .unwrap_err();
        assert_eq!(
            refusal,
            Error::StaleRequest {
                mailbox_time: mailbox_now
            }
        );
        let MailboxError::StaleRequest { mailbox_time } = MailboxError::from(refusal) else {
            panic!("not stale")
        };
        let mut offset = ClockOffset::default();
        offset.learn(mailbox_time, local_now);
        // A little later, the retry is signed with the corrected time and accepted.
        let retry = offset
            .sign(
                req,
                sam.id,
                &sam.sign,
                local_now.plus_millis(2_000).unwrap(),
            )
            .unwrap();
        assert!(retry
            .verify(
                &sam.sign.verifying_key(),
                mailbox_now.plus_millis(2_000).unwrap()
            )
            .is_ok());
        // A device behind is refused the same way.
        let behind = Authed::sign(
            ReadMembers {
                household: HouseholdId::random(),
            },
            sam.id,
            &sam.sign,
            mailbox_now.plus_millis(-MAX_REQUEST_SKEW_MS - 1).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            behind.verify(&sam.sign.verifying_key(), mailbox_now),
            Err(Error::StaleRequest { .. })
        ));
    }

    #[test]
    fn sealed_files_open_only_as_the_file_named() {
        let hk = HouseholdKey::generate(1);
        let ring: KeyRing = [hk.clone()].into_iter().collect();
        let photo = b"Biscuit at the park".to_vec();
        let id = RowId::file(&photo);
        let sealed = SealedFile::seal(&photo, &id, &hk);
        assert_eq!(&sealed.open(&id, &ring).unwrap()[..], &photo[..]);
        assert!(sealed.open(&RowId::file(b"other"), &ring).is_err());
        let mut t = sealed.clone();
        t.sealed[30] ^= 1;
        assert!(t.open(&id, &ring).is_err());
        round_trip(&PutFile {
            household: HouseholdId::random(),
            address: ring.file_address(&id).unwrap(),
            file: sealed,
        });
    }

    /// One of every request and message, valid, for the round-trip and hostile-input tests.
    pub(crate) struct Samples {
        pub requests: Vec<(&'static str, Json)>,
        pub messages: Vec<(&'static str, Json)>,
        pub sam: Phone,
    }

    pub(crate) fn samples() -> Samples {
        let sam = Phone::new();
        let h = HouseholdId::random();
        let hk = HouseholdKey::generate(1);
        let code = InviteCode::generate();
        let keys = |p: &Phone| DeviceKeys {
            device: p.id,
            signing_key: p.sign.verifying_key(),
            sealing_key: p.seal.public_key(),
        };
        let list = MemberList::start(h, sam.member(true, 1));
        let jo = Phone::new();
        let join = Join::new(h, &code, keys(&jo)).unwrap();
        let welcome = crate::membership::WelcomePackage {
            household: h,
            keys: [hk.clone()].into_iter().collect(),
            members: list.clone(),
        }
        .seal(&code.wrap_key())
        .unwrap();
        let auth = Signed::sign(
            Authorisation::new(&list, &code, true, now()).unwrap(),
            sam.id,
            &sam.sign,
        )
        .unwrap();
        let mut e = crate::entry::tests::plate_entry(1);
        e.device = sam.id;
        e.clock = crate::Clock::new(1, 0, sam.id).unwrap();
        let bundle = Bundle::seal(h, &[e], &hk, sam.id, &sam.sign).unwrap();
        let remove_list = MemberList {
            members: vec![sam.member(true, 1), jo.member(true, 2)],
            ..list.clone()
        };
        let remove = Signed::sign(
            Remove::build(&remove_list, jo.id, &HouseholdKey::generate(2)).unwrap(),
            sam.id,
            &sam.sign,
        )
        .unwrap();
        let code_r = crate::RecoveryCode::generate();
        let set = Signed::sign(
            SetRecovery::build(&list, &code_r, &[hk.clone()].into_iter().collect()).unwrap(),
            sam.id,
            &sam.sign,
        )
        .unwrap();
        let new = Phone::new();
        let use_r = Signed::sign_self(
            UseRecovery::new(&code_r, h, 1, keys(&new)).unwrap(),
            &new.sign,
        )
        .unwrap();
        let address = [hk.clone()]
            .into_iter()
            .collect::<KeyRing>()
            .file_address(&RowId::file(b"x"))
            .unwrap();
        let file = SealedFile::seal(b"x", &RowId::file(b"x"), &hk);
        let j = |v: &dyn erased::Ser| v.json();
        let requests = vec![
            (
                "start",
                j(&Signed::sign_self(
                    Start {
                        household: h,
                        keys: keys(&sam),
                    },
                    &sam.sign,
                )
                .unwrap()),
            ),
            (
                "join",
                j(&Signed::sign_self(join.clone(), &jo.sign).unwrap()),
            ),
            (
                "leave_invite",
                j(&LeaveInvite {
                    authorisation: auth.clone(),
                    welcome: welcome.clone(),
                }),
            ),
            ("remove", j(&remove)),
            ("read_members", j(&ReadMembers { household: h })),
            ("collect_keys", j(&CollectKeys { household: h })),
            (
                "send",
                j(&SendBundle {
                    bundle: bundle.clone(),
                }),
            ),
            (
                "collect",
                j(&CollectAfter {
                    household: h,
                    after: 3,
                    ack_through: None,
                }),
            ),
            (
                "put_file",
                j(&PutFile {
                    household: h,
                    address,
                    file: file.clone(),
                }),
            ),
            (
                "get_file",
                j(&GetFile {
                    household: h,
                    address,
                }),
            ),
            (
                "wake",
                j(&SetWake {
                    household: h,
                    device: sam.id,
                    address: "opaque-token".into(),
                }),
            ),
            ("set_recovery", j(&set)),
            (
                "lookup_recovery",
                j(&LookupRecovery {
                    ticket_hash: code_r.ticket().hash(),
                }),
            ),
            ("use_recovery", j(&use_r)),
        ];
        let collected = Collected {
            items: vec![
                Delivery {
                    number: 1,
                    received: now(),
                    item: DeliveryItem::Started {
                        member: sam.member(true, 1),
                    },
                },
                Delivery {
                    number: 2,
                    received: now(),
                    item: DeliveryItem::Joined {
                        member: jo.member(true, 2),
                        admission: Admission::Invite {
                            authorisation: auth,
                            keys_signature: join.keys_signature,
                        },
                    },
                },
                Delivery {
                    number: 3,
                    received: now(),
                    item: DeliveryItem::Bundle {
                        bundle: bundle.clone(),
                    },
                },
                Delivery {
                    number: 4,
                    received: now(),
                    item: DeliveryItem::Removed {
                        remove,
                        cancelled_invites: vec![code.ticket().hash()],
                    },
                },
                Delivery {
                    number: 5,
                    received: now(),
                    item: DeliveryItem::RecoverySet {
                        set,
                        words_for: vec![],
                    },
                },
            ],
            more: false,
            has_wanted: None,
            holding_back: None,
        };
        let messages = vec![
            ("member_list", j(&list)),
            (
                "join_response",
                j(&JoinResponse {
                    welcome,
                    members: list.clone(),
                }),
            ),
            (
                "collected_keys",
                j(&CollectedKeys {
                    keys: vec![hk.seal_to(&sam.seal.public_key()).unwrap()],
                }),
            ),
            (
                "receipt",
                j(&Receipt {
                    number: 3,
                    received: now(),
                }),
            ),
            ("collected", j(&collected)),
            ("sealed_file", j(&file)),
            (
                "recovery_lookup",
                j(&RecoveryLookup {
                    household: h,
                    list_version: 4,
                }),
            ),
            (
                "recovery_response",
                j(&RecoveryResponse {
                    household: h,
                    members: list,
                    keys: vec![hk.seal_to(&code_r.public().sealing_key).unwrap()],
                }),
            ),
            (
                "error",
                j(&MailboxError::StaleRequest {
                    mailbox_time: now(),
                }),
            ),
            (
                "stamped_bundle",
                j(&StampedBundle {
                    number: 3,
                    received: now(),
                    bundle,
                }),
            ),
        ];
        Samples {
            requests,
            messages,
            sam,
        }
    }

    /// Lets the samples hold different types as JSON.
    mod erased {
        pub trait Ser {
            fn json(&self) -> serde_json::Value;
        }
        impl<T: serde::Serialize> Ser for T {
            fn json(&self) -> serde_json::Value {
                serde_json::to_value(self).unwrap()
            }
        }
    }

    /// Parses `json` as the sample named, then does what a receiver would: write it canonically, and for a
    /// request, check its signature. Any error is fine; a panic is not.
    fn receive(name: &str, json: &Json, key: &VerifyingKey) -> Result<(), Error> {
        fn req<R: Request>(json: &Json, key: &VerifyingKey) -> Result<(), Error> {
            let request: R = serde_json::from_value(json.clone())?;
            let auth = RequestAuth {
                device: DeviceId::random(),
                at: Moment::from_millis(0)?,
                nonce: [0; 16],
                signature: Signature([0; 64]),
            };
            let _ = Authed::new(request, auth).verify(key, Moment::from_millis(0)?);
            let request: R = serde_json::from_value(json.clone())?;
            request.body().map(|_| ())
        }
        fn msg<T: Serialize + DeserializeOwned>(json: &Json) -> Result<(), Error> {
            let t: T = serde_json::from_value(json.clone())?;
            canonical::to_vec(&t).map(|_| ())
        }
        match name {
            "start" => req::<StartRequest>(json, key),
            "join" => req::<JoinRequest>(json, key),
            "leave_invite" => req::<LeaveInvite>(json, key),
            "remove" => req::<RemoveRequest>(json, key),
            "read_members" => req::<ReadMembers>(json, key),
            "collect_keys" => req::<CollectKeys>(json, key),
            "send" => req::<SendBundle>(json, key),
            "collect" => req::<CollectAfter>(json, key),
            "put_file" => req::<PutFile>(json, key),
            "get_file" => req::<GetFile>(json, key),
            "wake" => req::<SetWake>(json, key),
            "set_recovery" => req::<SetRecoveryRequest>(json, key),
            "lookup_recovery" => req::<LookupRecovery>(json, key),
            "use_recovery" => req::<UseRecoveryRequest>(json, key),
            "member_list" => msg::<MemberList>(json),
            "join_response" => msg::<JoinResponse>(json),
            "collected_keys" => msg::<CollectedKeys>(json),
            "receipt" => msg::<Receipt>(json),
            "collected" => msg::<Collected>(json),
            "sealed_file" => msg::<SealedFile>(json),
            "recovery_lookup" => msg::<RecoveryLookup>(json),
            "recovery_response" => msg::<RecoveryResponse>(json),
            "error" => msg::<MailboxError>(json),
            "stamped_bundle" => msg::<StampedBundle>(json),
            other => panic!("no sample {other}"),
        }
    }

    /// Every way to make `json` hostile at one place: each value replaced by a huge number, the minimum
    /// integer, the first number past 2^53, a fraction, a value of the wrong type, or 200 levels of nesting;
    /// and each field removed. Returns (mutated, whether it may still be accepted).
    fn mutations(json: &Json) -> Vec<(Json, bool)> {
        let hostile = [
            Json::from(u64::MAX),
            Json::from(i64::MIN),
            Json::from(9_007_199_254_740_992u64),
            serde_json::json!(1.5),
            serde_json::json!(-1),
        ];
        let mut deep = Json::from(1);
        for _ in 0..200 {
            deep = Json::Array(vec![deep]);
        }
        let mut out = Vec::new();
        let mut paths = Vec::new();
        collect_paths(json, &mut Vec::new(), &mut paths);
        for path in paths {
            let original = get(json, &path).clone();
            let wrong_type = match &original {
                Json::String(_) => vec![Json::from(7), Json::Bool(true), serde_json::json!({})],
                Json::Number(_) => vec![Json::from("7"), Json::Bool(true), serde_json::json!([])],
                Json::Bool(_) => vec![Json::from("yes"), Json::from(1)],
                Json::Null => vec![],
                Json::Array(_) => vec![Json::from("x"), serde_json::json!({})],
                Json::Object(_) => vec![Json::from("x"), serde_json::json!([])],
            };
            // A number that is already negative or a whole number may legitimately stay so; the rest may not.
            let numeric_ok =
                |h: &Json| matches!(original, Json::Number(_)) && h.as_i64() == Some(-1);
            for h in hostile
                .iter()
                .chain(wrong_type.iter())
                .chain(std::iter::once(&deep))
            {
                let mut m = json.clone();
                *get_mut(&mut m, &path) = h.clone();
                out.push((m, numeric_ok(h)));
            }
            if let Some((last, parent)) = path.split_last() {
                let mut m = json.clone();
                if let Json::Object(pm) = get_mut(&mut m, parent) {
                    pm.remove(last.as_str());
                    // An optional field left out reads as empty, which is only fine if it was empty.
                    out.push((m, original.is_null()));
                }
            }
        }
        out
    }

    fn collect_paths(json: &Json, at: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
        if !at.is_empty() {
            out.push(at.clone());
        }
        match json {
            Json::Object(m) => {
                for (k, v) in m {
                    at.push(k.clone());
                    collect_paths(v, at, out);
                    at.pop();
                }
            }
            Json::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    at.push(i.to_string());
                    collect_paths(v, at, out);
                    at.pop();
                }
            }
            _ => {}
        }
    }

    fn get<'a>(json: &'a Json, path: &[String]) -> &'a Json {
        path.iter().fold(json, |j, k| match j {
            Json::Array(a) => &a[k.parse::<usize>().unwrap()],
            _ => &j[k.as_str()],
        })
    }

    fn get_mut<'a>(json: &'a mut Json, path: &[String]) -> &'a mut Json {
        path.iter().fold(json, |j, k| match j {
            Json::Array(a) => &mut a[k.parse::<usize>().unwrap()],
            _ => &mut j[k.as_str()],
        })
    }

    #[test]
    fn every_request_and_message_round_trips() {
        let s = samples();
        for (name, json) in s.requests.iter().chain(s.messages.iter()) {
            assert_eq!(
                receive(name, json, &s.sam.sign.verifying_key()),
                Ok(()),
                "{name}"
            );
        }
        assert_eq!(
            serde_json::to_string(&MailboxError::StaleKey { current: 2 }).unwrap(),
            r#"{"error":"stale_key","current":2}"#
        );
    }

    #[test]
    fn every_refusal_has_its_own_name_and_round_trips() {
        let cases = [
            (
                MailboxError::NumbersDontCarryOn { last_stored: 41 },
                r#"{"error":"numbers_dont_carry_on","last_stored":41}"#.to_string(),
            ),
            (
                MailboxError::DifferentBundle,
                r#"{"error":"different_bundle"}"#.to_string(),
            ),
            (
                MailboxError::TooManyTries { retry_after: now() },
                format!(r#"{{"error":"too_many_tries","retry_after":"{}"}}"#, now()),
            ),
            (
                MailboxError::UnknownTicket,
                r#"{"error":"unknown_ticket"}"#.to_string(),
            ),
            (
                MailboxError::TicketUsed,
                r#"{"error":"ticket_used"}"#.to_string(),
            ),
        ];
        for (e, json) in cases {
            assert_eq!(serde_json::to_string(&e).unwrap(), json);
            assert_eq!(serde_json::from_str::<MailboxError>(&json).unwrap(), e);
        }
        // Too many tries is the mailbox answering, not a failure to reach it.
        assert_ne!(
            std::mem::discriminant(&MailboxError::TooManyTries { retry_after: now() }),
            std::mem::discriminant(&MailboxError::Transport {
                message: String::new()
            })
        );
        assert!(serde_json::from_str::<MailboxError>(
            r#"{"error":"numbers_dont_carry_on","last_stored":9007199254740992}"#
        )
        .is_err());
    }

    #[test]
    fn hostile_json_is_an_error_never_a_panic() {
        let s = samples();
        let key = s.sam.sign.verifying_key();
        let mut tried = 0;
        for (name, json) in s.requests.iter().chain(s.messages.iter()) {
            for (m, may_pass) in mutations(json) {
                tried += 1;
                let got = std::panic::catch_unwind(|| receive(name, &m, &key));
                let got = got.unwrap_or_else(|_| panic!("{name} panicked on {m}"));
                // Only the error type's free-text message can take any string.
                if !may_pass && *name != "error" {
                    assert!(got.is_err(), "{name} accepted {m}");
                }
            }
        }
        assert!(tried > 2000, "only {tried} hostile inputs");
        // Deep nesting in raw bytes stops at the JSON reader's depth limit rather than the stack.
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        assert!(serde_json::from_str::<CollectAfter>(&deep).is_err());
        assert!(Bundle::from_bytes(deep.as_bytes()).is_err());
        assert!(Entry::from_json(deep.as_bytes()).is_err());
        assert!(Value::parse(&deep).is_err());
    }

    #[test]
    fn an_untrusted_number_is_refused_before_the_signature_check() {
        // The review's probe: `after` of 2^64 - 1 panicked inside `Request::body`.
        let p = Phone::new();
        let parsed: Result<CollectAfter, _> = serde_json::from_str(&format!(
            "{{\"household\":\"{}\",\"after\":18446744073709551615}}",
            HouseholdId::random()
        ));
        assert!(parsed.is_err());
        // Built by hand, it still can't panic: the body is refused.
        let authed = Authed::new(
            CollectAfter {
                household: HouseholdId::random(),
                after: u64::MAX,
                ack_through: None,
            },
            RequestAuth {
                device: p.id,
                at: now(),
                nonce: [0; 16],
                signature: Signature([0; 64]),
            },
        );
        assert!(matches!(
            authed.verify(&p.sign.verifying_key(), now()),
            Err(Error::Format(_))
        ));
        assert!(Authed::sign(
            CollectAfter {
                household: HouseholdId::random(),
                after: u64::MAX,
                ack_through: None,
            },
            p.id,
            &p.sign,
            now()
        )
        .is_err());
    }

    /// A trivial in-process mailbox, to show the trait is implementable and object-safe.
    struct Refuses;
    impl Mailbox for Refuses {
        fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
            r.verify_self()?;
            Err(MailboxError::AlreadyExists)
        }
        fn join(&self, _: &JoinRequest) -> Result<JoinResponse, MailboxError> {
            Err(MailboxError::UnknownTicket)
        }
        fn leave_invite(&self, _: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
            Err(MailboxError::NotAMember)
        }
        fn remove_device(&self, _: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
            Err(MailboxError::NotAMember)
        }
        fn read_members(&self, _: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
            Err(MailboxError::NotAMember)
        }
        fn collect_keys(&self, _: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
            Err(MailboxError::NotAMember)
        }
        fn send_bundle(&self, _: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
            Err(MailboxError::StaleKey { current: 2 })
        }
        fn collect(&self, _: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
            Ok(Collected {
                items: vec![],
                more: false,
                has_wanted: None,
                holding_back: None,
            })
        }
        fn put_file(&self, _: &Authed<PutFile>) -> Result<Done, MailboxError> {
            Err(MailboxError::Full)
        }
        fn get_file(&self, _: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
            Err(MailboxError::NotFound)
        }
        fn set_wake(&self, _: &Authed<SetWake>) -> Result<Done, MailboxError> {
            Ok(Done {})
        }
        fn set_recovery(&self, _: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
            Err(MailboxError::ChildDevice)
        }
        fn lookup_recovery(&self, _: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
            Err(MailboxError::UnknownHousehold)
        }
        fn use_recovery(&self, _: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
            Err(MailboxError::UnknownHousehold)
        }
    }

    #[test]
    fn the_trait_is_object_safe() {
        let m: Box<dyn Mailbox> = Box::new(Refuses);
        let sam = Phone::new();
        let start = Signed::sign_self(
            Start {
                household: HouseholdId::random(),
                keys: DeviceKeys {
                    device: sam.id,
                    signing_key: sam.sign.verifying_key(),
                    sealing_key: sam.seal.public_key(),
                },
            },
            &sam.sign,
        )
        .unwrap();
        assert_eq!(m.start(&start), Err(MailboxError::AlreadyExists));
        let c = Authed::sign(
            CollectAfter {
                household: HouseholdId::random(),
                after: 0,
                ack_through: None,
            },
            sam.id,
            &sam.sign,
            now(),
        )
        .unwrap();
        assert_eq!(m.collect(&c).unwrap().items.len(), 0);
    }

    #[test]
    fn the_queue_and_copy_requests_round_trip_and_bound_their_parts() {
        let h = HouseholdId::random();
        let part = CopyPart {
            index: 2,
            last: true,
            part: vec![7; 10],
        };
        round_trip(&Acknowledge {
            household: h,
            through: 41,
        });
        round_trip(&ReadMembership {
            household: h,
            after: 0,
        });
        round_trip(&PutInviteCopy {
            household: h,
            ticket_hash: crate::keys::TicketHash([3; 32]),
            part: part.clone(),
        });
        round_trip(&GetInviteCopy {
            household: h,
            index: 0,
        });
        round_trip(&WantCopy {
            household: h,
            gaps: vec![[3, 7], [9, 9]],
        });
        assert!(
            gaps_ok(&[[3, 7], [9, 9]])
                && !gaps_ok(&[[3, 7], [8, 9]])
                && !gaps_ok(&[[0, 1]])
                && !gaps_ok(&[[5, 4]])
        );
        assert!(!gaps_ok(&vec![[1, 1]; MAX_WANT_GAPS + 1]));
        round_trip(&CancelInvite {
            household: h,
            ticket_hash: crate::membership::InviteCode::generate().ticket().hash(),
        });
        round_trip(&CopyWanted {
            request: RowId::random(),
            device: Some(DeviceId::random()),
            expires: now(),
            gaps: vec![[1, 2]],
        });
        round_trip(&Wanted {
            copies: vec![CopyWanted {
                request: RowId::random(),
                device: None,
                expires: now(),
                gaps: vec![],
            }],
            files: vec![],
            holding_back: vec![HoldingBack {
                device: DeviceId::random(),
                since: now(),
            }],
        });
        round_trip(&PutWantedCopy {
            household: h,
            request: RowId::random(),
            part: part.clone(),
        });
        round_trip(&GetWantedCopy {
            household: h,
            request: RowId::random(),
            index: 1,
        });
        round_trip(&part);
        // The part's fields sit beside the others, flat.
        let json: Json = serde_json::from_slice(
            &PutWantedCopy {
                household: h,
                request: RowId::random(),
                part: part.clone(),
            }
            .body()
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            (json["index"].clone(), json["last"].clone()),
            (Json::from(2), Json::from(true))
        );
        assert!(CopyPart {
            index: 0,
            last: false,
            part: vec![0; MAX_COPY_PART + 1]
        }
        .check()
        .is_err());
        assert!(part.check().is_ok());
        let e: MailboxError =
            serde_json::from_str(r#"{"error":"too_far_behind","held_after":4120,"last":4188}"#)
                .unwrap();
        assert_eq!(
            e,
            MailboxError::TooFarBehind {
                held_after: 4120,
                last: 4188
            }
        );
        round_trip(&e);
        let e: MailboxError =
            serde_json::from_str(r#"{"error":"unknown_request","path":"/v1/copy/want"}"#).unwrap();
        assert_eq!(
            e,
            MailboxError::UnknownRequest {
                path: "/v1/copy/want".into()
            }
        );
        // A mailbox from before these answers each as a request it doesn't know, by that name.
        struct Old;
        impl Mailbox for Old {
            fn start(&self, _: &StartRequest) -> Result<MemberList, MailboxError> {
                unreachable!()
            }
            fn join(&self, _: &JoinRequest) -> Result<JoinResponse, MailboxError> {
                unreachable!()
            }
            fn leave_invite(&self, _: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
                unreachable!()
            }
            fn remove_device(&self, _: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
                unreachable!()
            }
            fn read_members(&self, _: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
                unreachable!()
            }
            fn collect_keys(&self, _: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
                unreachable!()
            }
            fn send_bundle(&self, _: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
                unreachable!()
            }
            fn collect(&self, _: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
                unreachable!()
            }
            fn put_file(&self, _: &Authed<PutFile>) -> Result<Done, MailboxError> {
                unreachable!()
            }
            fn get_file(&self, _: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
                unreachable!()
            }
            fn set_wake(&self, _: &Authed<SetWake>) -> Result<Done, MailboxError> {
                unreachable!()
            }
            fn set_recovery(&self, _: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
                unreachable!()
            }
            fn lookup_recovery(&self, _: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
                unreachable!()
            }
            fn use_recovery(
                &self,
                _: &UseRecoveryRequest,
            ) -> Result<RecoveryResponse, MailboxError> {
                unreachable!()
            }
        }
        let sam = Phone::new();
        let want = Authed::sign(
            WantCopy {
                household: h,
                gaps: vec![],
            },
            sam.id,
            &sam.sign,
            now(),
        )
        .unwrap();
        assert_eq!(
            Old.want_copy(&want),
            Err(MailboxError::UnknownRequest {
                path: WantCopy::PATH.into()
            })
        );
    }

    #[test]
    fn watch_auth_signs_verifies_and_rejects_tampering() {
        let sam = Phone::new();
        let h = HouseholdId::random();
        let watch = WatchAuth::sign(h, sam.id, &sam.sign, now());
        let [(_, hh), (_, d), (_, a), (_, n), (_, s)] = watch.to_headers();
        let parsed = WatchAuth::from_headers(&hh, &d, &a, &n, &s).unwrap();
        assert_eq!(parsed, watch);
        parsed.verify(&sam.sign.verifying_key(), now()).unwrap();

        // Tampering with household fails verification.
        let mut wrong_h = parsed.clone();
        wrong_h.household = HouseholdId::random();
        assert!(wrong_h.verify(&sam.sign.verifying_key(), now()).is_err());

        // Stale timestamp fails with StaleRequest.
        let later = now().plus_millis(MAX_REQUEST_SKEW_MS + 1).unwrap();
        assert!(matches!(
            parsed.verify(&sam.sign.verifying_key(), later),
            Err(Error::StaleRequest { .. })
        ));
    }

    #[test]
    fn delivery_item_unknown_and_unsupported_bundle_round_trip() {
        let unknown_json = r#"{"type":"mailbox_moved","new_url":"https://hub.example"}"#;
        let item: DeliveryItem = serde_json::from_str(unknown_json).unwrap();
        assert!(item.is_unsupported());
        assert!(matches!(&item, DeliveryItem::Unknown { kind, .. } if kind == "mailbox_moved"));
        let back = serde_json::to_string(&item).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&back).unwrap(),
            serde_json::from_str::<serde_json::Value>(unknown_json).unwrap()
        );

        // A future bundle format (version 2) with unknown v2 fields must parse as UnsupportedBundle rather
        // than failing the entire Collected response on Bundle's strict v1 deserializer.
        let future_bundle = r#"{"type":"bundle","bundle":{"version":2,"future_field":"ok"}}"#;
        let item: DeliveryItem = serde_json::from_str(future_bundle).unwrap();
        assert!(item.is_unsupported());
        assert!(matches!(
            &item,
            DeliveryItem::UnsupportedBundle { version: 2, .. }
        ));
        let back = serde_json::to_string(&item).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&back).unwrap(),
            serde_json::from_str::<serde_json::Value>(future_bundle).unwrap()
        );

        // A v1 bundle with unknown fields is still strictly rejected.
        let bad_v1 = r#"{"type":"bundle","bundle":{"version":1,"extra":true}}"#;
        assert!(serde_json::from_str::<DeliveryItem>(bad_v1).is_err());
    }

    #[test]
    fn parse_http_error_prefers_body_tag_and_handles_new_codes() {
        // Shared HTTP 410 status disambiguates strictly by JSON body error tag.
        assert_eq!(
            parse_http_error(410, CollectAfter::PATH, br#"{"error":"ticket_used"}"#, None),
            MailboxError::TicketUsed
        );
        assert_eq!(
            parse_http_error(
                410,
                CollectAfter::PATH,
                br#"{"error":"household_gone"}"#,
                None
            ),
            MailboxError::HouseholdGone
        );
        assert_eq!(
            parse_http_error(
                426,
                CollectAfter::PATH,
                br#"{"error":"upgrade_required","min_version":"1.2.0","message":"please update"}"#,
                None
            ),
            MailboxError::UpgradeRequired {
                min_version: Some("1.2.0".into()),
                message: "please update".into(),
            }
        );
        assert_eq!(
            parse_http_error(
                503,
                CollectAfter::PATH,
                br#"{"error":"maintenance","message":"back soon"}"#,
                Some(45)
            ),
            MailboxError::Maintenance {
                retry_after_secs: Some(45),
                message: "back soon".into(),
            }
        );
        // An unrecognized 404 JSON error tag must NOT be misclassified as UnknownRequest.
        assert_eq!(
            parse_http_error(
                404,
                CollectAfter::PATH,
                br#"{"error":"future_not_found","message":"nope"}"#,
                None
            ),
            MailboxError::Unknown {
                status: 404,
                code: "future_not_found".into(),
                message: "nope".into(),
            }
        );
        // Bare status fallbacks when body carries no JSON error tag.
        assert_eq!(
            parse_http_error(404, WantCopy::PATH, b"not found", None),
            MailboxError::UnknownRequest {
                path: WantCopy::PATH.into(),
            }
        );
        assert!(matches!(
            parse_http_error(426, CollectAfter::PATH, b"", None),
            MailboxError::UpgradeRequired { .. }
        ));
        assert_eq!(
            parse_http_error(503, CollectAfter::PATH, b"", Some(30)),
            MailboxError::Maintenance {
                retry_after_secs: Some(30),
                message: "mailbox unavailable for maintenance".into(),
            }
        );
        assert_eq!(
            parse_http_error(503, CollectAfter::PATH, b"gateway down", None),
            MailboxError::Transport {
                message: "status 503".into(),
            }
        );
    }

    #[test]
    fn authed_with_digest_verifies_raw_body_without_reserialising() {
        let sam = Phone::new();
        let req = ReadMembers {
            household: HouseholdId::random(),
        };
        let raw = req.body().unwrap();
        let auth = RequestAuth::sign(sam.id, &sam.sign, METHOD, ReadMembers::PATH, &raw, now());
        let with_good = Authed::with_digest(req.clone(), auth.clone(), body_digest(&raw));
        with_good.verify(&sam.sign.verifying_key(), now()).unwrap();

        let with_bad = Authed::with_digest(req, auth, body_digest(b"{\"tampered\":true}"));
        assert_eq!(
            with_bad.verify(&sam.sign.verifying_key(), now()),
            Err(Error::BadSignature)
        );
    }
}
