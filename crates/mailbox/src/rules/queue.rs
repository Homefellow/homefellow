//! The queue (formats section 14): each device's position, what is dropped and when, reading who belongs on its
//! own, and whom to wake (section 18).
//!
//! What may be dropped is decided by the protocol crate's `QueueSettings::may_drop`, over the operator's
//! settings ([`Config::queue`](crate::Config::queue)). Dropping is done by [`tidy`], a bounded step at a time:
//! at most `tidy_batch` bundles and `tidy_batch` files each time, all in the transaction of the request (or
//! alarm, or server round) that runs it, so stopping at any point leaves the household as it was before that
//! step or after it, never between.

use homefellow_protocol::mailbox::{Acknowledge, Collected, Done, ReadMembership};
use homefellow_protocol::{DeviceId, HouseholdId, MailboxError, Member, MemberList, Moment};

use super::{bad, copies, load, Ctx};
use crate::storage::{FileMeta, QueueState, Tx};

/// The width of the buckets the moments devices' positions rise are kept in. Within one, the later moment is
/// kept, so an item may wait up to this much longer than its grace period, never less.
const MARK_BUCKET_MS: i64 = 60 * 60 * 1000;
/// The most marks kept; past it the oldest two are merged into the later, which again only keeps items longer.
const MAX_MARKS: usize = 256;

/// A household's queue: its record, or an empty one for a household from before the queue.
pub(super) fn load_queue(
    tx: &mut dyn Tx,
    household: &HouseholdId,
) -> Result<QueueState, MailboxError> {
    Ok(tx.queue(household)?.unwrap_or_default())
}

/// A device's position: what it last said, or where it started; for a device that belonged before the queue and
/// has never said, its own join's number.
fn position(q: &QueueState, m: &Member) -> u64 {
    q.positions.get(&m.device).copied().unwrap_or(m.joined_at)
}

/// The lowest position among the devices that belong: every bundle at or below it is stored by all of them.
fn lowest(q: &QueueState, list: &MemberList) -> u64 {
    list.current().map(|m| position(q, m)).min().unwrap_or(0)
}

/// Works out the lowest position again after positions or the member list changed, and notes when it rose.
/// When it falls (a device joining from an invite's copy older than every other device's position), what lies
/// above it is no longer stored by all, and the marks say so.
pub(super) fn note_positions(q: &mut QueueState, list: &MemberList, now: Moment) {
    let low = lowest(q, list);
    if low > q.stored_through {
        let bucket = |m: Moment| m.as_millis().div_euclid(MARK_BUCKET_MS);
        match q.marks.last_mut() {
            Some((through, at)) if bucket(*at) == bucket(now) => {
                *through = low;
                *at = now.max(*at);
            }
            _ => q.marks.push((low, now)),
        }
        if q.marks.len() > MAX_MARKS {
            q.marks.remove(0);
        }
    } else if low < q.stored_through {
        if let Some(i) = q.marks.iter().position(|(through, _)| *through > low) {
            let at = q.marks[i].1;
            q.marks.truncate(i);
            if q.marks.last().is_none_or(|(through, _)| *through < low) {
                q.marks.push((low, at));
            }
        }
    }
    q.stored_through = low;
}

/// Since when every device that belongs has stored bundle `number`, if they all have.
fn stored_since(q: &QueueState, number: u64) -> Option<Moment> {
    if q.stored_through < number {
        return None;
    }
    q.marks
        .iter()
        .find(|(through, _)| *through >= number)
        .map(|(_, at)| *at)
}

/// Notes the wake addresses of every device that belongs, but `except`, to ring once the request is kept,
/// and flags live watchers to poke.
pub(super) fn ring_others(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    list: &MemberList,
    except: Option<DeviceId>,
) -> Result<(), MailboxError> {
    ctx.note_poke(except);
    let addresses = tx
        .wakes(&list.household)?
        .into_iter()
        .filter(|(d, _)| Some(*d) != except && list.current_member(d).is_ok())
        .map(|(_, a)| a);
    ctx.ring(addresses);
    Ok(())
}

/// Whether the mailbox keeps `address` as a wake address: the wake relay's own check
/// (`homefellow_wake_client::check_wake_address`): `https://`, under `/w/`, at the origin of one of `relays`
/// (the operator's list), and never a loopback, private or local host even if listed. An empty list: no waking.
pub fn wake_relay_allowed(address: &str, relays: &[String]) -> bool {
    let relays: Vec<&str> = relays.iter().map(String::as_str).collect();
    homefellow_wake_client::check_wake_address(address, &relays).is_ok()
}

/// Applies an acknowledgement through `through` for `device`. Writes nothing when `device` has already
/// acknowledged at least once, its position does not advance, and no copy/want state changes.
pub(super) fn apply_acknowledge(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    household: &HouseholdId,
    device: DeviceId,
    through: u64,
) -> Result<(), MailboxError> {
    let mut state = load(tx, household)?;
    if through > state.last_number {
        return Err(bad("past the household's latest number"));
    }
    let mut q = load_queue(tx, household)?;
    let before = q.clone();
    // A first acknowledgment below where the device started (a device saying it reads the queue, at 0) leaves its
    // position where it started.
    let start = state.list.get(&device).map_or(0, |m| position(&q, m));
    let p = q.positions.entry(device).or_insert(start);
    *p = (*p).max(through);
    q.first_acks.entry(device).or_insert(ctx.now);
    let used = state.used_bytes;
    copies::acknowledged(tx, &mut state, &mut q, &device, through)?;
    note_positions(&mut q, &state.list, ctx.now);
    if q != before {
        tx.put_queue(household, &q)?;
    }
    if state.used_bytes != used {
        tx.put_household(&state)?;
    }
    Ok(())
}

/// Says how far a device has stored (formats section 14). A number lower than its position changes nothing;
/// one past the household's latest is refused. The copy left with the invite it joined with, and the answer to
/// a copy it asked for, have done their work and go.
pub fn acknowledge(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &Acknowledge,
) -> Result<Done, MailboxError> {
    apply_acknowledge(tx, ctx, &request.household, device, request.through)?;
    Ok(Done {})
}

/// The membership changes after a number, a page at a time. Never `too_far_behind`: they're never dropped.
pub fn read_membership(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    request: &ReadMembership,
) -> Result<Collected, MailboxError> {
    let page = tx.membership_after(
        &request.household,
        request.after,
        ctx.config.collect_max_items.max(1),
        ctx.config.collect_max_bytes,
    )?;
    Ok(Collected {
        items: page.items,
        more: page.more,
        has_wanted: None,
        holding_back: None,
    })
}

/// Notes that `device` holds a file (it fetched it or stored it), and when every device that belongs first
/// did.
pub(super) fn holds_file(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    list: &MemberList,
    address: &homefellow_protocol::keys::FileAddress,
    mut meta: FileMeta,
    device: DeviceId,
) -> Result<(), MailboxError> {
    let before = meta.clone();
    if !meta.holders.contains(&device) && list.current_member(&device).is_ok() {
        meta.holders.push(device);
        // Bounded: only devices that belong are added, and those that left are let go here.
        meta.holders.retain(|d| list.current_member(d).is_ok());
    }
    if meta.all_since.is_none() && list.current().all(|m| meta.holders.contains(&m.device)) {
        meta.all_since = Some(ctx.now);
    }
    if meta != before {
        tx.put_file_meta(&list.household, address, &meta)?;
    }
    Ok(())
}

/// What a step of tidying found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tidied {
    /// Whether it stopped at its batch with more to look at: run another step soon.
    pub more: bool,
    /// The earliest moment something left may be dropped or go, as far as this step could tell; `None` when the
    /// household holds nothing that ever goes.
    pub next: Option<Moment>,
    /// How many bundles, files and copies it dropped.
    pub dropped: u64,
}

/// One bounded step of tidying a household: copies and requests past their day go, then bundles in number order
/// while `may_drop` allows, then a batch of files from where the last step stopped. Skipped (and nothing
/// written) until the queue's next tidy is due, unless `force`. Bytes dropped are taken off what the household
/// counts against its limit in the same step.
pub fn tidy(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    household: &HouseholdId,
    force: bool,
) -> Result<Tidied, MailboxError> {
    let Some(mut state) = tx.household(household)? else {
        return Ok(Tidied::default());
    };
    let mut q = load_queue(tx, household)?;
    let now = ctx.now;
    if !force && q.tidy_at.is_some_and(|at| now < at) {
        return Ok(Tidied {
            more: false,
            next: q.tidy_at,
            dropped: 0,
        });
    }
    let used = state.used_bytes;
    let settings = ctx.queue;
    let batch = ctx.config.tidy_batch.max(1);
    let mut out = Tidied::default();
    let mut soonest = |m: Option<Moment>| {
        if let Some(m) = m {
            out.next = Some(out.next.map_or(m, |n| n.min(m)));
        }
    };

    // Expired invites go, with their packages and copies, on their own (not only when the next is left).
    for ticket in tx.invites_of(household)? {
        if let Some(i) = tx.invite(&ticket)? {
            if i.invite.authorisation.body.is_expired(now) {
                tx.delete_invite(&ticket)?;
                copies::drop_invite_copy(tx, &mut state, &ticket)?;
                if let Some(d) = i.used_by {
                    state.pending_welcome.remove(&d);
                }
                out.dropped += 1;
            } else {
                soonest(Some(i.invite.authorisation.body.expires));
            }
        }
    }
    let copies = copies::expire(tx, ctx, &mut state, &mut q)?;
    out.dropped += copies.dropped;
    soonest(copies.next);
    q.files_wanted.retain(|(_, expires)| now < *expires);
    soonest(q.files_wanted.iter().map(|(_, e)| *e).min());

    // Bundles go in number order: the limit, the grace period and the pin each allow a prefix, so the first that
    // may not go ends the step. Unacknowledged devices still prevent grace-period pruning (their position stays
    // at `joined_at`), but never pin bundles past `limit_ms`.
    note_positions(&mut q, &state.list, now);
    let pin = copies::pin(tx, household)?;
    let heads = tx.bundle_heads(household, q.held_after, batch)?;
    let mut dropped_bundles = 0usize;
    for head in &heads {
        let received = head.received;
        let by_all = stored_since(&q, head.number);
        let pinned = pin.is_some_and(|p| head.number > p);
        if !settings.may_drop(received, by_all, pinned, now) {
            // When it may go at the earliest: at its limit, or a grace period after everyone stored it.
            if let Some(limit) = settings.limit_ms {
                soonest(received.plus_millis(limit).ok());
                if let (Some(at), false) = (by_all, pinned) {
                    soonest(at.plus_millis(settings.grace_ms).ok());
                }
            }
            break;
        }
        tx.drop_item(household, head.number)?;
        state.used_bytes = state.used_bytes.saturating_sub(head.size);
        q.held_after = head.number;
        dropped_bundles += 1;
    }
    out.dropped += dropped_bundles as u64;
    if dropped_bundles == batch {
        out.more = true;
    }
    // Marks at or below what is held are no longer needed.
    let held_after = q.held_after;
    q.marks.retain(|(through, _)| *through > held_after);

    // Files: a batch from where the last step stopped, round and round.
    let files = tx.files_after(household, q.file_cursor.as_ref(), batch)?;
    for (address, mut meta) in files.iter().cloned() {
        q.file_cursor = Some(address);
        // A file's limit clock starts when it was received (a migrated file with no `received` counts from now).
        if meta.clock.is_none() {
            meta.clock = Some(meta.received.unwrap_or(now));
            tx.put_file_meta(household, &address, &meta)?;
        }
        let received = meta.clock.unwrap_or(now);
        if meta.all_since.is_none()
            && state
                .list
                .current()
                .all(|m| meta.holders.contains(&m.device))
        {
            meta.all_since = Some(now);
            tx.put_file_meta(household, &address, &meta)?;
        }
        if settings.may_drop(received, meta.all_since, false, now) {
            tx.drop_file(household, &address)?;
            state.used_bytes = state.used_bytes.saturating_sub(meta.size);
            out.dropped += 1;
        }
    }
    if files.len() < batch {
        q.file_cursor = None;
    } else {
        out.more = true;
    }
    if !files.is_empty() && settings.limit_ms.is_some() {
        // Files aren't kept in an order that says which goes next: look again after a while.
        soonest(now.plus_millis(ctx.config.tidy_every_ms.max(0)).ok());
    }

    q.tidy_at = if out.more {
        None
    } else {
        now.plus_millis(ctx.config.tidy_every_ms.max(0)).ok()
    };
    tx.put_queue(household, &q)?;
    if state.used_bytes != used {
        tx.put_household(&state)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{
        ItemHead, NonceState, Page, Storage, StoreResult, StoredBundle, StoredCopy, StoredInvite,
        StoredItem,
    };
    use crate::{rules, Config, MemoryStorage};
    use homefellow_protocol::keys::{
        DeviceSigningKey, FileAddress, SealedHouseholdKey, SealingSecretKey, TicketHash,
    };
    use homefellow_protocol::mailbox::{Acknowledge, SealedFile};
    use homefellow_protocol::membership::{DeviceKeys, Signed, Start};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct CountingTx<'a> {
        inner: &'a mut dyn Tx,
        queue_writes: Arc<AtomicUsize>,
    }

    impl Tx for CountingTx<'_> {
        fn household(&mut self, h: &HouseholdId) -> StoreResult<Option<crate::HouseholdState>> {
            self.inner.household(h)
        }
        fn put_household(&mut self, s: &crate::HouseholdState) -> StoreResult<()> {
            self.inner.put_household(s)
        }
        fn household_count(&mut self) -> StoreResult<u64> {
            self.inner.household_count()
        }
        fn append(&mut self, h: &HouseholdId, i: &StoredItem) -> StoreResult<()> {
            self.inner.append(h, i)
        }
        fn items_after(
            &mut self,
            h: &HouseholdId,
            after: u64,
            max_items: usize,
            max_bytes: u64,
        ) -> StoreResult<Page> {
            self.inner.items_after(h, after, max_items, max_bytes)
        }
        fn bundle_by_first(
            &mut self,
            h: &HouseholdId,
            d: &DeviceId,
            first: u64,
        ) -> StoreResult<Option<StoredBundle>> {
            self.inner.bundle_by_first(h, d, first)
        }
        fn put_invite(&mut self, t: &TicketHash, i: &StoredInvite) -> StoreResult<()> {
            self.inner.put_invite(t, i)
        }
        fn invite(&mut self, t: &TicketHash) -> StoreResult<Option<StoredInvite>> {
            self.inner.invite(t)
        }
        fn invites_of(&mut self, h: &HouseholdId) -> StoreResult<Vec<TicketHash>> {
            self.inner.invites_of(h)
        }
        fn delete_invite(&mut self, t: &TicketHash) -> StoreResult<()> {
            self.inner.delete_invite(t)
        }
        fn add_sealed_key(
            &mut self,
            h: &HouseholdId,
            d: &DeviceId,
            k: &SealedHouseholdKey,
        ) -> StoreResult<()> {
            self.inner.add_sealed_key(h, d, k)
        }
        fn sealed_keys(
            &mut self,
            h: &HouseholdId,
            d: &DeviceId,
        ) -> StoreResult<Vec<SealedHouseholdKey>> {
            self.inner.sealed_keys(h, d)
        }
        fn put_file(
            &mut self,
            h: &HouseholdId,
            a: &FileAddress,
            f: &SealedFile,
            m: &FileMeta,
        ) -> StoreResult<()> {
            self.inner.put_file(h, a, f, m)
        }
        fn file(&mut self, h: &HouseholdId, a: &FileAddress) -> StoreResult<Option<SealedFile>> {
            self.inner.file(h, a)
        }
        fn set_wake(&mut self, h: &HouseholdId, d: &DeviceId, a: &str) -> StoreResult<()> {
            self.inner.set_wake(h, d, a)
        }
        fn recovery_owner(&mut self, t: &TicketHash) -> StoreResult<Option<HouseholdId>> {
            self.inner.recovery_owner(t)
        }
        fn set_recovery_owner(
            &mut self,
            t: &TicketHash,
            h: Option<&HouseholdId>,
        ) -> StoreResult<()> {
            self.inner.set_recovery_owner(t, h)
        }
        fn nonces(&mut self, h: &HouseholdId, d: &DeviceId) -> StoreResult<NonceState> {
            self.inner.nonces(h, d)
        }
        fn put_nonces(&mut self, h: &HouseholdId, d: &DeviceId, s: &NonceState) -> StoreResult<()> {
            self.inner.put_nonces(h, d, s)
        }
        fn queue(&mut self, h: &HouseholdId) -> StoreResult<Option<QueueState>> {
            self.inner.queue(h)
        }
        fn put_queue(&mut self, h: &HouseholdId, q: &QueueState) -> StoreResult<()> {
            self.queue_writes.fetch_add(1, Ordering::SeqCst);
            self.inner.put_queue(h, q)
        }
        fn bundle_heads(
            &mut self,
            h: &HouseholdId,
            after: u64,
            limit: usize,
        ) -> StoreResult<Vec<ItemHead>> {
            self.inner.bundle_heads(h, after, limit)
        }
        fn drop_item(&mut self, h: &HouseholdId, number: u64) -> StoreResult<()> {
            self.inner.drop_item(h, number)
        }
        fn membership_after(
            &mut self,
            h: &HouseholdId,
            after: u64,
            max_items: usize,
            max_bytes: u64,
        ) -> StoreResult<Page> {
            self.inner.membership_after(h, after, max_items, max_bytes)
        }
        fn file_meta(&mut self, h: &HouseholdId, a: &FileAddress) -> StoreResult<Option<FileMeta>> {
            self.inner.file_meta(h, a)
        }
        fn put_file_meta(
            &mut self,
            h: &HouseholdId,
            a: &FileAddress,
            m: &FileMeta,
        ) -> StoreResult<()> {
            self.inner.put_file_meta(h, a, m)
        }
        fn files_after(
            &mut self,
            h: &HouseholdId,
            after: Option<&FileAddress>,
            limit: usize,
        ) -> StoreResult<Vec<(FileAddress, FileMeta)>> {
            self.inner.files_after(h, after, limit)
        }
        fn drop_file(&mut self, h: &HouseholdId, a: &FileAddress) -> StoreResult<()> {
            self.inner.drop_file(h, a)
        }
        fn copies(&mut self, h: &HouseholdId) -> StoreResult<Vec<(String, StoredCopy)>> {
            self.inner.copies(h)
        }
        fn put_copy(&mut self, h: &HouseholdId, id: &str, c: &StoredCopy) -> StoreResult<()> {
            self.inner.put_copy(h, id, c)
        }
        fn delete_copy(&mut self, h: &HouseholdId, id: &str) -> StoreResult<()> {
            self.inner.delete_copy(h, id)
        }
        fn copy_part(
            &mut self,
            h: &HouseholdId,
            id: &str,
            index: u32,
        ) -> StoreResult<Option<Vec<u8>>> {
            self.inner.copy_part(h, id, index)
        }
        fn put_copy_part(
            &mut self,
            h: &HouseholdId,
            id: &str,
            index: u32,
            bytes: &[u8],
        ) -> StoreResult<()> {
            self.inner.put_copy_part(h, id, index, bytes)
        }
        fn wakes(&mut self, h: &HouseholdId) -> StoreResult<Vec<(DeviceId, String)>> {
            self.inner.wakes(h)
        }
        fn clear_wake(&mut self, h: &HouseholdId, d: &DeviceId) -> StoreResult<()> {
            self.inner.clear_wake(h, d)
        }
        fn households_after(
            &mut self,
            after: Option<&HouseholdId>,
            limit: usize,
        ) -> StoreResult<Vec<HouseholdId>> {
            self.inner.households_after(after, limit)
        }
    }

    #[test]
    fn first_ack_writes_first_acks_and_noop_ack_writes_nothing() {
        let mut storage = MemoryStorage::new();
        let config = Config::default();
        let now = Moment::parse("2026-11-20T09:00:00.000Z").unwrap();
        let ctx = Ctx::new(now, &config);
        let household = HouseholdId::random();
        let device = DeviceId::random();
        let sign = DeviceSigningKey::generate();
        let seal = SealingSecretKey::generate();
        let start = Signed::sign_self(
            Start {
                household,
                keys: DeviceKeys {
                    device,
                    signing_key: sign.verifying_key(),
                    sealing_key: seal.public_key(),
                },
            },
            &sign,
        )
        .unwrap();
        storage
            .transact(&mut |tx| rules::start(tx, &ctx, &start))
            .unwrap();

        let writes = Arc::new(AtomicUsize::new(0));
        // First ack even at through = 0 MUST write first_acks so the device stops holding back the queue.
        storage
            .transact(&mut |tx| {
                let mut ctx_tx = CountingTx {
                    inner: tx,
                    queue_writes: writes.clone(),
                };
                acknowledge(
                    &mut ctx_tx,
                    &ctx,
                    device,
                    &Acknowledge {
                        household,
                        through: 0,
                    },
                )
            })
            .unwrap();
        assert_eq!(writes.load(Ordering::SeqCst), 1);

        // Repeating ack at through <= position (0 or 1 where position is already 1) writes nothing.
        writes.store(0, Ordering::SeqCst);
        storage
            .transact(&mut |tx| {
                let mut ctx_tx = CountingTx {
                    inner: tx,
                    queue_writes: writes.clone(),
                };
                acknowledge(
                    &mut ctx_tx,
                    &ctx,
                    device,
                    &Acknowledge {
                        household,
                        through: 1,
                    },
                )
            })
            .unwrap();
        assert_eq!(
            writes.load(Ordering::SeqCst),
            0,
            "no-op ack must not write queue"
        );
    }
}
