//! The storage the rules are written over: one transaction per request, a few plain operations inside it.

use std::collections::BTreeMap;
use std::fmt;

use homefellow_protocol::keys::{FileAddress, SealedHouseholdKey, TicketHash};
use homefellow_protocol::mailbox::{Delivery, LeaveInvite, SealedFile};
use homefellow_protocol::{DeviceId, HouseholdId, MailboxError, MemberList, Moment, RowId};
use serde::{Deserialize, Serialize};

/// A storage failure: the disk, the database, or a record that no longer reads. Never carries a request body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError(pub String);

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "storage: {}", self.0)
    }
}

impl std::error::Error for StorageError {}

impl From<StorageError> for MailboxError {
    // A failure on the mailbox's side: nothing was changed, and the device may try again.
    fn from(e: StorageError) -> Self {
        MailboxError::Transport {
            message: e.to_string(),
        }
    }
}

/// What a storage operation returns.
pub type StoreResult<T> = Result<T, StorageError>;

/// One household's own record: its member list and the counters that go with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseholdState {
    /// The member list, changed only through `MemberList::apply`.
    pub list: MemberList,
    /// The last number taken in the household's one count.
    pub last_number: u64,
    /// The time stamped on the last numbered item. Stamps never go backwards in number order.
    pub last_received: Moment,
    /// Bytes stored: bundles as written out and sealed files.
    pub used_bytes: u64,
    /// Each device's last entry number, from its last bundle.
    pub last_entry: BTreeMap<DeviceId, u64>,
    /// The recovery ticket and every household key sealed to the recovery key, once recovery is set.
    pub recovery: Option<RecoveryState>,
    /// Devices that joined but haven't yet made a signed request, with the ticket they joined on. Their invite
    /// is kept so a join whose answer was lost can be asked again and get the same package.
    #[serde(default)]
    pub pending_welcome: BTreeMap<DeviceId, TicketHash>,
    /// The head of each device's last bundle, kept for good after its bytes are dropped (formats section 10), so a
    /// device that lost its receipt sending it again gets the same number back. A household stored before this
    /// has none until each device's next bundle.
    #[serde(default)]
    pub last_heads: BTreeMap<DeviceId, LastHead>,
}

/// What's kept of a device's last bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastHead {
    /// Its first and last entry numbers.
    pub first: u64,
    pub last: u64,
    /// Its number in the household's count, and when it was received.
    pub number: u64,
    pub received: Moment,
    /// Its `Bundle::fingerprint`, in hex.
    pub fingerprint: String,
}

/// What recovery needs: the ticket's hash and the household keys sealed to the recovery key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryState {
    /// The recovery ticket's hash.
    pub ticket_hash: TicketHash,
    /// Every household key so far, sealed to the recovery key.
    pub keys: Vec<SealedHouseholdKey>,
}

/// An invite waiting at the mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredInvite {
    /// The household it lets a device into.
    pub household: HouseholdId,
    /// What the adult's device left: the signed authorisation and the sealed welcome package.
    pub invite: LeaveInvite,
    /// The device that joined on it, once one has: the invite is kept only until that device's first signed
    /// request, or until it expires.
    #[serde(default)]
    pub used_by: Option<DeviceId>,
    /// The device that left it, the only one that may leave its copy. Absent on an invite stored before copies
    /// were kept: the authorisation's signer stands in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_by: Option<DeviceId>,
}

/// A household's queue (formats section 14): what the mailbox keeps to know what it may drop. One record per
/// household; a household stored before the queue has none until its first request after the change, and starts
/// with an empty one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueState {
    /// Every bundle numbered above it is held; some at or below it are gone. 0 while nothing has been dropped.
    pub held_after: u64,
    /// Each device's position: the last number it has said it stored, or where it started. A device with none
    /// (one that belonged before the queue) counts from its own join's number.
    pub positions: BTreeMap<DeviceId, u64>,
    /// When each device first said how far it has stored. Until a device that belongs has, nothing numbered after
    /// its starting position goes, the limit included; a bundle's limit counts from its arrival or, if later, from
    /// when every device that belonged at its number had first said. Kept for removed devices too, so that clock
    /// never restarts.
    pub first_acks: BTreeMap<DeviceId, Moment>,
    /// The lowest position among the devices that belong, when it was last worked out.
    pub stored_through: u64,
    /// When the lowest position first reached each number: `(through, at)`, rising in both. A bundle numbered
    /// `n` has been stored by every device since the `at` of the first mark whose `through` is at least `n`.
    pub marks: Vec<(u64, Moment)>,
    /// Copies asked for, at most one per device.
    pub wants: Vec<Want>,
    /// Files asked for, each with when the note goes.
    pub files_wanted: Vec<(FileAddress, Moment)>,
    /// Where the last look through the files stopped; `None` to start from the first.
    pub file_cursor: Option<FileAddress>,
    /// When the queue is next tidied; `None` for at once.
    pub tidy_at: Option<Moment>,
}

/// A copy asked for by a device (formats section 16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Want {
    /// The request's id.
    pub request: RowId,
    /// The device that asked.
    pub device: DeviceId,
    /// When it goes, answered or not.
    pub expires: Moment,
    /// The copy that answered it, once one is complete.
    pub answer: Option<String>,
    /// Whether the asking device has fetched the answer's last part: only an acknowledgment after that ends the
    /// request.
    #[serde(default)]
    pub fetched: bool,
    /// What the device is missing, as it last said: `[first, last]` pairs in order.
    #[serde(default)]
    pub gaps: Vec<[u64; 2]>,
    /// An answer was refused as past the cap: the asking device is told `too_large` (formats section 15).
    #[serde(default)]
    pub too_large: bool,
}

/// What the mailbox keeps about a sealed file besides its bytes (formats section 17).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FileMeta {
    /// Its sealed size.
    pub size: u64,
    /// When it was first stored; `None` for a file stored before the queue.
    pub received: Option<Moment>,
    /// The devices that have fetched it or stored it.
    pub holders: Vec<DeviceId>,
    /// When every device that belongs first held it, as far as the mailbox noticed.
    pub all_since: Option<Moment>,
    /// When its limit's clock started: when it was stored, if every device that belonged then had already said
    /// how far it has stored, else when they all first had. `None` until then; it never restarts.
    #[serde(default)]
    pub clock: Option<Moment>,
}

/// What a copy at the mailbox is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "for", rename_all = "snake_case")]
pub enum CopyKind {
    /// Left with an invite, by the device that left the invite.
    Invite {
        /// The invite.
        ticket_hash: TicketHash,
    },
    /// An answer to a copy request, by one device.
    Answer {
        /// The request.
        request: RowId,
    },
}

/// A copy at the mailbox, as its parts arrive. Its parts are kept apart, by index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredCopy {
    /// What it's for.
    pub kind: CopyKind,
    /// The device leaving it.
    pub by: DeviceId,
    /// How many parts have come.
    pub parts: u32,
    /// Their bytes together.
    pub bytes: u64,
    /// Whether the last part has come and the header checked out.
    pub complete: bool,
    /// The position its header names, once complete.
    pub position: Option<u64>,
    /// When it goes.
    pub expires: Moment,
    /// The device that may fetch it: for an invite's copy, the device that joined with the invite.
    pub for_device: Option<DeviceId>,
}

/// A held bundle, as pruning sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemHead {
    /// Its number.
    pub number: u64,
    /// When it was received.
    pub received: Moment,
    /// The bytes it counts for.
    pub size: u64,
}

/// One numbered item, with the bytes it counts for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredItem {
    /// The item as collected.
    pub delivery: Delivery,
    /// Its stored size (a bundle as written out; membership changes count as their JSON).
    pub size: u64,
    /// A bundle's `Bundle::fingerprint`, kept so a resend can be told from a different bundle.
    pub fingerprint: Option<[u8; 32]>,
}

/// What is kept about a stored bundle to answer a resend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredBundle {
    /// Its number in the household's count.
    pub number: u64,
    /// When it was received.
    pub received: Moment,
    /// Its last entry number.
    pub last: u64,
    /// Its `Bundle::fingerprint`.
    pub fingerprint: [u8; 32],
}

/// One page of items after a number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    /// In number order.
    pub items: Vec<Delivery>,
    /// Whether more follow.
    pub more: bool,
}

impl Page {
    /// Takes items from `iter` (in number order) up to `max_items`, stopping once `max_bytes` is reached but
    /// always taking at least one. Both storages share this so they page the same way.
    pub fn take<I: Iterator<Item = StoreResult<StoredItem>>>(
        mut iter: I,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        let mut page = Page::default();
        let mut bytes = 0u64;
        for item in iter.by_ref() {
            let item = item?;
            if !page.items.is_empty()
                && (page.items.len() >= max_items || bytes.saturating_add(item.size) > max_bytes)
            {
                page.more = true;
                return Ok(page);
            }
            bytes = bytes.saturating_add(item.size);
            page.items.push(item.delivery);
        }
        Ok(page)
    }
}

/// The request nonces seen from one device within the window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NonceState {
    /// The latest mailbox time (ms) at which this device was heard. It only rises, so a step back of the
    /// mailbox's clock can't bring a forgotten nonce's request back inside the window.
    pub high: i64,
    /// The nonces kept, with the time each request was signed (ms), hex.
    pub seen: Vec<(i64, String)>,
}

/// The operations inside one transaction. Every method may fail; a failure anywhere means nothing the
/// transaction did is kept.
pub trait Tx {
    /// A household's record.
    fn household(&mut self, id: &HouseholdId) -> StoreResult<Option<HouseholdState>>;
    /// Writes a household's record, new or changed.
    fn put_household(&mut self, state: &HouseholdState) -> StoreResult<()>;
    /// How many households there are.
    fn household_count(&mut self) -> StoreResult<u64>;
    /// Appends a numbered item.
    fn append(&mut self, household: &HouseholdId, item: &StoredItem) -> StoreResult<()>;
    /// Items numbered after `after`, paged with [`Page::take`].
    fn items_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page>;
    /// The stored bundle from `device` whose first entry number is `first`.
    fn bundle_by_first(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        first: u64,
    ) -> StoreResult<Option<StoredBundle>>;
    /// Stores an invite under its ticket's hash.
    fn put_invite(&mut self, ticket: &TicketHash, invite: &StoredInvite) -> StoreResult<()>;
    /// The invite with this ticket's hash.
    fn invite(&mut self, ticket: &TicketHash) -> StoreResult<Option<StoredInvite>>;
    /// The ticket hashes of a household's waiting invites, in order.
    fn invites_of(&mut self, household: &HouseholdId) -> StoreResult<Vec<TicketHash>>;
    /// Deletes an invite.
    fn delete_invite(&mut self, ticket: &TicketHash) -> StoreResult<()>;
    /// Stores a household key sealed to a device.
    fn add_sealed_key(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        key: &SealedHouseholdKey,
    ) -> StoreResult<()>;
    /// The household keys sealed to a device, in the order stored.
    fn sealed_keys(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
    ) -> StoreResult<Vec<SealedHouseholdKey>>;
    /// Stores a sealed file, with what is kept about it.
    fn put_file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        file: &SealedFile,
        meta: &FileMeta,
    ) -> StoreResult<()>;
    /// A sealed file.
    fn file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<SealedFile>>;
    /// Stores how to wake a device.
    fn set_wake(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        address: &str,
    ) -> StoreResult<()>;
    /// Which household a recovery ticket's hash is for.
    fn recovery_owner(&mut self, ticket: &TicketHash) -> StoreResult<Option<HouseholdId>>;
    /// Points a recovery ticket's hash at a household, or at nothing.
    fn set_recovery_owner(
        &mut self,
        ticket: &TicketHash,
        household: Option<&HouseholdId>,
    ) -> StoreResult<()>;
    /// The nonces seen from a device.
    fn nonces(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<NonceState>;
    /// Writes the nonces seen from a device.
    fn put_nonces(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        state: &NonceState,
    ) -> StoreResult<()>;

    // ----- the queue (formats sections 14 to 18) -----

    /// A household's queue; `None` for a household from before the queue.
    fn queue(&mut self, household: &HouseholdId) -> StoreResult<Option<QueueState>>;
    /// Writes a household's queue.
    fn put_queue(&mut self, household: &HouseholdId, queue: &QueueState) -> StoreResult<()>;
    /// The bundles numbered after `after`, in order, at most `limit` of them. Membership changes are left out.
    fn bundle_heads(
        &mut self,
        household: &HouseholdId,
        after: u64,
        limit: usize,
    ) -> StoreResult<Vec<ItemHead>>;
    /// Drops a numbered item.
    fn drop_item(&mut self, household: &HouseholdId, number: u64) -> StoreResult<()>;
    /// The membership changes numbered after `after`, paged with [`Page::take`]. Bundles are left out.
    fn membership_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page>;
    /// What is kept about a file, if it's there.
    fn file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<FileMeta>>;
    /// Writes what is kept about a file that's there.
    fn put_file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        meta: &FileMeta,
    ) -> StoreResult<()>;
    /// The files whose addresses come after `after` (from the first if `None`), in order, at most `limit`.
    fn files_after(
        &mut self,
        household: &HouseholdId,
        after: Option<&FileAddress>,
        limit: usize,
    ) -> StoreResult<Vec<(FileAddress, FileMeta)>>;
    /// Drops a file: it is gone at once for every request, and its bytes are freed.
    fn drop_file(&mut self, household: &HouseholdId, address: &FileAddress) -> StoreResult<()>;
    /// The household's copies, by id.
    fn copies(&mut self, household: &HouseholdId) -> StoreResult<Vec<(String, StoredCopy)>>;
    /// Writes a copy's record, new or changed.
    fn put_copy(&mut self, household: &HouseholdId, id: &str, copy: &StoredCopy)
        -> StoreResult<()>;
    /// Deletes a copy's record and all its parts.
    fn delete_copy(&mut self, household: &HouseholdId, id: &str) -> StoreResult<()>;
    /// One part of a copy.
    fn copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
    ) -> StoreResult<Option<Vec<u8>>>;
    /// Stores one part of a copy.
    fn put_copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
        part: &[u8],
    ) -> StoreResult<()>;
    /// Every device's wake address in a household.
    fn wakes(&mut self, household: &HouseholdId) -> StoreResult<Vec<(DeviceId, String)>>;
    /// Forgets how to wake a device.
    fn clear_wake(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<()>;
    /// The households whose ids come after `after` (from the first if `None`), in order, at most `limit`: how
    /// a server tidies every household a few at a time.
    fn households_after(
        &mut self,
        after: Option<&HouseholdId>,
        limit: usize,
    ) -> StoreResult<Vec<HouseholdId>>;
}

/// A place to keep households. Each call to `transact` is one transaction: if `f` fails, or the storage
/// fails, nothing `f` did is kept.
pub trait Storage: Send {
    /// Runs `f` in one transaction and keeps its changes only if it succeeds.
    fn transact<T>(
        &mut self,
        f: &mut dyn FnMut(&mut dyn Tx) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use homefellow_protocol::mailbox::DeliveryItem;
    use homefellow_protocol::Member;

    fn item(number: u64, size: u64) -> StoreResult<StoredItem> {
        let keys = homefellow_protocol::DeviceSigningKey::generate();
        let member = Member {
            device: DeviceId::random(),
            signing_key: keys.verifying_key(),
            sealing_key: homefellow_protocol::SealingSecretKey::generate().public_key(),
            adult: true,
            joined_at: 1,
            removed_at: None,
        };
        let received = Moment::from_millis(0).unwrap();
        Ok(StoredItem {
            delivery: Delivery {
                number,
                received,
                item: DeliveryItem::Started { member },
            },
            size,
            fingerprint: None,
        })
    }

    fn numbers(p: &Page) -> Vec<u64> {
        p.items.iter().map(|d| d.number).collect()
    }

    #[test]
    fn a_page_stops_at_its_items_or_its_bytes_but_always_holds_one() {
        let items = || (1..=5).map(|n| item(n, 100));
        let p = Page::take(items(), 2, u64::MAX).unwrap();
        assert_eq!((numbers(&p), p.more), (vec![1, 2], true));
        let p = Page::take(items(), 10, 250).unwrap();
        assert_eq!((numbers(&p), p.more), (vec![1, 2], true));
        let p = Page::take(items(), 10, 300).unwrap();
        assert_eq!((numbers(&p), p.more), (vec![1, 2, 3], true));
        let p = Page::take(items(), 10, 10).unwrap();
        assert_eq!((numbers(&p), p.more), (vec![1], true));
        let p = Page::take(items(), 5, 500).unwrap();
        assert_eq!((numbers(&p), p.more), (vec![1, 2, 3, 4, 5], false));
        let p = Page::take(std::iter::empty(), 5, 500).unwrap();
        assert_eq!((numbers(&p), p.more), (vec![], false));
        // A storage failure part-way is an error, not a short page.
        let failing = (1..=3).map(|n| {
            if n == 2 {
                Err(StorageError("disk".into()))
            } else {
                item(n, 1)
            }
        });
        assert!(Page::take(failing, 10, 500).is_err());
    }
}
