//! The mailbox's rules (formats sections 9 to 11), each written over one storage transaction. Every membership
//! change is applied with the protocol crate's own `MemberList::apply`, so a device that checks the list
//! always agrees with the mailbox.
//!
//! [`MailboxService`](crate::MailboxService) runs them in process and behind the plain server. A host that runs
//! them itself (the Cloudflare Worker) calls them the same way: [`authenticate`] in one transaction, then
//! [`tidy`] and the request's rule in a second, each transaction kept only if its rule succeeds. A rule that
//! stores something for the household notes the wake addresses to ring in the [`Ctx`]; the host rings them
//! once the transaction is kept, off the request's path.
//!
//! The queue (formats sections 14 to 18: positions, what is dropped and when, copies at the mailbox, files
//! wanted, waking) is in [`queue`] and [`copies`].

mod copies;
mod queue;

use std::cell::RefCell;

pub use copies::{
    cancel_invite, get_invite_copy, get_wanted_copy, put_invite_copy, put_wanted_copy, read_wanted,
    want_copy, want_file,
};
pub use queue::{acknowledge, read_membership, tidy, wake_relay_allowed, Tidied};

use homefellow_protocol::keys::{TicketHash, NONCE_BYTES};
use homefellow_protocol::mailbox::{
    wake_address_ok, Acknowledge, Authed, CancelInvite, CollectAfter, CollectKeys, Collected,
    CollectedKeys, Delivery, DeliveryItem, Done, GetFile, GetInviteCopy, GetWantedCopy,
    JoinRequest, JoinResponse, LeaveInvite, LookupRecovery, PutFile, PutInviteCopy, PutWantedCopy,
    QueueSettings, ReadMembers, ReadMembership, ReadWanted, Receipt, RecoveryLookup,
    RecoveryResponse, RemoveRequest, Request, RequestAuth, SealedFile, SendBundle,
    SetRecoveryRequest, SetWake, StartRequest, UseRecoveryRequest, WantCopy, WantFile, WatchAuth,
    MAX_WAKE_ADDRESS,
};
use homefellow_protocol::membership::{Admission, INVITE_LIFETIME_MS};
use homefellow_protocol::{
    canonical, DeviceId, HouseholdId, MailboxError, Member, MemberList, MembershipError, Moment,
};

use crate::storage::{
    FileMeta, HouseholdState, QueueState, RecoveryState, StoredInvite, StoredItem, Tx,
};
use crate::Config;

/// The poly1305 tag that ends every sealed file.
const TAG_BYTES: usize = 16;

/// What every rule needs besides the transaction: the mailbox's time for this request and its limits, and
/// where a rule notes the wake addresses to ring and live watchers to poke once its transaction is kept.
pub struct Ctx<'a> {
    /// The mailbox's time for this request.
    pub now: Moment,
    /// The mailbox's limits.
    pub config: &'a Config,
    /// How long bundles and files are kept: the configuration's, unless the host says otherwise.
    pub queue: QueueSettings,
    rings: RefCell<Vec<String>>,
    /// Devices to exclude when poking live watchers (each entry means "poke every device except this one").
    pokes: RefCell<Vec<Option<DeviceId>>>,
    /// Devices removed in this transaction (whose live watch sockets must be closed with 4003).
    removed: RefCell<Vec<DeviceId>>,
}

impl<'a> Ctx<'a> {
    /// The context for one request at `now`.
    pub fn new(now: Moment, config: &'a Config) -> Self {
        Ctx {
            now,
            config,
            queue: config.queue(),
            rings: RefCell::new(Vec::new()),
            pokes: RefCell::new(Vec::new()),
            removed: RefCell::new(Vec::new()),
        }
    }
    /// The same context keeping bundles and files by `queue` instead of the configuration's settings.
    pub fn with_queue(mut self, queue: QueueSettings) -> Self {
        self.queue = queue;
        self
    }
    /// Notes addresses to ring, each once.
    fn ring(&self, addresses: impl IntoIterator<Item = String>) {
        let mut rings = self.rings.borrow_mut();
        for a in addresses {
            if !rings.contains(&a) {
                rings.push(a);
            }
        }
    }
    /// Notes that live watchers (everyone except `except`) should be poked once the transaction is kept.
    pub(super) fn note_poke(&self, except: Option<DeviceId>) {
        let mut pokes = self.pokes.borrow_mut();
        if !pokes.contains(&except) {
            pokes.push(except);
        }
    }
    /// Notes that `device` was removed in this transaction so its live watch sockets can be closed.
    pub(super) fn note_removed(&self, device: DeviceId) {
        let mut removed = self.removed.borrow_mut();
        if !removed.contains(&device) {
            removed.push(device);
        }
    }
    /// The addresses noted, emptied: what the host rings once the transaction is kept, and forgets if not.
    pub fn take_rings(&self) -> Vec<String> {
        std::mem::take(&mut *self.rings.borrow_mut())
    }
    /// The live-watcher pokes noted, emptied: what the host broadcasts once the transaction is kept.
    pub fn take_pokes(&self) -> Vec<Option<DeviceId>> {
        std::mem::take(&mut *self.pokes.borrow_mut())
    }
    /// The removed devices noted, emptied: whose live watch sockets the host closes once the transaction is kept.
    pub fn take_removed(&self) -> Vec<DeviceId> {
        std::mem::take(&mut *self.removed.borrow_mut())
    }
}

/// The household an authenticated request is for, as the request names it.
pub trait ForHousehold {
    /// The household it names.
    fn household(&self) -> HouseholdId;
}

macro_rules! for_household {
    ($($t:ty => |$r:ident| $e:expr;)*) => {
        $(impl ForHousehold for $t {
            fn household(&self) -> HouseholdId {
                let $r = self;
                $e
            }
        })*
    };
}

for_household! {
    LeaveInvite => |r| r.authorisation.body.household;
    RemoveRequest => |r| r.remove.body.household;
    ReadMembers => |r| r.household;
    CollectKeys => |r| r.household;
    SendBundle => |r| r.bundle.household;
    CollectAfter => |r| r.household;
    PutFile => |r| r.household;
    GetFile => |r| r.household;
    SetWake => |r| r.household;
    SetRecoveryRequest => |r| r.set.body.household;
    Acknowledge => |r| r.household;
    ReadMembership => |r| r.household;
    PutInviteCopy => |r| r.household;
    GetInviteCopy => |r| r.household;
    WantCopy => |r| r.household;
    ReadWanted => |r| r.household;
    PutWantedCopy => |r| r.household;
    GetWantedCopy => |r| r.household;
    WantFile => |r| r.household;
    CancelInvite => |r| r.household;
}

fn bad(message: &str) -> MailboxError {
    MailboxError::BadRequest {
        message: message.to_owned(),
    }
}

fn load(tx: &mut dyn Tx, household: &HouseholdId) -> Result<HouseholdState, MailboxError> {
    tx.household(household)?
        .ok_or(MailboxError::UnknownHousehold)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A membership change that doesn't check out, as the refusal a device can act on.
fn refusal(e: MembershipError, list: &MemberList) -> MailboxError {
    use MembershipError as M;
    match e {
        M::AlreadyMember => MailboxError::AlreadyExists,
        M::SignerUnknown | M::SignerRemoved => MailboxError::NotAMember,
        M::SignerNotAdult => MailboxError::ChildDevice,
        M::BadSignature | M::BadKeysSignature => MailboxError::BadSignature,
        M::FromALaterList | M::StaleList => MailboxError::StaleList {
            current: list.version,
        },
        M::Expired => MailboxError::Expired,
        M::NoRecoveryKey => MailboxError::UnknownHousehold,
        // Waiting invites are deleted when the key changes, so the mailbox can't tell this from no invite.
        M::InviteCancelled => MailboxError::UnknownTicket,
        M::InviteUsed => MailboxError::TicketUsed,
        other => MailboxError::BadRequest {
            message: other.to_string(),
        },
    }
}

/// The next number in the household's count, and its stamp: the mailbox's time, never earlier than the last
/// stamp, so stamps rise with numbers even if the system clock steps back.
fn next(state: &HouseholdState, now: Moment) -> Result<(u64, Moment), MailboxError> {
    let number = state
        .last_number
        .checked_add(1)
        .filter(|n| canonical::is_safe_count(*n))
        .ok_or(MailboxError::Full)?;
    Ok((number, now.max(state.last_received)))
}

/// Stores a numbered item and moves the household's count on. The caller writes the household afterwards.
fn record(
    tx: &mut dyn Tx,
    state: &mut HouseholdState,
    delivery: Delivery,
    size: u64,
) -> Result<(), MailboxError> {
    let fingerprint = match &delivery.item {
        DeliveryItem::Bundle { bundle } => Some(bundle.fingerprint()?),
        _ => None,
    };
    tx.append(
        &state.list.household,
        &StoredItem {
            delivery: delivery.clone(),
            size,
            fingerprint,
        },
    )?;
    state.last_number = delivery.number;
    state.last_received = delivery.received;
    state.used_bytes = state.used_bytes.saturating_add(size);
    Ok(())
}

fn json_size<T: serde::Serialize>(t: &T) -> u64 {
    serde_json::to_vec(t)
        .map(|v| v.len() as u64)
        .unwrap_or(u64::MAX)
}

fn check_room(state: &HouseholdState, config: &Config, size: u64) -> Result<(), MailboxError> {
    if state.used_bytes.saturating_add(size) > config.max_household_bytes {
        return Err(MailboxError::Full);
    }
    Ok(())
}

fn adult(state: &HouseholdState, device: &DeviceId) -> Result<Member, MailboxError> {
    let m = state
        .list
        .current_member(device)
        .map_err(|_| MailboxError::NotAMember)?;
    if !m.adult {
        return Err(MailboxError::ChildDevice);
    }
    Ok(m.clone())
}

/// Shared authentication logic for signed POST requests and `GET /v1/watch` upgrades.
fn authenticate_auth(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    household: HouseholdId,
    auth: &RequestAuth,
    verify: impl FnOnce(
        &homefellow_protocol::keys::VerifyingKey,
        Moment,
    ) -> Result<(), homefellow_protocol::Error>,
) -> Result<DeviceId, MailboxError> {
    let mut state = load(tx, &household)?;
    let device = auth.device;
    let member = state
        .list
        .current_member(&device)
        .map_err(|_| MailboxError::NotAMember)?;
    verify(&member.signing_key, ctx.now)?;
    let now = ctx.now.as_millis();
    let at = auth.at.as_millis();
    let window = ctx.config.skew_limit();
    // Moments lie within years 0000-9999, so this can't overflow.
    if !(-window..=window).contains(&(now - at)) {
        return Err(MailboxError::StaleRequest {
            mailbox_time: ctx.now,
        });
    }
    let mut seen = tx.nonces(&household, &device)?;
    // The window's lower edge is measured from the latest time this device was heard, which never goes back:
    // a nonce is forgotten only once a request signed at its time is refused by that edge, whatever the
    // mailbox's clock does afterwards.
    seen.high = seen.high.max(now);
    let low = seen.high - window;
    if at < low {
        return Err(MailboxError::StaleRequest {
            mailbox_time: ctx.now,
        });
    }
    seen.seen.retain(|(t, _)| *t >= low);
    let nonce = hex(&auth.nonce);
    if seen.seen.iter().any(|(_, n)| *n == nonce) {
        return Err(MailboxError::StaleRequest {
            mailbox_time: ctx.now,
        });
    }
    // Bounded per device: when full, the new request waits rather than an old nonce being forgotten early,
    // until the oldest kept leaves the window.
    if seen.seen.len() >= ctx.config.nonces_per_device.max(1) {
        let oldest = seen.seen.iter().map(|(t, _)| *t).min().unwrap_or(at);
        let retry_after =
            Moment::from_millis(oldest.saturating_add(window).saturating_add(1)).unwrap_or(ctx.now);
        return Err(MailboxError::TooManyTries {
            retry_after: retry_after.max(ctx.now),
        });
    }
    seen.seen.push((at, nonce));
    tx.put_nonces(&household, &device, &seen)?;
    // Its first signed request shows a joined device got its package, so the used invite can go.
    if let Some(ticket) = state.pending_welcome.remove(&device) {
        tx.delete_invite(&ticket)?;
        tx.put_household(&state)?;
    }
    Ok(device)
}

/// The first step of every authenticated request, in its own transaction so a replay is remembered even when
/// the request itself is refused: the device belongs, its signature checks, the request is within the window
/// of the mailbox's clock, and its nonce hasn't been seen.
pub fn authenticate<R: Request + ForHousehold>(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    authed: &Authed<R>,
) -> Result<(), MailboxError> {
    authenticate_auth(
        tx,
        ctx,
        authed.request.household(),
        &authed.auth,
        |k, now| authed.verify(k, now).map(|_| ()),
    )?;
    Ok(())
}

/// Authenticates a `GET /v1/watch` WebSocket upgrade with the same membership, signature, clock-skew, and
/// single-use nonce rules as any signed request.
pub fn authenticate_watch(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    watch: &WatchAuth,
) -> Result<DeviceId, MailboxError> {
    authenticate_auth(tx, ctx, watch.household, &watch.auth, |k, now| {
        watch.verify(k, now)
    })
}

/// Starts a household: the first device is the first adult, at number 1.
pub fn start(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    request: &StartRequest,
) -> Result<MemberList, MailboxError> {
    request.verify_self()?;
    let body = &request.body;
    if tx.household(&body.household)?.is_some() {
        return Err(MailboxError::AlreadyExists);
    }
    if tx.household_count()? >= ctx.config.max_households {
        return Err(MailboxError::Full);
    }
    let member = Member {
        device: body.keys.device,
        signing_key: body.keys.signing_key,
        sealing_key: body.keys.sealing_key.clone(),
        adult: true,
        joined_at: 1,
        removed_at: None,
    };
    let list = MemberList::start(body.household, member.clone());
    let mut state = HouseholdState {
        list: list.clone(),
        last_number: 0,
        last_received: ctx.now,
        used_bytes: 0,
        last_entry: Default::default(),
        recovery: None,
        pending_welcome: Default::default(),
        last_heads: Default::default(),
    };
    let delivery = Delivery {
        number: 1,
        received: ctx.now,
        item: DeliveryItem::Started { member },
    };
    let size = json_size(&delivery);
    record(tx, &mut state, delivery, size)?;
    tx.put_household(&state)?;
    // The first device starts at its own start.
    let mut q = QueueState::default();
    q.positions.insert(body.keys.device, 1);
    queue::note_positions(&mut q, &state.list, ctx.now);
    tx.put_queue(&body.household, &q)?;
    Ok(list)
}

/// Joins with a ticket: the invite is found by the ticket's hash, the join is applied, and the welcome package
/// is handed back and deleted.
pub fn join(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    request: &JoinRequest,
) -> Result<JoinResponse, MailboxError> {
    request.verify_self()?;
    let body = &request.body;
    let mut state = load(tx, &body.household)?;
    let hash = body.ticket.hash();
    if state.list.used_invites.contains(&hash) {
        return join_again(tx, ctx, &state, &hash, request);
    }
    let invite = tx
        .invite(&hash)?
        .filter(|i| i.household == body.household)
        .ok_or(MailboxError::UnknownTicket)?;
    if invite.used_by.is_some() {
        return Err(MailboxError::TicketUsed);
    }
    let (number, stamp) = next(&state, ctx.now)?;
    let authorisation = invite.invite.authorisation.clone();
    // Checked with the stamp, as every device's `verify_join` will.
    if authorisation.body.is_expired(stamp) {
        return Err(MailboxError::Expired);
    }
    room_for_a_device(&state, ctx.config)?;
    let member = Member {
        device: body.keys.device,
        signing_key: body.keys.signing_key,
        sealing_key: body.keys.sealing_key.clone(),
        adult: authorisation.body.adult,
        joined_at: number,
        removed_at: None,
    };
    let admission = Admission::Invite {
        authorisation: authorisation.clone(),
        keys_signature: body.keys_signature,
    };
    let delivery = Delivery {
        number,
        received: stamp,
        item: DeliveryItem::Joined { member, admission },
    };
    state.list = state
        .list
        .apply(&delivery)
        .map_err(|e| refusal(e, &state.list))?;
    let size = json_size(&delivery);
    record(tx, &mut state, delivery, size)?;
    state.pending_welcome.insert(body.keys.device, hash);
    // It starts from the invite's copy, if one was left whole; else from its own join.
    let start = copies::joined_with(tx, &mut state, &hash, body.keys.device)?.unwrap_or(number);
    let mut q = queue::load_queue(tx, &body.household)?;
    q.positions.insert(body.keys.device, start);
    queue::note_positions(&mut q, &state.list, ctx.now);
    tx.put_queue(&body.household, &q)?;
    tx.put_household(&state)?;
    let welcome = invite.invite.welcome.clone();
    tx.put_invite(
        &hash,
        &StoredInvite {
            used_by: Some(body.keys.device),
            ..invite
        },
    )?;
    queue::ring_others(tx, ctx, &state.list, Some(body.keys.device))?;
    Ok(JoinResponse {
        welcome,
        members: state.list,
    })
}

/// The same join again, its answer lost on the way: the same device, with the same keys, before its first signed
/// request and before the invite expires, gets the same package. Any other device gets the used-ticket refusal.
fn join_again(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    state: &HouseholdState,
    hash: &TicketHash,
    request: &JoinRequest,
) -> Result<JoinResponse, MailboxError> {
    let keys = &request.body.keys;
    let Some(invite) = tx.invite(hash)? else {
        return Err(MailboxError::TicketUsed);
    };
    let same_keys = state
        .list
        .current_member(&keys.device)
        .is_ok_and(|m| m.signing_key == keys.signing_key && m.sealing_key == keys.sealing_key);
    if invite.used_by != Some(keys.device)
        || !same_keys
        || invite.invite.authorisation.body.is_expired(ctx.now)
    {
        return Err(MailboxError::TicketUsed);
    }
    Ok(JoinResponse {
        welcome: invite.invite.welcome,
        members: state.list.clone(),
    })
}

/// Whether one more device may join: a cap on those that belong now, and a larger one on all who ever joined,
/// so the member list stays bounded.
fn room_for_a_device(state: &HouseholdState, config: &Config) -> Result<(), MailboxError> {
    if state.list.current().count() >= config.max_devices
        || state.list.members.len() >= config.max_devices_ever
    {
        return Err(MailboxError::Full);
    }
    Ok(())
}

/// Leaves an invite from an adult's device, against the current list.
pub fn leave_invite(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &LeaveInvite,
) -> Result<Done, MailboxError> {
    let household = request.household();
    let mut state = load(tx, &household)?;
    adult(&state, &device)?;
    let signed = &request.authorisation;
    let auth = &signed.body;
    // Whoever signed it must be an adult's device that belongs now, as `verify_join` will check at the join.
    let signer = adult(&state, &signed.signer)?;
    signed.verify(&signer.signing_key)?;
    if auth.list_version != state.list.version {
        return Err(MailboxError::StaleList {
            current: state.list.version,
        });
    }
    if auth.is_expired(ctx.now) {
        return Err(MailboxError::Expired);
    }
    let latest = ctx
        .now
        .as_millis()
        .saturating_add(INVITE_LIFETIME_MS)
        .saturating_add(ctx.config.skew_limit());
    if auth.expires.as_millis() > latest {
        return Err(bad("an invite expires within a day"));
    }
    if state.list.used_invites.contains(&auth.ticket_hash) {
        return Err(MailboxError::TicketUsed);
    }
    if let Some(stored) = tx.invite(&auth.ticket_hash)? {
        // A fresh request can retry a lost receipt. Never replace the invite or extend its lifetime.
        if stored.household == household
            && stored.left_by == Some(device)
            && stored.used_by.is_none()
            && stored.invite == *request
        {
            return Ok(Done {});
        }
        return Err(MailboxError::AlreadyExists);
    }
    let size = request.welcome.0.len() as u64;
    if size > ctx.config.max_welcome_bytes {
        return Err(MailboxError::TooLarge {
            limit: ctx.config.max_welcome_bytes,
        });
    }
    if request.welcome.0.len() < NONCE_BYTES + TAG_BYTES {
        return Err(bad(
            "a sealed welcome package holds at least a nonce and a tag",
        ));
    }
    // An expired invite can never be used, so it goes rather than holding a place; so does a used one kept
    // for a lost answer, once expired.
    let mut waiting = 0;
    for ticket in tx.invites_of(&household)? {
        match tx.invite(&ticket)? {
            Some(i) if i.invite.authorisation.body.is_expired(ctx.now) => {
                tx.delete_invite(&ticket)?;
                copies::drop_invite_copy(tx, &mut state, &ticket)?;
                if let Some(d) = i.used_by {
                    state.pending_welcome.remove(&d);
                }
            }
            Some(i) if i.used_by.is_none() => waiting += 1,
            _ => {}
        }
    }
    if waiting >= ctx.config.max_waiting_invites {
        return Err(MailboxError::Full);
    }
    tx.put_invite(
        &auth.ticket_hash,
        &StoredInvite {
            household,
            invite: request.clone(),
            used_by: None,
            left_by: Some(device),
        },
    )?;
    tx.put_household(&state)?;
    Ok(Done {})
}

/// Removes a device in one step: marks it removed, moves the key number on, stores the new key sealed to each
/// remaining device and to the recovery key, and cancels every waiting invite.
pub fn remove_device(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &RemoveRequest,
) -> Result<MemberList, MailboxError> {
    let household = request.household();
    let mut state = load(tx, &household)?;
    adult(&state, &device)?;
    let target = request.body.device;
    let target_adult = state.list.current_member(&target).is_ok_and(|m| m.adult);
    // An adult's device goes only with a new recovery code, applied first and together (formats section 9).
    match &request.recovery {
        Some(set) => {
            if !target_adult {
                return Err(bad(
                    "a new recovery code goes with removing an adult's device",
                ));
            }
            apply_set_recovery(tx, ctx, &mut state, device, set, Some(target))?;
        }
        None if target_adult && state.recovery.is_some() => {
            return Err(bad("an adult's device is removed with a new recovery code"));
        }
        None => {}
    }
    if request.body.list_version != state.list.version {
        return Err(MailboxError::StaleList {
            current: state.list.version,
        });
    }
    // Waiting invites are cancelled; a used one kept for a lost answer stays, unless its device is the one going.
    let mut cancelled: Vec<TicketHash> = Vec::new();
    let mut gone: Vec<TicketHash> = Vec::new();
    for ticket in tx.invites_of(&household)? {
        match tx.invite(&ticket)?.and_then(|i| i.used_by) {
            None => cancelled.push(ticket),
            Some(d) if d == request.body.device => gone.push(ticket),
            Some(_) => {}
        }
    }
    let (number, stamp) = next(&state, ctx.now)?;
    let delivery = Delivery {
        number,
        received: stamp,
        item: DeliveryItem::Removed {
            remove: request.remove.clone(),
            cancelled_invites: cancelled.clone(),
        },
    };
    state.list = state
        .list
        .apply(&delivery)
        .map_err(|e| refusal(e, &state.list))?;
    for sealed in &request.body.sealed_keys {
        tx.add_sealed_key(&household, &sealed.device, &sealed.key)?;
    }
    if let (Some(key), Some(recovery)) = (&request.body.recovery_key, state.recovery.as_mut()) {
        recovery.keys.push(key.clone());
    }
    for ticket in cancelled.iter().chain(&gone) {
        tx.delete_invite(ticket)?;
        copies::drop_invite_copy(tx, &mut state, ticket)?;
    }
    let removed = request.body.device;
    state.pending_welcome.remove(&removed);
    // Its position stops counting, it's woken no more, and nothing it asked for or left is kept for it.
    let mut q = queue::load_queue(tx, &household)?;
    q.positions.remove(&removed);
    tx.clear_wake(&household, &removed)?;
    copies::forget_device(tx, &mut state, &mut q, &removed)?;
    // A removal is never refused for lack of room: it may be how a family shuts out a lost phone.
    let size = json_size(&delivery);
    record(tx, &mut state, delivery, size)?;
    queue::note_positions(&mut q, &state.list, ctx.now);
    tx.put_queue(&household, &q)?;
    tx.put_household(&state)?;
    ctx.note_removed(removed);
    queue::ring_others(tx, ctx, &state.list, Some(device))?;
    Ok(state.list)
}

/// Reads the member list.
pub fn read_members(tx: &mut dyn Tx, request: &ReadMembers) -> Result<MemberList, MailboxError> {
    Ok(load(tx, &request.household)?.list)
}

/// The household keys sealed to the asking device.
pub fn collect_keys(
    tx: &mut dyn Tx,
    device: DeviceId,
    request: &CollectKeys,
) -> Result<CollectedKeys, MailboxError> {
    Ok(CollectedKeys {
        keys: tx.sealed_keys(&request.household, &device)?,
    })
}

/// Stores a bundle and gives it the next number. The same bundle sent again gets the same number back.
pub fn send_bundle(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &SendBundle,
) -> Result<Receipt, MailboxError> {
    let bundle = &request.bundle;
    let mut state = load(tx, &bundle.household)?;
    if bundle.device != device {
        return Err(bad("a device sends only its own bundles"));
    }
    let size = bundle.to_bytes()?.len() as u64;
    let limit = ctx.config.bundle_limit();
    if size > limit {
        return Err(MailboxError::TooLarge { limit });
    }
    bundle.verify(&state.list, None)?;
    // Sent before, perhaps with the answer lost on the way: the same bundle gets the same number, stored once;
    // another bundle under the same numbers means the device's history has forked.
    if let Some(stored) = tx.bundle_by_first(&bundle.household, &device, bundle.first)? {
        if stored.last == bundle.last {
            if stored.fingerprint == bundle.fingerprint()? {
                return Ok(Receipt {
                    number: stored.number,
                    received: stored.received,
                });
            }
            return Err(MailboxError::DifferentBundle);
        }
    }
    // Its bytes may have been dropped: the head of the device's last bundle is kept for good (formats section 10).
    if let Some(head) = state.last_heads.get(&device) {
        if head.first == bundle.first && head.last == bundle.last {
            if head.fingerprint == hex(&bundle.fingerprint()?) {
                return Ok(Receipt {
                    number: head.number,
                    received: head.received,
                });
            }
            return Err(MailboxError::DifferentBundle);
        }
    }
    let current = state.list.key_number;
    if bundle.key_number == 0 || bundle.key_number > current {
        return Err(bad("sealed with a key the household doesn't have"));
    }
    if bundle.key_number < current {
        return Err(MailboxError::StaleKey { current });
    }
    // A gap or an overlap: say where this device's numbers stand, so it sends only what's missing.
    let last_stored = state.last_entry.get(&device).copied().unwrap_or(0);
    if Some(bundle.first) != last_stored.checked_add(1) {
        return Err(MailboxError::NumbersDontCarryOn { last_stored });
    }
    check_room(&state, ctx.config, size)?;
    let (number, stamp) = next(&state, ctx.now)?;
    state.last_entry.insert(device, bundle.last);
    state.last_heads.insert(
        device,
        crate::storage::LastHead {
            first: bundle.first,
            last: bundle.last,
            number,
            received: stamp,
            fingerprint: hex(&bundle.fingerprint()?),
        },
    );
    record(
        tx,
        &mut state,
        Delivery {
            number,
            received: stamp,
            item: DeliveryItem::Bundle {
                bundle: bundle.clone(),
            },
        },
        size,
    )?;
    tx.put_household(&state)?;
    queue::ring_others(tx, ctx, &state.list, Some(device))?;
    Ok(Receipt {
        number,
        received: stamp,
    })
}

/// Everything numbered after `after`, a page at a time; `too_far_behind` if some of it has been dropped.
/// If `ack_through` is set, acknowledges through that number in the same transaction first.
pub fn collect(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &CollectAfter,
) -> Result<Collected, MailboxError> {
    if let Some(through) = request.ack_through {
        queue::apply_acknowledge(tx, ctx, &request.household, device, through)?;
    }
    let state = load(tx, &request.household)?;
    let q = queue::load_queue(tx, &request.household)?;
    if request.after < q.held_after {
        // With the household's last number, which `held_after` never passes, so the device can bound the claim.
        let last = state.last_number;
        return Err(MailboxError::TooFarBehind {
            held_after: q.held_after.min(last),
            last,
        });
    }
    let page = tx.items_after(
        &request.household,
        request.after,
        ctx.config.collect_max_items.max(1),
        ctx.config.collect_max_bytes,
    )?;
    let has_wanted = Some(copies::has_wanted_for(&state, &q, device, ctx.now));
    let holding_back = Some(copies::holding_back_list(tx, &state, &q)?);
    Ok(Collected {
        items: page.items,
        more: page.more,
        has_wanted,
        holding_back,
    })
}

/// Stores a sealed file at its address. Storing the same address again keeps the first and counts once, and
/// says the device holds it. A note that the file is wanted goes.
pub fn put_file(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &PutFile,
) -> Result<Done, MailboxError> {
    let mut state = load(tx, &request.household)?;
    let SealedFile { key_number, sealed } = &request.file;
    let size = sealed.len() as u64;
    if size > ctx.config.max_file_bytes {
        return Err(MailboxError::TooLarge {
            limit: ctx.config.max_file_bytes,
        });
    }
    if sealed.len() < NONCE_BYTES + TAG_BYTES {
        return Err(bad("a sealed file holds at least a nonce and a tag"));
    }
    // Like a bundle: nothing new is sealed with a key a removed device holds.
    let current = state.list.key_number;
    if *key_number == 0 || *key_number > current {
        return Err(bad("sealed with a key the household doesn't have"));
    }
    if *key_number < current {
        return Err(MailboxError::StaleKey { current });
    }
    let cleared_want = copies::file_stored(tx, &request.household, &request.address)?;
    if let Some(meta) = tx.file_meta(&request.household, &request.address)? {
        queue::holds_file(tx, ctx, &state.list, &request.address, meta, device)?;
        if cleared_want {
            ctx.note_poke(Some(device));
        }
        return Ok(Done {});
    }
    check_room(&state, ctx.config, size)?;
    let meta = FileMeta {
        size,
        received: Some(ctx.now),
        holders: vec![device],
        all_since: None,
        clock: Some(ctx.now),
    };
    tx.put_file(&request.household, &request.address, &request.file, &meta)?;
    state.used_bytes = state.used_bytes.saturating_add(size);
    tx.put_household(&state)?;
    if cleared_want {
        ctx.note_poke(Some(device));
    }
    Ok(Done {})
}

/// Fetches a sealed file, and notes that the device holds it.
pub fn get_file(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &GetFile,
) -> Result<SealedFile, MailboxError> {
    let file = tx
        .file(&request.household, &request.address)?
        .ok_or(MailboxError::NotFound)?;
    if let Some(meta) = tx.file_meta(&request.household, &request.address)? {
        let state = load(tx, &request.household)?;
        queue::holds_file(tx, ctx, &state.list, &request.address, meta, device)?;
    }
    Ok(file)
}

/// Keeps how to wake a device (formats section 18): an `https://` address at one of the wake relays this
/// mailbox is configured to ring. An empty address clears it.
pub fn set_wake(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &SetWake,
) -> Result<Done, MailboxError> {
    if request.device != device {
        return Err(bad("a device sets only its own wake address"));
    }
    let limit = ctx.config.max_wake_bytes.min(MAX_WAKE_ADDRESS);
    if request.address.len() > limit {
        return Err(MailboxError::TooLarge {
            limit: limit as u64,
        });
    }
    if request.address.is_empty() {
        tx.clear_wake(&request.household, &device)?;
        return Ok(Done {});
    }
    if !wake_address_ok(&request.address) {
        return Err(bad("a wake address is an https:// address"));
    }
    if !wake_relay_allowed(&request.address, &ctx.config.wake_relays) {
        return Err(bad("a wake address at a relay this mailbox doesn't ring"));
    }
    tx.set_wake(&request.household, &device, &request.address)?;
    Ok(Done {})
}

/// Sets or changes recovery from an adult's device: a change of the member list like a join or a removal.
pub fn set_recovery(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &SetRecoveryRequest,
) -> Result<Done, MailboxError> {
    let household = request.household();
    let mut state = load(tx, &household)?;
    adult(&state, &device)?;
    apply_set_recovery(tx, ctx, &mut state, device, request, None)?;
    tx.put_household(&state)?;
    queue::ring_others(tx, ctx, &state.list, Some(device))?;
    Ok(Done {})
}

/// Applies a change of recovery code to `state` (numbered, recorded, its ticket the household's), with its boxes
/// beside it; `except`, a device being removed in the same request, may have none.
fn apply_set_recovery(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    state: &mut HouseholdState,
    device: DeviceId,
    request: &SetRecoveryRequest,
    except: Option<DeviceId>,
) -> Result<(), MailboxError> {
    let household = state.list.household;
    if request.set.signer != device {
        return Err(bad(
            "a change of recovery code is signed by the device sending it",
        ));
    }
    if !homefellow_protocol::mailbox::words_for_ok(&state.list, &request.words_for, except) {
        return Err(bad("the words go to current adults' devices, once each"));
    }
    let body = &request.body;
    if body.list_version != state.list.version {
        return Err(MailboxError::StaleList {
            current: state.list.version,
        });
    }
    if tx
        .recovery_owner(&body.ticket_hash)?
        .is_some_and(|h| h != household)
    {
        return Err(MailboxError::AlreadyExists);
    }
    let (number, stamp) = next(state, ctx.now)?;
    let delivery = Delivery {
        number,
        received: stamp,
        item: DeliveryItem::RecoverySet {
            set: request.set.clone(),
            words_for: request.words_for.clone(),
        },
    };
    // Never refused for lack of room, like a removal: the code is changed when a person leaves.
    let size = json_size(&delivery);
    state.list = state
        .list
        .apply(&delivery)
        .map_err(|e| refusal(e, &state.list))?;
    if let Some(old) = &state.recovery {
        if old.ticket_hash != body.ticket_hash {
            tx.set_recovery_owner(&old.ticket_hash, None)?;
        }
    }
    tx.set_recovery_owner(&body.ticket_hash, Some(&household))?;
    state.recovery = Some(RecoveryState {
        ticket_hash: body.ticket_hash,
        keys: body.sealed_keys.clone(),
    });
    record(tx, state, delivery, size)?;
    Ok(())
}

/// Recovery's first step: the household a recovery ticket is for, and the list's version.
pub fn lookup_recovery(
    tx: &mut dyn Tx,
    request: &LookupRecovery,
) -> Result<RecoveryLookup, MailboxError> {
    let household = tx
        .recovery_owner(&request.ticket_hash)?
        .ok_or(MailboxError::UnknownHousehold)?;
    let state = load(tx, &household)?;
    if state.recovery.as_ref().map(|r| r.ticket_hash) != Some(request.ticket_hash) {
        return Err(MailboxError::UnknownHousehold);
    }
    Ok(RecoveryLookup {
        household,
        list_version: state.list.version,
    })
}

/// Admits a new adult's device on the recovery ticket and hands it the household keys sealed to the recovery key.
pub fn use_recovery(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    request: &UseRecoveryRequest,
) -> Result<RecoveryResponse, MailboxError> {
    request.verify_self()?;
    let body = &request.body;
    let mut state = load(tx, &body.household)?;
    let hash = body.ticket.hash();
    let keys = match &state.recovery {
        Some(r) if r.ticket_hash == hash => r.keys.clone(),
        _ => return Err(MailboxError::UnknownHousehold),
    };
    if body.list_version != state.list.version {
        return Err(MailboxError::StaleList {
            current: state.list.version,
        });
    }
    room_for_a_device(&state, ctx.config)?;
    let (number, stamp) = next(&state, ctx.now)?;
    let member = Member {
        device: body.keys.device,
        signing_key: body.keys.signing_key,
        sealing_key: body.keys.sealing_key.clone(),
        adult: true,
        joined_at: number,
        removed_at: None,
    };
    let admission = Admission::Recovery {
        list_version: body.list_version,
        keys_signature: body.keys_signature,
    };
    let delivery = Delivery {
        number,
        received: stamp,
        item: DeliveryItem::Joined { member, admission },
    };
    state.list = state
        .list
        .apply(&delivery)
        .map_err(|e| refusal(e, &state.list))?;
    let size = json_size(&delivery);
    record(tx, &mut state, delivery, size)?;
    tx.put_household(&state)?;
    // A recovering device starts at its own admission.
    let mut q = queue::load_queue(tx, &body.household)?;
    q.positions.insert(body.keys.device, number);
    queue::note_positions(&mut q, &state.list, ctx.now);
    tx.put_queue(&body.household, &q)?;
    queue::ring_others(tx, ctx, &state.list, Some(body.keys.device))?;
    Ok(RecoveryResponse {
        household: body.household,
        members: state.list,
        keys,
    })
}
