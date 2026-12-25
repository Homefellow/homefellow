//! Mailbox-queued copies: acknowledgements, `too_far_behind`, requesting and answering copies, invite copies,
//! and part-by-part transfers.

use std::io::{Read as _, Seek as _, Write as _};
use std::path::Path;

use homefellow_protocol::copy::{CopyKey, CopyOpener, CopySeal};
use homefellow_protocol::mailbox::{
    Acknowledge, CopyPart, DeliveryItem, GetInviteCopy, GetWantedCopy, PutInviteCopy,
    PutWantedCopy, ReadMembership, ReadWanted, WantCopy, WantFile, DAY_MS, MAX_COPY_PART,
};
use homefellow_protocol::membership::InviteCode;
use homefellow_protocol::{MailboxError, Moment, RowId};
use serde::{Deserialize, Serialize};

use super::copy_setting as cs;
use super::{io, json, TooFar};
use crate::device::gaps::{self, Gaps};
use crate::device::{Device, Event, Invite, Stop, SyncError, SyncReport, SyncResult};
use crate::keys::KeyItem;

/// How many pages of membership changes one catching up asks for at most.
const MAX_PAGES: usize = 100_000;
/// The most parts a copy at the mailbox is fetched in: what its largest size allows.
const MAX_PARTS: u32 =
    (homefellow_protocol::copy::MAX_COPY_BYTES / MAX_COPY_PART as u64) as u32 + 1;
/// How many accepted `too_far_behind` claims are kept for the app.
const CLAIMS_KEPT: usize = 20;
/// How many copies may be refused in a row before the app is told.
pub const REFUSALS_TO_TELL: u32 = 3;

/// A copy being fetched part by part, so a stop part way carries on from the next part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stage {
    source: String,
    parts: u32,
}

/// A claim of `too_far_behind` the device accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldClaim {
    /// What the mailbox said it holds everything after.
    pub held_after: u64,
    /// The household's last number, as it said.
    pub last: u64,
    /// When, by this device's clock.
    pub at: Moment,
    /// A collect later came back empty below `last`: the claim was false.
    #[serde(default)]
    pub contradicted: bool,
}

/// This device's copy request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Wanted {
    request: RowId,
    expires: Moment,
    gaps: Gaps,
}

/// How fetching a copy at the mailbox went.
pub(in crate::device) enum Fetched {
    /// Every part is in the staging file.
    Whole,
    /// Not there yet (or not reached): try again later.
    NotYet,
    /// Gone (expired, or not a copy this device can take): ask again.
    Gone,
}

impl Device {
    // ----- saying how far -----

    /// The highest number this device can acknowledge now: `collected_to`, capped below any standing refused
    /// bundle (formats section 14).
    fn ack_candidate(&self) -> SyncResult<u64> {
        let mut through = self.collected_to()?;
        if let Some(r) = self.refused_bundles()?.first() {
            through = through.min(r.saturating_sub(1));
        }
        Ok(through)
    }

    /// Returns `Some(through)` when this device has already sent its first acknowledgment and can advance its
    /// acknowledged number, suitable for piggybacking on `CollectAfter.ack_through`.
    pub(in crate::device) fn pending_ack(&self) -> SyncResult<Option<u64>> {
        let Some(acked_text) = self.local(cs::ACKED)? else {
            return Ok(None);
        };
        let acked: u64 = acked_text.parse().unwrap_or(0);
        let through = self.ack_candidate()?;
        Ok((through > acked).then_some(through))
    }

    /// Records that the mailbox acknowledged `through` (e.g., via piggybacked `CollectAfter.ack_through`).
    pub(in crate::device) fn record_acked(&mut self, through: u64) -> SyncResult<()> {
        let current: u64 = self
            .local(cs::ACKED)?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if through > current || self.local(cs::ACKED)?.is_none() {
            self.set_local(cs::ACKED, &through.to_string())?;
        }
        Ok(())
    }

    /// Persists the `holding_back` list learned inline from `Collected`, skipping the local write if unchanged.
    pub(in crate::device) fn note_holding_back(
        &mut self,
        holding_back: &[homefellow_protocol::mailbox::HoldingBack],
    ) -> SyncResult<()> {
        if self.removed()? {
            return Ok(());
        }
        let encoded = json(&holding_back)?;
        if self.local(cs::HOLDING_BACK)?.as_deref() != Some(encoded.as_str()) {
            self.set_local(cs::HOLDING_BACK, &encoded)?;
        }
        Ok(())
    }

    /// Tells the mailbox how far this device needs nothing more (formats section 14), if that moved on since it
    /// last said. Only `unknown_request` means an older mailbox; any other refusal is said in the report.
    pub(in crate::device) fn acknowledge(&mut self, report: &mut SyncReport) -> SyncResult<()> {
        self.acknowledge_if(false, report)
    }

    /// Says how far, even if it said so already when `always`: after fetching an answer, so the mailbox lets it go.
    fn acknowledge_if(&mut self, always: bool, report: &mut SyncReport) -> SyncResult<()> {
        // Never at or past a bundle it refused while that stands (formats section 14).
        let through = self.ack_candidate()?;
        let first = self.local(cs::ACKED)?.is_none();
        let acked: u64 = self
            .local(cs::ACKED)?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        // The first, even at 0, says this device reads the queue (formats section 14).
        if !first && through <= acked && !always {
            return Ok(());
        }
        let household = self.household_id()?;
        match self.call(&Acknowledge { household, through }, |m, r| m.acknowledge(r)) {
            Ok(_) => self.set_local(cs::ACKED, &through.to_string()),
            Err(e) if Self::unknown(&e) => Ok(()),
            Err(e) => self.refused("acknowledge", e, report),
        }
    }

    /// Says how far before its first collect, so the mailbox knows this device reads the queue.
    pub(in crate::device) fn acknowledge_first(
        &mut self,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        if self.local(cs::ACKED)?.is_none() {
            self.acknowledge_if(true, report)?;
        }
        Ok(())
    }

    /// The bundles this device refused, by number, while they stand.
    pub(in crate::device) fn refused_bundles(&self) -> SyncResult<Vec<u64>> {
        Ok(self
            .local(cs::REFUSED_BUNDLES)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// Notes a bundle it refused, or (`refused` false) that one at that number was taken after all.
    pub(in crate::device) fn note_refused_bundle(
        &mut self,
        number: u64,
        refused: bool,
    ) -> SyncResult<()> {
        let mut list = self.refused_bundles()?;
        let before = list.clone();
        if refused {
            if !list.contains(&number) {
                list.push(number);
                list.sort_unstable();
            }
        } else {
            list.retain(|n| *n != number);
        }
        if list != before {
            self.set_local(cs::REFUSED_BUNDLES, &json(&list)?)?;
        }
        Ok(())
    }

    /// Forgets refused bundles at or below `n`: gone from the mailbox, recorded as part of a gap instead.
    fn forget_refused_through(&mut self, n: u64) -> SyncResult<()> {
        let list: Vec<u64> = self
            .refused_bundles()?
            .into_iter()
            .filter(|r| *r > n)
            .collect();
        self.set_local(cs::REFUSED_BUNDLES, &json(&list)?)
    }

    /// Too far behind is over: a collect after the position succeeded, so the mailbox holds what comes next.
    pub(in crate::device) fn not_too_far(&mut self) -> SyncResult<()> {
        if self.local(cs::TOO_FAR)?.is_some() {
            self.store.local_remove(cs::TOO_FAR)?;
        }
        Ok(())
    }

    /// A collect came back with nothing more while the device is below a `last` it accepted: a fault it records,
    /// once for each claim (formats section 14).
    pub(in crate::device) fn check_short_collect(
        &mut self,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        let position = self.collected_to()?;
        let mut claims = self.held_claims()?;
        let mut changed = false;
        for c in claims
            .iter_mut()
            .filter(|c| !c.contradicted && position < c.last)
        {
            c.contradicted = true;
            changed = true;
            report.events.push(Event::ShortCollect {
                position,
                last: c.last,
            });
        }
        if changed {
            self.set_local(cs::CLAIMS, &json(&claims)?)?;
        }
        Ok(())
    }

    /// Reads the membership changes after its position, without the bundles between: takes those after the last
    /// one it checked, and notes every one's number (none of them is ever a gap).
    pub(in crate::device) fn catch_up_membership(
        &mut self,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        let household = self.household_id()?;
        let mut after = self
            .collected_to()?
            .min(self.members()?.map_or(0, |l| l.as_of));
        for _ in 0..MAX_PAGES {
            let page = match self.call(&ReadMembership { household, after }, |m, r| {
                m.read_membership(r)
            }) {
                Ok(p) => p,
                Err(e) if Self::unknown(&e) => return Ok(()),
                Err(e) => return self.soft(e, report),
            };
            for d in &page.items {
                if d.number <= after {
                    continue;
                }
                if d.item.is_unsupported() {
                    report.stopped = Some(Stop::UpgradeRequired);
                    return Ok(());
                }
                if matches!(d.item, DeliveryItem::Bundle { .. }) {
                    continue;
                }
                self.note_membership_number(d.number)?;
                let as_of = self.members()?.map_or(0, |l| l.as_of);
                if d.number > as_of {
                    self.take_membership(d, report)?;
                }
                after = d.number;
            }
            if page.items.is_empty() || !page.more {
                break;
            }
        }
        Ok(())
    }

    /// What this device lacks in `first..=last`: neither an entry it holds (its own bundles included, whose
    /// numbers it knows from the mailbox's receipts) nor a membership change.
    fn missing(&self, first: u64, last: u64) -> SyncResult<Gaps> {
        let mut known = self.store.held_numbers(first, last)?;
        known.extend(self.membership_seen()?.range(first..=last.max(first)));
        Ok(gaps::minus(&gaps::range(first, last), &known))
    }

    // ----- too far behind -----

    /// The mailbox said this device is too far behind. True once it moved on (a copy, or carrying on); false with
    /// a reason to stop in the report.
    pub(in crate::device) fn too_far_behind(
        &mut self,
        held_after: u64,
        last: u64,
        report: &mut SyncReport,
    ) -> SyncResult<bool> {
        let position = self.collected_to()?;
        // The claim isn't taken on the mailbox's word alone.
        if held_after > last || held_after <= position {
            report.events.push(Event::BadHeldClaim { held_after, last });
            report.stopped = Some(Stop::Gap);
            return Ok(false);
        }
        let now = self.now();
        let mut claims = self.held_claims()?;
        if claims
            .last()
            .is_none_or(|c| c.held_after != held_after || c.last != last)
        {
            claims.push(HeldClaim {
                held_after,
                last,
                at: now,
                contradicted: false,
            });
            let from = claims.len().saturating_sub(CLAIMS_KEPT);
            claims.drain(..from);
            self.set_local(cs::CLAIMS, &json(&claims)?)?;
        }
        let since = self
            .too_far()?
            .filter(|t| t.held_after <= held_after)
            .map_or(now, |t| t.since);
        self.set_local(
            cs::TOO_FAR,
            &json(&TooFar {
                held_after,
                last,
                since,
            })?,
        )?;
        report.events.push(Event::TooFarBehind { held_after });
        self.catch_up_membership(report)?;
        if report.stopped.is_some() {
            return Ok(false);
        }
        // The copy left with the invite it joined with, if fetching it was cut off and it still sits there.
        self.retry_invite_copy(report)?;
        // Its own bundles sent again first: the mailbox answers with their numbers (it keeps each device's last
        // bundle's head), so its own are never counted missing.
        if !self.store.unsent()?.is_empty() || self.has_pending()? {
            let mut scratch = SyncReport::default();
            self.send_into(&mut scratch)?;
        }
        for _ in 0..4 {
            let position = self.collected_to()?;
            if position >= held_after {
                self.store.local_remove(cs::TOO_FAR)?;
                return Ok(true);
            }
            let missing = self.missing(position + 1, held_after)?;
            if missing.is_empty() {
                // Nothing missing (what was dropped was its own, or membership): simply carry on.
                self.carry_on(held_after, Vec::new(), report)?;
                return Ok(true);
            }
            let wanted = gaps::union(&self.gaps()?, &missing);
            if !self.take_wanted_copy(&wanted, report)? {
                break;
            }
        }
        if report.stopped.is_some() && report.stopped != Some(Stop::WaitingForCopy) {
            return Ok(false);
        }
        let position = self.collected_to()?;
        if position >= held_after {
            self.store.local_remove(cs::TOO_FAR)?;
            return Ok(true);
        }
        let missing = self.missing(position + 1, held_after)?;
        let alone = self
            .members()?
            .is_some_and(|l| l.members.iter().filter(|m| m.removed_at.is_none()).count() <= 1);
        if alone || now.as_millis().saturating_sub(since.as_millis()) >= DAY_MS {
            self.carry_on(held_after, missing, report)?;
            return Ok(true);
        }
        report.stopped = Some(Stop::WaitingForCopy);
        Ok(false)
    }

    /// Carries on from `held_after` keeping everything, with `missing` recorded as a gap.
    fn carry_on(
        &mut self,
        held_after: u64,
        missing: Gaps,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        let position = self.collected_to()?.max(held_after);
        let all = gaps::union(&self.gaps()?, &missing);
        self.set_local(cs::GAPS, &json(&all)?)?;
        if !missing.is_empty() {
            self.set_local(cs::GAP_BEFORE, "pending")?;
            // Past a gap, nothing held is hidden: each device's entries go on from the first after a hole.
            self.store.go_on_past_holes(None)?;
        }
        self.set_collected_to(position)?;
        self.forget_refused_through(held_after)?;
        self.store.local_remove(cs::TOO_FAR)?;
        report.events.push(Event::CarriedOn {
            held_after,
            missing: gaps::count(&missing),
        });
        Ok(())
    }

    /// The person says to carry on without a copy: done at once, keeping everything, with what's missing recorded
    /// as a gap. Then keeps in step.
    pub fn carry_on_without_copy(&mut self) -> SyncResult<SyncReport> {
        self.ready()?;
        let mut report = SyncReport::default();
        if let Some(t) = self.too_far()? {
            let position = self.collected_to()?;
            let missing = self.missing(position + 1, t.held_after)?;
            self.carry_on(t.held_after, missing, &mut report)?;
        }
        let mut r = self.sync()?;
        report.events.append(&mut r.events);
        r.events = report.events;
        Ok(r)
    }

    /// With a gap recorded, a request stands: asked again whenever it expires, and any answer loaded.
    pub(in crate::device) fn keep_asking(&mut self, report: &mut SyncReport) -> SyncResult<()> {
        let gaps = self.gaps()?;
        if gaps.is_empty() {
            return Ok(());
        }
        let mut scratch = SyncReport::default();
        self.take_wanted_copy(&gaps, &mut scratch)?;
        report.events.append(&mut scratch.events);
        Ok(())
    }

    /// Asks for a copy naming `missing` (or keeps the request that stands, naming it), then fetches and loads the
    /// answer if there is one. True once a copy was loaded. Any failure to load counts as a refusal, with a pause
    /// before asking again that doubles with each.
    pub(in crate::device) fn take_wanted_copy(
        &mut self,
        missing: &[[u64; 2]],
        report: &mut SyncReport,
    ) -> SyncResult<bool> {
        let now = self.now();
        if let Some(at) = self
            .local(cs::RETRY_AT)?
            .and_then(|s| Moment::parse(&s).ok())
        {
            if now < at {
                return Ok(false);
            }
        }
        let household = self.household_id()?;
        let missing = gaps::bounded(missing);
        let mine: Option<Wanted> = self
            .local(cs::WANTED)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|w: &Wanted| w.expires > now);
        let request = match mine {
            Some(w) if w.gaps == missing => w.request,
            _ => match self.call(
                &WantCopy {
                    household,
                    gaps: missing.clone(),
                },
                |m, r| m.want_copy(r),
            ) {
                Ok(w) => {
                    self.set_local(
                        cs::WANTED,
                        &json(&Wanted {
                            request: w.request.clone(),
                            expires: w.expires,
                            gaps: missing.clone(),
                        })?,
                    )?;
                    w.request
                }
                Err(e) if Self::unknown(&e) => return Ok(false),
                Err(e) => {
                    self.refused("want_copy", e, report)?;
                    return Ok(false);
                }
            },
        };
        let source = format!("wanted:{}", request.to_text());
        let fetched = self.fetch_parts(&source, report, |d, index| {
            d.call(
                &GetWantedCopy {
                    household,
                    request: request.clone(),
                    index,
                },
                |m, r| m.get_wanted_copy(r),
            )
        })?;
        match fetched {
            Fetched::Whole => {}
            Fetched::NotYet => return Ok(false),
            Fetched::Gone => {
                // Expired, or no copy: ask again next time.
                self.store.local_remove(cs::WANTED)?;
                return Ok(false);
            }
        }
        self.store.local_remove(cs::WANTED)?;
        let opened = self.identity()?.sealing.to_secret_bytes();
        let sealing = homefellow_protocol::SealingSecretKey::from_secret_bytes(&opened);
        let path = self.stage_path();
        let loaded = self.load_copy_path(&path, CopyOpener::Device(&sealing), None);
        self.forget_stage()?;
        let taken = match loaded {
            Ok(l) => {
                report.events.push(Event::CopyLoaded {
                    position: l.position,
                    made_by: l.made_by,
                });
                true
            }
            Err(e) => {
                self.copy_refused(&e, report)?;
                false
            }
        };
        self.store.local_remove(cs::TOO_LARGE)?;
        // Fetched whole: saying how far lets the mailbox drop the answer.
        self.acknowledge_if(true, report)?;
        Ok(taken)
    }

    /// A copy that didn't load: counted, with a pause before asking again (1 minute, doubling, up to a day).
    pub(super) fn copy_refused(
        &mut self,
        e: &SyncError,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        let n = self.copy_refusals()?.saturating_add(1);
        self.set_local(cs::REFUSALS, &n.to_string())?;
        let pause = (60_000i64 << (n - 1).min(20)).min(DAY_MS);
        let at = self.now().plus_millis(pause).unwrap_or_else(|_| self.now());
        self.set_local(cs::RETRY_AT, &at.to_text())?;
        report.events.push(Event::CopyRefused {
            count: n,
            why: e.to_string(),
        });
        Ok(())
    }

    /// Fetches a copy at the mailbox part by part into the staging file, carrying on from the last part kept.
    fn fetch_parts(
        &mut self,
        source: &str,
        report: &mut SyncReport,
        get: impl Fn(&mut Device, u32) -> SyncResult<CopyPart>,
    ) -> SyncResult<Fetched> {
        let path = self.stage_path();
        let mut stage: Stage = self
            .local(cs::STAGE)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|s: &Stage| s.source == source)
            .unwrap_or(Stage {
                source: source.to_owned(),
                parts: 0,
            });
        if stage.parts == 0 {
            std::fs::File::create(&path).map_err(io)?;
        }
        loop {
            if stage.parts >= MAX_PARTS {
                self.forget_stage()?;
                return Ok(Fetched::Gone);
            }
            let part = match get(self, stage.parts) {
                Ok(p) => p,
                Err(SyncError::Mailbox(MailboxError::NotFound)) => return Ok(Fetched::NotYet),
                // The household is past the mailbox's cap: get it side by side or from a backup.
                Err(SyncError::Mailbox(MailboxError::TooLarge { limit })) => {
                    if self.local(cs::TOO_LARGE)?.is_none() {
                        self.set_local(cs::TOO_LARGE, &limit.to_string())?;
                        report.events.push(Event::CopyTooLarge { limit });
                    }
                    return Ok(Fetched::NotYet);
                }
                Err(SyncError::Mailbox(MailboxError::Expired)) => {
                    self.forget_stage()?;
                    return Ok(Fetched::Gone);
                }
                Err(e) if Self::unknown(&e) => return Ok(Fetched::NotYet),
                Err(e) => {
                    self.refused("fetch a copy", e, report)?;
                    return Ok(Fetched::NotYet);
                }
            };
            if part.index != stage.parts || part.check().is_err() {
                self.forget_stage()?;
                return Ok(Fetched::Gone);
            }
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .map_err(io)?;
            f.write_all(&part.part).map_err(io)?;
            f.sync_all().map_err(io)?;
            stage.parts += 1;
            self.set_local(cs::STAGE, &json(&stage)?)?;
            if part.last {
                return Ok(Fetched::Whole);
            }
        }
    }

    fn forget_stage(&mut self) -> SyncResult<()> {
        let _ = std::fs::remove_file(self.stage_path());
        Ok(self.store.local_remove(cs::STAGE)?)
    }

    /// Sends a copy file to the mailbox in parts, streamed from the file.
    fn upload(
        &mut self,
        path: &Path,
        put: impl Fn(&mut Device, CopyPart) -> SyncResult<()>,
    ) -> SyncResult<()> {
        let mut f = std::fs::File::open(path).map_err(io)?;
        let total = f.metadata().map_err(io)?.len();
        let size = self.copy_part.clamp(1, MAX_COPY_PART) as u64;
        // The first part holds the whole header (formats section 15), whatever the part size.
        let mut head = [0u8; 12];
        f.read_exact(&mut head).map_err(io)?;
        let header = 12 + u64::from(u32::from_be_bytes([head[8], head[9], head[10], head[11]]));
        f.seek(std::io::SeekFrom::Start(0)).map_err(io)?;
        let first = size.max(header).min(total);
        let mut sent = 0u64;
        let mut index = 0u32;
        while sent < total || index == 0 {
            let want = if index == 0 {
                first
            } else {
                size.min(total - sent)
            };
            let mut part = vec![
                0u8;
                usize::try_from(want)
                    .map_err(|_| io(std::io::Error::other("part size")))?
            ];
            f.read_exact(&mut part).map_err(io)?;
            sent += want;
            put(
                self,
                CopyPart {
                    index,
                    last: sent >= total,
                    part,
                },
            )?;
            index = index
                .checked_add(1)
                .ok_or_else(|| io(std::io::Error::other("too many parts")))?;
        }
        Ok(())
    }

    /// Answers what's wanted: a copy for each other device asking that this device can help (it holds an entry
    /// numbered in what's missing), even when it is behind itself; each request once. And each wanted file it
    /// holds, stored again.
    pub(in crate::device) fn answer_wanted(&mut self, report: &mut SyncReport) -> SyncResult<()> {
        if self.removed()? {
            return Ok(());
        }
        let household = self.household_id()?;
        let wanted = match self.call(&ReadWanted { household }, |m, r| m.read_wanted(r)) {
            Ok(w) => w,
            Err(e) if Self::unknown(&e) => return Ok(()),
            Err(e) => return self.refused("what's wanted", e, report),
        };
        // Who holds back the queue, for the app to tell the family (formats section 16).
        self.set_local(cs::HOLDING_BACK, &json(&wanted.holding_back)?)?;
        let me = self.device_id()?;
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let answered = self.remembered(cs::ANSWERED)?;
        for want in wanted.copies.iter().take(8) {
            let Some(device) = want.device.filter(|d| *d != me) else {
                continue;
            };
            let Ok(member) = list.current_member(&device) else {
                continue;
            };
            if answered.contains(&want.request.to_text())
                || (!want.gaps.is_empty() && !self.store.holds_any_in(&want.gaps)?)
            {
                continue;
            }
            let key = CopyKey::generate();
            let seal = CopySeal::Device {
                device,
                key: key.seal_to(&member.sealing_key)?,
                pairing: None,
            };
            let path = self.path.with_extension("answer");
            let made = self.make_copy_file(&path, seal, key);
            let request = want.request.clone();
            let sent = made.and_then(|_| {
                self.upload(&path, |d, part| {
                    d.call(
                        &PutWantedCopy {
                            household,
                            request: request.clone(),
                            part,
                        },
                        |m, r| m.put_wanted_copy(r),
                    )
                    .map(|_| ())
                })
            });
            let _ = std::fs::remove_file(&path);
            // Answered once its last part is taken, or the mailbox says it's done with: cut off part way, it's tried
            // again (formats section 16).
            match sent {
                Ok(()) => {
                    self.remember(cs::ANSWERED, want.request.to_text())?;
                    report.events.push(Event::CopyAnswered { device });
                }
                Err(SyncError::Mailbox(MailboxError::AlreadyExists | MailboxError::Expired)) => {
                    self.remember(cs::ANSWERED, want.request.to_text())?
                }
                Err(SyncError::Mailbox(MailboxError::TooLarge { .. })) => {
                    self.remember(cs::ANSWERED, want.request.to_text())?;
                    report.events.push(Event::CopyTooLarge { limit: 0 });
                }
                Err(SyncError::Mailbox(MailboxError::NotFound)) => {}
                Err(e) if Self::unknown(&e) => {}
                Err(e) => return self.refused("answer a copy", e, report),
            }
        }
        if !wanted.files.is_empty() {
            self.offer_wanted_files(&wanted.files)?;
        }
        Ok(())
    }

    /// Asks the household for a file the mailbox doesn't have.
    pub(in crate::device) fn want_file(&mut self, id: &RowId) -> SyncResult<()> {
        let household = self.household_id()?;
        let address = self.ring()?.file_address(id)?;
        // Only a note: whatever the mailbox says (an older one, full, no answer), the file stays missing, never an
        // error.
        match self.call(&WantFile { household, address }, |m, r| m.want_file(r)) {
            Ok(_) | Err(SyncError::Mailbox(_) | SyncError::WaitUntil(_)) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Leaves a copy with an invite, sealed with its code. An invite with no copy still works (the joining device
    /// asks for one), so this says whether it was left and fails only for what's this device's own fault.
    pub(in crate::device) fn leave_invite_copy(&mut self, code: &InviteCode) -> SyncResult<bool> {
        let household = self.household_id()?;
        let ticket_hash = code.ticket().hash();
        let path = self.path.with_extension("invite");
        let made = self.make_copy_file(
            &path,
            CopySeal::Invite { ticket_hash },
            CopyKey::for_invite(code),
        );
        let sent = made.and_then(|_| {
            self.upload(&path, |d, part| {
                d.call(
                    &PutInviteCopy {
                        household,
                        ticket_hash,
                        part,
                    },
                    |m, r| m.put_invite_copy(r),
                )
                .map(|_| ())
            })
        });
        let _ = std::fs::remove_file(&path);
        Ok(sent.is_ok())
    }

    /// Fetches and loads the copy left with the invite this device joined with, if there is one.
    pub(in crate::device) fn take_invite_copy(
        &mut self,
        code: &InviteCode,
        report: &mut SyncReport,
    ) -> SyncResult<bool> {
        let household = self.household_id()?;
        // What stops the fetch (no answer) stops the sync after it too, which says so.
        let mut scratch = SyncReport::default();
        match self.fetch_parts("invite", &mut scratch, |d, index| {
            d.call(&GetInviteCopy { household, index }, |m, r| {
                m.get_invite_copy(r)
            })
        })? {
            Fetched::Whole => {}
            // Not reached this time: it may still sit at the mailbox, so it's tried again (formats section 16).
            Fetched::NotYet if scratch.stopped.is_some() => {
                self.keys
                    .put(KeyItem::PendingInvite, code.to_text().as_bytes())?;
                self.set_local(cs::INVITE_PENDING, "1")?;
                return Ok(false);
            }
            Fetched::NotYet | Fetched::Gone => {
                self.forget_invite_pending()?;
                self.forget_stage()?;
                return Ok(false);
            }
        }
        let path = self.stage_path();
        let loaded = self.load_copy_path(&path, CopyOpener::Invite(code), None);
        self.forget_stage()?;
        self.forget_invite_pending()?;
        match loaded {
            Ok(l) => {
                report.events.push(Event::CopyLoaded {
                    position: l.position,
                    made_by: l.made_by,
                });
                Ok(true)
            }
            Err(e) => {
                self.copy_refused(&e, report)?;
                Ok(false)
            }
        }
    }

    fn forget_invite_pending(&mut self) -> SyncResult<()> {
        if self.local(cs::INVITE_PENDING)?.is_some() {
            self.keys.delete(KeyItem::PendingInvite)?;
            self.store.local_remove(cs::INVITE_PENDING)?;
        }
        Ok(())
    }

    /// A join whose invite's copy couldn't be fetched tries again while it sits at the mailbox.
    pub(in crate::device) fn retry_invite_copy(
        &mut self,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        if self.local(cs::INVITE_PENDING)?.is_none() {
            return Ok(());
        }
        let Some(secret) = self.keys.get(KeyItem::PendingInvite)? else {
            return self.forget_invite_pending();
        };
        let Some(code) = std::str::from_utf8(&secret)
            .ok()
            .and_then(|t| InviteCode::parse(t).ok())
        else {
            return self.forget_invite_pending();
        };
        self.take_invite_copy(&code, report).map(|_| ())
    }

    /// Invites a device, leaving a copy of the household with the invite when `copy` (an invite meant to be sent
    /// as a link): the joining device starts from it. Says whether the copy was left.
    pub fn invite_with_copy(&mut self, adult: bool, copy: bool) -> SyncResult<(Invite, bool)> {
        let invite = self.invite_only(adult, None)?;
        let left = copy && self.leave_invite_copy(&invite.code)?;
        Ok((invite, left))
    }

    /// Leaves copies at the mailbox in parts of at most `bytes` (at most `MAX_COPY_PART`): for tests of a copy
    /// fetched in many parts and cut off part way.
    #[doc(hidden)]
    pub fn set_copy_part_bytes(&mut self, bytes: usize) {
        self.copy_part = bytes;
    }
}
