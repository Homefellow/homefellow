//! The mailbox as a queue (formats sections 14 to 17), against the protocol crate's `Mailbox` trait and run the
//! same four ways as the conformance suite: positions, what is dropped and when, too far behind, reading who
//! belongs alone, copies with an invite and on request, and files wanted. Every clock is the test's own; nothing
//! sleeps.

mod common;

/// What `too_far_behind` said `held_after` is, checked against the household's last number; `None` for anything
/// else.
fn behind<T: std::fmt::Debug>(r: Result<T, homefellow_protocol::MailboxError>) -> Option<u64> {
    match r {
        Err(homefellow_protocol::MailboxError::TooFarBehind { held_after, last }) => {
            assert!(
                held_after <= last,
                "held_after {held_after} past the last number {last}"
            );
            Some(held_after)
        }
        _ => None,
    }
}

use std::sync::{Arc, Mutex};

use common::*;
use homefellow_mailbox::{Config, MailboxService, MemoryStorage, Ringer};
use homefellow_protocol::copy::{BodyPlan, CopyKey, CopySeal, CopyWriter};
use homefellow_protocol::keys::TicketHash;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::InviteCode;
use homefellow_protocol::*;

macro_rules! four_ways {
    ($($name:ident),* $(,)?) => {
        mod memory { $( #[test] fn $name() { super::$name(super::Via::Memory) } )* }
        mod sqlite { $( #[test] fn $name() { super::$name(super::Via::Sqlite) } )* }
        mod http { $( #[test] fn $name() { super::$name(super::Via::Http) } )* }
        mod wrangler { $( #[test] #[ignore = "needs wrangler dev: run services/mailbox/check.sh"] fn $name() { super::$name(super::Via::Wrangler) } )* }
    };
}

four_ways!(
    saying_how_far_a_device_has_stored,
    reading_who_belongs_alone,
    unacked_device_cannot_pin_bundles_or_files_past_limit,
    bundles_go_a_grace_period_after_everyone_stored_them,
    two_devices_one_never_returns,
    a_device_back_at_day_29_and_at_day_31,
    keep_everything_keeps_everything,
    pruning_a_step_at_a_time,
    a_full_household_is_freed_by_pruning,
    a_removed_devices_position_stops_counting,
    an_invites_copy,
    an_invites_copy_is_only_for_the_device_that_joined_with_it,
    an_invites_copy_goes_with_its_invite,
    an_invites_copy_holds_back_what_the_joiner_needs,
    a_copy_on_request,
    two_answers_race,
    a_wanted_copy_goes_after_its_time,
    a_wanted_copy_for_a_removed_device,
    copies_are_checked_and_limited,
    files_go_once_everyone_holds_them,
    a_file_is_wanted,
    the_limit_counts_from_receipt_even_before_first_ack,
    too_far_behind_says_the_last_number,
    cancelling_an_invite,
    a_copy_request_names_its_gaps,
    a_household_adding_a_device_every_few_weeks_still_drops_old_items,
    a_device_that_never_said_gets_too_far_behind_after_the_limit,
    an_answer_goes_only_on_an_acknowledgment_after_its_last_part,
    the_first_part_holds_the_whole_header,
);

fn config() -> Config {
    // Tidied at every request, so a test sees each step as it happens.
    Config {
        tidy_every_ms: 0,
        ..Config::default()
    }
}

fn ack(f: &Family, d: &Device, through: u64) -> Result<Done, MailboxError> {
    f.h.mailbox.acknowledge(&d.authed(
        Acknowledge {
            household: f.household,
            through,
        },
        f.now(),
    ))
}

fn last_number(f: &Family, d: &Device) -> u64 {
    f.collect_after(d, 0)
        .ok()
        .and_then(|items| items.last().map(|i| i.number))
        .unwrap_or(0)
}

/// Any signed request: the mailbox tidies the household before answering it.
fn poke(f: &Family, d: &Device) {
    f.list(d);
}

fn numbers(items: &[Delivery]) -> Vec<u64> {
    items.iter().map(|d| d.number).collect()
}

fn held_after(f: &Family, d: &Device) -> u64 {
    match f.collect_after(d, 0) {
        Ok(_) => 0,
        Err(MailboxError::TooFarBehind { held_after, last }) => {
            assert!(held_after <= last);
            held_after
        }
        Err(e) => panic!("{e:?}"),
    }
}

/// A household of Sam and Jo, both adults, each having said where it stands.
fn two(via: Via, config: Config) -> (Family, Device) {
    let f = Family::start_with(via, config);
    let jo = f.add(&f.sam, true);
    ack(&f, &f.sam, 2).unwrap();
    ack(&f, &jo, 2).unwrap();
    (f, jo)
}

/// An empty copy of the household made by `maker`, sealed by `seal`, at `position`, as bytes.
fn copy_bytes(f: &Family, maker: &Device, position: u64, seal: CopySeal, key: CopyKey) -> Vec<u8> {
    let list = f.list(maker);
    let header = BodyPlan::new().header(
        f.household,
        maker.id,
        f.now(),
        position,
        list.version,
        list.key_number,
        seal,
    );
    let w = CopyWriter::new(header, maker.id, &maker.sign, key).unwrap();
    let mut out = w.start();
    out.extend(w.finish().unwrap());
    out
}

fn for_invite(f: &Family, maker: &Device, position: u64, code: &InviteCode) -> Vec<u8> {
    copy_bytes(
        f,
        maker,
        position,
        CopySeal::Invite {
            ticket_hash: code.ticket().hash(),
        },
        CopyKey::for_invite(code),
    )
}

fn for_device(f: &Family, maker: &Device, position: u64, to: &Device) -> Vec<u8> {
    let key = CopyKey::generate();
    let seal = CopySeal::Device {
        device: to.id,
        key: key.seal_to(&to.seal.public_key()).unwrap(),
        pairing: None,
    };
    copy_bytes(f, maker, position, seal, key)
}

/// A copy in parts of `size` bytes, but the first, which holds the whole header (formats section 15).
fn parts(bytes: &[u8], size: usize) -> Vec<CopyPart> {
    let header = 12 + u32::from_be_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let first = size.max(header).min(bytes.len());
    let mut chunks: Vec<&[u8]> = vec![&bytes[..first]];
    chunks.extend(bytes[first..].chunks(size));
    let n = chunks.len();
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, c)| CopyPart {
            index: i as u32,
            last: i + 1 == n,
            part: c.to_vec(),
        })
        .collect()
}

fn put_invite_part(
    f: &Family,
    by: &Device,
    ticket: TicketHash,
    part: CopyPart,
) -> Result<Done, MailboxError> {
    f.h.mailbox.put_invite_copy(&by.authed(
        PutInviteCopy {
            household: f.household,
            ticket_hash: ticket,
            part,
        },
        f.now(),
    ))
}

fn put_invite_copy(
    f: &Family,
    by: &Device,
    code: &InviteCode,
    bytes: &[u8],
    size: usize,
) -> Result<(), MailboxError> {
    for p in parts(bytes, size) {
        put_invite_part(f, by, code.ticket().hash(), p)?;
    }
    Ok(())
}

/// Every part of a copy, fetched in order with `get`.
fn fetch(get: impl Fn(u32) -> Result<CopyPart, MailboxError>) -> Result<Vec<u8>, MailboxError> {
    let mut out = Vec::new();
    for i in 0.. {
        let p = get(i)?;
        assert_eq!(p.index, i);
        out.extend(p.part);
        if p.last {
            return Ok(out);
        }
    }
    unreachable!()
}

fn fetch_invite_copy(f: &Family, d: &Device) -> Result<Vec<u8>, MailboxError> {
    fetch(|index| {
        f.h.mailbox.get_invite_copy(&d.authed(
            GetInviteCopy {
                household: f.household,
                index,
            },
            f.now(),
        ))
    })
}

fn want(f: &Family, d: &Device) -> CopyWanted {
    want_gaps(f, d, vec![]).unwrap()
}

fn want_gaps(f: &Family, d: &Device, gaps: Vec<[u64; 2]>) -> Result<CopyWanted, MailboxError> {
    f.h.mailbox.want_copy(&d.authed(
        WantCopy {
            household: f.household,
            gaps,
        },
        f.now(),
    ))
}

fn wanted(f: &Family, d: &Device) -> Wanted {
    f.h.mailbox
        .read_wanted(&d.authed(
            ReadWanted {
                household: f.household,
            },
            f.now(),
        ))
        .unwrap()
}

fn answer_part(
    f: &Family,
    by: &Device,
    request: &RowId,
    part: CopyPart,
) -> Result<Done, MailboxError> {
    f.h.mailbox.put_wanted_copy(&by.authed(
        PutWantedCopy {
            household: f.household,
            request: request.clone(),
            part,
        },
        f.now(),
    ))
}

fn answer(
    f: &Family,
    by: &Device,
    request: &RowId,
    bytes: &[u8],
    size: usize,
) -> Result<(), MailboxError> {
    for p in parts(bytes, size) {
        answer_part(f, by, request, p)?;
    }
    Ok(())
}

fn fetch_answer(f: &Family, d: &Device, request: &RowId) -> Result<Vec<u8>, MailboxError> {
    fetch(|index| {
        f.h.mailbox.get_wanted_copy(&d.authed(
            GetWantedCopy {
                household: f.household,
                request: request.clone(),
                index,
            },
            f.now(),
        ))
    })
}

fn saying_how_far_a_device_has_stored(via: Via) {
    let mut f = Family::start_with(via, config());
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    f.sam = sam;
    assert_eq!(ack(&f, &f.sam, 1), Ok(Done {}));
    // Lower than where it stands changes nothing; the same again is fine.
    assert_eq!(ack(&f, &f.sam, 0), Ok(Done {}));
    assert_eq!(ack(&f, &f.sam, 1), Ok(Done {}));
    // Past the household's latest number is refused.
    assert!(matches!(
        ack(&f, &f.sam, 3),
        Err(MailboxError::BadRequest { .. })
    ));
    // Only devices that belong.
    let stranger = Device::new();
    assert_eq!(ack(&f, &stranger, 1), Err(MailboxError::NotAMember));
    // Collecting doesn't move a position: the bundle is still there to collect after a long while.
    f.h.clock.advance(5 * DAY_MS);
    assert_eq!(numbers(&f.collect_all(&f.sam)), vec![1, 2]);
}

fn reading_who_belongs_alone(via: Via) {
    let (mut f, mut jo) = two(via, config());
    f.send(&mut jo, 2).unwrap();
    let eli = f.add(&f.sam, false);
    let read = |after| {
        f.h.mailbox
            .read_membership(&f.sam.authed(
                ReadMembership {
                    household: f.household,
                    after,
                },
                f.now(),
            ))
            .unwrap()
    };
    assert_eq!(numbers(&read(0).items), vec![1, 2, 4]);
    assert_eq!(numbers(&read(2).items), vec![4]);
    assert!(read(4).items.is_empty());
    // Bundles gone or not, membership changes are always there: never too far behind.
    ack(&f, &f.sam, 4).unwrap();
    ack(&f, &jo, 4).unwrap();
    ack(&f, &eli, 4).unwrap();
    f.h.clock.advance(DEFAULT_GRACE_MS);
    poke(&f, &f.sam);
    assert_eq!(held_after(&f, &f.sam), 3);
    assert_eq!(numbers(&read(0).items), vec![1, 2, 4]);
    let _ = &mut f;
}

fn unacked_device_cannot_pin_bundles_or_files_past_limit(via: Via) {
    // Jo joins and never acknowledges (ghost / abandoned device). Grace-period pruning waits for Jo,
    // but the hard limit (limit_ms) still drops bundles and files on time, and Jo is reported in holding_back.
    let mut f = Family::start_with(via, config());
    let jo = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    let r = f.send(&mut sam, 1).unwrap();
    let file_id = RowId::file(b"photo-while-jo-is-unacked");
    let address = sam.ring.file_address(&file_id).unwrap();
    let sealed = SealedFile::seal(b"jpeg-bytes", &file_id, sam.ring.current().unwrap());
    f.h.mailbox
        .put_file(&sam.authed(
            PutFile {
                household: f.household,
                address,
                file: sealed,
            },
            f.now(),
        ))
        .unwrap();
    ack(&f, &sam, 3).unwrap();
    // Before limit_ms (past grace_ms), Jo's lack of ack holds off grace-period pruning.
    f.h.clock
        .set(r.received.plus_millis(DEFAULT_LIMIT_MS - 1).unwrap());
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 0);
    assert!(f
        .h
        .mailbox
        .get_file(&sam.authed(
            GetFile {
                household: f.household,
                address,
            },
            f.now(),
        ))
        .is_ok());
    assert_eq!(wanted(&f, &sam).holding_back.len(), 1);
    assert_eq!(wanted(&f, &sam).holding_back[0].device, jo.id);
    // At limit_ms, both bundle and file are dropped despite Jo never acknowledging.
    f.h.clock.advance(1);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 3);
    assert_eq!(
        f.h.mailbox.get_file(&sam.authed(
            GetFile {
                household: f.household,
                address,
            },
            f.now(),
        )),
        Err(MailboxError::NotFound)
    );
    // Reconnecting without ever having acknowledged gets typed TooFarBehind (never bad_request).
    assert_eq!(
        f.collect_after(&jo, 0).err(),
        Some(MailboxError::TooFarBehind {
            held_after: 3,
            last: 3,
        })
    );
    f.sam = sam;
}

fn bundles_go_a_grace_period_after_everyone_stored_them(via: Via) {
    let (mut f, jo) = two(via, config());
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 4).unwrap();
    f.h.clock.advance(DAY_MS);
    ack(&f, &jo, 3).unwrap();
    // Number 3 is stored by both from now; 4 only by Sam.
    f.h.clock.advance(DEFAULT_GRACE_MS - 1);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &jo), 0);
    f.h.clock.advance(1);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &jo), 3);
    // Collecting after what is held is fine; before it is too far behind.
    assert_eq!(numbers(&f.collect_after(&jo, 3).unwrap()), vec![4]);
    assert_eq!(behind(f.collect_after(&jo, 2)), Some(3));
    // Numbers never restart.
    assert_eq!(f.send(&mut sam, 1).unwrap().number, 5);
    f.sam = sam;
}

fn two_devices_one_never_returns(via: Via) {
    let (mut f, jo) = two(via, config());
    let mut sam = f.sam.twin();
    let first = f.send(&mut sam, 1).unwrap();
    f.h.clock.advance(DAY_MS);
    f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 4).unwrap();
    // Jo never comes back. Nothing goes before the limit, counted from when each was received.
    f.h.clock
        .set(first.received.plus_millis(DEFAULT_LIMIT_MS - 1).unwrap());
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 0);
    f.h.clock.advance(1);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 3);
    f.h.clock.advance(DAY_MS);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 4);
    // Sam carries on; Jo is told how far the mailbox holds, and can still read who belongs.
    assert_eq!(f.collect_after(&sam, 4).unwrap(), vec![]);
    assert_eq!(behind(f.collect_after(&jo, 2)), Some(4));
    let members =
        f.h.mailbox
            .read_membership(&jo.authed(
                ReadMembership {
                    household: f.household,
                    after: 0,
                },
                f.now(),
            ))
            .unwrap();
    assert_eq!(numbers(&members.items), vec![1, 2]);
    f.sam = sam;
}

fn a_device_back_at_day_29_and_at_day_31(via: Via) {
    let (mut f, jo) = two(via, config());
    let mut sam = f.sam.twin();
    let r = f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 3).unwrap();
    f.h.clock.set(r.received.plus_millis(29 * DAY_MS).unwrap());
    poke(&f, &sam);
    assert_eq!(numbers(&f.collect_after(&jo, 2).unwrap()), vec![3]);
    f.h.clock.set(r.received.plus_millis(31 * DAY_MS).unwrap());
    poke(&f, &sam);
    assert_eq!(behind(f.collect_after(&jo, 2)), Some(3));
    f.sam = sam;
}

fn keep_everything_keeps_everything(via: Via) {
    let (mut f, jo) = two(
        via,
        Config {
            limit_ms: None,
            ..config()
        },
    );
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 3).unwrap();
    ack(&f, &jo, 3).unwrap();
    f.h.clock.advance(400 * DAY_MS);
    poke(&f, &sam);
    assert_eq!(numbers(&f.collect_all(&jo)), vec![1, 2, 3]);
    f.sam = sam;
}

fn pruning_a_step_at_a_time(via: Via) {
    let mut f = Family::start_with(
        via,
        Config {
            tidy_batch: 2,
            ..config()
        },
    );
    let mut sam = f.sam.twin();
    for _ in 0..7 {
        f.send(&mut sam, 1).unwrap();
    }
    ack(&f, &sam, 8).unwrap();
    f.h.clock.advance(DEFAULT_GRACE_MS);
    // Each request drops at most two bundles; what's above stays whole and in order.
    let mut seen = Vec::new();
    for _ in 0..4 {
        poke(&f, &sam);
        let h = held_after(&f, &sam);
        seen.push(h);
        assert_eq!(
            numbers(&f.collect_after(&sam, h).unwrap()),
            ((h + 1)..=8).collect::<Vec<_>>()
        );
    }
    // The collect after each poke tidies too: steps of two, two at a time per request.
    assert!(seen.windows(2).all(|w| w[1] >= w[0]), "{seen:?}");
    assert_eq!(*seen.last().unwrap(), 8);
    assert_eq!(
        seen[0], 5,
        "two bundles in the poke and two in the collect: {seen:?}"
    );
    f.sam = sam;
}

fn a_full_household_is_freed_by_pruning(via: Via) {
    let mut f = Family::start_with(
        via,
        Config {
            max_household_bytes: 12_000,
            ..config()
        },
    );
    let mut sam = f.sam.twin();
    let mut sent = 0;
    let full = loop {
        match f.send(&mut sam, 3) {
            Ok(_) => sent += 1,
            Err(e) => break e,
        }
        assert!(sent < 100);
    };
    assert_eq!(full, MailboxError::Full);
    assert!(sent >= 2);
    // The refused entries are sent again once there's room.
    sam.next -= 3;
    let last = last_number(&f, &sam);
    ack(&f, &sam, last).unwrap();
    assert_eq!(f.send(&mut sam.twin(), 3).err(), Some(MailboxError::Full));
    f.h.clock.advance(DEFAULT_GRACE_MS);
    let r = f.send(&mut sam, 3).unwrap();
    assert_eq!(r.number, last + 1);
    // And there's room for as many again: the bytes dropped were freed.
    for _ in 1..sent {
        f.send(&mut sam, 3).unwrap();
    }
    f.sam = sam;
}

fn a_removed_devices_position_stops_counting(via: Via) {
    let (mut f, jo) = two(via, config());
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 3).unwrap();
    f.h.clock.advance(DEFAULT_GRACE_MS);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 0, "Jo holds number 3 back");
    f.remove(&mut sam, jo.id).unwrap();
    ack(&f, &sam, 4).unwrap();
    f.h.clock.advance(DEFAULT_GRACE_MS);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 3);
    f.sam = sam;
}

fn an_invites_copy(via: Via) {
    let f = Family::start_with(via, config());
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    let bytes = for_invite(&f, &f.sam, 1, &code);
    assert!(bytes.len() > 300);
    // Small parts after the first, which holds the header.
    put_invite_copy(&f, &f.sam, &code, &bytes, 128).unwrap();
    let ps = parts(&bytes, 128);
    // The same part again is fine; a different one under an index already stored is not.
    assert_eq!(
        put_invite_part(&f, &f.sam, code.ticket().hash(), ps[1].clone()),
        Ok(Done {})
    );
    assert_eq!(
        put_invite_part(&f, &f.sam, code.ticket().hash(), ps.last().unwrap().clone()),
        Ok(Done {})
    );
    let mut other = ps[1].clone();
    other.part[0] ^= 1;
    assert_eq!(
        put_invite_part(&f, &f.sam, code.ticket().hash(), other),
        Err(MailboxError::AlreadyExists)
    );
    let mut not_last = ps.last().unwrap().clone();
    not_last.last = false;
    assert_eq!(
        put_invite_part(&f, &f.sam, code.ticket().hash(), not_last),
        Err(MailboxError::AlreadyExists)
    );
    let (nora, _) = f.join(&code).unwrap();
    assert_eq!(fetch_invite_copy(&f, &nora).unwrap(), bytes);
    // Fetched again (a fetch cut off) until Nora says how far she has stored; then it's gone.
    assert_eq!(fetch_invite_copy(&f, &nora).unwrap(), bytes);
    ack(&f, &nora, 1).unwrap();
    assert_eq!(fetch_invite_copy(&f, &nora), Err(MailboxError::NotFound));
}

fn an_invites_copy_is_only_for_the_device_that_joined_with_it(via: Via) {
    let f = Family::start_with(via, config());
    let jo = f.add(&f.sam, true);
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    let bytes = for_invite(&f, &f.sam, 2, &code);
    // Only the device that left the invite may leave its copy.
    assert_eq!(
        put_invite_copy(&f, &jo, &code, &bytes, 1 << 20),
        Err(MailboxError::UnknownTicket)
    );
    put_invite_copy(&f, &f.sam, &code, &bytes, 1 << 20).unwrap();
    // Before the join nobody can fetch it, and after it only the device that joined: anyone else, Sam who left
    // it included, finds what they'd find if there were none.
    assert_eq!(fetch_invite_copy(&f, &jo), Err(MailboxError::NotFound));
    let (nora, _) = f.join(&code).unwrap();
    // Once used, the invite takes no more parts.
    let more = CopyPart {
        index: 9,
        last: true,
        part: vec![1],
    };
    assert_eq!(
        put_invite_part(&f, &f.sam, code.ticket().hash(), more),
        Err(MailboxError::TicketUsed)
    );
    let nothing = {
        let g = Family::start_with(Via::Memory, config());
        fetch_invite_copy(&g, &g.sam)
    };
    assert_eq!(fetch_invite_copy(&f, &jo), nothing);
    assert_eq!(fetch_invite_copy(&f, &f.sam), nothing);
    assert_eq!(fetch_invite_copy(&f, &nora).unwrap(), bytes);
}

fn an_invites_copy_goes_with_its_invite(via: Via) {
    let f = Family::start_with(via, config());
    let jo = f.add(&f.sam, true);
    // Cancelled by a removal.
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    put_invite_copy(
        &f,
        &f.sam,
        &code,
        &for_invite(&f, &f.sam, 2, &code),
        1 << 20,
    )
    .unwrap();
    let mut sam = f.sam.twin();
    let eli = f.add(&sam, false);
    let (code, r) = f.invite(&sam, true);
    r.unwrap();
    put_invite_copy(&f, &sam, &code, &for_invite(&f, &sam, 3, &code), 1 << 20).unwrap();
    f.remove(&mut sam, eli.id).unwrap();
    assert_eq!(f.join(&code).err(), Some(MailboxError::UnknownTicket));
    // Used without it: a copy not yet whole goes when the invite is used.
    let (code, r) = f.invite(&sam, true);
    r.unwrap();
    let bytes = for_invite(&f, &sam, 4, &code);
    put_invite_part(
        &f,
        &sam,
        code.ticket().hash(),
        parts(&bytes, 200)[0].clone(),
    )
    .unwrap();
    let (nora, _) = f.join(&code).unwrap();
    assert_eq!(fetch_invite_copy(&f, &nora), Err(MailboxError::NotFound));
    // A day old: the invite expires and its copy goes.
    let (code, r) = f.invite(&sam, true);
    r.unwrap();
    put_invite_copy(&f, &sam, &code, &for_invite(&f, &sam, 1, &code), 1 << 20).unwrap();
    f.h.clock.advance(membership::INVITE_LIFETIME_MS);
    assert_eq!(f.join(&code).err(), Some(MailboxError::Expired));
    let more = CopyPart {
        index: 0,
        last: true,
        part: vec![1],
    };
    // Tidying deletes an expired invite on its own: a copy left for it after that is for an invite not there.
    assert!(matches!(
        put_invite_part(&f, &sam, code.ticket().hash(), more),
        Err(MailboxError::Expired | MailboxError::UnknownTicket)
    ));
    let _ = jo;
}

fn an_invites_copy_holds_back_what_the_joiner_needs(via: Via) {
    // Sam alone; a copy at position 2 is left with an invite, and Sam's bundles after it wait for the joiner.
    // A grace period of an hour, so it passes while the copy (kept a day) waits.
    const HOUR: i64 = 3_600_000;
    let mut f = Family::start_with(
        via,
        Config {
            grace_ms: HOUR,
            ..config()
        },
    );
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    let (code, r) = f.invite(&sam, true);
    r.unwrap();
    put_invite_copy(&f, &sam, &code, &for_invite(&f, &sam, 2, &code), 1 << 20).unwrap();
    f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 3).unwrap();
    // While the copy waits, nothing after its position goes before the limit.
    f.h.clock.advance(HOUR);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 2);
    // Nora joins (number 4) and starts from the copy's position, 2: number 3 waits for her.
    let (nora, _) = f.join(&code).unwrap();
    ack(&f, &sam, 4).unwrap();
    f.h.clock.advance(HOUR);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 2);
    assert_eq!(numbers(&f.collect_after(&nora, 2).unwrap()), vec![3, 4]);
    ack(&f, &nora, 4).unwrap();
    f.h.clock.advance(HOUR);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 3);
    f.sam = sam;
}

fn a_copy_on_request(via: Via) {
    let (f, jo) = two(via, config());
    let eli = f.add(&f.sam, false);
    let asked = want(&f, &jo);
    assert_eq!(asked.device, None);
    // Asked again while it waits: the same request.
    assert_eq!(want(&f, &jo), asked);
    // Every other device sees it; the asker doesn't see its own.
    let seen = wanted(&f, &f.sam);
    assert_eq!(
        seen.copies,
        vec![CopyWanted {
            request: asked.request.clone(),
            device: Some(jo.id),
            expires: asked.expires,
            gaps: vec![]
        }]
    );
    assert_eq!(wanted(&f, &eli).copies.len(), 1);
    assert!(wanted(&f, &jo).copies.is_empty());
    assert_eq!(
        fetch_answer(&f, &jo, &asked.request),
        Err(MailboxError::NotFound)
    );
    // A device doesn't answer itself.
    let own = for_device(&f, &jo, 3, &jo);
    assert!(matches!(
        answer(&f, &jo, &asked.request, &own, 1 << 20),
        Err(MailboxError::BadRequest { .. })
    ));
    let bytes = for_device(&f, &eli, 3, &jo);
    answer(&f, &eli, &asked.request, &bytes, 100).unwrap();
    assert!(wanted(&f, &f.sam).copies.is_empty(), "answered");
    // Only the asking device fetches it.
    assert_eq!(
        fetch_answer(&f, &f.sam, &asked.request),
        Err(MailboxError::Expired)
    );
    assert_eq!(fetch_answer(&f, &jo, &asked.request).unwrap(), bytes);
    // Fetched again until Jo says how far it has stored; then it's gone.
    assert_eq!(fetch_answer(&f, &jo, &asked.request).unwrap(), bytes);
    ack(&f, &jo, 3).unwrap();
    assert_eq!(
        fetch_answer(&f, &jo, &asked.request),
        Err(MailboxError::Expired)
    );
    // Asked again after an answer it couldn't take: a new request.
    let again = want(&f, &jo);
    assert_ne!(again.request, asked.request);
}

fn two_answers_race(via: Via) {
    let (f, jo) = two(via, config());
    let eli = f.add(&f.sam, true);
    let asked = want(&f, &jo);
    let from_sam = parts(&for_device(&f, &f.sam, 3, &jo), 20);
    let from_eli = parts(&for_device(&f, &eli, 3, &jo), 20);
    assert!(from_sam.len() >= 2 && from_eli.len() >= 2);
    // Both start; Eli's last part arrives first.
    answer_part(&f, &f.sam, &asked.request, from_sam[0].clone()).unwrap();
    for p in &from_eli {
        answer_part(&f, &eli, &asked.request, p.clone()).unwrap();
    }
    assert_eq!(
        answer_part(&f, &f.sam, &asked.request, from_sam[1].clone()),
        Err(MailboxError::AlreadyExists)
    );
    // Eli's last part again (its answer lost) is fine.
    assert_eq!(
        answer_part(&f, &eli, &asked.request, from_eli.last().unwrap().clone()),
        Ok(Done {})
    );
    let got = fetch_answer(&f, &jo, &asked.request).unwrap();
    assert_eq!(
        got,
        from_eli
            .iter()
            .flat_map(|p| p.part.clone())
            .collect::<Vec<_>>()
    );
}

fn a_wanted_copy_goes_after_its_time(via: Via) {
    let (f, jo) = two(via, config());
    let asked = want(&f, &jo);
    let bytes = for_device(&f, &f.sam, 2, &jo);
    f.h.clock.advance(COPY_TTL_MS);
    assert_eq!(
        answer(&f, &f.sam, &asked.request, &bytes, 1 << 20),
        Err(MailboxError::Expired)
    );
    assert_eq!(
        fetch_answer(&f, &jo, &asked.request),
        Err(MailboxError::Expired)
    );
    assert!(wanted(&f, &f.sam).copies.is_empty());
    // An answer left in time goes at the same moment.
    let asked = want(&f, &jo);
    answer(&f, &f.sam, &asked.request, &bytes, 1 << 20).unwrap();
    f.h.clock.advance(COPY_TTL_MS);
    assert_eq!(
        fetch_answer(&f, &jo, &asked.request),
        Err(MailboxError::Expired)
    );
}

fn a_wanted_copy_for_a_removed_device(via: Via) {
    let (mut f, jo) = two(via, config());
    let eli = f.add(&f.sam, false);
    let asked = want(&f, &eli);
    let mut sam = f.sam.twin();
    // Jo starts answering, then Eli is removed: the request and what was left for it go.
    let bytes = for_device(&f, &jo, 3, &eli);
    answer_part(&f, &jo, &asked.request, parts(&bytes, 100)[0].clone()).unwrap();
    f.remove(&mut sam, eli.id).unwrap();
    assert!(wanted(&f, &sam).copies.is_empty());
    assert_eq!(
        answer(&f, &jo, &asked.request, &bytes, 1 << 20),
        Err(MailboxError::Expired)
    );
    assert_eq!(
        fetch_answer(&f, &eli, &asked.request),
        Err(MailboxError::NotAMember)
    );
    // A request answered by a device that is then removed waits for another answer.
    let asked = want(&f, &jo);
    let nora = f.add(&sam, true);
    answer(
        &f,
        &nora,
        &asked.request,
        &for_device(&f, &nora, 1, &jo),
        1 << 20,
    )
    .unwrap();
    f.remove(&mut sam, nora.id).unwrap();
    assert_eq!(
        fetch_answer(&f, &jo, &asked.request),
        Err(MailboxError::NotFound)
    );
    assert_eq!(wanted(&f, &sam).copies.len(), 1);
    f.sam = sam;
}

fn copies_are_checked_and_limited(via: Via) {
    let (f, jo) = two(
        via,
        Config {
            max_copy_bytes: 4096,
            max_waiting_copies: 2,
            ..config()
        },
    );
    let eli = f.add(&f.sam, false);
    let asked = want(&f, &jo);
    // Sealed to someone else, made by someone else, or not a copy at all: refused, and nothing kept.
    let to_eli = for_device(&f, &f.sam, 3, &eli);
    assert!(matches!(
        answer(&f, &f.sam, &asked.request, &to_eli, 1 << 20),
        Err(MailboxError::BadRequest { .. })
    ));
    let by_eli = for_device(&f, &eli, 3, &jo);
    assert!(matches!(
        answer(&f, &f.sam, &asked.request, &by_eli, 1 << 20),
        Err(MailboxError::BadRequest { .. })
    ));
    let junk = CopyPart {
        index: 0,
        last: true,
        part: b"not a copy at all".to_vec(),
    };
    assert!(matches!(
        answer_part(&f, &f.sam, &asked.request, junk),
        Err(MailboxError::BadRequest { .. })
    ));
    // A forged signature.
    let mut forged = for_device(&f, &f.sam, 3, &jo);
    let at = forged
        .windows(11)
        .position(|w| w == b"\"signature\"")
        .unwrap()
        + 14;
    forged[at] = if forged[at] == b'A' { b'B' } else { b'A' };
    assert_eq!(
        answer(&f, &f.sam, &asked.request, &forged, 1 << 20),
        Err(MailboxError::BadSignature)
    );
    // Parts in order.
    let ps = parts(&for_device(&f, &f.sam, 3, &jo), 100);
    assert!(matches!(
        answer_part(&f, &f.sam, &asked.request, ps[1].clone()),
        Err(MailboxError::BadRequest { .. })
    ));
    // Over the size a copy may be.
    let big = CopyPart {
        index: 1,
        last: false,
        part: vec![0; 4096],
    };
    answer_part(&f, &f.sam, &asked.request, ps[0].clone()).unwrap();
    assert_eq!(
        answer_part(&f, &f.sam, &asked.request, big),
        Err(MailboxError::TooLarge { limit: 4096 })
    );
    // A part over 1 MB.
    let huge = CopyPart {
        index: 1,
        last: false,
        part: vec![0; MAX_COPY_PART + 1],
    };
    assert!(matches!(
        answer_part(&f, &f.sam, &asked.request, huge),
        Err(MailboxError::TooLarge { .. })
    ));
    // How many copies may wait: two here (Sam's, being made, and Eli's).
    answer_part(
        &f,
        &eli,
        &asked.request,
        parts(&for_device(&f, &eli, 3, &jo), 100)[0].clone(),
    )
    .unwrap();
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    assert_eq!(
        put_invite_copy(
            &f,
            &f.sam,
            &code,
            &for_invite(&f, &f.sam, 3, &code),
            1 << 20
        ),
        Err(MailboxError::Full)
    );
}

fn files_go_once_everyone_holds_them(via: Via) {
    let (f, jo) = two(via, config());
    let photo = |text: &[u8]| {
        let id = RowId::file(text);
        let address = f.sam.ring.file_address(&id).unwrap();
        (
            address,
            SealedFile::seal(text, &id, f.sam.ring.current().unwrap()),
        )
    };
    let (fetched, sealed) = photo(b"Biscuit at the park");
    f.h.mailbox
        .put_file(&f.sam.authed(
            PutFile {
                household: f.household,
                address: fetched,
                file: sealed,
            },
            f.now(),
        ))
        .unwrap();
    let (unfetched, sealed) = photo(b"the Honda's registration");
    f.h.mailbox
        .put_file(&f.sam.authed(
            PutFile {
                household: f.household,
                address: unfetched,
                file: sealed,
            },
            f.now(),
        ))
        .unwrap();
    let get = |d: &Device, address| {
        f.h.mailbox.get_file(&d.authed(
            GetFile {
                household: f.household,
                address,
            },
            f.now(),
        ))
    };
    get(&jo, fetched).unwrap();
    f.h.clock.advance(DEFAULT_GRACE_MS);
    poke(&f, &f.sam);
    assert_eq!(get(&f.sam, fetched), Err(MailboxError::NotFound));
    // One that Jo never fetched stays until the limit.
    assert!(get(&f.sam, unfetched).is_ok());
    f.h.clock.advance(DEFAULT_LIMIT_MS - DEFAULT_GRACE_MS);
    poke(&f, &f.sam);
    assert_eq!(get(&f.sam, unfetched), Err(MailboxError::NotFound));
}

fn a_file_is_wanted(via: Via) {
    let (f, jo) = two(via, config());
    let id = RowId::file(b"Nora's school photo");
    let address = jo.ring.file_address(&id).unwrap();
    let want_it = || {
        f.h.mailbox.want_file(&jo.authed(
            WantFile {
                household: f.household,
                address,
            },
            f.now(),
        ))
    };
    assert_eq!(want_it(), Ok(Done {}));
    assert_eq!(want_it(), Ok(Done {}));
    assert_eq!(wanted(&f, &f.sam).files, vec![address]);
    assert_eq!(wanted(&f, &jo).files, vec![address]);
    // Sam holds it and stores it again: the note goes.
    let file = SealedFile::seal(b"Nora's school photo", &id, f.sam.ring.current().unwrap());
    f.h.mailbox
        .put_file(&f.sam.authed(
            PutFile {
                household: f.household,
                address,
                file,
            },
            f.now(),
        ))
        .unwrap();
    assert!(wanted(&f, &f.sam).files.is_empty());
    // A note nobody answers goes after its time.
    let other = jo.ring.file_address(&RowId::file(b"lost")).unwrap();
    f.h.mailbox
        .want_file(&jo.authed(
            WantFile {
                household: f.household,
                address: other,
            },
            f.now(),
        ))
        .unwrap();
    f.h.clock.advance(COPY_TTL_MS);
    assert!(wanted(&f, &f.sam).files.is_empty());
}

/// Rings recorded, for the in-process tests.
#[derive(Default)]
struct Rang(Mutex<Vec<String>>);

impl Ringer for Rang {
    fn ring(&self, addresses: Vec<String>) {
        self.0.lock().unwrap().extend(addresses);
    }
}

#[test]
fn storing_something_rings_every_other_device_once() {
    let rang = Arc::new(Rang::default());
    let config = Config {
        wake_relays: vec!["https://wake.example.com".into()],
        ..config()
    };
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let service =
        MailboxService::new(MemoryStorage::new(), clock.clone(), config).with_ringer(rang.clone());
    let mut f = Family::start_on(Harness {
        mailbox: Box::new(service),
        clock,
        server: None,
        dir: None,
    });
    let mut jo = f.add(&f.sam, true);
    let eli = f.add(&f.sam, false);
    let set = |d: &Device, address: &str| {
        f.h.mailbox
            .set_wake(&d.authed(
                SetWake {
                    household: f.household,
                    device: d.id,
                    address: address.into(),
                },
                f.now(),
            ))
            .unwrap()
    };
    set(&f.sam, "https://wake.example.com/w/sam");
    set(&jo, "https://wake.example.com/w/jo");
    set(&eli, "https://wake.example.com/w/eli");
    let take = || {
        let mut rung = std::mem::take(&mut *rang.0.lock().unwrap());
        rung.sort();
        rung
    };
    assert!(take().is_empty(), "setting an address rings nobody");
    f.send(&mut jo, 1).unwrap();
    assert_eq!(
        take(),
        vec![
            "https://wake.example.com/w/eli",
            "https://wake.example.com/w/sam"
        ]
    );
    // A resend stores nothing new and rings nobody; a refused request rings nobody.
    let _ = ack(&f, &jo, 99);
    assert!(take().is_empty());
    want(&f, &eli);
    assert_eq!(
        take(),
        vec![
            "https://wake.example.com/w/jo",
            "https://wake.example.com/w/sam"
        ]
    );
    let address = jo.ring.file_address(&RowId::file(b"x")).unwrap();
    f.h.mailbox
        .want_file(&jo.authed(
            WantFile {
                household: f.household,
                address,
            },
            f.now(),
        ))
        .unwrap();
    assert_eq!(take().len(), 2);
    // A removed device is rung no more, and an empty address clears one.
    let mut sam = f.sam.twin();
    f.remove(&mut sam, eli.id).unwrap();
    assert_eq!(take(), vec!["https://wake.example.com/w/jo"]);
    set(&jo, "");
    jo.take_keys(&f.collect_keys(&jo).unwrap());
    f.send(&mut sam, 1).unwrap();
    assert!(take().is_empty());
    f.sam = sam;
}

fn the_limit_counts_from_receipt_even_before_first_ack(via: Via) {
    // Jo joins and says nothing for twenty days: the limit still counts from when the bundle arrived.
    let mut f = Family::start_with(via, config());
    let jo = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    let r = f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 3).unwrap();
    f.h.clock.advance(20 * DAY_MS);
    ack(&f, &jo, 2).unwrap();
    // Twenty-nine days after receipt: still held.
    f.h.clock.set(r.received.plus_millis(29 * DAY_MS).unwrap());
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 0);
    // Thirty days after receipt: dropped by the limit.
    f.h.clock
        .set(r.received.plus_millis(DEFAULT_LIMIT_MS).unwrap());
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 3);
    f.sam = sam;
}

fn too_far_behind_says_the_last_number(via: Via) {
    let (mut f, jo) = two(via, config());
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 3).unwrap();
    ack(&f, &jo, 3).unwrap();
    f.h.clock.advance(DEFAULT_GRACE_MS);
    poke(&f, &sam);
    assert_eq!(
        f.collect_after(&jo, 1).err(),
        Some(MailboxError::TooFarBehind {
            held_after: 3,
            last: 4
        })
    );
    f.sam = sam;
}

fn cancelling_an_invite(via: Via) {
    let f = Family::start_with(via, config());
    let jo = f.add(&f.sam, true);
    let cancel = |by: &Device, code: &InviteCode| {
        f.h.mailbox.cancel_invite(&by.authed(
            CancelInvite {
                household: f.household,
                ticket_hash: code.ticket().hash(),
            },
            f.now(),
        ))
    };
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    put_invite_copy(
        &f,
        &f.sam,
        &code,
        &for_invite(&f, &f.sam, 2, &code),
        1 << 20,
    )
    .unwrap();
    // Only the device that left it.
    assert_eq!(cancel(&jo, &code), Err(MailboxError::NotFound));
    assert_eq!(cancel(&f.sam, &code), Ok(Done {}));
    assert_eq!(f.join(&code).err(), Some(MailboxError::UnknownTicket));
    // Gone, its copy with it: there's room for as many copies again, and cancelling again finds nothing.
    assert_eq!(cancel(&f.sam, &code), Err(MailboxError::NotFound));
    // One already used can't be.
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    f.join(&code).unwrap();
    assert_eq!(cancel(&f.sam, &code), Err(MailboxError::NotFound));
}

fn a_copy_request_names_its_gaps(via: Via) {
    let (f, jo) = two(via, config());
    // Badly formed: out of order, touching, from 0, too many.
    for bad in [
        vec![[5, 9], [1, 2]],
        vec![[1, 2], [3, 4]],
        vec![[0, 2]],
        vec![[4, 3]],
        (0..300).map(|i| [3 * i + 1, 3 * i + 1]).collect(),
    ] {
        assert!(matches!(
            want_gaps(&f, &jo, bad),
            Err(MailboxError::BadRequest { .. })
        ));
    }
    let asked = want_gaps(&f, &jo, vec![[3, 7], [9, 9]]).unwrap();
    assert_eq!(asked.gaps, vec![[3, 7], [9, 9]]);
    assert_eq!(wanted(&f, &f.sam).copies[0].gaps, vec![[3, 7], [9, 9]]);
    // Asked again while it waits: the same request, what's missing as said now.
    let again = want_gaps(&f, &jo, vec![[4, 7]]).unwrap();
    assert_eq!(
        (again.request, again.gaps.clone()),
        (asked.request, vec![[4, 7]])
    );
    assert_eq!(wanted(&f, &f.sam).copies[0].gaps, vec![[4, 7]]);
}

fn a_household_adding_a_device_every_few_weeks_still_drops_old_items(via: Via) {
    // Sam alone, saying how far it has stored each time; a new device every three weeks that hasn't said yet.
    let mut f = Family::start_with(via, config());
    let mut sam = f.sam.twin();
    let mut joined = Vec::new();
    let first = f.send(&mut sam, 1).unwrap();
    for _ in 0..3 {
        ack(&f, &sam, last_number(&f, &sam)).unwrap();
        f.h.clock.advance(21 * DAY_MS);
        joined.push(f.add(&sam, false));
        f.send(&mut sam, 1).unwrap();
    }
    ack(&f, &sam, last_number(&f, &sam)).unwrap();
    poke(&f, &sam);
    // The first bundle came before every newcomer's start: it went, though one device or another has always been
    // new; what came after the newest's start waits for it.
    assert!(
        held_after(&f, &sam) >= first.number,
        "{}",
        held_after(&f, &sam)
    );
    let newest = joined.last().unwrap();
    let start = f.list(&sam).current_member(&newest.id).unwrap().joined_at;
    assert!(held_after(&f, &sam) <= start);
    assert!(f.collect_after(newest, start).is_ok());
    f.sam = sam;
}

fn a_device_that_never_said_gets_too_far_behind_after_the_limit(via: Via) {
    // Jo never acknowledges. Sam's bundles before Jo joined go after the grace period; the bundle after Jo's
    // start waits past grace, then goes at limit_ms, returning TooFarBehind when Jo collects from its join.
    let mut f = Family::start_with(via, config());
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    f.send(&mut sam, 1).unwrap();
    let jo = f.add(&sam, true);
    let after_jo = f.send(&mut sam, 1).unwrap();
    ack(&f, &sam, 5).unwrap();
    f.h.clock.advance(DEFAULT_GRACE_MS);
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 3);
    assert_eq!(numbers(&f.collect_after(&jo, 4).unwrap()), vec![5]);
    f.h.clock
        .set(after_jo.received.plus_millis(DEFAULT_LIMIT_MS).unwrap());
    poke(&f, &sam);
    assert_eq!(held_after(&f, &sam), 5);
    assert_eq!(
        f.collect_after(&jo, 4).err(),
        Some(MailboxError::TooFarBehind {
            held_after: 5,
            last: 5,
        })
    );
    f.sam = sam;
}

fn an_answer_goes_only_on_an_acknowledgment_after_its_last_part(via: Via) {
    let (f, jo) = two(via, config());
    let asked = want(&f, &jo);
    let bytes = for_device(&f, &f.sam, 2, &jo);
    answer(&f, &f.sam, &asked.request, &bytes, 1 << 20).unwrap();
    // Jo says how far it has stored for other progress before fetching: the answer stays.
    ack(&f, &jo, 2).unwrap();
    assert_eq!(fetch_answer(&f, &jo, &asked.request).unwrap(), bytes);
    // Once fetched to its last part, Jo's next acknowledgment ends it.
    ack(&f, &jo, 2).unwrap();
    assert_eq!(
        fetch_answer(&f, &jo, &asked.request),
        Err(MailboxError::Expired)
    );
}

fn the_first_part_holds_the_whole_header(via: Via) {
    let f = Family::start_with(via, config());
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    let bytes = for_invite(&f, &f.sam, 1, &code);
    let short = CopyPart {
        index: 0,
        last: false,
        part: bytes[..100].to_vec(),
    };
    assert!(matches!(
        put_invite_part(&f, &f.sam, code.ticket().hash(), short),
        Err(MailboxError::BadRequest { .. })
    ));
    // Nothing was kept: the whole copy, properly cut, goes in.
    put_invite_copy(&f, &f.sam, &code, &bytes, 100).unwrap();
}
