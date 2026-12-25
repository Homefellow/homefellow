//! The last step of recovering from the words alone: collect the household's changes, have the protocol crate
//! work out the member list and household keys from the change the words anchor (`recover_from_changes`), and
//! only then treat them as the household's. The pages collected are kept as they come, so this can be cut off
//! and resumed.

use homefellow_protocol::mailbox::{CollectAfter, Delivery, ReadMembership};
use homefellow_protocol::membership::recover_from_changes;
use homefellow_protocol::MailboxError;

use super::{setting, Device, Event, Stop, SyncError, SyncReport, SyncResult};
use crate::keys::{self, KeyItem};

/// How many pages one recovery check asks for at most.
const MAX_PAGES: usize = 100_000;

impl Device {
    /// Whether this device may go on: true once any recovery it is in the middle of has checked out (or there
    /// is none). False with a reason in the report: offline, or refused (a `RecoveryRefused` event).
    pub(super) fn recovery_checked(&mut self, report: &mut SyncReport) -> SyncResult<bool> {
        if self.local(setting::RECOVERING)?.is_none() {
            // A recovery finished up to clearing its flag but stopped before forgetting the words: forget them.
            if self.keys.get(KeyItem::RecoveryCodeInUse)?.is_some() {
                self.keys.delete(KeyItem::RecoveryCodeInUse)?;
            }
            return Ok(true);
        }
        let code = self
            .recovery_code_in_use()?
            .ok_or(SyncError::BadRecoveryCode)?;
        let household = self.household_id()?;
        let mut pages: u64 = self
            .local(setting::RECOVERY_PAGES)?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut items: Vec<Delivery> = Vec::new();
        for i in 0..pages {
            let json = self
                .local(&format!("{}{i}", setting::RECOVERY_PAGE))?
                .unwrap_or_default();
            let page: Vec<Delivery> =
                serde_json::from_str(&json).map_err(homefellow_protocol::Error::from)?;
            items.extend(page);
        }
        for _ in 0..MAX_PAGES {
            let after = items.last().map(|d| d.number).unwrap_or(0);
            // Only who belongs is needed, and it is all the mailbox keeps for good (formats section 14). An older
            // mailbox that doesn't know the request keeps everything: collect from it as before.
            let read = match self.call(&ReadMembership { household, after }, |m, r| {
                m.read_membership(r)
            }) {
                Err(SyncError::Mailbox(MailboxError::UnknownRequest { .. })) => self.call(
                    &CollectAfter {
                        household,
                        after,
                        ack_through: None,
                    },
                    |m, r| m.collect(r),
                ),
                other => other,
            };
            let page = match read {
                Ok(p) => p,
                Err(e) => {
                    self.soft(e, report)?;
                    return Ok(false);
                }
            };
            if page.items.is_empty() {
                break;
            }
            let json =
                serde_json::to_string(&page.items).map_err(homefellow_protocol::Error::from)?;
            self.set_local(&format!("{}{pages}", setting::RECOVERY_PAGE), &json)?;
            pages = pages.saturating_add(1);
            self.set_local(setting::RECOVERY_PAGES, &pages.to_string())?;
            let more = page.more;
            items.extend(page.items);
            if !more {
                break;
            }
        }
        let checked = recover_from_changes(&code, household, &items);
        // The number of the change that set these words, kept with the key.
        let set_by = items.iter().rev().find_map(|d| match &d.item {
            homefellow_protocol::mailbox::DeliveryItem::RecoverySet { set, .. }
                if set.body.recovery_key == code.public() =>
            {
                Some((d.number, d.received, set.signer))
            }
            _ => None,
        });
        self.forget_recovery_pages(pages)?;
        match checked {
            Ok(r) => {
                // In this order, so a stop between any two steps leaves a state the next launch finishes from:
                // until the flag is cleared, the whole check runs again and writes the same keys and list; after
                // it, a leftover copy of the words is forgotten (above). The words go last.
                keys::write_ring(&mut *self.keys, &r.keys)?;
                self.set_members(&r.list)?;
                // A recovered device is an adult's: it keeps the recovery key, for this household.
                let (set_at, at, by) = set_by.unwrap_or((0, self.now(), self.device_id()?));
                self.keep_recovery_key(household, set_at, &code, at, by)?;
                self.set_collected_to(0)?;
                self.store.local_remove(setting::RECOVERING)?;
                self.keys.delete(KeyItem::RecoveryCodeInUse)?;
                Ok(true)
            }
            Err(error) => {
                let upgrade = matches!(
                    error,
                    homefellow_protocol::membership::RecoveryError::ChangeRefused {
                        why: homefellow_protocol::MembershipError::UnsupportedItem,
                        ..
                    }
                );
                // Asking again starts the check from the beginning: perhaps the mailbox will behave (or the app
                // has been updated when `UnsupportedItem` halted it).
                report.events.push(Event::RecoveryRefused { error });
                report.stopped = Some(if upgrade {
                    Stop::UpgradeRequired
                } else {
                    Stop::RecoveryRefused
                });
                Ok(false)
            }
        }
    }

    fn forget_recovery_pages(&mut self, pages: u64) -> SyncResult<()> {
        for i in 0..pages {
            self.store
                .local_remove(&format!("{}{i}", setting::RECOVERY_PAGE))?;
        }
        Ok(self.store.local_remove(setting::RECOVERY_PAGES)?)
    }
}

/// What abandoning a refused recovery leaves behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abandoned {
    /// The household the recovery was for.
    pub household: homefellow_protocol::HouseholdId,
    /// The device the mailbox admitted for the recovery. It is still on the household's list, as an adult's
    /// device; the family removes it like any device they don't recognise.
    pub still_listed: homefellow_protocol::DeviceId,
}

impl Device {
    /// Gives up a recovery that was refused (or is stuck): forgets what was collected for it, the device's own
    /// keys and identity, and the recovery words, and takes a new device id, so the device is as new. It can then
    /// recover with other words, or join with an invite. Refused for a device that isn't recovering
    /// (`NotRecovering`).
    pub fn abandon_recovery(&mut self) -> SyncResult<Abandoned> {
        if self.local(setting::RECOVERING)?.is_none() {
            return Err(SyncError::NotRecovering);
        }
        let household = self.household_id()?;
        let still_listed = self.device_id()?;
        // One transaction empties the store and takes the new id; then secure storage is emptied. A stop between
        // the two leaves a store with no household and keys for an id it no longer has, which `open` forgets.
        self.store.start_over_as_new_device()?;
        keys::forget_all(&mut *self.keys)?;
        self.identity = None;
        Ok(Abandoned {
            household,
            still_listed,
        })
    }
}
