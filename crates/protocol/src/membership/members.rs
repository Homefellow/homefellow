//! The member list (`Member`, `MemberList`) and verification of joins, removals, and recovery changes.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::invites::{invite_claim, JOIN_KEYS_CONTEXT};
use super::recovery::{recovery_claim, RecoveryPublic, SetRecovery, RECOVERY_KEYS_CONTEXT};
use super::{adult_signer, Admission, DeviceKeys, MembershipError, Remove, Signed};
use crate::canonical;
use crate::ids::{DeviceId, HouseholdId};
use crate::keys::{SealingPublicKey, TicketHash, VerifyingKey};
use crate::mailbox::{Delivery, DeliveryItem};
use crate::value::Moment;
use crate::Error;

/// One device on the member list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// The device.
    pub device: DeviceId,
    /// The public half of its signing key.
    pub signing_key: VerifyingKey,
    /// The public half of its sealing key.
    pub sealing_key: SealingPublicKey,
    /// Whether it's an adult's. A child's device can't change who belongs.
    pub adult: bool,
    /// The number in the household's one count at which it joined.
    #[serde(deserialize_with = "canonical::count")]
    pub joined_at: u64,
    /// The number at which it was removed, if it was. Its bundles numbered before this still count.
    #[serde(deserialize_with = "canonical::opt_count")]
    pub removed_at: Option<u64>,
}

/// The member list the mailbox keeps. The order members are listed in never matters: two lists with the same
/// members are equal, and written out they are in the order of their device ids.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberList {
    /// The household.
    pub household: HouseholdId,
    /// Goes up by one with every change. Membership requests name it, so two can't happen at once.
    #[serde(deserialize_with = "canonical::count")]
    pub version: u64,
    /// The current household key's number. Bundles sealed with an older one are refused.
    pub key_number: u32,
    /// The list's version when the household key last changed. An invite made against an earlier version was
    /// cancelled by that change, since its package holds only the old keys.
    #[serde(deserialize_with = "canonical::count")]
    pub key_changed_at: u64,
    /// The number, in the household's one count, of the last membership change this list includes.
    #[serde(deserialize_with = "canonical::count")]
    pub as_of: u64,
    /// Every invite that has let a device in, by its ticket's hash (which the adult's authorisation signs). An
    /// invite lets in one device: a second join on it is refused.
    pub used_invites: BTreeSet<TicketHash>,
    /// Every device that has ever joined, removed ones included. Each device once.
    #[serde(serialize_with = "members_by_id", deserialize_with = "members_once")]
    pub members: Vec<Member>,
    /// The recovery key's public halves, once an adult has set it.
    pub recovery: Option<RecoveryPublic>,
}

fn sorted_members(members: &[Member]) -> Vec<&Member> {
    let mut v: Vec<&Member> = members.iter().collect();
    v.sort_by_key(|m| m.device);
    v
}

fn members_by_id<S: serde::Serializer>(members: &[Member], s: S) -> Result<S::Ok, S::Error> {
    sorted_members(members).serialize(s)
}

fn members_once<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Member>, D::Error> {
    let mut members = Vec::<Member>::deserialize(d)?;
    members.sort_by_key(|m| m.device);
    if members.is_empty() || members.windows(2).any(|w| w[0].device == w[1].device) {
        return Err(serde::de::Error::custom(
            "a member list has each device once, and at least one",
        ));
    }
    Ok(members)
}

impl PartialEq for MemberList {
    fn eq(&self, other: &Self) -> bool {
        self.household == other.household
            && self.version == other.version
            && self.key_number == other.key_number
            && self.key_changed_at == other.key_changed_at
            && self.as_of == other.as_of
            && self.used_invites == other.used_invites
            && self.recovery == other.recovery
            && sorted_members(&self.members) == sorted_members(&other.members)
    }
}

impl Eq for MemberList {}

impl MemberList {
    /// The list as the household starts: the first device, an adult's, at version 1 with key 1. The first
    /// device is trusted as given.
    pub fn start(household: HouseholdId, first: Member) -> Self {
        MemberList {
            household,
            version: 1,
            key_number: 1,
            key_changed_at: 1,
            as_of: first.joined_at,
            members: vec![first],
            recovery: None,
            used_invites: BTreeSet::new(),
        }
    }

    /// The list after one numbered item, checked as every device checks it: a join by `verify_join`, a removal
    /// by `verify_removal`, a change of recovery key by `verify_set_recovery`. A bundle changes nothing.
    pub fn apply(&self, delivery: &Delivery) -> Result<MemberList, MembershipError> {
        if delivery.number <= self.as_of {
            return Err(MembershipError::OutOfOrder);
        }
        let mut next = self.clone();
        let version = self
            .version
            .checked_add(1)
            .filter(|v| canonical::is_safe_count(*v))
            .ok_or(MembershipError::OutOfOrder)?;
        match &delivery.item {
            DeliveryItem::Bundle { .. } => return Ok(next),
            DeliveryItem::Started { .. } => return Err(MembershipError::UnexpectedStart),
            DeliveryItem::Joined { member, admission } => {
                verify_join(self, member, admission, delivery.received)?;
                if member.joined_at != delivery.number || member.removed_at.is_some() {
                    return Err(MembershipError::WrongNumber);
                }
                if let Admission::Invite { authorisation, .. } = admission {
                    next.used_invites.insert(authorisation.body.ticket_hash);
                }
                next.members.push(member.clone());
                next.members.sort_by_key(|m| m.device);
            }
            DeliveryItem::Removed { remove, .. } => {
                verify_removal(self, remove)?;
                let m = next
                    .members
                    .iter_mut()
                    .find(|m| m.device == remove.body.device)
                    .ok_or(MembershipError::BadRemoval)?;
                m.removed_at = Some(delivery.number);
                next.key_number = remove.body.key_number;
                next.key_changed_at = version;
            }
            DeliveryItem::RecoverySet { set, .. } => {
                verify_set_recovery(self, set)?;
                next.recovery = Some(set.body.recovery_key.clone());
            }
            DeliveryItem::Unknown { .. } | DeliveryItem::UnsupportedBundle { .. } => {
                return Err(MembershipError::UnsupportedItem);
            }
        }
        next.version = version;
        next.as_of = delivery.number;
        Ok(next)
    }

    /// Follows every membership change after this list, checking each, in the numbered items as collected from
    /// the mailbox (which must run on from `as_of` with no gaps; earlier ones are skipped). A joining device starts
    /// from the list in its welcome package, so it never has to trust the mailbox's word for who belongs.
    pub fn catch_up(&self, deliveries: &[Delivery]) -> Result<MemberList, MembershipError> {
        let mut list = self.clone();
        let mut last = self.as_of;
        for d in deliveries.iter().filter(|d| d.number > self.as_of) {
            if Some(d.number) != last.checked_add(1) {
                return Err(MembershipError::Gap);
            }
            last = d.number;
            if !matches!(d.item, DeliveryItem::Bundle { .. }) {
                list = list.apply(d)?;
            }
        }
        Ok(list)
    }

    /// Whether the mailbox's list is the one this device worked out for itself.
    pub fn check_same(&self, from_mailbox: &MemberList) -> Result<(), MembershipError> {
        if self == from_mailbox {
            Ok(())
        } else {
            Err(MembershipError::ListMismatch)
        }
    }

    /// The device's entry, removed or not.
    pub fn get(&self, device: &DeviceId) -> Option<&Member> {
        self.members.iter().find(|m| m.device == *device)
    }
    /// The devices that belong now.
    pub fn current(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(|m| m.removed_at.is_none())
    }
    /// The device, if it belongs now.
    pub fn current_member(&self, device: &DeviceId) -> Result<&Member, Error> {
        self.get(device)
            .filter(|m| m.removed_at.is_none())
            .ok_or(Error::NotAMember)
    }
    /// The device, if a bundle of its that took `number` in the household's count is accepted: the device
    /// joined before that number and wasn't removed before it. With no number yet, it must belong now.
    pub fn sender_at(&self, device: &DeviceId, number: Option<u64>) -> Result<&Member, Error> {
        let m = self.get(device).ok_or(Error::NotAMember)?;
        let inside = match number {
            None => m.removed_at.is_none(),
            Some(n) => m.joined_at < n && m.removed_at.is_none_or(|r| n < r),
        };
        if inside {
            Ok(m)
        } else {
            Err(Error::NotAMember)
        }
    }
}

/// Checks a join, as every device does on collecting a `Joined` change. `list` is the member list as it stood
/// just before the join; `stamp` is when the mailbox received it. By invite: an adult's device that belonged
/// signed the authorisation, it hadn't expired at the stamp, and the invite key in it signed the new device's
/// keys. By recovery: the recovery key in the list signed them, and the device is an adult's.
pub fn verify_join(
    list: &MemberList,
    member: &Member,
    admission: &Admission,
    stamp: Moment,
) -> Result<(), MembershipError> {
    if list.get(&member.device).is_some() {
        return Err(MembershipError::AlreadyMember);
    }
    let keys = DeviceKeys {
        device: member.device,
        signing_key: member.signing_key,
        sealing_key: member.sealing_key.clone(),
    };
    match admission {
        Admission::Invite {
            authorisation,
            keys_signature,
        } => {
            let auth = &authorisation.body;
            if auth.household != list.household {
                return Err(MembershipError::OtherHousehold);
            }
            adult_signer(list, authorisation)?;
            if auth.list_version > list.version {
                return Err(MembershipError::FromALaterList);
            }
            if auth.list_version < list.key_changed_at {
                return Err(MembershipError::InviteCancelled);
            }
            if list.used_invites.contains(&auth.ticket_hash) {
                return Err(MembershipError::InviteUsed);
            }
            if auth.is_expired(stamp) {
                return Err(MembershipError::Expired);
            }
            if auth.adult != member.adult {
                return Err(MembershipError::WrongAdult);
            }
            let claim = invite_claim(list.household, &keys)
                .map_err(|_| MembershipError::BadKeysSignature)?;
            auth.invite_key
                .verify(JOIN_KEYS_CONTEXT, &claim, keys_signature)
                .map_err(|_| MembershipError::BadKeysSignature)
        }
        Admission::Recovery {
            list_version,
            keys_signature,
        } => {
            let recovery = list
                .recovery
                .as_ref()
                .ok_or(MembershipError::NoRecoveryKey)?;
            if !member.adult {
                return Err(MembershipError::WrongAdult);
            }
            if *list_version != list.version {
                return Err(MembershipError::StaleList);
            }
            let claim = recovery_claim(list.household, *list_version, &keys)
                .map_err(|_| MembershipError::BadKeysSignature)?;
            recovery
                .signing_key
                .verify(RECOVERY_KEYS_CONTEXT, &claim, keys_signature)
                .map_err(|_| MembershipError::BadKeysSignature)
        }
    }
}

/// Checks a removal, as every device does on collecting a `Removed` change: signed by an adult's device that
/// belonged, against this list (`list` as it stood just before).
pub fn verify_removal(list: &MemberList, remove: &Signed<Remove>) -> Result<(), MembershipError> {
    if remove.body.household != list.household {
        return Err(MembershipError::OtherHousehold);
    }
    adult_signer(list, remove)?;
    remove
        .body
        .check_shapes()
        .map_err(|_| MembershipError::MalformedSealedKey)?;
    remove
        .body
        .check(list)
        .map_err(|_| MembershipError::BadRemoval)
}

/// Checks a change of recovery key: signed by an adult's device that belonged, for this household.
pub fn verify_set_recovery(
    list: &MemberList,
    set: &Signed<SetRecovery>,
) -> Result<(), MembershipError> {
    if set.body.household != list.household {
        return Err(MembershipError::OtherHousehold);
    }
    adult_signer(list, set)?;
    if set.body.list_version != list.version {
        return Err(MembershipError::StaleList);
    }
    set.body.check_keys(list)?;
    // The list the anchor covers is exactly the list it's applied to, and the anchor verifies.
    if set.body.list != *list {
        return Err(MembershipError::AnchorInvalid);
    }
    set.body.check_anchor()
}
