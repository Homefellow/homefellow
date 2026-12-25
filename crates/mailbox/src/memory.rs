//! Storage in memory, for tests. A transaction works on a copy and replaces the original only on success.

use std::collections::{BTreeMap, HashMap};

use homefellow_protocol::keys::{FileAddress, SealedHouseholdKey, TicketHash};
use homefellow_protocol::mailbox::SealedFile;
use homefellow_protocol::{DeviceId, HouseholdId, MailboxError};

use crate::storage::{
    FileMeta, HouseholdState, ItemHead, NonceState, Page, QueueState, Storage, StoreResult,
    StoredBundle, StoredCopy, StoredInvite, StoredItem, Tx,
};

#[derive(Debug, Clone, Default)]
struct State {
    households: HashMap<HouseholdId, HouseholdState>,
    items: HashMap<HouseholdId, BTreeMap<u64, StoredItem>>,
    invites: BTreeMap<TicketHash, StoredInvite>,
    sealed_keys: HashMap<(HouseholdId, DeviceId), Vec<SealedHouseholdKey>>,
    files: BTreeMap<(HouseholdId, FileAddress), (SealedFile, FileMeta)>,
    queues: HashMap<HouseholdId, QueueState>,
    copies: BTreeMap<(HouseholdId, String), StoredCopy>,
    copy_parts: BTreeMap<(HouseholdId, String, u32), Vec<u8>>,
    wake: HashMap<(HouseholdId, DeviceId), String>,
    recovery: HashMap<TicketHash, HouseholdId>,
    nonces: HashMap<(HouseholdId, DeviceId), NonceState>,
}

/// Households kept in memory.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    state: State,
}

impl MemoryStorage {
    /// An empty storage.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Storage for MemoryStorage {
    fn transact<T>(
        &mut self,
        f: &mut dyn FnMut(&mut dyn Tx) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        let mut copy = self.state.clone();
        let out = f(&mut copy)?;
        self.state = copy;
        Ok(out)
    }
}

impl Tx for State {
    fn household(&mut self, id: &HouseholdId) -> StoreResult<Option<HouseholdState>> {
        Ok(self.households.get(id).cloned())
    }
    fn put_household(&mut self, state: &HouseholdState) -> StoreResult<()> {
        self.households.insert(state.list.household, state.clone());
        Ok(())
    }
    fn household_count(&mut self) -> StoreResult<u64> {
        Ok(self.households.len() as u64)
    }
    fn append(&mut self, household: &HouseholdId, item: &StoredItem) -> StoreResult<()> {
        self.items
            .entry(*household)
            .or_default()
            .insert(item.delivery.number, item.clone());
        Ok(())
    }
    fn items_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        let (Some(items), Some(start)) = (self.items.get(household), after.checked_add(1)) else {
            return Ok(Page::default());
        };
        Page::take(
            items.range(start..).map(|(_, i)| Ok(i.clone())),
            max_items,
            max_bytes,
        )
    }
    fn bundle_by_first(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        first: u64,
    ) -> StoreResult<Option<StoredBundle>> {
        use homefellow_protocol::mailbox::DeliveryItem;
        let Some(items) = self.items.get(household) else {
            return Ok(None);
        };
        Ok(items
            .values()
            .find_map(|i| match (&i.delivery.item, i.fingerprint) {
                (DeliveryItem::Bundle { bundle }, Some(fingerprint))
                    if bundle.device == *device && bundle.first == first =>
                {
                    Some(StoredBundle {
                        number: i.delivery.number,
                        received: i.delivery.received,
                        last: bundle.last,
                        fingerprint,
                    })
                }
                _ => None,
            }))
    }
    fn put_invite(&mut self, ticket: &TicketHash, invite: &StoredInvite) -> StoreResult<()> {
        self.invites.insert(*ticket, invite.clone());
        Ok(())
    }
    fn invite(&mut self, ticket: &TicketHash) -> StoreResult<Option<StoredInvite>> {
        Ok(self.invites.get(ticket).cloned())
    }
    fn invites_of(&mut self, household: &HouseholdId) -> StoreResult<Vec<TicketHash>> {
        Ok(self
            .invites
            .iter()
            .filter(|(_, i)| i.household == *household)
            .map(|(t, _)| *t)
            .collect())
    }
    fn delete_invite(&mut self, ticket: &TicketHash) -> StoreResult<()> {
        self.invites.remove(ticket);
        Ok(())
    }
    fn add_sealed_key(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        key: &SealedHouseholdKey,
    ) -> StoreResult<()> {
        self.sealed_keys
            .entry((*household, *device))
            .or_default()
            .push(key.clone());
        Ok(())
    }
    fn sealed_keys(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
    ) -> StoreResult<Vec<SealedHouseholdKey>> {
        Ok(self
            .sealed_keys
            .get(&(*household, *device))
            .cloned()
            .unwrap_or_default())
    }
    fn put_file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        file: &SealedFile,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        self.files
            .insert((*household, *address), (file.clone(), meta.clone()));
        Ok(())
    }
    fn file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<SealedFile>> {
        Ok(self
            .files
            .get(&(*household, *address))
            .map(|(f, _)| f.clone()))
    }
    fn set_wake(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        address: &str,
    ) -> StoreResult<()> {
        self.wake.insert((*household, *device), address.to_owned());
        Ok(())
    }
    fn recovery_owner(&mut self, ticket: &TicketHash) -> StoreResult<Option<HouseholdId>> {
        Ok(self.recovery.get(ticket).copied())
    }
    fn set_recovery_owner(
        &mut self,
        ticket: &TicketHash,
        household: Option<&HouseholdId>,
    ) -> StoreResult<()> {
        match household {
            Some(h) => self.recovery.insert(*ticket, *h),
            None => self.recovery.remove(ticket),
        };
        Ok(())
    }
    fn nonces(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<NonceState> {
        Ok(self
            .nonces
            .get(&(*household, *device))
            .cloned()
            .unwrap_or_default())
    }
    fn put_nonces(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        state: &NonceState,
    ) -> StoreResult<()> {
        self.nonces.insert((*household, *device), state.clone());
        Ok(())
    }

    fn queue(&mut self, household: &HouseholdId) -> StoreResult<Option<QueueState>> {
        Ok(self.queues.get(household).cloned())
    }
    fn put_queue(&mut self, household: &HouseholdId, queue: &QueueState) -> StoreResult<()> {
        self.queues.insert(*household, queue.clone());
        Ok(())
    }
    fn bundle_heads(
        &mut self,
        household: &HouseholdId,
        after: u64,
        limit: usize,
    ) -> StoreResult<Vec<ItemHead>> {
        use homefellow_protocol::mailbox::DeliveryItem;
        let (Some(items), Some(start)) = (self.items.get(household), after.checked_add(1)) else {
            return Ok(Vec::new());
        };
        Ok(items
            .range(start..)
            .filter(|(_, i)| matches!(i.delivery.item, DeliveryItem::Bundle { .. }))
            .take(limit)
            .map(|(n, i)| ItemHead {
                number: *n,
                received: i.delivery.received,
                size: i.size,
            })
            .collect())
    }
    fn drop_item(&mut self, household: &HouseholdId, number: u64) -> StoreResult<()> {
        if let Some(items) = self.items.get_mut(household) {
            items.remove(&number);
        }
        Ok(())
    }
    fn membership_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        use homefellow_protocol::mailbox::DeliveryItem;
        let (Some(items), Some(start)) = (self.items.get(household), after.checked_add(1)) else {
            return Ok(Page::default());
        };
        let membership = items
            .range(start..)
            .filter(|(_, i)| !matches!(i.delivery.item, DeliveryItem::Bundle { .. }));
        Page::take(membership.map(|(_, i)| Ok(i.clone())), max_items, max_bytes)
    }
    fn file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<FileMeta>> {
        Ok(self
            .files
            .get(&(*household, *address))
            .map(|(_, m)| m.clone()))
    }
    fn put_file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        if let Some((_, m)) = self.files.get_mut(&(*household, *address)) {
            *m = meta.clone();
        }
        Ok(())
    }
    fn files_after(
        &mut self,
        household: &HouseholdId,
        after: Option<&FileAddress>,
        limit: usize,
    ) -> StoreResult<Vec<(FileAddress, FileMeta)>> {
        Ok(self
            .files
            .iter()
            .filter(|((h, a), _)| h == household && after.is_none_or(|after| a > after))
            .take(limit)
            .map(|((_, a), (_, m))| (*a, m.clone()))
            .collect())
    }
    fn drop_file(&mut self, household: &HouseholdId, address: &FileAddress) -> StoreResult<()> {
        self.files.remove(&(*household, *address));
        Ok(())
    }
    fn copies(&mut self, household: &HouseholdId) -> StoreResult<Vec<(String, StoredCopy)>> {
        Ok(self
            .copies
            .iter()
            .filter(|((h, _), _)| h == household)
            .map(|((_, id), c)| (id.clone(), c.clone()))
            .collect())
    }
    fn put_copy(
        &mut self,
        household: &HouseholdId,
        id: &str,
        copy: &StoredCopy,
    ) -> StoreResult<()> {
        self.copies
            .insert((*household, id.to_owned()), copy.clone());
        Ok(())
    }
    fn delete_copy(&mut self, household: &HouseholdId, id: &str) -> StoreResult<()> {
        self.copies.remove(&(*household, id.to_owned()));
        self.copy_parts
            .retain(|(h, i, _), _| !(h == household && i == id));
        Ok(())
    }
    fn copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
    ) -> StoreResult<Option<Vec<u8>>> {
        Ok(self
            .copy_parts
            .get(&(*household, id.to_owned(), index))
            .cloned())
    }
    fn put_copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
        part: &[u8],
    ) -> StoreResult<()> {
        self.copy_parts
            .insert((*household, id.to_owned(), index), part.to_vec());
        Ok(())
    }
    fn wakes(&mut self, household: &HouseholdId) -> StoreResult<Vec<(DeviceId, String)>> {
        let mut out: Vec<(DeviceId, String)> = self
            .wake
            .iter()
            .filter(|((h, _), _)| h == household)
            .map(|((_, d), a)| (*d, a.clone()))
            .collect();
        out.sort();
        Ok(out)
    }
    fn clear_wake(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<()> {
        self.wake.remove(&(*household, *device));
        Ok(())
    }
    fn households_after(
        &mut self,
        after: Option<&HouseholdId>,
        limit: usize,
    ) -> StoreResult<Vec<HouseholdId>> {
        let mut ids: Vec<HouseholdId> = self
            .households
            .keys()
            .filter(|h| after.is_none_or(|a| *h > a))
            .copied()
            .collect();
        ids.sort();
        ids.truncate(limit);
        Ok(ids)
    }
}
