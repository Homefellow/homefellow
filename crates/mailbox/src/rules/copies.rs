//! Copies of the household at the mailbox (formats section 16) and files wanted (section 17).
//!
//! The mailbox can't open a copy. What it reads is the header, which isn't sealed: the position (so nothing a
//! waiting copy needs is dropped, and a device joining from it starts there), who made it (a device that belongs,
//! whose signature checks, and the one leaving it) and whom it's sealed to (the invite it's left with, or the
//! device that asked). Who may fetch it is the mailbox's to enforce: an invite's copy only by the device that
//! joined with that invite, an answer only by the device that asked. Anyone else is told there's nothing there,
//! exactly as if there weren't.

use homefellow_protocol::copy::{
    check_header, CopyHeader, CopyReader, CopySeal, COPY_MAGIC, MAX_COPY_HEADER,
};
use homefellow_protocol::keys::{FileAddress, TicketHash};
use homefellow_protocol::mailbox::{
    gaps_ok, CancelInvite, CopyPart, CopyWanted, Done, GetInviteCopy, GetWantedCopy, PutInviteCopy,
    PutWantedCopy, ReadWanted, WantCopy, WantFile, Wanted,
};
use homefellow_protocol::membership::Signed;
use homefellow_protocol::{DeviceId, Error, HouseholdId, MailboxError, Moment, RowId};

use super::queue::{load_queue, ring_others};
use super::{bad, check_room, hex, load, Ctx};
use crate::storage::{CopyKind, HouseholdState, QueueState, StoredCopy, Tx, Want};

/// The most bytes a copy's header can take, with the magic and its length before it.
const HEADER_ROOM: usize = COPY_MAGIC.len() + 4 + MAX_COPY_HEADER;

fn invite_id(ticket: &TicketHash) -> String {
    format!("invite-{}", hex(&ticket.0))
}

fn answer_id(request: &RowId, device: &DeviceId) -> String {
    format!("answer-{}-{}", request.to_text(), device.to_text())
}

fn from_error(e: Error) -> MailboxError {
    match e {
        Error::BadSignature => MailboxError::BadSignature,
        other => bad(&format!("a copy's header: {other}")),
    }
}

/// Deletes a copy and frees its bytes.
fn drop_copy(
    tx: &mut dyn Tx,
    state: &mut HouseholdState,
    id: &str,
    copy: &StoredCopy,
) -> Result<(), MailboxError> {
    tx.delete_copy(&state.list.household, id)?;
    state.used_bytes = state.used_bytes.saturating_sub(copy.bytes);
    Ok(())
}

/// Takes one part of a copy, in order. The same part again is fine; a different one under an index already
/// stored is `already_exists`. The header is read as soon as its bytes have come, checked (a device that
/// belongs signed it, it's the device leaving it, and `sealed_right` says it's sealed as it should be), and its
/// position kept; a copy whose last part comes before its header did is refused.
fn put_part(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    state: &mut HouseholdState,
    id: &str,
    copy: &mut StoredCopy,
    part: &CopyPart,
    sealed_right: &dyn Fn(&CopySeal) -> bool,
) -> Result<(), MailboxError> {
    part.check().map_err(MailboxError::from)?;
    let household = state.list.household;
    // A first part again with other bytes, before the copy is whole: the device started a new copy after a cut
    // (formats section 16). What it left before goes, and this one starts.
    if part.index == 0
        && copy.parts > 0
        && !copy.complete
        && tx
            .copy_part(&household, id, 0)?
            .is_none_or(|p| p != part.part)
    {
        tx.delete_copy(&household, id)?;
        state.used_bytes = state.used_bytes.saturating_sub(copy.bytes);
        copy.parts = 0;
        copy.bytes = 0;
        copy.position = None;
    }
    if part.index < copy.parts {
        let same = tx
            .copy_part(&household, id, part.index)?
            .is_some_and(|p| p == part.part);
        let was_last = copy.complete && part.index.checked_add(1) == Some(copy.parts);
        return if same && part.last == was_last {
            Ok(())
        } else {
            Err(MailboxError::AlreadyExists)
        };
    }
    if copy.complete {
        return Err(bad("a part after a copy's last"));
    }
    if part.index != copy.parts {
        return Err(bad("a copy's parts go in order from 0"));
    }
    let limit = ctx.config.max_copy_bytes;
    let len = part.part.len() as u64;
    let parts = copy
        .parts
        .checked_add(1)
        .filter(|n| *n <= ctx.config.max_copy_parts.max(1))
        .ok_or(MailboxError::TooLarge { limit })?;
    let bytes = copy.bytes.saturating_add(len);
    if bytes > limit {
        return Err(MailboxError::TooLarge { limit });
    }
    check_room(state, ctx.config, len)?;
    if part.index == 0 {
        // The first part holds the whole header (formats section 15): read and checked on arrival.
        let mut reader = CopyReader::new();
        reader
            .feed(&part.part[..part.part.len().min(HEADER_ROOM)])
            .map_err(from_error)?;
        let header = reader
            .header()
            .ok_or_else(|| bad("a copy's first part holds its whole header"))?;
        check(header, state, copy, sealed_right)?;
        copy.position = Some(header.body.position);
    }
    tx.put_copy_part(&household, id, part.index, &part.part)?;
    copy.parts = parts;
    copy.bytes = bytes;
    copy.complete = part.last;
    state.used_bytes = state.used_bytes.saturating_add(len);
    Ok(())
}

fn check(
    header: &Signed<CopyHeader>,
    state: &HouseholdState,
    copy: &StoredCopy,
    sealed_right: &dyn Fn(&CopySeal) -> bool,
) -> Result<(), MailboxError> {
    check_header(header, &state.list.household, &state.list).map_err(from_error)?;
    if header.body.made_by != copy.by {
        return Err(bad("a copy is left by the device that made it"));
    }
    if !sealed_right(&header.body.seal) {
        return Err(bad(
            "a copy sealed to someone other than the one it's left for",
        ));
    }
    if header.body.position > state.last_number {
        return Err(bad("a copy's position past the household's last number"));
    }
    Ok(())
}

/// A new copy's record, if the household may have one more waiting.
fn new_copy(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    household: &HouseholdId,
    kind: CopyKind,
    by: DeviceId,
    expires: Moment,
) -> Result<StoredCopy, MailboxError> {
    if tx.copies(household)?.len() >= ctx.config.max_waiting_copies {
        return Err(MailboxError::Full);
    }
    Ok(StoredCopy {
        kind,
        by,
        parts: 0,
        bytes: 0,
        complete: false,
        position: None,
        expires,
        for_device: None,
    })
}

fn find_copy(
    tx: &mut dyn Tx,
    household: &HouseholdId,
    id: &str,
) -> Result<Option<StoredCopy>, MailboxError> {
    Ok(tx
        .copies(household)?
        .into_iter()
        .find(|(i, _)| i == id)
        .map(|(_, c)| c))
}

/// One part of a whole copy, as fetched.
fn part_of(
    tx: &mut dyn Tx,
    household: &HouseholdId,
    id: &str,
    copy: &StoredCopy,
    index: u32,
) -> Result<CopyPart, MailboxError> {
    if !copy.complete {
        return Err(MailboxError::NotFound);
    }
    let part = tx
        .copy_part(household, id, index)?
        .ok_or(MailboxError::NotFound)?;
    Ok(CopyPart {
        index,
        last: index.checked_add(1) == Some(copy.parts),
        part,
    })
}

/// Copies and requests past their time, and answers whose request has gone, go. Says how many went and when the
/// next of those left goes.
pub(super) struct Expired {
    pub dropped: u64,
    pub next: Option<Moment>,
}

pub(super) fn expire(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    state: &mut HouseholdState,
    q: &mut QueueState,
) -> Result<Expired, MailboxError> {
    let now = ctx.now;
    let list = state.list.clone();
    q.wants
        .retain(|w| now < w.expires && list.current_member(&w.device).is_ok());
    let mut out = Expired {
        dropped: 0,
        next: q.wants.iter().map(|w| w.expires).min(),
    };
    for (id, c) in tx.copies(&state.list.household)? {
        let goes = now >= c.expires
            || match &c.kind {
                CopyKind::Invite { .. } => false,
                CopyKind::Answer { request } => !q.wants.iter().any(|w| w.request == *request),
            };
        if goes {
            drop_copy(tx, state, &id, &c)?;
            out.dropped += 1;
        } else {
            out.next = Some(out.next.map_or(c.expires, |n| n.min(c.expires)));
        }
    }
    Ok(out)
}

/// The lowest position of a copy waiting at the mailbox (formats section 14), above which nothing goes before the
/// limit: an invite's copy's (0 until its header has come), and a whole answer's. A request with no answer yet
/// pins nothing: it may stand for as long as its device has a gap, and the device's own position already holds
/// back everything after it.
pub(super) fn pin(tx: &mut dyn Tx, household: &HouseholdId) -> Result<Option<u64>, MailboxError> {
    let mut pin: Option<u64> = None;
    let mut low = |p: u64| pin = Some(pin.map_or(p, |x| x.min(p)));
    for (_, c) in tx.copies(household)? {
        match c.kind {
            CopyKind::Invite { .. } => low(c.position.unwrap_or(0)),
            CopyKind::Answer { .. } if c.complete => low(c.position.unwrap_or(0)),
            CopyKind::Answer { .. } => {}
        }
    }
    Ok(pin)
}

/// A device joined with an invite: its copy, if whole, is now that device's to fetch, and its position is where
/// the device starts. A copy not yet whole goes: the invite was used without it.
pub(super) fn joined_with(
    tx: &mut dyn Tx,
    state: &mut HouseholdState,
    ticket: &TicketHash,
    device: DeviceId,
) -> Result<Option<u64>, MailboxError> {
    let id = invite_id(ticket);
    let Some(mut copy) = find_copy(tx, &state.list.household, &id)? else {
        return Ok(None);
    };
    if !copy.complete {
        drop_copy(tx, state, &id, &copy)?;
        return Ok(None);
    }
    copy.for_device = Some(device);
    tx.put_copy(&state.list.household, &id, &copy)?;
    Ok(copy.position)
}

/// An invite went (cancelled or expired): its copy goes with it.
pub(super) fn drop_invite_copy(
    tx: &mut dyn Tx,
    state: &mut HouseholdState,
    ticket: &TicketHash,
) -> Result<(), MailboxError> {
    let id = invite_id(ticket);
    if let Some(copy) = find_copy(tx, &state.list.household, &id)? {
        drop_copy(tx, state, &id, &copy)?;
    }
    Ok(())
}

/// A device was removed: what it asked for goes, and so does every copy it left or was to fetch (one it made
/// can't be loaded any more, since its maker no longer belongs). A request it had answered waits again.
pub(super) fn forget_device(
    tx: &mut dyn Tx,
    state: &mut HouseholdState,
    q: &mut QueueState,
    device: &DeviceId,
) -> Result<(), MailboxError> {
    q.wants.retain(|w| w.device != *device);
    for (id, c) in tx.copies(&state.list.household)? {
        let mine = c.by == *device || c.for_device == Some(*device);
        let orphan = matches!(&c.kind, CopyKind::Answer { request } if !q.wants.iter().any(|w| w.request == *request));
        if mine || orphan {
            for w in q
                .wants
                .iter_mut()
                .filter(|w| w.answer.as_deref() == Some(id.as_str()))
            {
                w.answer = None;
            }
            drop_copy(tx, state, &id, &c)?;
        }
    }
    Ok(())
}

/// A device said how far it has stored: the copy left with the invite it joined with, and an answer to its own
/// request, have done their work.
pub(super) fn acknowledged(
    tx: &mut dyn Tx,
    state: &mut HouseholdState,
    q: &mut QueueState,
    device: &DeviceId,
    through: u64,
) -> Result<(), MailboxError> {
    // Only once the answer's last part has been fetched: an acknowledgment for other progress before then doesn't
    // end the request (formats section 16).
    let answered: Vec<RowId> = q
        .wants
        .iter()
        .filter(|w| w.device == *device && w.answer.is_some() && w.fetched)
        .map(|w| w.request.clone())
        .collect();
    q.wants.retain(|w| !answered.contains(&w.request));
    for (id, c) in tx.copies(&state.list.household)? {
        let done = match &c.kind {
            // The invite's copy goes once its device says it holds at least as much (formats section 16): not on
            // the acknowledgment before its first collect, so a fetch cut off can be made again.
            CopyKind::Invite { .. } => {
                c.for_device == Some(*device) && through > 0 && through >= c.position.unwrap_or(0)
            }
            CopyKind::Answer { request } => answered.contains(request),
        };
        if done {
            drop_copy(tx, state, &id, &c)?;
        }
    }
    Ok(())
}

/// A file was stored: the note that it's wanted goes. Returns `true` if a wanted entry was cleared.
pub(super) fn file_stored(
    tx: &mut dyn Tx,
    household: &HouseholdId,
    address: &FileAddress,
) -> Result<bool, MailboxError> {
    let mut q = load_queue(tx, household)?;
    let before = q.files_wanted.len();
    q.files_wanted.retain(|(a, _)| a != address);
    let cleared = q.files_wanted.len() != before;
    if cleared {
        tx.put_queue(household, &q)?;
    }
    Ok(cleared)
}

/// Leaves one part of the copy that goes with an invite. Only the device that left the invite, only while the
/// invite waits, and only a copy sealed with that invite.
pub fn put_invite_copy(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &PutInviteCopy,
) -> Result<Done, MailboxError> {
    let household = request.household;
    let mut state = load(tx, &household)?;
    let ticket = request.ticket_hash;
    let invite = tx
        .invite(&ticket)?
        .filter(|i| i.household == household)
        .ok_or(MailboxError::UnknownTicket)?;
    if invite.left_by.unwrap_or(invite.invite.authorisation.signer) != device {
        return Err(MailboxError::UnknownTicket);
    }
    if invite.used_by.is_some() {
        return Err(MailboxError::TicketUsed);
    }
    let expires = invite.invite.authorisation.body.expires;
    if ctx.now >= expires {
        return Err(MailboxError::Expired);
    }
    let id = invite_id(&ticket);
    let mut copy = match find_copy(tx, &household, &id)? {
        Some(c) => c,
        None => new_copy(
            tx,
            ctx,
            &household,
            CopyKind::Invite {
                ticket_hash: ticket,
            },
            device,
            expires,
        )?,
    };
    let sealed_right = |seal: &CopySeal| matches!(seal, CopySeal::Invite { ticket_hash } if *ticket_hash == ticket);
    put_part(
        tx,
        ctx,
        &mut state,
        &id,
        &mut copy,
        &request.part,
        &sealed_right,
    )?;
    tx.put_copy(&household, &id, &copy)?;
    tx.put_household(&state)?;
    Ok(Done {})
}

/// Cancels an invite this device left that hasn't been used (a side-by-side transfer that failed), with its
/// copy. Any other invite (another device's, used, or gone) is `not_found`.
pub fn cancel_invite(
    tx: &mut dyn Tx,
    _ctx: &Ctx,
    device: DeviceId,
    request: &CancelInvite,
) -> Result<Done, MailboxError> {
    let household = request.household;
    let mut state = load(tx, &household)?;
    let invite = tx
        .invite(&request.ticket_hash)?
        .filter(|i| i.household == household)
        .ok_or(MailboxError::NotFound)?;
    if invite.used_by.is_some()
        || invite.left_by.unwrap_or(invite.invite.authorisation.signer) != device
    {
        return Err(MailboxError::NotFound);
    }
    tx.delete_invite(&request.ticket_hash)?;
    drop_invite_copy(tx, &mut state, &request.ticket_hash)?;
    tx.put_household(&state)?;
    Ok(Done {})
}

/// Fetches one part of the copy left with the invite this device joined with. Any other device, and any copy not
/// yet whole, finds nothing.
pub fn get_invite_copy(
    tx: &mut dyn Tx,
    _ctx: &Ctx,
    device: DeviceId,
    request: &GetInviteCopy,
) -> Result<CopyPart, MailboxError> {
    let household = request.household;
    let found = tx
        .copies(&household)?
        .into_iter()
        .find(|(_, c)| matches!(c.kind, CopyKind::Invite { .. }) && c.for_device == Some(device));
    let Some((id, copy)) = found else {
        return Err(MailboxError::NotFound);
    };
    part_of(tx, &household, &id, &copy, request.index)
}

/// Says this device wants a copy. Asked again while its request waits unanswered, the same request; once
/// answered, asking again means the answer wasn't one it could take, and a new request replaces it.
pub fn want_copy(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &WantCopy,
) -> Result<CopyWanted, MailboxError> {
    let household = request.household;
    let mut state = load(tx, &household)?;
    let mut q = load_queue(tx, &household)?;
    if !gaps_ok(&request.gaps) {
        return Err(bad(
            "gaps are [first, last] pairs in order, from 1, apart, at most 256",
        ));
    }
    expire(tx, ctx, &mut state, &mut q)?;
    if let Some(w) = q
        .wants
        .iter_mut()
        .find(|w| w.device == device && w.answer.is_none())
    {
        // Asked again while it waits: the same request, with what's missing as the device says now.
        w.gaps = request.gaps.clone();
        let same = CopyWanted {
            request: w.request.clone(),
            device: None,
            expires: w.expires,
            gaps: w.gaps.clone(),
        };
        tx.put_queue(&household, &q)?;
        tx.put_household(&state)?;
        return Ok(same);
    }
    // An answered request of this device's goes, with its answer.
    q.wants.retain(|w| w.device != device);
    expire(tx, ctx, &mut state, &mut q)?;
    let expires = ctx
        .now
        .plus_millis(ctx.config.want_ttl_ms.max(0))
        .map_err(|_| bad("the mailbox's clock is at the end of time"))?;
    let want = Want {
        request: RowId::random(),
        device,
        expires,
        answer: None,
        fetched: false,
        gaps: request.gaps.clone(),
        too_large: false,
    };
    let answer = CopyWanted {
        request: want.request.clone(),
        device: None,
        expires,
        gaps: want.gaps.clone(),
    };
    q.wants.push(want);
    tx.put_queue(&household, &q)?;
    tx.put_household(&state)?;
    ring_others(tx, ctx, &state.list, Some(device))?;
    Ok(answer)
}

/// Whether any active copy or file request is currently wanted from `device` (exact same filter as
/// [`read_wanted`]).
pub(super) fn has_wanted_for(
    state: &HouseholdState,
    q: &QueueState,
    device: DeviceId,
    now: Moment,
) -> bool {
    let wants_copy = q.wants.iter().any(|w| {
        w.device != device
            && w.answer.is_none()
            && now < w.expires
            && state.list.current_member(&w.device).is_ok()
    });
    wants_copy || q.files_wanted.iter().any(|(_, e)| now < *e)
}

/// Devices that belong and have never acknowledged how far they have stored (matching `Wanted.holding_back`).
pub(super) fn holding_back_list(
    tx: &mut dyn Tx,
    state: &HouseholdState,
    q: &QueueState,
) -> Result<Vec<homefellow_protocol::mailbox::HoldingBack>, MailboxError> {
    let mut holding_back = Vec::new();
    for m in state
        .list
        .current()
        .filter(|m| !q.first_acks.contains_key(&m.device))
    {
        if let Some(since) = tx
            .items_after(
                &state.list.household,
                m.joined_at.saturating_sub(1),
                1,
                u64::MAX,
            )?
            .items
            .first()
            .filter(|d| d.number == m.joined_at)
            .map(|d| d.received)
        {
            holding_back.push(homefellow_protocol::mailbox::HoldingBack {
                device: m.device,
                since,
            });
        }
    }
    Ok(holding_back)
}

/// What's wanted that this device may answer: requests still waiting, none its own and none answered, from
/// devices that belong; and the files wanted.
pub fn read_wanted(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &ReadWanted,
) -> Result<Wanted, MailboxError> {
    let state = load(tx, &request.household)?;
    let q = load_queue(tx, &request.household)?;
    let copies = q
        .wants
        .iter()
        .filter(|w| {
            w.device != device
                && w.answer.is_none()
                && ctx.now < w.expires
                && state.list.current_member(&w.device).is_ok()
        })
        .map(|w| CopyWanted {
            request: w.request.clone(),
            device: Some(w.device),
            expires: w.expires,
            gaps: w.gaps.clone(),
        })
        .collect();
    let files = q
        .files_wanted
        .iter()
        .filter(|(_, e)| ctx.now < *e)
        .map(|(a, _)| *a)
        .collect();
    // Who holds back the queue: a device that belongs and has never said how far it has stored, since it joined.
    let holding_back = holding_back_list(tx, &state, &q)?;
    Ok(Wanted {
        copies,
        files,
        holding_back,
    })
}

/// Leaves one part of an answer to another device's request, sealed to that device. The first answer whose last
/// part arrives is the answer; every other's parts go, and later ones get `already_exists`. A request that has
/// gone, or never was, is `expired`.
pub fn put_wanted_copy(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &PutWantedCopy,
) -> Result<Done, MailboxError> {
    let household = request.household;
    let mut state = load(tx, &household)?;
    let mut q = load_queue(tx, &household)?;
    expire(tx, ctx, &mut state, &mut q)?;
    let Some(want) = q
        .wants
        .iter()
        .find(|w| w.request == request.request)
        .cloned()
    else {
        return Err(MailboxError::Expired);
    };
    if want.device == device {
        return Err(bad("a device doesn't answer its own request"));
    }
    let id = answer_id(&want.request, &device);
    if want.answer.as_ref().is_some_and(|a| *a != id) {
        return Err(MailboxError::AlreadyExists);
    }
    let mut copy = match find_copy(tx, &household, &id)? {
        Some(c) => c,
        None => new_copy(
            tx,
            ctx,
            &household,
            CopyKind::Answer {
                request: want.request.clone(),
            },
            device,
            want.expires,
        )?,
    };
    let was_complete = copy.complete;
    let sealed_right =
        |seal: &CopySeal| matches!(seal, CopySeal::Device { device: d, .. } if *d == want.device);
    if let Err(e) = put_part(
        tx,
        ctx,
        &mut state,
        &id,
        &mut copy,
        &request.part,
        &sealed_right,
    ) {
        if let MailboxError::TooLarge { .. } = e {
            // Past the cap: the asking device is told, to get the household side by side or from a backup.
            for w in q.wants.iter_mut().filter(|w| w.request == want.request) {
                w.too_large = true;
            }
            drop_copy(tx, &mut state, &id, &copy)?;
            tx.put_queue(&household, &q)?;
            tx.put_household(&state)?;
        }
        return Err(e);
    }
    tx.put_copy(&household, &id, &copy)?;
    if copy.complete && !was_complete {
        for w in q.wants.iter_mut().filter(|w| w.request == want.request) {
            w.answer = Some(id.clone());
        }
        // The other answers' parts go.
        for (other, c) in tx.copies(&household)? {
            if other != id
                && matches!(&c.kind, CopyKind::Answer { request } if *request == want.request)
            {
                drop_copy(tx, &mut state, &other, &c)?;
            }
        }
        ring_others(tx, ctx, &state.list, Some(device))?;
    }
    tx.put_queue(&household, &q)?;
    tx.put_household(&state)?;
    Ok(Done {})
}

/// Fetches one part of the answer to this device's own request: `not_found` while no answer is whole, `expired`
/// once the request has gone (or for a request that isn't this device's).
pub fn get_wanted_copy(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &GetWantedCopy,
) -> Result<CopyPart, MailboxError> {
    let household = request.household;
    let q = load_queue(tx, &household)?;
    let Some(want) = q
        .wants
        .iter()
        .find(|w| w.request == request.request && w.device == device)
    else {
        return Err(MailboxError::Expired);
    };
    if ctx.now >= want.expires {
        return Err(MailboxError::Expired);
    }
    if want.too_large && want.answer.is_none() {
        return Err(MailboxError::TooLarge {
            limit: ctx.config.max_copy_bytes,
        });
    }
    let Some(id) = want.answer.clone() else {
        return Err(MailboxError::NotFound);
    };
    let copy = find_copy(tx, &household, &id)?.ok_or(MailboxError::NotFound)?;
    let part = part_of(tx, &household, &id, &copy, request.index)?;
    if part.last && !want.fetched {
        let mut q = q;
        for w in q.wants.iter_mut().filter(|w| w.request == request.request) {
            w.fetched = true;
        }
        tx.put_queue(&household, &q)?;
    }
    Ok(part)
}

/// Says a file is wanted: every device is told when it asks what's wanted, and one that holds it stores it
/// again. The note goes when the file is stored, or a day after it was made.
pub fn want_file(
    tx: &mut dyn Tx,
    ctx: &Ctx,
    device: DeviceId,
    request: &WantFile,
) -> Result<Done, MailboxError> {
    let household = request.household;
    let state = load(tx, &household)?;
    let mut q = load_queue(tx, &household)?;
    q.files_wanted.retain(|(_, e)| ctx.now < *e);
    if q.files_wanted.iter().any(|(a, _)| *a == request.address) {
        return Ok(Done {});
    }
    if q.files_wanted.len() >= ctx.config.max_wanted_files {
        return Err(MailboxError::Full);
    }
    let expires = ctx
        .now
        .plus_millis(ctx.config.want_ttl_ms.max(0))
        .map_err(|_| bad("the mailbox's clock is at the end of time"))?;
    q.files_wanted.push((request.address, expires));
    tx.put_queue(&household, &q)?;
    ring_others(tx, ctx, &state.list, Some(device))?;
    Ok(Done {})
}
