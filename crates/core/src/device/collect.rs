//! Collecting: everything after the last number held, taken strictly in the mailbox's order. Membership changes
//! are checked against the list as it stood; bundles against the list at their number, then opened and handed
//! to the record. Each item is taken whole and then `collected_to` moves past it, and taking an item twice
//! changes nothing, so a crash between any two steps loses nothing and applies nothing twice.

use homefellow_protocol::mailbox::{CollectAfter, Delivery, DeliveryItem, HoldingBack};
use homefellow_protocol::{Bundle, DeviceId, EntryId, MembershipError, Moment};

use homefellow_protocol::MailboxError;

use super::{setting, BundleProblem, Device, Event, Stop, SyncError, SyncReport, SyncResult};
use crate::{CoreError, Incoming, Outcome};

/// How many pages one collect asks for at most. Each page moves on, so this only stops a mailbox that never
/// runs out.
const MAX_PAGES: usize = 100_000;

/// What one `collect_into` pass took and learned from the mailbox's inline metadata.
#[derive(Debug, Default)]
pub(super) struct CollectOutcome {
    pub taken: u64,
    /// `true` once any `Collected` page returned `has_wanted: Some(_)`, proving the mailbox understands
    /// `CollectAfter.ack_through`.
    pub server_supports_inline: bool,
    pub has_wanted: Option<bool>,
    pub holding_back: Option<Vec<HoldingBack>>,
}

impl Device {
    /// Collects and takes everything after `collected_to`. Returns how many numbered items it took along with
    /// inline wanted/holding-back metadata when the mailbox provides it. A reason to stop (offline, a gap,
    /// removed) is put in the report rather than returned as an error.
    pub(super) fn collect_into(
        &mut self,
        report: &mut SyncReport,
        allow_ack: bool,
    ) -> SyncResult<CollectOutcome> {
        let household = self.household_id()?;
        let mut outcome = CollectOutcome::default();
        let mut can_ack = allow_ack;
        // Before its first collect, it says how far, so the mailbox knows it reads the queue (formats section 14).
        self.acknowledge_first(report)?;
        if report.stopped.is_some() {
            return Ok(outcome);
        }
        'pages: for _ in 0..MAX_PAGES {
            let after = self.collected_to()?;
            let ack_through = if can_ack { self.pending_ack()? } else { None };
            let page = match self.call(
                &CollectAfter {
                    household,
                    after,
                    ack_through,
                },
                |m, r| m.collect(r),
            ) {
                Ok(p) => {
                    if let Some(through) = ack_through {
                        self.record_acked(through)?;
                    }
                    if p.has_wanted.is_some() {
                        outcome.server_supports_inline = true;
                        can_ack = true;
                        outcome.has_wanted = p.has_wanted;
                        outcome.holding_back = p.holding_back.clone();
                    }
                    // The mailbox holds what comes next after all: "too far behind" is over.
                    self.not_too_far()?;
                    p
                }
                // The mailbox no longer holds everything after this device's position: it needs a copy first
                // (formats section 14). Once one is loaded, collecting carries on from the copy's position.
                // A copy, or carrying on with a gap: it always has a way out (formats section 14).
                Err(SyncError::Mailbox(MailboxError::TooFarBehind { held_after, last })) => {
                    if self.too_far_behind(held_after, last, report)? {
                        continue 'pages;
                    }
                    report.stopped.get_or_insert(Stop::WaitingForCopy);
                    return Ok(outcome);
                }
                Err(e) => {
                    self.soft(e, report)?;
                    return Ok(outcome);
                }
            };
            let mut expected = after.saturating_add(1);
            let empty = page.items.is_empty();
            for d in &page.items {
                if d.number != expected {
                    report.events.push(Event::Gap {
                        expected,
                        got: d.number,
                    });
                    report.stopped = Some(Stop::Gap);
                    return Ok(outcome);
                }
                // Fail closed on any item type or bundle format newer than this build understands, before
                // touching `collected_to` or acknowledging past it.
                if d.item.is_unsupported()
                    || matches!(
                        &d.item,
                        DeliveryItem::Bundle { bundle }
                            if bundle.version > homefellow_protocol::bundle::BUNDLE_FORMAT
                    )
                {
                    report.stopped = Some(Stop::UpgradeRequired);
                    return Ok(outcome);
                }
                if self
                    .local(super::copies::copy_setting::GAP_BEFORE)?
                    .as_deref()
                    == Some("pending")
                {
                    // The first item after a gap: what may be missing is from before it.
                    self.set_local(
                        super::copies::copy_setting::GAP_BEFORE,
                        &d.received.to_text(),
                    )?;
                }
                self.take(d, report, false)?;
                if matches!(
                    report.events.last(),
                    Some(Event::BundleRejected { number, .. }) if *number == d.number
                ) {
                    // Something stood in the place of what belonged at this number: look again later, in case
                    // the mailbox then hands over what's really there.
                    self.want_rescan(&format!("rejected {}", d.number))?;
                    // Never acknowledged at or past while it stands (formats section 14).
                    self.note_refused_bundle(d.number, true)?;
                } else if matches!(
                    report.events.last(),
                    Some(Event::MembershipRejected { number, .. }) if *number == d.number
                ) {
                    // Fail closed (`B3`): never skip past a rejected membership item or advance `collected_to`
                    // / `ack_through`, because skipping a membership change permanently desyncs the member list.
                    self.note_refused_bundle(d.number, true)?;
                    report.stopped = Some(Stop::UnreadableResponse);
                    return Ok(outcome);
                } else {
                    self.note_refused_bundle(d.number, false)?;
                }
                self.set_collected_to(d.number)?;
                outcome.taken += 1;
                expected = expected.saturating_add(1);
                if self.removed()? {
                    report.stopped = Some(Stop::Removed);
                    return Ok(outcome);
                }
            }
            if empty || !page.more {
                if empty {
                    self.check_short_collect(report)?;
                }
                break 'pages;
            }
        }
        // Caught up with the mailbox.
        self.look_again(report)?;
        Ok(outcome)
    }

    /// One numbered item. On a second look (`again`) only bundles are taken, and faults aren't reported twice.
    fn take(&mut self, d: &Delivery, report: &mut SyncReport, again: bool) -> SyncResult<()> {
        match &d.item {
            DeliveryItem::Bundle { bundle } => {
                self.take_bundle(d.number, d.received, bundle, report, again)
            }
            _ if again => Ok(()),
            _ => self.take_membership(d, report),
        }
    }

    pub(super) fn take_membership(
        &mut self,
        d: &Delivery,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        self.note_membership_number(d.number)?;
        let me = self.device_id()?;
        let reject = |report: &mut SyncReport, error| {
            report.events.push(Event::MembershipRejected {
                number: d.number,
                error,
            })
        };
        // Every device starts from a list it can trust: the one a member vouched for in its welcome package, the
        // one its own start made, or the one recovering checked from the words. Never from the mailbox's word.
        let Some(list) = self.members()? else {
            reject(report, MembershipError::OutOfOrder);
            return Ok(());
        };
        if d.number <= list.as_of {
            // Already in the list this device started from (a recovered device's own admission among them).
            match &d.item {
                DeliveryItem::Joined { member, admission } if member.device == me => {
                    self.note_own_admission(d, admitted_by(admission))?;
                }
                DeliveryItem::Started { member } if member.device == me => {
                    self.note_own_admission(d, None)?
                }
                // Who made the code the list has, for a device that joined after it was made.
                DeliveryItem::RecoverySet { set, .. } => {
                    self.note_earlier_recovery_made(&list, set, d.number, d.received)?
                }
                _ => {}
            }
            return Ok(());
        }
        let next = match list.apply(d) {
            Ok(next) => next,
            Err(error) => {
                reject(report, error);
                return Ok(());
            }
        };
        match &d.item {
            DeliveryItem::Joined { member, admission } => {
                if member.device == me {
                    self.note_own_admission(d, admitted_by(admission))?;
                }
                // A device admitted by recovery holds the words.
                if matches!(admission, homefellow_protocol::Admission::Recovery { .. }) {
                    self.words_holder_joined(member.device)?;
                }
                report.events.push(Event::Joined {
                    device: member.device,
                    adult: member.adult,
                    number: d.number,
                });
            }
            DeliveryItem::Removed { remove, .. } => {
                let body = &remove.body;
                if body.device == me {
                    self.set_members(&next)?;
                    self.set_local(setting::REMOVED, &d.number.to_string())?;
                    // Its household's recovery key was replaced as it was removed: the one kept here is stale.
                    self.drop_stale_kept_key()?;
                    report
                        .events
                        .push(Event::ThisDeviceRemoved { number: d.number });
                    return Ok(());
                }
                // The new key comes only from a removal this device has checked, signed by an adult: the
                // mailbox knows this device's public key and could seal it a key of its own making.
                let opened = body
                    .sealed_keys
                    .iter()
                    .find(|s| s.device == me)
                    .and_then(|s| s.key.open(&self.identity().ok()?.sealing).ok())
                    .filter(|k| k.number() == body.key_number);
                match opened {
                    Some(k) => {
                        self.add_key(k)?;
                        // Once it knows of the removal, nothing sealed with an older key leaves this device.
                        self.drop_pending_older_than(body.key_number)?;
                    }
                    // A removal from before this device joined (seen while recovering) has no key for it.
                    None if list.current_member(&me).is_err() => {}
                    None => report
                        .events
                        .push(Event::KeyUnreadable { number: d.number }),
                }
                report.events.push(Event::Removed {
                    device: body.device,
                    number: d.number,
                });
                self.words_changed_by_removal(remove.signer, body.device, d.number)?;
                // Its entries behind a hole will never be filled by it: they're applied from the first held after.
                self.set_members(&next)?;
                self.store.go_on_past_holes(Some(body.device))?;
            }
            DeliveryItem::RecoverySet { set, words_for } => {
                let changed = list.recovery.as_ref() != Some(&set.body.recovery_key);
                // A code set again with the same key only shares it: no change, nothing to tell.
                let had = list.recovery.is_some();
                let (words_before, backup_before) =
                    (self.recovery_words_changed()?, self.backup_wanted()?);
                self.note_recovery_set(set, words_for, d.number, d.received, changed && had)?;
                self.note_recovery_made(set, d.number, d.received)?;
                if changed {
                    report
                        .events
                        .push(Event::RecoveryChanged { number: d.number });
                }
                if changed && had && self.recovery_words_changed()? {
                    // The latest change is the one the notice speaks of.
                    self.words_chosen(set.signer, d.number)?;
                }
                if !words_before && self.recovery_words_changed()? {
                    report.events.push(Event::RecoveryWordsChanged);
                }
                if !backup_before && self.backup_wanted()? {
                    report.events.push(Event::BackupWanted);
                }
            }
            DeliveryItem::Started { .. }
            | DeliveryItem::Bundle { .. }
            | DeliveryItem::Unknown { .. }
            | DeliveryItem::UnsupportedBundle { .. } => {}
        }
        self.set_members(&next)
    }

    /// Remembers who let this device in, and when, for its own row in `device`.
    fn note_own_admission(&mut self, d: &Delivery, by: Option<DeviceId>) -> SyncResult<()> {
        let me = self.device_id()?;
        let mine = match &d.item {
            DeliveryItem::Started { member } | DeliveryItem::Joined { member, .. } => {
                member.device == me
            }
            _ => false,
        };
        if mine {
            let json =
                serde_json::json!({ "by": by.map(|b| b.to_text()), "at": d.received.to_text() });
            self.set_local(setting::ADDED, &json.to_string())?;
        }
        Ok(())
    }

    fn take_bundle(
        &mut self,
        number: u64,
        stamp: Moment,
        bundle: &Bundle,
        report: &mut SyncReport,
        again: bool,
    ) -> SyncResult<()> {
        let reject = |report: &mut SyncReport, problem| {
            if !again {
                report.events.push(Event::BundleRejected {
                    number,
                    device: bundle.device,
                    problem,
                });
            }
        };
        let Some(list) = self.members()? else {
            reject(report, BundleProblem::NoMemberList);
            return Ok(());
        };
        // The device belonged when the mailbox numbered it: after joining and before any removal.
        if let Err(e) = bundle.verify(&list, Some(number)) {
            reject(report, BundleProblem::from(&e));
            return Ok(());
        }
        // The key in force at this number: the first, and one more for each removal numbered before it.
        let removals_before = list
            .members
            .iter()
            .filter(|m| m.removed_at.is_some_and(|r| r < number))
            .count();
        let key_then = u32::try_from(removals_before)
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        if bundle.key_number < key_then {
            reject(report, BundleProblem::StaleKey);
            return Ok(());
        }
        // Another device's bundles carry on from each other, in the mailbox's order, as the mailbox itself
        // insists when storing them. One that starts at or before what was taken from that device is a replay
        // or a reordering; one that starts further on means something was missed: look again, don't skip.
        let own = bundle.device == self.device_id()?;
        let mut carried = self.carried()?;
        // Whether it carries on from what was taken from its device; if not, it is still taken (its entries wait
        // for the earlier ones, formats section 5), so nothing collected is ever skipped.
        let mut carries_on = true;
        let mut restart_from: Option<u64> = None;
        if !own {
            let (at, last) = carried
                .get(&bundle.device.to_text())
                .copied()
                .unwrap_or((0, 0));
            let retaken = number == at;
            if !retaken && bundle.first <= last {
                reject(report, BundleProblem::OutOfOrder);
                return Ok(());
            }
            if !retaken && number < at {
                // It carries on, yet the mailbox numbered it before the last one taken from its device: two of
                // one device's bundles were handed over in the wrong order. Seen only on a second look.
                report.events.push(Event::BundleRejected {
                    number,
                    device: bundle.device,
                    problem: BundleProblem::OutOfOrder,
                });
                return Ok(());
            }
            if !retaken && Some(bundle.first) != last.checked_add(1) {
                // Across a recorded gap, its device's entries carry on from here (formats section 14); else
                // something was missed: look again.
                if super::gaps::any_between(&self.gaps()?, at, number) {
                    // Across a recorded gap: its entries go on from this bundle's first (formats section 5).
                    restart_from = Some(bundle.first);
                } else {
                    carries_on = false;
                    if again {
                        self.missing.push((bundle.device, last, bundle.last));
                    } else {
                        self.want_rescan(&format!(
                            "missing {} after {last}",
                            bundle.device.to_text()
                        ))?;
                    }
                }
            }
        }
        let opened = match bundle.open(&self.ring()?) {
            Ok(o) => o,
            Err(e) => {
                reject(report, BundleProblem::from(&e));
                return Ok(());
            }
        };
        let incoming: Vec<Incoming> = opened
            .entries
            .into_iter()
            .map(|entry| Incoming {
                entry,
                mailbox_number: number,
                stamp,
            })
            .collect();
        let ids: Vec<EntryId> = incoming.iter().map(|i| entry_id(&i.entry)).collect();
        if let Some(r) = restart_from {
            self.store.set_restart(&bundle.device, r)?;
        }
        // Keep the ordering and per-entry outcomes of Store::receive.
        // No transaction spans a handoff. Advance the mailbox cursor only
        // after processing the entire bundle.
        let mut outcomes = Vec::with_capacity(incoming.len());
        for inc in &incoming {
            outcomes.push(self.store.receive_one(inc));
            if let Some(checkpoint) = &self.receive_checkpoint {
                checkpoint(&self.store)?;
            }
        }
        for (inc, outcome) in incoming.iter().zip(outcomes) {
            let id = entry_id(&inc.entry);
            match outcome {
                Ok(Outcome::Applied | Outcome::Waiting) => report.received.push(id),
                Ok(Outcome::Held) => {
                    report.received.push(id);
                    report.events.push(Event::EntryHeld { entry: id });
                }
                Ok(Outcome::Ignored) => report.events.push(Event::EntryIgnored {
                    entry: id,
                    device: inc.entry.device(),
                }),
                Ok(Outcome::Duplicate) => {}
                // An entry the record won't take as it stands came from outside: report it, don't stop.
                Err(CoreError::Protocol(_)) => reject(report, BundleProblem::Format),
                Err(e) => return Err(e.into()),
            }
        }
        self.note_refused_bundle(number, false)?;
        if !own && carries_on {
            carried.insert(bundle.device.to_text(), (number, bundle.last));
            let json = serde_json::to_string(&carried).map_err(homefellow_protocol::Error::from)?;
            self.set_local(setting::CARRIED, &json)?;
        }
        if own {
            // This device's own bundle: the mailbox has these entries, whether or not the answer to sending
            // them ever arrived.
            self.store.mark_sent(&ids)?;
            self.forget_pending(bundle)?;
        }
        Ok(())
    }

    /// For each other device, the mailbox number of the last bundle taken from it and the last entry number in
    /// it.
    fn carried(&self) -> SyncResult<std::collections::BTreeMap<String, (u64, u64)>> {
        Ok(self
            .local(setting::CARRIED)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// Asks for everything collected so far to be looked through again, and why.
    fn want_rescan(&mut self, why: &str) -> SyncResult<()> {
        let mut whys: Vec<String> = self
            .local(setting::RESCAN_WANTED)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if !whys.iter().any(|w| w == why) {
            whys.push(why.to_owned());
            whys.sort();
            let json = serde_json::to_string(&whys).map_err(homefellow_protocol::Error::from)?;
            self.set_local(setting::RESCAN_WANTED, &json)?;
        }
        Ok(())
    }

    /// Looks through everything collected so far once more when something was missed: another device's bundle
    /// that didn't carry on from the last one taken, or bundles a recovering device couldn't open yet. The look
    /// keeps its place, so it can be cut off and resumed. It isn't repeated for the same reasons, and what's
    /// still missing after it is reported.
    fn look_again(&mut self, report: &mut SyncReport) -> SyncResult<()> {
        if report.stopped.is_some() {
            return Ok(());
        }
        if self.local(setting::RESCAN_AT)?.is_none() {
            let Some(why) = self.local(setting::RESCAN_WANTED)? else {
                return Ok(());
            };
            if self.local(setting::RESCAN_SEEN)?.as_deref() == Some(why.as_str()) {
                // Looked already for exactly these reasons; it was reported then.
                self.store.local_remove(setting::RESCAN_WANTED)?;
                return Ok(());
            }
            self.set_local(setting::RESCAN_TO, &self.collected_to()?.to_string())?;
            self.set_local(setting::RESCAN_AT, "0")?;
        }
        let Some(at) = self.local(setting::RESCAN_AT)? else {
            return Ok(());
        };
        let mut after: u64 = at.parse().unwrap_or(0);
        let upto: u64 = self
            .local(setting::RESCAN_TO)?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let household = self.household_id()?;
        self.missing.clear();
        'pages: for _ in 0..MAX_PAGES {
            if after >= upto {
                break;
            }
            let page = match self.call(
                &CollectAfter {
                    household,
                    after,
                    ack_through: None,
                },
                |m, r| m.collect(r),
            ) {
                Ok(p) => p,
                // What came first is gone from the mailbox's queue: the look starts from what it still holds.
                Err(SyncError::Mailbox(MailboxError::TooFarBehind { held_after, .. }))
                    if held_after > after =>
                {
                    after = held_after;
                    continue;
                }
                Err(e) => return self.soft(e, report),
            };
            for d in &page.items {
                // A second look takes only what was taken before, in the same order.
                if d.number != after.saturating_add(1) || d.number > upto {
                    break 'pages;
                }
                if d.item.is_unsupported()
                    || matches!(
                        &d.item,
                        DeliveryItem::Bundle { bundle }
                            if bundle.version > homefellow_protocol::bundle::BUNDLE_FORMAT
                    )
                {
                    report.stopped = Some(Stop::UpgradeRequired);
                    return Ok(());
                }
                self.take(d, report, true)?;
                after = d.number;
                self.set_local(setting::RESCAN_AT, &after.to_string())?;
            }
            if page.items.is_empty() || !page.more {
                break;
            }
        }
        let why = self.local(setting::RESCAN_WANTED)?.unwrap_or_default();
        self.set_local(setting::RESCAN_SEEN, &why)?;
        self.store.local_remove(setting::RESCAN_WANTED)?;
        self.store.local_remove(setting::RESCAN_AT)?;
        self.store.local_remove(setting::RESCAN_TO)?;
        // Only the first bundle that doesn't carry on, for each device, says what's missing.
        let mut told = std::collections::BTreeSet::new();
        for (device, in_order, highest) in std::mem::take(&mut self.missing) {
            if told.insert(device) {
                report.events.push(Event::Missing {
                    device,
                    in_order,
                    highest,
                });
            }
        }
        Ok(())
    }
}

/// The adult's device that let a device in by invite; none for recovery.
fn admitted_by(admission: &homefellow_protocol::Admission) -> Option<DeviceId> {
    match admission {
        homefellow_protocol::Admission::Invite { authorisation, .. } => Some(authorisation.signer),
        homefellow_protocol::Admission::Recovery { .. } => None,
    }
}

fn entry_id(e: &homefellow_protocol::Received) -> EntryId {
    match e {
        homefellow_protocol::Received::Known(e) => e.id,
        homefellow_protocol::Received::Held(h) => h.id,
    }
}
