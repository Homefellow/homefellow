//! Invites and welcome packages: `InviteCode`, `WrapKey`, `WelcomePackage`, `SealedWelcome`, `Authorisation`, and `Join`.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{DeviceKeys, MemberList, SelfSigned, Signable};
use crate::canonical;
use crate::ids::{DeviceId, HouseholdId};
use crate::keys::{
    aead_open, aead_seal, derive, label, DeviceSigningKey, HouseholdKey, KeyRing, Signature,
    Ticket, TicketHash, VerifyingKey, KEY_BYTES,
};
use crate::value::Moment;
use crate::{b64, Error};

/// How long an invite's authorisation lasts: a day.
pub const INVITE_LIFETIME_MS: i64 = 24 * 60 * 60 * 1000;

pub(super) const JOIN_KEYS_CONTEXT: &str = "homefellow/v1/join_keys";

/// The 20-byte one-time code an invite is made from. Shown as a link or to scan; never sent to the mailbox.
pub struct InviteCode(Zeroizing<[u8; 20]>);

impl InviteCode {
    /// A new random code.
    pub fn generate() -> Self {
        let mut b = Zeroizing::new([0u8; 20]);
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, b.as_mut());
        InviteCode(b)
    }
    /// The code from its bytes.
    pub fn from_bytes(bytes: [u8; 20]) -> Self {
        InviteCode(Zeroizing::new(bytes))
    }
    /// The code as 32 lower-case base32 characters (RFC 4648, no padding), for a link or a QR code.
    pub fn to_text(&self) -> Zeroizing<String> {
        Zeroizing::new(base32_encode(self.0.as_ref()))
    }
    /// Reads the text form back, in either case: exactly 32 base32 characters.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() != 32 {
            return Err(Error::format("an invite code is 32 characters"));
        }
        let bytes = Zeroizing::new(base32_decode(&text.to_ascii_lowercase())?);
        let arr: [u8; 20] = bytes
            .as_slice()
            .try_into()
            .map_err(|_| Error::format("an invite code is 20 bytes"))?;
        Ok(InviteCode::from_bytes(arr))
    }
    pub(crate) fn secret_bytes(&self) -> &[u8] {
        self.0.as_ref()
    }
    /// The ticket the joining device shows the mailbox.
    pub fn ticket(&self) -> Ticket {
        Ticket(*derive(self.0.as_ref(), label::INVITE_TICKET))
    }
    /// The key the welcome package is sealed with. It never reaches the mailbox.
    pub fn wrap_key(&self) -> WrapKey {
        WrapKey(derive(self.0.as_ref(), label::INVITE_WRAP))
    }
    // The invite's signing key exists only as the code, so it is never handed out: only its public half and
    // the one signature it makes.
    fn invite_key(&self) -> DeviceSigningKey {
        DeviceSigningKey::from_secret_bytes(&derive(self.0.as_ref(), label::INVITE_SIGN))
    }
    /// The public half of the invite's signing key, which the inviter puts in the authorisation.
    pub fn invite_public(&self) -> VerifyingKey {
        self.invite_key().verifying_key()
    }
    /// The joining device's keys, signed with the invite's key. Only someone holding the code can make it, so
    /// the mailbox can't add a device nobody invited.
    pub fn sign_keys(&self, household: HouseholdId, keys: &DeviceKeys) -> Result<Signature, Error> {
        Ok(self
            .invite_key()
            .sign(JOIN_KEYS_CONTEXT, &invite_claim(household, keys)?))
    }
}

/// What the invite's key signs: the new device's id and public keys, and the household.
pub(super) fn invite_claim(household: HouseholdId, keys: &DeviceKeys) -> Result<Vec<u8>, Error> {
    #[derive(Serialize)]
    struct Claim<'a> {
        household: HouseholdId,
        keys: &'a DeviceKeys,
    }
    canonical::to_vec(&Claim { household, keys })
}

impl fmt::Debug for InviteCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InviteCode(…)")
    }
}

const BASE32: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut buf, mut bits) = (0u32, 0);
    for &b in bytes {
        buf = (buf << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32[((buf >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn base32_decode(text: &str) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let (mut buf, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let v = BASE32
            .iter()
            .position(|&x| x == c)
            .ok_or_else(|| Error::format("not base32"))? as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Ok(out)
}

/// The key a welcome package is sealed with, worked out from an invite code.
pub struct WrapKey(pub(super) Zeroizing<[u8; KEY_BYTES]>);

impl fmt::Debug for WrapKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WrapKey(…)")
    }
}

const WELCOME_AAD: &[u8] = b"homefellow/v1/welcome";

/// What a joining device is handed: the household's id and every household key so far.
#[derive(Debug, Clone)]
pub struct WelcomePackage {
    /// The household.
    pub household: HouseholdId,
    /// Every household key so far.
    pub keys: KeyRing,
    /// The member list as the inviting device knows it. The joining device starts from this, not from the
    /// mailbox's word, and checks every later change itself (`MemberList::catch_up`).
    pub members: MemberList,
}

#[derive(Serialize, Deserialize)]
struct WelcomeWire {
    household: HouseholdId,
    keys: Vec<WelcomeKey>,
    members: MemberList,
    /// For an adult's device: the recovery code's words (formats section 9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery_words: Option<String>,
}

impl Drop for WelcomeWire {
    fn drop(&mut self) {
        if let Some(w) = self.recovery_words.as_mut() {
            zeroize::Zeroize::zeroize(w);
        }
    }
}

#[derive(Serialize, Deserialize)]
struct WelcomeKey {
    number: u32,
    #[serde(with = "b64::array")]
    key: [u8; KEY_BYTES],
}

impl Drop for WelcomeKey {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.key);
    }
}

impl WelcomePackage {
    /// Seals the package with the invite's wrap key.
    pub fn seal(&self, wrap: &WrapKey) -> Result<SealedWelcome, Error> {
        self.seal_with_recovery(wrap, None)
    }

    /// Seals the package with the recovery code's words in it too: an invite for an adult's device.
    pub fn seal_with_recovery(
        &self,
        wrap: &WrapKey,
        recovery_words: Option<&str>,
    ) -> Result<SealedWelcome, Error> {
        let mut nonce = [0u8; 24];
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut nonce);
        self.seal_inner(wrap, nonce, recovery_words)
    }

    fn seal_inner(
        &self,
        wrap: &WrapKey,
        nonce: [u8; 24],
        recovery_words: Option<&str>,
    ) -> Result<SealedWelcome, Error> {
        let wire = WelcomeWire {
            household: self.household,
            keys: self
                .keys
                .iter()
                .map(|k| WelcomeKey {
                    number: k.number(),
                    key: *k.secret_bytes(),
                })
                .collect(),
            members: self.members.clone(),
            recovery_words: recovery_words.map(str::to_owned),
        };
        let plain = Zeroizing::new(canonical::to_vec(&wire)?);
        Ok(SealedWelcome(aead_seal(
            &wrap.0,
            nonce,
            WELCOME_AAD,
            &plain,
        )))
    }
}

/// A welcome package sealed with a wrap key. The mailbox holds it until the invite is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedWelcome(#[serde(with = "b64")] pub Vec<u8>);

impl SealedWelcome {
    /// Opens it with the wrap key worked out from the same code.
    pub fn open(&self, wrap: &WrapKey) -> Result<WelcomePackage, Error> {
        Ok(self.open_with_recovery(wrap)?.0)
    }

    /// Opens it, with the recovery code's words if the package carries them.
    pub fn open_with_recovery(
        &self,
        wrap: &WrapKey,
    ) -> Result<(WelcomePackage, Option<Zeroizing<String>>), Error> {
        let plain = aead_open(&wrap.0, WELCOME_AAD, &self.0)?;
        let mut wire: WelcomeWire = serde_json::from_slice(&plain)?;
        let words = wire.recovery_words.take().map(Zeroizing::new);
        if wire.members.household != wire.household {
            return Err(Error::format(
                "welcome package's list is for another household",
            ));
        }
        // Every household key so far: exactly 1 to the list's key number, each once, in any order.
        let mut seen = BTreeSet::new();
        if u64::try_from(wire.keys.len()).ok() != Some(u64::from(wire.members.key_number))
            || !wire.keys.iter().all(|k| {
                k.number >= 1 && k.number <= wire.members.key_number && seen.insert(k.number)
            })
        {
            return Err(Error::format(
                "a welcome package holds every household key so far, each once",
            ));
        }
        let keys = wire
            .keys
            .iter()
            .map(|k| HouseholdKey::from_bytes(k.number, &k.key))
            .collect();
        Ok((
            WelcomePackage {
                household: wire.household,
                keys,
                members: wire.members.clone(),
            },
            words,
        ))
    }
}

/// What the inviting device signs: the ticket's hash, the invite key's public half, adult or child, an expiry a
/// day away, and the member list's version it was made against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Authorisation {
    /// The household.
    pub household: HouseholdId,
    /// The member list's version it was made against. A removal since then cancels it.
    #[serde(deserialize_with = "canonical::count")]
    pub list_version: u64,
    /// The hash of the invite's ticket. One ticket admits one device: a second use is seen by this hash.
    pub ticket_hash: TicketHash,
    /// The public half of the invite's signing key, which must have signed the joining device's keys.
    pub invite_key: VerifyingKey,
    /// Whether the new device is an adult's.
    pub adult: bool,
    /// When the invite stops working.
    pub expires: Moment,
}

impl Signable for Authorisation {
    const CONTEXT: &'static str = "homefellow/v1/authorisation";
}

impl Authorisation {
    /// An authorisation for this invite code against `list`, expiring a day after `now`.
    pub fn new(
        list: &MemberList,
        code: &InviteCode,
        adult: bool,
        now: Moment,
    ) -> Result<Self, Error> {
        Self::lasting(list, code, adult, now, INVITE_LIFETIME_MS)
    }
    /// The same, expiring `ms` after `now` (at most a day): an invite handed over side by side lasts minutes.
    pub fn lasting(
        list: &MemberList,
        code: &InviteCode,
        adult: bool,
        now: Moment,
        ms: i64,
    ) -> Result<Self, Error> {
        Ok(Authorisation {
            household: list.household,
            list_version: list.version,
            ticket_hash: code.ticket().hash(),
            invite_key: code.invite_public(),
            adult,
            expires: now.plus_millis(ms.clamp(1, INVITE_LIFETIME_MS))?,
        })
    }
    /// Whether it has expired at `now`.
    pub fn is_expired(&self, now: Moment) -> bool {
        now >= self.expires
    }
}

/// Joining: the ticket, the new device's public keys, and those keys signed with the invite's key. The whole
/// is signed by the new device, to show it holds its own signing key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Join {
    /// The household.
    pub household: HouseholdId,
    /// The ticket worked out from the invite code.
    pub ticket: Ticket,
    /// The new device.
    pub keys: DeviceKeys,
    /// `keys` and `household`, signed with the invite's key (`InviteCode::sign_keys`).
    pub keys_signature: Signature,
}

impl Join {
    /// A join for the new device's keys, made from the invite code.
    pub fn new(household: HouseholdId, code: &InviteCode, keys: DeviceKeys) -> Result<Self, Error> {
        let keys_signature = code.sign_keys(household, &keys)?;
        Ok(Join {
            household,
            ticket: code.ticket(),
            keys,
            keys_signature,
        })
    }
}

impl Signable for Join {
    const CONTEXT: &'static str = "homefellow/v1/join";
}
impl SelfSigned for Join {
    fn device(&self) -> DeviceId {
        self.keys.device
    }
    fn signing_key(&self) -> &VerifyingKey {
        &self.keys.signing_key
    }
}
