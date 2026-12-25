//! A test double for the mailbox as a queue (formats sections 14 to 17), in front of the real in-process
//! mailbox: what the mailbox builder is making, written here so the core's side can be tested before it lands.
//!
//! It answers the queue's requests itself (saying how far a device has stored, reading who belongs, copies with
//! an invite and on request, files wanted) and passes every other request to the real mailbox. Pruning is a view:
//! the bundles it has dropped stay in the real mailbox's storage, but a device collecting from before them is
//! told `too_far_behind`, and a dropped file is `not_found`.
//!
//! It follows the contract where the real mailbox (crates/mailbox) does: it checks each request's signature by
//! the household's list (not its time or nonce: the real mailbox does those), reads and checks a copy's header in
//! its first part, keeps an answer until the asking device acknowledges, makes a new request when asked again
//! after an answer, and refuses by the names formats sections 14 to 17 give. Where it is simpler:
//! - Pruning happens when `prune` is called, or at the start of each collect, by `QueueSettings::may_drop`.
//! - A device's starting position is its own join number, or the position in its invite copy's header.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use homefellow_mailbox::{MailboxService, MemoryStorage, Storage, Tx, WallClock};
use homefellow_protocol::copy::CopyReader;
use homefellow_protocol::keys::{FileAddress, TicketHash};
use homefellow_protocol::mailbox::*;
use homefellow_protocol::{
    DeviceId, HouseholdId, Mailbox, MailboxError, MemberList, Moment, RowId,
};

/// The real mailbox's storage, shared so the queue can read what it holds.
#[derive(Clone, Default)]
pub struct SharedStorage(Arc<Mutex<MemoryStorage>>);

impl Storage for SharedStorage {
    fn transact<T>(
        &mut self,
        f: &mut dyn FnMut(&mut dyn Tx) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).transact(f)
    }
}

/// The real mailbox the queue stands in front of.
pub type Service = MailboxService<SharedStorage>;

/// A copy at the mailbox, part by part.
#[derive(Debug, Clone, Default)]
struct Parts {
    parts: Vec<Vec<u8>>,
    complete: bool,
}

/// The most parts a copy at the mailbox may have.
const MAX_PARTS: usize = 4096;
/// The most copies waiting for one household.
const MAX_WAITING_COPIES: usize = 8;
/// The most wanted-file notes for one household.
const MAX_WANTED_FILES: usize = 256;

impl Parts {
    /// Takes a part; the first must hold the whole header, which `check` checks.
    fn put(
        &mut self,
        part: &CopyPart,
        limit: u64,
        check: impl Fn(&homefellow_protocol::copy::CopyHeader) -> bool,
    ) -> Result<(), MailboxError> {
        part.check().map_err(|e| MailboxError::BadRequest {
            message: e.to_string(),
        })?;
        if part.index == 0 && self.parts.is_empty() {
            let mut r = CopyReader::new();
            let _ = r.feed(&part.part);
            match r.header() {
                Some(h) if check(&h.body) => {}
                _ => return Err(bad("the first part holds the whole header, for this household, by its maker, sealed to whom it's left for")),
            }
        }
        if part.index as usize >= MAX_PARTS {
            return Err(MailboxError::TooLarge { limit });
        }
        // A part asked again is fine; one out of order isn't.
        if (part.index as usize) < self.parts.len() {
            return Ok(());
        }
        if part.index as usize != self.parts.len() || self.complete {
            return Err(MailboxError::BadRequest {
                message: "parts come in order".into(),
            });
        }
        let size: u64 =
            self.parts.iter().map(|p| p.len() as u64).sum::<u64>() + part.part.len() as u64;
        if size > limit {
            return Err(MailboxError::TooLarge { limit });
        }
        self.parts.push(part.part.clone());
        self.complete = part.last;
        Ok(())
    }
    fn get(&self, index: u32) -> Result<CopyPart, MailboxError> {
        if !self.complete {
            return Err(MailboxError::NotFound);
        }
        let i = index as usize;
        let part = self.parts.get(i).ok_or(MailboxError::NotFound)?;
        Ok(CopyPart {
            index,
            last: i + 1 == self.parts.len(),
            part: part.clone(),
        })
    }
    /// The position the copy's header names.
    fn position(&self) -> Option<u64> {
        let mut r = CopyReader::new();
        let _ = r.feed(self.parts.first()?);
        r.header().map(|h| h.body.position)
    }
}

#[derive(Debug, Clone)]
struct InviteCopy {
    household: HouseholdId,
    copy: Parts,
    left_at: Moment,
    /// The device that joined with the invite.
    joined: Option<DeviceId>,
}

#[derive(Debug, Clone)]
struct Want {
    request: RowId,
    device: DeviceId,
    expires: Moment,
    /// Each answering device's parts, until one is complete.
    answers: BTreeMap<DeviceId, Parts>,
    answer: Option<Parts>,
    gaps: Vec<[u64; 2]>,
    /// The asking device has fetched the answer's last part: its next acknowledgment ends the request.
    fetched: bool,
}

#[derive(Default)]
struct State {
    /// When each wanted-file note goes.
    files_wanted_until: HashMap<(HouseholdId, FileAddress), Moment>,
    /// None: keeps everything (as before the queue). Some: drops by these.
    settings: Option<QueueSettings>,
    /// False: the queue's requests are refused as an older mailbox would (`bad_request`).
    knows_queue: bool,
    positions: HashMap<(HouseholdId, DeviceId), u64>,
    /// For each household, when everyone current had stored each number.
    stored_by_all: HashMap<HouseholdId, BTreeMap<u64, Moment>>,
    held_after: HashMap<HouseholdId, u64>,
    invite_copies: HashMap<TicketHash, InviteCopy>,
    wanted: HashMap<HouseholdId, Vec<Want>>,
    files_wanted: HashMap<HouseholdId, Vec<FileAddress>>,
    dropped_files: HashSet<(HouseholdId, FileAddress)>,
    /// Answers to copy requests completed, for tests to count.
    answers_left: u64,
}

/// The queue in front of the real mailbox.
pub struct Queue {
    /// The real mailbox.
    pub service: Arc<Service>,
    storage: SharedStorage,
    clock: Arc<dyn WallClock>,
    state: Mutex<State>,
    copy_limit: u64,
    /// Whether every request goes to the real mailbox (`MailboxService`, which is itself a queue) rather than
    /// being answered here: `HOMEFELLOW_SIM_MAILBOX=real` (the default) or `stand-in`. The methods tests call to
    /// look and to steer then read and steer the real mailbox.
    real: bool,
    /// Answers completed at the real mailbox, counted as they complete.
    real_answers: Mutex<u64>,
}

fn bad(message: &str) -> MailboxError {
    MailboxError::BadRequest {
        message: message.into(),
    }
}

impl Queue {
    /// A queue in front of `service`, over `storage` (the one `service` uses), knowing the queue's requests and
    /// keeping everything until `set_settings`.
    pub fn new(service: Arc<Service>, storage: SharedStorage, clock: Arc<dyn WallClock>) -> Queue {
        let state = State {
            knows_queue: true,
            ..State::default()
        };
        let real = std::env::var("HOMEFELLOW_SIM_MAILBOX").map_or(true, |v| v != "stand-in");
        if real {
            // Keeping everything until `set_settings`, as the stand-in does.
            service.set_queue_settings(QueueSettings::keep_everything());
        }
        Queue {
            service,
            storage,
            clock,
            state: Mutex::new(state),
            copy_limit: DEFAULT_MAX_COPY_AT_MAILBOX,
            real,
            real_answers: Mutex::new(0),
        }
    }

    /// Whether requests go to the real mailbox.
    pub fn is_real(&self) -> bool {
        self.real
    }

    /// The real mailbox's queue record for a household.
    fn real_queue(&self, household: &HouseholdId) -> homefellow_mailbox::QueueState {
        self.read(|tx| Ok(tx.queue(household)?))
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Refuses a queue request as an older mailbox would, when this one is told it is one.
    fn real_knows(&self, path: &str) -> Result<(), MailboxError> {
        if self.lock().knows_queue {
            Ok(())
        } else {
            Err(MailboxError::UnknownRequest { path: path.into() })
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Turns dropping on (`Some`) or off.
    pub fn set_settings(&self, settings: Option<QueueSettings>) {
        if self.real {
            self.service
                .set_queue_settings(settings.unwrap_or_else(QueueSettings::keep_everything));
        }
        self.lock().settings = settings;
    }

    /// Makes it an older mailbox that doesn't know the queue's requests.
    pub fn set_knows_queue(&self, knows: bool) {
        self.lock().knows_queue = knows;
    }

    /// The number a household's bundles are held after.
    pub fn held_after(&self, household: &HouseholdId) -> u64 {
        if self.real {
            return self.real_queue(household).held_after;
        }
        self.lock().held_after.get(household).copied().unwrap_or(0)
    }

    /// Each device's position, as last said.
    pub fn position(&self, household: &HouseholdId, device: &DeviceId) -> Option<u64> {
        if self.real {
            return self.real_queue(household).positions.get(device).copied();
        }
        self.lock().positions.get(&(*household, *device)).copied()
    }

    /// Copy requests waiting for a household.
    pub fn wanted_count(&self, household: &HouseholdId) -> usize {
        if self.real {
            return self
                .real_queue(household)
                .wants
                .iter()
                .filter(|w| w.answer.is_none())
                .count();
        }
        self.lock()
            .wanted
            .get(household)
            .map_or(0, |w| w.iter().filter(|w| w.answer.is_none()).count())
    }

    /// How many answers to copy requests were completed.
    pub fn answers_left(&self) -> u64 {
        if self.real {
            return *self.real_answers.lock().unwrap_or_else(|p| p.into_inner());
        }
        self.lock().answers_left
    }

    /// Drops a file, as the queue would once its time is up.
    pub fn drop_file(&self, household: HouseholdId, address: FileAddress) {
        if self.real {
            let _ = self.read(|tx| {
                let mut state = tx
                    .household(&household)?
                    .ok_or(MailboxError::UnknownHousehold)?;
                if let Some(meta) = tx.file_meta(&household, &address)? {
                    tx.drop_file(&household, &address)?;
                    state.used_bytes = state.used_bytes.saturating_sub(meta.size);
                    tx.put_household(&state)?;
                }
                Ok(())
            });
            return;
        }
        self.lock().dropped_files.insert((household, address));
    }

    /// The files wanted in a household.
    pub fn files_wanted(&self, household: &HouseholdId) -> Vec<FileAddress> {
        if self.real {
            return self
                .real_queue(household)
                .files_wanted
                .iter()
                .map(|(a, _)| *a)
                .collect();
        }
        self.lock()
            .files_wanted
            .get(household)
            .cloned()
            .unwrap_or_default()
    }

    fn read<T>(
        &self,
        f: impl FnOnce(&mut dyn Tx) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        let mut f = Some(f);
        let mut storage = self.storage.clone();
        storage.transact(&mut |tx| (f.take().ok_or_else(|| bad("once"))?)(tx))
    }

    fn list(&self, household: &HouseholdId) -> Result<(MemberList, u64), MailboxError> {
        let state = self
            .read(|tx| Ok(tx.household(household)?))?
            .ok_or(MailboxError::UnknownHousehold)?;
        Ok((state.list, state.last_number))
    }

    fn items(&self, household: &HouseholdId, after: u64) -> Result<Vec<Delivery>, MailboxError> {
        Ok(self
            .read(|tx| Ok(tx.items_after(household, after, usize::MAX, u64::MAX)?))?
            .items)
    }

    /// The asking device, if it's on the household's list now and signed the request.
    fn member<R: Request>(
        &self,
        household: &HouseholdId,
        r: &Authed<R>,
    ) -> Result<(MemberList, u64), MailboxError> {
        if !self.lock().knows_queue {
            return Err(MailboxError::UnknownRequest {
                path: R::PATH.into(),
            });
        }
        let (list, last) = self.list(household)?;
        let m = list
            .current_member(&r.auth.device)
            .map_err(|_| MailboxError::NotAMember)?;
        r.verify(&m.signing_key, self.clock.now())
            .map_err(MailboxError::from)?;
        Ok((list, last))
    }

    fn waiting_copies(s: &State, household: &HouseholdId) -> usize {
        s.invite_copies
            .values()
            .filter(|c| c.household == *household)
            .count()
            + s.wanted.get(household).map_or(0, |w| {
                w.iter()
                    .filter(|w| w.answer.is_some() || !w.answers.is_empty())
                    .count()
            })
    }

    /// A device's position: what it said, else where it started (the invite copy's, or its join number).
    fn position_of(
        &self,
        s: &State,
        household: &HouseholdId,
        m: &homefellow_protocol::Member,
    ) -> u64 {
        if let Some(p) = s.positions.get(&(*household, m.device)) {
            return *p;
        }
        let copy = s
            .invite_copies
            .values()
            .find(|c| c.joined == Some(m.device))
            .and_then(|c| c.copy.position());
        copy.unwrap_or(m.joined_at)
    }

    /// Drops what may be dropped now.
    pub fn prune(&self) {
        if self.real {
            // Every household tidied until nothing is left to do now, a bounded number of rounds.
            for _ in 0..1000 {
                if self.service.tidy_round(1000) == 0 {
                    break;
                }
            }
            return;
        }
        let now = self.clock.now();
        let households: Vec<HouseholdId> = self
            .lock()
            .positions
            .keys()
            .map(|(h, _)| *h)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        for h in households {
            let _ = self.prune_household(&h, now);
        }
        // Copies a day old go.
        let mut s = self.lock();
        s.invite_copies
            .retain(|_, c| now.as_millis() - c.left_at.as_millis() < COPY_TTL_MS);
        for w in s.wanted.values_mut() {
            w.retain(|w| now < w.expires);
        }
    }

    fn prune_household(&self, household: &HouseholdId, now: Moment) -> Result<(), MailboxError> {
        let (list, _) = self.list(household)?;
        let items = self.items(household, self.held_after(household))?;
        let mut s = self.lock();
        let Some(settings) = s.settings else {
            return Ok(());
        };
        // Unacknowledged devices still hold back grace-period pruning (their position starts at `joined_at`),
        // but never pin bundles past `limit_ms` (the limit clock always runs from `d.received`).
        // When everyone current had stored each number: noted now for what is newly stored by all.
        let least = list
            .members
            .iter()
            .filter(|m| m.removed_at.is_none())
            .map(|m| self.position_of(&s, household, m))
            .min()
            .unwrap_or(0);
        let stored = s.stored_by_all.entry(*household).or_default();
        for d in &items {
            if d.number <= least {
                stored.entry(d.number).or_insert(now);
            }
        }
        // Only a waiting copy pins what comes after it.
        let pinned_below = s
            .invite_copies
            .values()
            .filter(|c| c.household == *household)
            .filter_map(|c| c.copy.position())
            .chain(
                s.wanted
                    .get(household)
                    .into_iter()
                    .flatten()
                    .filter_map(|w| w.answer.as_ref().and_then(|a| a.position())),
            )
            .min();
        let mut held = s.held_after.get(household).copied().unwrap_or(0);
        for d in &items {
            let bundle = matches!(d.item, DeliveryItem::Bundle { .. });
            // Membership changes are kept for good; the number moves past each bundle dropped.
            if bundle {
                let by_all = s
                    .stored_by_all
                    .get(household)
                    .and_then(|m| m.get(&d.number))
                    .copied();
                let pinned = pinned_below.is_some_and(|p| d.number > p);
                if !settings.may_drop(d.received, by_all, pinned, now) {
                    break;
                }
                held = d.number;
            }
        }
        s.held_after.insert(*household, held);
        Ok(())
    }

    fn too_far(&self, household: &HouseholdId, after: u64) -> Result<(), MailboxError> {
        let held = self.held_after(household);
        if after < held {
            let (_, last) = self.list(household)?;
            return Err(MailboxError::TooFarBehind {
                held_after: held,
                last,
            });
        }
        Ok(())
    }
}

impl Mailbox for Queue {
    fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
        if self.real {
            return self.service.start(r);
        }
        self.service.start(r)
    }
    fn join(&self, r: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        if self.real {
            return self.service.join(r);
        }
        let got = self.service.join(r)?;
        let ticket = r.body.ticket.hash();
        let device = r.body.keys.device;
        let mut s = self.lock();
        if let Some(c) = s.invite_copies.get_mut(&ticket) {
            if c.copy.complete {
                c.joined = Some(device);
            } else {
                s.invite_copies.remove(&ticket);
            }
        }
        Ok(got)
    }
    fn leave_invite(&self, r: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        if self.real {
            return self.service.leave_invite(r);
        }
        self.service.leave_invite(r)
    }
    fn remove_device(&self, r: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        if self.real {
            return self.service.remove_device(r);
        }
        self.service.remove_device(r)
    }
    fn read_members(&self, r: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        if self.real {
            return self.service.read_members(r);
        }
        self.service.read_members(r)
    }
    fn collect_keys(&self, r: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        if self.real {
            return self.service.collect_keys(r);
        }
        self.service.collect_keys(r)
    }
    fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        if self.real {
            return self.service.send_bundle(r);
        }
        self.service.send_bundle(r)
    }
    fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        if self.real {
            return self.service.collect(r);
        }
        self.prune();
        self.too_far(&r.request.household, r.request.after)?;
        self.service.collect(r)
    }
    fn put_file(&self, r: &Authed<PutFile>) -> Result<Done, MailboxError> {
        if self.real {
            return self.service.put_file(r);
        }
        let done = self.service.put_file(r)?;
        let mut s = self.lock();
        let key = (r.request.household, r.request.address);
        s.dropped_files.remove(&key);
        if let Some(w) = s.files_wanted.get_mut(&r.request.household) {
            w.retain(|a| *a != r.request.address);
        }
        Ok(done)
    }
    fn get_file(&self, r: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        if self.real {
            return self.service.get_file(r);
        }
        if self
            .lock()
            .dropped_files
            .contains(&(r.request.household, r.request.address))
        {
            return Err(MailboxError::NotFound);
        }
        self.service.get_file(r)
    }
    fn set_wake(&self, r: &Authed<SetWake>) -> Result<Done, MailboxError> {
        if self.real {
            return self.service.set_wake(r);
        }
        self.service.set_wake(r)
    }
    fn set_recovery(&self, r: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        if self.real {
            return self.service.set_recovery(r);
        }
        self.service.set_recovery(r)
    }
    fn lookup_recovery(&self, r: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        if self.real {
            return self.service.lookup_recovery(r);
        }
        self.service.lookup_recovery(r)
    }
    fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        if self.real {
            return self.service.use_recovery(r);
        }
        self.service.use_recovery(r)
    }

    fn acknowledge(&self, r: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        if self.real {
            self.real_knows(Acknowledge::PATH)?;
            return self.service.acknowledge(r);
        }
        let h = r.request.household;
        let (_, last) = self.member(&h, r)?;
        if r.request.through > last {
            return Err(bad("past the household's last number"));
        }
        let mut s = self.lock();
        let p = s.positions.entry((h, r.auth.device)).or_insert(0);
        *p = (*p).max(r.request.through);
        // The copy left with the invite it joined with, and the answers to its requests, have done their work.
        s.invite_copies
            .retain(|_, c| c.joined != Some(r.auth.device));
        if let Some(w) = s.wanted.get_mut(&h) {
            w.retain(|w| !(w.device == r.auth.device && w.fetched));
        }
        Ok(Done {})
    }
    fn read_membership(&self, r: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        if self.real {
            self.real_knows(ReadMembership::PATH)?;
            return self.service.read_membership(r);
        }
        let h = r.request.household;
        // A recovering device is on the list already (admitted), like any other.
        self.member(&h, r)?;
        let items = self
            .items(&h, r.request.after)?
            .into_iter()
            .filter(|d| !matches!(d.item, DeliveryItem::Bundle { .. }))
            .collect();
        Ok(Collected {
            items,
            more: false,
            has_wanted: None,
            holding_back: None,
        })
    }
    fn put_invite_copy(&self, r: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        if self.real {
            self.real_knows(PutInviteCopy::PATH)?;
            return self.service.put_invite_copy(r);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        let invite = self
            .read(|tx| Ok(tx.invite(&r.request.ticket_hash)?))?
            .ok_or(MailboxError::UnknownTicket)?;
        if invite.household != h || invite.invite.authorisation.signer != r.auth.device {
            return Err(MailboxError::UnknownTicket);
        }
        if invite.used_by.is_some() {
            return Err(MailboxError::TicketUsed);
        }
        let now = self.clock.now();
        if invite.invite.authorisation.body.is_expired(now) {
            return Err(MailboxError::Expired);
        }
        let limit = self.copy_limit;
        let mut s = self.lock();
        if !s.invite_copies.contains_key(&r.request.ticket_hash)
            && Self::waiting_copies(&s, &h) >= MAX_WAITING_COPIES
        {
            return Err(MailboxError::Full);
        }
        let (ticket, by) = (r.request.ticket_hash, r.auth.device);
        let c = s
            .invite_copies
            .entry(r.request.ticket_hash)
            .or_insert_with(|| InviteCopy {
                household: h,
                copy: Parts::default(),
                left_at: now,
                joined: None,
            });
        c.copy.put(&r.request.part, limit, |hd| {
            hd.household == h && hd.made_by == by && matches!(&hd.seal, homefellow_protocol::copy::CopySeal::Invite { ticket_hash } if *ticket_hash == ticket)
        })?;
        Ok(Done {})
    }
    fn get_invite_copy(&self, r: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        if self.real {
            self.real_knows(GetInviteCopy::PATH)?;
            return self.service.get_invite_copy(r);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        let s = self.lock();
        let c = s
            .invite_copies
            .values()
            .find(|c| c.household == h && c.joined == Some(r.auth.device))
            .ok_or(MailboxError::NotFound)?;
        c.copy.get(r.request.index)
    }
    fn want_copy(&self, r: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        if self.real {
            self.real_knows(WantCopy::PATH)?;
            return self.service.want_copy(r);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        if !gaps_ok(&r.request.gaps) {
            return Err(bad("gaps"));
        }
        let now = self.clock.now();
        let mut s = self.lock();
        let list = s.wanted.entry(h).or_default();
        list.retain(|w| now < w.expires);
        if let Some(w) = list
            .iter()
            .find(|w| w.device == r.auth.device && w.answer.is_none())
        {
            let out = CopyWanted {
                request: w.request.clone(),
                device: None,
                expires: w.expires,
                gaps: vec![],
            };
            if let Some(w) = list
                .iter_mut()
                .find(|w| w.device == r.auth.device && w.answer.is_none())
            {
                w.gaps = r.request.gaps.clone();
            }
            return Ok(out);
        }
        let expires = now.plus_millis(COPY_TTL_MS).map_err(|_| bad("time"))?;
        let request = RowId::random();
        list.push(Want {
            request: request.clone(),
            device: r.auth.device,
            expires,
            answers: BTreeMap::new(),
            answer: None,
            gaps: r.request.gaps.clone(),
            fetched: false,
        });
        Ok(CopyWanted {
            request,
            device: None,
            expires,
            gaps: vec![],
        })
    }
    fn read_wanted(&self, r: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        if self.real {
            self.real_knows(ReadWanted::PATH)?;
            return self.service.read_wanted(r);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        let now = self.clock.now();
        let s = self.lock();
        let copies = s
            .wanted
            .get(&h)
            .into_iter()
            .flatten()
            .filter(|w| w.answer.is_none() && now < w.expires && w.device != r.auth.device)
            .map(|w| CopyWanted {
                request: w.request.clone(),
                device: Some(w.device),
                expires: w.expires,
                gaps: w.gaps.clone(),
            })
            .collect();
        Ok(Wanted {
            copies,
            files: s.files_wanted.get(&h).cloned().unwrap_or_default(),
            holding_back: vec![],
        })
    }
    fn put_wanted_copy(&self, r: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        if self.real {
            self.real_knows(PutWantedCopy::PATH)?;
            let before = self
                .real_queue(&r.request.household)
                .wants
                .iter()
                .filter(|w| w.answer.is_some())
                .count();
            let done = self.service.put_wanted_copy(r)?;
            if self
                .real_queue(&r.request.household)
                .wants
                .iter()
                .filter(|w| w.answer.is_some())
                .count()
                > before
            {
                *self.real_answers.lock().unwrap_or_else(|p| p.into_inner()) += 1;
            }
            return Ok(done);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        let now = self.clock.now();
        let limit = self.copy_limit;
        let mut s = self.lock();
        let waiting = Self::waiting_copies(&s, &h);
        let want = s
            .wanted
            .get_mut(&h)
            .and_then(|l| l.iter_mut().find(|w| w.request == r.request.request))
            .ok_or(MailboxError::Expired)?;
        if now >= want.expires {
            return Err(MailboxError::Expired);
        }
        if want.answer.is_some() {
            return Err(MailboxError::AlreadyExists);
        }
        if want.answers.is_empty() && waiting >= MAX_WAITING_COPIES {
            return Err(MailboxError::Full);
        }
        let (asking, by) = (want.device, r.auth.device);
        let parts = want.answers.entry(r.auth.device).or_default();
        parts.put(&r.request.part, limit, |hd| {
            hd.household == h && hd.made_by == by && matches!(&hd.seal, homefellow_protocol::copy::CopySeal::Device { device, .. } if *device == asking)
        })?;
        if parts.complete {
            want.answer = Some(parts.clone());
            want.answers.clear();
            s.answers_left += 1;
        }
        Ok(Done {})
    }
    fn get_wanted_copy(&self, r: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        if self.real {
            self.real_knows(GetWantedCopy::PATH)?;
            return self.service.get_wanted_copy(r);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        let now = self.clock.now();
        let mut s = self.lock();
        let list = s.wanted.get_mut(&h).ok_or(MailboxError::NotFound)?;
        let Some(at) = list
            .iter()
            .position(|w| w.request == r.request.request && w.device == r.auth.device)
        else {
            return Err(MailboxError::Expired);
        };
        if now >= list[at].expires {
            list.remove(at);
            return Err(MailboxError::Expired);
        }
        // Kept until the asking device, having fetched the last part, acknowledges: a fetch cut off can be made again.
        let part = list[at]
            .answer
            .as_ref()
            .ok_or(MailboxError::NotFound)?
            .get(r.request.index)?;
        if part.last {
            list[at].fetched = true;
        }
        Ok(part)
    }
    fn cancel_invite(&self, r: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        if self.real {
            self.real_knows(CancelInvite::PATH)?;
            return self.service.cancel_invite(r);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        let ticket = r.request.ticket_hash;
        let device = r.auth.device;
        let mut storage = self.storage.clone();
        storage.transact(&mut |tx| {
            let invite = tx.invite(&ticket)?.ok_or(MailboxError::NotFound)?;
            if invite.household != h
                || invite.invite.authorisation.signer != device
                || invite.used_by.is_some()
            {
                return Err(MailboxError::NotFound);
            }
            tx.delete_invite(&ticket)?;
            Ok(())
        })?;
        self.lock().invite_copies.remove(&ticket);
        Ok(Done {})
    }
    fn want_file(&self, r: &Authed<WantFile>) -> Result<Done, MailboxError> {
        if self.real {
            self.real_knows(WantFile::PATH)?;
            return self.service.want_file(r);
        }
        let h = r.request.household;
        self.member(&h, r)?;
        let now = self.clock.now();
        let mut s = self.lock();
        let until: Vec<(FileAddress, Moment)> = s
            .files_wanted_until
            .iter()
            .filter(|((hh, _), _)| *hh == h)
            .map(|((_, a), t)| (*a, *t))
            .collect();
        let gone: Vec<FileAddress> = until
            .iter()
            .filter(|(_, t)| now >= *t)
            .map(|(a, _)| *a)
            .collect();
        let w = s.files_wanted.entry(h).or_default();
        w.retain(|a| !gone.contains(a));
        if w.contains(&r.request.address) {
            return Ok(Done {});
        }
        if w.len() >= MAX_WANTED_FILES {
            return Err(MailboxError::Full);
        }
        w.push(r.request.address);
        let expires = now.plus_millis(DAY_MS).map_err(|_| bad("time"))?;
        s.files_wanted_until.insert((h, r.request.address), expires);
        Ok(Done {})
    }
}
