//! Recovery keys, anchoring, `SetRecovery`, `UseRecovery`, `SealedWords`, and recovering from changes alone.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{DeviceKeys, MemberList, MembershipError, SelfSigned, Signable};
use crate::canonical;
use crate::ids::{DeviceId, HouseholdId};
use crate::keys::{
    derive, label, DeviceSigningKey, KeyRing, RecoveryCode, SealedHouseholdKey, SealingPublicKey,
    Signature, Ticket, TicketHash, VerifyingKey,
};
use crate::mailbox::{Delivery, DeliveryItem};
use crate::{b64, Error};

pub(super) const RECOVERY_KEYS_CONTEXT: &str = "homefellow/v1/recovery_keys";
pub(super) const RECOVERY_ANCHOR_CONTEXT: &str = "homefellow/v1/recovery_anchor";

/// The public halves of the recovery key, made from the recovery code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryPublic {
    /// Checks the signature a device joining by recovery makes over its keys.
    pub signing_key: VerifyingKey,
    /// Household keys are sealed to it.
    pub sealing_key: SealingPublicKey,
}

/// What the recovery key signs: the household, the list's version, and the new device's id and public keys.
pub(super) fn recovery_claim(
    household: HouseholdId,
    list_version: u64,
    keys: &DeviceKeys,
) -> Result<Vec<u8>, Error> {
    #[derive(Serialize)]
    struct Claim<'a> {
        household: HouseholdId,
        list_version: u64,
        keys: &'a DeviceKeys,
    }
    canonical::to_vec(&Claim {
        household,
        list_version,
        keys,
    })
}

impl RecoveryCode {
    /// The Ed25519 signing key derived from the 24 recovery words, used for recovery anchors, recovering
    /// device key claims, and authenticating `.hfbackup` headers.
    pub fn signing_key(&self) -> DeviceSigningKey {
        DeviceSigningKey::from_secret_bytes(&derive(self.0.as_ref(), label::RECOVERY_SIGN))
    }
    /// The recovery key's public halves, for the member list.
    pub fn public(&self) -> RecoveryPublic {
        RecoveryPublic {
            signing_key: self.signing_key().verifying_key(),
            sealing_key: self.recovery_key().public_key(),
        }
    }
    /// A recovering device's keys, signed with the recovery key, together with the household and the list's
    /// version that the recovery lookup returned. Naming both means the signature can't be replayed elsewhere.
    pub fn sign_keys(
        &self,
        household: HouseholdId,
        list_version: u64,
        keys: &DeviceKeys,
    ) -> Result<Signature, Error> {
        Ok(self.signing_key().sign(
            RECOVERY_KEYS_CONTEXT,
            &recovery_claim(household, list_version, keys)?,
        ))
    }
}

/// What a device recovering from the words alone has checked for itself: the member list and every household key.
#[derive(Debug, Clone)]
pub struct Recovered {
    /// The list, worked out from the anchored change of recovery key and every checked change since.
    pub list: MemberList,
    /// Every household key from 1 to the list's key number.
    pub keys: KeyRing,
}

/// Which step of recovering from the words alone failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryError {
    /// No change of recovery key for this household sets the key these words make.
    NoRecoveryChange,
    /// That change's anchor doesn't verify with the key these words make.
    AnchorInvalid,
    /// A change from the anchored one on doesn't check out, or the numbers skip.
    ChangeRefused { number: u64, why: MembershipError },
    /// The recovery key was changed since: these words no longer open the household.
    CodeReplaced,
    /// A household key sealed to the recovery key wouldn't open.
    KeyUnreadable(u32),
    /// A household key the list counts was never sealed to the recovery key.
    KeyMissing(u32),
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecoveryError::NoRecoveryChange => {
                f.write_str("no change of recovery key matches these words")
            }
            RecoveryError::AnchorInvalid => {
                f.write_str("the recovery anchor doesn't verify with these words")
            }
            RecoveryError::ChangeRefused { number, why } => {
                write!(f, "change {number} doesn't check out: {why}")
            }
            RecoveryError::CodeReplaced => f.write_str("the recovery code has been changed since"),
            RecoveryError::KeyUnreadable(n) => {
                write!(f, "household key {n} won't open with these words")
            }
            RecoveryError::KeyMissing(n) => write!(f, "household key {n} is missing"),
        }
    }
}

impl std::error::Error for RecoveryError {}

/// Recovers a household from the words alone, trusting nothing the mailbox hands over (`changes`: every
/// numbered item it gave, in order). Finds the most recent change of recovery key whose public halves are the
/// ones `code` makes, checks its anchor with the key `code` makes, and starts from the list the anchor covers.
/// Applies that change and every later one with `MemberList::apply`. Opens the household keys sealed in the
/// anchored change, and later keys only from removals that checked out while this recovery key was the
/// household's. Anything before the anchored change, a `Started` item included, is ignored.
pub fn recover_from_changes(
    code: &RecoveryCode,
    household: HouseholdId,
    changes: &[Delivery],
) -> Result<Recovered, RecoveryError> {
    let public = code.public();
    let secret = code.recovery_key();
    let at = changes
        .iter()
        .rposition(|d| matches!(&d.item, DeliveryItem::RecoverySet { set, .. } if set.body.household == household && set.body.recovery_key == public))
        .ok_or(RecoveryError::NoRecoveryChange)?;
    let DeliveryItem::RecoverySet { set, .. } = &changes[at].item else {
        return Err(RecoveryError::NoRecoveryChange);
    };
    set.body
        .check_anchor()
        .map_err(|_| RecoveryError::AnchorInvalid)?;
    let refused = |d: &Delivery, why| RecoveryError::ChangeRefused {
        number: d.number,
        why,
    };
    let mut list = set
        .body
        .list
        .apply(&changes[at])
        .map_err(|why| refused(&changes[at], why))?;
    let mut keys = KeyRing::new();
    for k in &set.body.sealed_keys {
        keys.insert(
            k.open(&secret)
                .map_err(|_| RecoveryError::KeyUnreadable(k.key_number))?,
        );
    }
    // Every membership change from the anchored one on, in rising numbers. Bundles between them may be left out
    // (a mailbox that keeps only a queue hands over who belongs alone, formats section 14): each change names the
    // list's version it was made against, so one left out makes the next fail to apply.
    let mut last = changes[at].number;
    for d in &changes[at + 1..] {
        if d.number <= last {
            return Err(refused(d, MembershipError::Gap));
        }
        last = d.number;
        let ours = list.recovery.as_ref() == Some(&public);
        let next = list.apply(d).map_err(|why| refused(d, why))?;
        if let (DeliveryItem::Removed { remove, .. }, true) = (&d.item, ours) {
            if let Some(k) = &remove.body.recovery_key {
                keys.insert(
                    k.open(&secret)
                        .map_err(|_| RecoveryError::KeyUnreadable(k.key_number))?,
                );
            }
        }
        list = next;
    }
    if list.recovery.as_ref() != Some(&public) {
        return Err(RecoveryError::CodeReplaced);
    }
    for n in 1..=list.key_number {
        keys.get(n).map_err(|_| RecoveryError::KeyMissing(n))?;
    }
    Ok(Recovered { list, keys })
}

/// Setting recovery: the recovery key's public half, the recovery ticket's hash, and every household key so far
/// sealed to the recovery key. Sent by an adult when the household starts and whenever the code changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetRecovery {
    /// The household.
    pub household: HouseholdId,
    /// The member list's version this is made against.
    #[serde(deserialize_with = "canonical::count")]
    pub list_version: u64,
    /// The recovery key's public halves, which go on the member list.
    pub recovery_key: RecoveryPublic,
    /// The recovery ticket's hash.
    pub ticket_hash: TicketHash,
    /// Every household key so far, sealed to the recovery key.
    pub sealed_keys: Vec<SealedHouseholdKey>,
    /// The member list as it stood when recovery was set (version `list_version`), so a device recovering
    /// from the words alone can start from a list the words vouch for.
    pub list: MemberList,
    /// Made with the recovery signing key, which only a holder of the words has: over the household, `list`,
    /// `recovery_key` and `sealed_keys` (`recovery_anchor_bytes`).
    pub anchor: Signature,
}

/// The recovery code's words sealed to one adult's device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedWords {
    /// The device.
    pub device: DeviceId,
    /// The words, in a sealed box to its sealing key.
    #[serde(with = "b64")]
    pub sealed: Vec<u8>,
}

impl SealedWords {
    /// The words sealed to `device`'s sealing key.
    pub fn seal(
        code: &RecoveryCode,
        device: DeviceId,
        to: &SealingPublicKey,
    ) -> Result<Self, Error> {
        Ok(SealedWords {
            device,
            sealed: to.seal(code.words().as_bytes())?,
        })
    }
    /// The words, opened with this device's sealing key, if they make a recovery code.
    pub fn open(&self, secret: &crate::keys::SealingSecretKey) -> Result<RecoveryCode, Error> {
        let plain = secret.open(&self.sealed)?;
        let words = std::str::from_utf8(&plain).map_err(|_| Error::CannotOpen)?;
        RecoveryCode::parse(words).map_err(|_| Error::CannotOpen)
    }
}

/// The bytes the recovery anchor signs, after its context line: canonical JSON of the household, the member
/// list (members in device-id order), the recovery key's public halves and the sealed keys' exact bytes (in
/// key-number order).
pub(crate) fn recovery_anchor_bytes(
    household: HouseholdId,
    list: &MemberList,
    recovery_key: &RecoveryPublic,
    sealed_keys: &[SealedHouseholdKey],
) -> Result<Vec<u8>, Error> {
    #[derive(Serialize)]
    struct Anchor<'a> {
        household: HouseholdId,
        list: &'a MemberList,
        recovery_key: &'a RecoveryPublic,
        sealed_keys: Vec<&'a SealedHouseholdKey>,
    }
    // The keys are a set: written in the order of their numbers, so the order they're listed in never matters.
    let mut sealed_keys: Vec<&SealedHouseholdKey> = sealed_keys.iter().collect();
    sealed_keys.sort_by_key(|k| k.key_number);
    canonical::to_vec(&Anchor {
        household,
        list,
        recovery_key,
        sealed_keys,
    })
}

impl Signable for SetRecovery {
    const CONTEXT: &'static str = "homefellow/v1/set_recovery";
}

impl SetRecovery {
    /// Builds it from the code and the household keys held, which must be every key from 1 to the list's.
    pub fn build(list: &MemberList, code: &RecoveryCode, keys: &KeyRing) -> Result<Self, Error> {
        let public = code.public();
        let sealed_keys = (1..=list.key_number)
            .map(|n| keys.get(n)?.seal_to(&public.sealing_key))
            .collect::<Result<Vec<_>, Error>>()?;
        if keys.iter().any(|k| k.number() > list.key_number) {
            return Err(Error::format(
                "the key ring holds a key the list doesn't know",
            ));
        }
        let anchor = code.signing_key().sign(
            RECOVERY_ANCHOR_CONTEXT,
            &recovery_anchor_bytes(list.household, list, &public, &sealed_keys)?,
        );
        let set = SetRecovery {
            household: list.household,
            list_version: list.version,
            ticket_hash: code.ticket().hash(),
            sealed_keys,
            recovery_key: public,
            list: list.clone(),
            anchor,
        };
        set.check_keys(list)
            .map_err(|_| Error::format("recovery key set"))?;
        Ok(set)
    }

    /// Checks the anchor with the recovery signing key in the request itself, so any device can: the words'
    /// holder vouched for this household, this list, these public halves and these sealed keys.
    pub fn check_anchor(&self) -> Result<(), MembershipError> {
        if self.list.household != self.household || self.list.version != self.list_version {
            return Err(MembershipError::AnchorInvalid);
        }
        let bytes = recovery_anchor_bytes(
            self.household,
            &self.list,
            &self.recovery_key,
            &self.sealed_keys,
        )
        .map_err(|_| MembershipError::AnchorInvalid)?;
        self.recovery_key
            .signing_key
            .verify(RECOVERY_ANCHOR_CONTEXT, &bytes, &self.anchor)
            .map_err(|_| MembershipError::AnchorInvalid)
    }

    /// Whether it carries exactly the household keys 1 to the list's key number, each once, in any order, each
    /// a well-formed sealed box. Never allocates from the list's claimed number: the lengths are compared first
    /// and only what was supplied is walked.
    pub fn check_keys(&self, list: &MemberList) -> Result<(), MembershipError> {
        if u64::try_from(self.sealed_keys.len()).ok() != Some(u64::from(list.key_number)) {
            return Err(MembershipError::BadKeySet);
        }
        let mut seen = BTreeSet::new();
        for k in &self.sealed_keys {
            k.check_shape()
                .map_err(|_| MembershipError::MalformedSealedKey)?;
            if k.key_number == 0 || k.key_number > list.key_number || !seen.insert(k.key_number) {
                return Err(MembershipError::BadKeySet);
            }
        }
        Ok(())
    }
}

/// Recovering, the second step: the household and list version the lookup returned, the recovery ticket, and
/// a new device's public keys signed with the recovery key. The whole is signed by the new device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UseRecovery {
    /// The household, as the recovery lookup said.
    pub household: HouseholdId,
    /// The member list's version, as the recovery lookup said.
    #[serde(deserialize_with = "canonical::count")]
    pub list_version: u64,
    /// The ticket worked out from the recovery code.
    pub ticket: Ticket,
    /// The new device.
    pub keys: DeviceKeys,
    /// The household, the version and `keys`, signed with the recovery key (`RecoveryCode::sign_keys`).
    pub keys_signature: Signature,
}

impl UseRecovery {
    /// A recovery request for the new device's keys, made from the recovery code and the lookup's answer.
    pub fn new(
        code: &RecoveryCode,
        household: HouseholdId,
        list_version: u64,
        keys: DeviceKeys,
    ) -> Result<Self, Error> {
        let keys_signature = code.sign_keys(household, list_version, &keys)?;
        Ok(UseRecovery {
            household,
            list_version,
            ticket: code.ticket(),
            keys,
            keys_signature,
        })
    }
}

impl Signable for UseRecovery {
    const CONTEXT: &'static str = "homefellow/v1/use_recovery";
}
impl SelfSigned for UseRecovery {
    fn device(&self) -> DeviceId {
        self.keys.device
    }
    fn signing_key(&self) -> &VerifyingKey {
        &self.keys.signing_key
    }
}
