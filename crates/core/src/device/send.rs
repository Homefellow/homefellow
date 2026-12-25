//! Sending: unsent entries sealed into bundles in number order. A bundle's exact bytes are kept until the
//! mailbox confirms them, and those same bytes are sent again after a lost answer: sealing again would make a
//! different bundle, which the mailbox refuses. Each refusal is handled by name.

use homefellow_protocol::bundle::BundleSize;
use homefellow_protocol::mailbox::SendBundle;
use homefellow_protocol::{Bundle, Entry, EntryId, MailboxError};
use serde::{Deserialize, Serialize};

use super::{setting, Device, Event, Stop, SyncError, SyncReport, SyncResult};

/// How many times one `sync` seals again after a refusal that asks for it (a new key, numbers to move on).
const MAX_SEND_ROUNDS: usize = 8;
/// The most entries sealed again in one go after the mailbox says its numbers stop short.
const MAX_RESEND: usize = 100_000;

/// A bundle sent or about to be, with the entries inside, kept until the mailbox confirms it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Pending {
    bundle: Bundle,
    ids: Vec<String>,
}

impl Device {
    /// Whether a bundle is waiting to be sent again.
    pub(super) fn has_pending(&self) -> SyncResult<bool> {
        Ok(!self.pending()?.is_empty())
    }

    fn pending(&self) -> SyncResult<Vec<Pending>> {
        match self.local(setting::PENDING)? {
            None => Ok(Vec::new()),
            Some(s) => Ok(serde_json::from_str(&s).map_err(homefellow_protocol::Error::from)?),
        }
    }

    fn set_pending(&mut self, pending: &[Pending]) -> SyncResult<()> {
        if pending.is_empty() {
            return Ok(self.store.local_remove(setting::PENDING)?);
        }
        let json = serde_json::to_string(pending).map_err(homefellow_protocol::Error::from)?;
        self.set_local(setting::PENDING, &json)
    }

    /// The mailbox has this bundle (it came back in a collect): it needn't be sent again.
    pub(super) fn forget_pending(&mut self, bundle: &Bundle) -> SyncResult<()> {
        let pending = self.pending()?;
        let before = pending.len();
        let kept: Vec<Pending> = pending
            .into_iter()
            .filter(|p| !p.bundle.is_same_bundle(bundle).unwrap_or(false))
            .collect();
        if kept.len() != before {
            self.set_pending(&kept)?;
        }
        Ok(())
    }

    /// Forgets pending bundles sealed with a key older than `key_number`; their entries are still unsent, so the
    /// next send seals them again with the new key. Anything of this device's stored before the key changed has
    /// already come back in a collect and been forgotten, so nothing is lost.
    pub(super) fn drop_pending_older_than(&mut self, key_number: u32) -> SyncResult<()> {
        let pending = self.pending()?;
        let before = pending.len();
        let kept: Vec<Pending> = pending
            .into_iter()
            .filter(|p| p.bundle.key_number >= key_number)
            .collect();
        if kept.len() != before {
            self.set_pending(&kept)?;
        }
        Ok(())
    }

    /// Seals `entries` with the household's current key, kept as pending before anything is sent.
    fn seal(&mut self, entries: &[Entry]) -> SyncResult<Vec<Pending>> {
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let household = self.household_id()?;
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let ring = self.ring()?;
        let key = ring
            .get(list.key_number)
            .map_err(|_| SyncError::MissingKey(list.key_number))?;
        let id = self.identity()?;
        let bundles = Bundle::seal_all(household, entries, key, id.device, &id.signing)?;
        let mut pending = Vec::new();
        let mut i = 0;
        for b in bundles {
            let n = usize::try_from(b.last.saturating_sub(b.first))
                .unwrap_or(usize::MAX)
                .saturating_add(1);
            let ids = entries
                .iter()
                .skip(i)
                .take(n)
                .map(|e| e.id.to_text())
                .collect();
            i = i.saturating_add(n);
            pending.push(Pending { bundle: b, ids });
        }
        self.set_pending(&pending)?;
        Ok(pending)
    }

    /// Sends what's pending, then what's unsent. Returns how many entries the mailbox confirmed.
    pub(super) fn send_into(&mut self, report: &mut SyncReport) -> SyncResult<u64> {
        if self.removed()? {
            report.stopped = Some(Stop::Removed);
            return Ok(0);
        }
        // A recovering device seals nothing until it has checked its keys against signed changes.
        if self.local(setting::RECOVERING)?.is_some() {
            return Ok(0);
        }
        let mut confirmed = 0;
        let mut reseals = 0;
        loop {
            let mut pending = self.pending()?;
            if pending.is_empty() {
                // Persist exact bytes only for the next request. Older pending
                // lists are drained intact before preparing anything new.
                let mut size = BundleSize::default();
                let unsent = self.store.unsent_until(|e| Ok(size.starts_next(e)?))?;
                pending = self.seal(&unsent)?;
            }
            if pending.is_empty() {
                return Ok(confirmed);
            }
            let first = pending.remove(0);
            let ids: Vec<EntryId> = first
                .ids
                .iter()
                .map(|s| EntryId::parse(s))
                .collect::<Result<_, _>>()?;
            let refusal = match self.call(
                &SendBundle {
                    bundle: first.bundle.clone(),
                },
                |m, r| m.send_bundle(r),
            ) {
                Ok(receipt) => {
                    // Each confirmation takes at least one entry off the queue, so this ends.
                    self.store.stamped(&ids, receipt.received, receipt.number)?;
                    self.store.mark_sent(&ids)?;
                    self.set_pending(&pending)?;
                    confirmed = confirmed.saturating_add(ids.len() as u64);
                    report.sent.extend(ids);
                    continue;
                }
                Err(e) => e,
            };
            reseals += 1;
            if reseals > MAX_SEND_ROUNDS {
                return Err(SyncError::TooManyRounds);
            }
            match refusal {
                SyncError::Mailbox(MailboxError::StaleKey { current }) => {
                    // Not stored. Collect the removal that changed the key (taking the new key from it), then
                    // seal what's unsent again with that key.
                    self.set_pending(&[])?;
                    self.collect_into(report, false)?;
                    if report.stopped.is_some() {
                        return Ok(confirmed);
                    }
                    let held = self.members()?.map(|l| l.key_number).unwrap_or(0);
                    if held < current || self.ring()?.get(held).is_err() {
                        return Err(SyncError::MissingKey(current));
                    }
                }
                SyncError::Mailbox(MailboxError::NumbersDontCarryOn { last_stored }) => {
                    // The mailbox's numbers for this device stop at `last_stored`: what's at or below it is
                    // there (it comes back when collected, with its stamp); send only what follows.
                    self.set_pending(&[])?;
                    let stored: Vec<EntryId> = self
                        .store
                        .unsent()?
                        .into_iter()
                        .filter(|e| e.number <= last_stored)
                        .map(|e| e.id)
                        .collect();
                    self.store.mark_sent(&stored)?;
                    let rest = self.store.own_entries_after(last_stored, MAX_RESEND)?;
                    self.seal(&rest)?;
                }
                SyncError::Mailbox(MailboxError::DifferentBundle) => {
                    // Another bundle is stored under these numbers: this device's history forked. Resending
                    // can't fix that, so stop and say so; collecting settles which entries count, and the next
                    // sync seals whatever is still unsent.
                    self.set_pending(&[])?;
                    report.events.push(Event::DifferentBundle {
                        first: first.bundle.first,
                        last: first.bundle.last,
                    });
                    return Ok(confirmed);
                }
                e => {
                    // Not stored or not answered: the same bytes stay pending for next time.
                    self.soft(e, report)?;
                    return Ok(confirmed);
                }
            }
        }
    }
}
