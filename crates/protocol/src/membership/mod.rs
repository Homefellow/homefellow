//! Who belongs (formats section 9): the member list, invites, joining, removing and recovering, with the
//! signing and checking of each message.

mod invites;
mod members;
mod recovery;
#[cfg(test)]
pub(crate) mod tests;

use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::canonical;
use crate::ids::{DeviceId, HouseholdId};
use crate::keys::{
    DeviceSigningKey, HouseholdKey, SealedHouseholdKey, SealingPublicKey, Signature, VerifyingKey,
};
use crate::Error;

pub use invites::{
    Authorisation, InviteCode, Join, SealedWelcome, WelcomePackage, WrapKey, INVITE_LIFETIME_MS,
};
pub use members::{verify_join, verify_removal, verify_set_recovery, Member, MemberList};
#[cfg(test)]
pub(crate) use recovery::recovery_anchor_bytes;
pub use recovery::{
    recover_from_changes, Recovered, RecoveryError, RecoveryPublic, SealedWords, SetRecovery,
    UseRecovery,
};

/// A message body that is signed, with the context that names what it is.
pub trait Signable: Serialize + DeserializeOwned {
    /// Names the kind of message inside the signature, so a signature over one can't be used for another.
    const CONTEXT: &'static str;
}

/// A message signed by one device. The signature covers the context, the signer and the body as canonical JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound = "T: Signable")]
pub struct Signed<T: Signable> {
    /// What is signed.
    pub body: T,
    /// The device that signed it.
    pub signer: DeviceId,
    /// Its signature.
    pub signature: Signature,
}

#[derive(Serialize)]
struct SignedPart<'a, T> {
    body: &'a T,
    signer: &'a DeviceId,
}

fn signed_bytes<T: Signable>(body: &T, signer: &DeviceId) -> Result<Vec<u8>, Error> {
    canonical::to_vec(&SignedPart { body, signer })
}

impl<T: Signable> Signed<T> {
    /// Signs `body` as `signer`.
    pub fn sign(body: T, signer: DeviceId, key: &DeviceSigningKey) -> Result<Self, Error> {
        let signature = key.sign(T::CONTEXT, &signed_bytes(&body, &signer)?);
        Ok(Signed {
            body,
            signer,
            signature,
        })
    }
    /// Checks the signature against the signer's public key, and returns the body.
    pub fn verify(&self, key: &VerifyingKey) -> Result<&T, Error> {
        key.verify(
            T::CONTEXT,
            &signed_bytes(&self.body, &self.signer)?,
            &self.signature,
        )?;
        Ok(&self.body)
    }
    /// Checks the signature against the signer as the member list has it. A removed device's signature
    /// doesn't count.
    pub fn verify_member(&self, list: &MemberList) -> Result<&T, Error> {
        let m = list.current_member(&self.signer)?;
        self.verify(&m.signing_key)
    }
}

/// A body that carries its own new device's keys, signed by that device to prove it holds them.
pub trait SelfSigned: Signable {
    /// The new device.
    fn device(&self) -> DeviceId;
    /// The new device's signing key.
    fn signing_key(&self) -> &VerifyingKey;
}

impl<T: SelfSigned> Signed<T> {
    /// Signs a body as the new device it names.
    pub fn sign_self(body: T, key: &DeviceSigningKey) -> Result<Self, Error> {
        if body.signing_key() != &key.verifying_key() {
            return Err(Error::format(
                "signing with a key other than the one in the body",
            ));
        }
        let device = body.device();
        Signed::sign(body, device, key)
    }
    /// Checks the signer is the device in the body and signed with the key in the body.
    pub fn verify_self(&self) -> Result<&T, Error> {
        if self.signer != self.body.device() {
            return Err(Error::BadSignature);
        }
        self.verify(self.body.signing_key())
    }
}

/// A new device's public keys, as it presents them to start, join or recover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceKeys {
    /// The device's new id.
    pub device: DeviceId,
    /// The public half of its signing key.
    pub signing_key: VerifyingKey,
    /// The public half of its sealing key.
    pub sealing_key: SealingPublicKey,
}

/// Starting: the first device, which is the first adult.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// The new household's id.
    pub household: HouseholdId,
    /// The first device.
    pub keys: DeviceKeys,
}

impl Signable for Start {
    const CONTEXT: &'static str = "homefellow/v1/start";
}
impl SelfSigned for Start {
    fn device(&self) -> DeviceId {
        self.keys.device
    }
    fn signing_key(&self) -> &VerifyingKey {
        &self.keys.signing_key
    }
}

/// How a device came to be admitted, carried in the `Joined` change every device collects so each can check it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
// A wire message handled one at a time; boxing would only make it clumsier to build and match.
#[allow(clippy::large_enum_variant)]
pub enum Admission {
    /// By an invite: the adult's signed authorisation, and the new device's keys signed with the invite's key.
    Invite {
        authorisation: Signed<Authorisation>,
        keys_signature: Signature,
    },
    /// By the recovery code: the new device's keys, with the household and the list's version it recovered
    /// at, signed with the recovery key.
    Recovery {
        #[serde(deserialize_with = "canonical::count")]
        list_version: u64,
        keys_signature: Signature,
    },
}

/// Why a join, a removal or a change of recovery key doesn't check out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembershipError {
    /// It is for another household.
    OtherHousehold,
    /// The device joining is already on the list.
    AlreadyMember,
    /// Whoever signed isn't on the list as it stood.
    SignerUnknown,
    /// Whoever signed had been removed.
    SignerRemoved,
    /// Whoever signed is a child's device, which can't change who belongs.
    SignerNotAdult,
    /// The adult's signature doesn't verify.
    BadSignature,
    /// The authorisation names a list version later than the list it is checked against.
    FromALaterList,
    /// The authorisation had expired when the mailbox stamped the join.
    Expired,
    /// The member's adult-or-child doesn't match the authorisation, or a recovered device isn't an adult's.
    WrongAdult,
    /// The new device's keys weren't signed by the invite's key or the recovery key.
    BadKeysSignature,
    /// A join by recovery, but no recovery key was set.
    NoRecoveryKey,
    /// A removal that doesn't match the list (`Remove::check`).
    BadRemoval,
    /// The authorisation names a list version before the household key last changed: the invite was cancelled.
    InviteCancelled,
    /// A change of recovery key made against another version of the list.
    StaleList,
    /// A join whose member doesn't carry the number the join took.
    WrongNumber,
    /// A start after the household has started.
    UnexpectedStart,
    /// An item numbered no later than the list already includes.
    OutOfOrder,
    /// The collected items skip a number.
    Gap,
    /// The mailbox's member list isn't the one worked out from the welcome package and the changes since.
    ListMismatch,
    /// The invite has already let a device in.
    InviteUsed,
    /// A change of recovery key, or a removal, without exactly the household keys it must carry.
    BadKeySet,
    /// A sealed household key that is empty, the wrong length, or carries a low-order ephemeral key.
    MalformedSealedKey,
    /// A change of recovery key whose anchor doesn't verify with its recovery key, or covers another list.
    AnchorInvalid,
    /// A numbered item whose type or bundle format is newer than this build understands.
    UnsupportedItem,
}

impl fmt::Display for MembershipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            MembershipError::OtherHousehold => "for another household",
            MembershipError::AlreadyMember => "device already a member",
            MembershipError::SignerUnknown => "signed by a device not on the list",
            MembershipError::SignerRemoved => "signed by a removed device",
            MembershipError::SignerNotAdult => "signed by a child's device",
            MembershipError::BadSignature => "the adult's signature doesn't verify",
            MembershipError::FromALaterList => "authorisation names a later list",
            MembershipError::Expired => "authorisation expired before the join",
            MembershipError::WrongAdult => "adult or child doesn't match",
            MembershipError::BadKeysSignature => {
                "the new device's keys aren't signed by the invite or recovery key"
            }
            MembershipError::NoRecoveryKey => "no recovery key was set",
            MembershipError::BadRemoval => "removal doesn't match the list",
            MembershipError::InviteCancelled => "the invite was cancelled by a key change",
            MembershipError::StaleList => "made against another version of the list",
            MembershipError::WrongNumber => "member doesn't carry the join's number",
            MembershipError::UnexpectedStart => "household already started",
            MembershipError::OutOfOrder => "item already included",
            MembershipError::Gap => "a number is missing",
            MembershipError::ListMismatch => "the mailbox's member list doesn't match",
            MembershipError::InviteUsed => "the invite has already let a device in",
            MembershipError::BadKeySet => {
                "the household keys sealed with it aren't exactly the ones needed"
            }
            MembershipError::MalformedSealedKey => "a sealed household key of the wrong shape",
            MembershipError::AnchorInvalid => "the recovery anchor doesn't verify",
            MembershipError::UnsupportedItem => {
                "an item type this build doesn't understand; update Homefellow"
            }
        };
        f.write_str(s)
    }
}

impl std::error::Error for MembershipError {}

/// The adult device that signed, as the list stood.
pub(super) fn adult_signer<T: Signable>(
    list: &MemberList,
    signed: &Signed<T>,
) -> Result<(), MembershipError> {
    let m = list
        .get(&signed.signer)
        .ok_or(MembershipError::SignerUnknown)?;
    if m.removed_at.is_some() {
        return Err(MembershipError::SignerRemoved);
    }
    if !m.adult {
        return Err(MembershipError::SignerNotAdult);
    }
    signed
        .verify(&m.signing_key)
        .map_err(|_| MembershipError::BadSignature)?;
    Ok(())
}

/// A household key sealed to one device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedKeyFor {
    /// The device it's for.
    pub device: DeviceId,
    /// The key, sealed to that device's sealing key.
    pub key: SealedHouseholdKey,
}

/// Removing: which device, and a new household key sealed to each device that remains and to the recovery key.
///
/// Its effects, which the mailbox applies in one step and every device sees in the `Removed` change: the
/// device is marked removed, the key number moves on by one, the sealed keys are stored, and every invite
/// still waiting is cancelled, since its package holds only the old keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remove {
    /// The household.
    pub household: HouseholdId,
    /// The member list's version this is made against.
    #[serde(deserialize_with = "canonical::count")]
    pub list_version: u64,
    /// The device to remove.
    pub device: DeviceId,
    /// The new key's number: the list's plus one.
    pub key_number: u32,
    /// The new key for each device that remains.
    pub sealed_keys: Vec<SealedKeyFor>,
    /// The new key sealed to the recovery key, present exactly when the list has one.
    pub recovery_key: Option<SealedHouseholdKey>,
}

impl Signable for Remove {
    const CONTEXT: &'static str = "homefellow/v1/remove";
}

impl Remove {
    /// Builds a removal against `list`, sealing `new_key` to every other current device and to the list's
    /// recovery key, if it has one.
    pub fn build(
        list: &MemberList,
        device: DeviceId,
        new_key: &HouseholdKey,
    ) -> Result<Self, Error> {
        list.current_member(&device)?;
        let r = Remove {
            household: list.household,
            list_version: list.version,
            device,
            key_number: new_key.number(),
            sealed_keys: list
                .current()
                .filter(|m| m.device != device)
                .map(|m| {
                    Ok(SealedKeyFor {
                        device: m.device,
                        key: new_key.seal_to(&m.sealing_key)?,
                    })
                })
                .collect::<Result<_, Error>>()?,
            recovery_key: list
                .recovery
                .as_ref()
                .map(|r| new_key.seal_to(&r.sealing_key))
                .transpose()?,
        };
        r.check(list)?;
        Ok(r)
    }

    /// What can be checked from the data: it names this list's version, a current device, the next key number,
    /// and a sealed key for exactly each device that remains.
    pub fn check(&self, list: &MemberList) -> Result<(), Error> {
        if self.household != list.household || self.list_version != list.version {
            return Err(Error::format("removal made against another list"));
        }
        list.current_member(&self.device)?;
        self.check_shapes()?;
        if Some(self.key_number) != list.key_number.checked_add(1) {
            return Err(Error::format("the new key's number is the list's plus one"));
        }
        let mut want: Vec<DeviceId> = list
            .current()
            .map(|m| m.device)
            .filter(|d| *d != self.device)
            .collect();
        let mut have: Vec<DeviceId> = self.sealed_keys.iter().map(|s| s.device).collect();
        want.sort();
        have.sort();
        if want != have
            || self
                .sealed_keys
                .iter()
                .any(|s| s.key.key_number != self.key_number)
        {
            return Err(Error::format(
                "a new key sealed to exactly each device that remains",
            ));
        }
        if self.recovery_key.is_some() != list.recovery.is_some()
            || self
                .recovery_key
                .as_ref()
                .is_some_and(|k| k.key_number != self.key_number)
        {
            return Err(Error::format(
                "the new key sealed to the recovery key exactly when there is one",
            ));
        }
        Ok(())
    }

    /// Every sealed key in it, the recovery key's included, has the shape of a real sealed box.
    pub fn check_shapes(&self) -> Result<(), Error> {
        self.sealed_keys
            .iter()
            .map(|s| &s.key)
            .chain(self.recovery_key.iter())
            .try_for_each(SealedHouseholdKey::check_shape)
    }
}
