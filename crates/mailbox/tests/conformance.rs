//! The conformance suite, written against the protocol crate's `Mailbox` trait and run four ways: in process
//! over memory, in process over SQLite, through the HTTP client against a server on 127.0.0.1, and through the
//! same client against the Cloudflare Worker under `wrangler dev` (ignored unless services/mailbox/check.sh runs them).

mod common;

use std::sync::Barrier;

use common::*;
use homefellow_mailbox::Config;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::{Admission, Signed, Start};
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
    starting,
    inviting_and_joining,
    retrying_the_same_pending_invite,
    a_used_ticket,
    an_expired_ticket,
    a_cancelled_invite,
    a_childs_device_cant_change_who_belongs,
    a_stale_list_version,
    bad_signatures_and_unknown_devices,
    a_removed_device_is_refused,
    a_stale_key,
    an_oversized_bundle,
    entry_numbers_carry_on,
    a_replayed_request,
    a_timestamp_too_far_off,
    over_the_storage_limit,
    files,
    waking,
    recovery,
    recovery_lookups_are_rate_limited,
    collecting_in_pages,
    two_membership_requests_on_one_version,
    many_devices_sending_at_once,
    a_removal_in_the_middle,
    a_devices_own_check_agrees,
    hostile_numbers_are_refused,
);

fn starting(via: Via) {
    let f = Family::start(via);
    let list = f.list(&f.sam);
    assert_eq!((list.version, list.key_number, list.as_of), (1, 1, 1));
    assert!(list.current_member(&f.sam.id).unwrap().adult);
    let items = f.collect_all(&f.sam);
    assert_eq!(items.len(), 1);
    assert!(matches!(items[0].item, DeliveryItem::Started { .. }));
    assert_eq!((items[0].number, items[0].received), (1, t0()));
    // The same household can't be started twice.
    let again = Signed::sign_self(
        Start {
            household: f.household,
            keys: f.sam.keys(),
        },
        &f.sam.sign,
    )
    .unwrap();
    assert_eq!(f.h.mailbox.start(&again), Err(MailboxError::AlreadyExists));
    // A start signed by a key other than the one it names.
    let other = Device::new();
    let mut forged = Signed::sign_self(
        Start {
            household: HouseholdId::random(),
            keys: other.keys(),
        },
        &other.sign,
    )
    .unwrap();
    forged.body.keys.signing_key = f.sam.sign.verifying_key();
    assert_eq!(f.h.mailbox.start(&forged), Err(MailboxError::BadSignature));
}

fn inviting_and_joining(via: Via) {
    let f = Family::start(via);
    let (code, r) = f.invite(&f.sam, true);
    assert_eq!(r, Ok(Done {}));
    let (jo, response) = f.join(&code).unwrap();
    assert_eq!(response.members.version, 2);
    let member = response.members.current_member(&jo.id).unwrap();
    assert!(member.adult);
    assert_eq!(member.joined_at, 2);
    assert!(response
        .members
        .used_invites
        .contains(&code.ticket().hash()));
    // Jo starts from the list in the welcome package and checks every change since.
    let welcome = response.welcome.open(&code.wrap_key()).unwrap();
    let items = f.collect_all(&jo);
    let worked_out = welcome.members.catch_up(&items).unwrap();
    worked_out.check_same(&f.list(&jo)).unwrap();
    let DeliveryItem::Joined {
        admission: Admission::Invite { .. },
        ..
    } = &items[1].item
    else {
        panic!("joined")
    };
    // An unknown ticket.
    assert_eq!(
        f.h.mailbox
            .join(&f.join_request(&membership::InviteCode::generate(), &Device::new())),
        Err(MailboxError::UnknownTicket)
    );
    // Joining for an unknown household.
    let mut lost = f.join_request(&code, &Device::new());
    lost.body.household = HouseholdId::random();
    assert!(f.h.mailbox.join(&lost).is_err());
}

fn retrying_the_same_pending_invite(via: Via) {
    let f = Family::start(via);
    let jo = f.add(&f.sam, true);
    let list = f.list(&f.sam);
    let code = membership::InviteCode::generate();
    let authorisation = Signed::sign(
        membership::Authorisation::new(&list, &code, false, f.now()).unwrap(),
        f.sam.id,
        &f.sam.sign,
    )
    .unwrap();
    let package = membership::WelcomePackage {
        household: f.household,
        keys: f.sam.ring.clone(),
        members: list,
    };
    let mut invite = LeaveInvite {
        authorisation,
        welcome: package.seal(&code.wrap_key()).unwrap(),
    };
    let leave = |request: &Authed<LeaveInvite>| f.h.mailbox.leave_invite(request);
    let first = f.sam.authed(invite.clone(), f.now());
    leave(&first).unwrap();
    // A duplicated delivery is still stale. Only a newly signed request may retry the same invite.
    assert!(matches!(
        leave(&first),
        Err(MailboxError::StaleRequest { .. })
    ));
    leave(&f.sam.authed(invite.clone(), f.now())).unwrap();
    assert_eq!(
        leave(&jo.authed(invite.clone(), f.now())),
        Err(MailboxError::AlreadyExists)
    );
    invite.welcome = package.seal(&code.wrap_key()).unwrap();
    assert_eq!(
        leave(&f.sam.authed(invite, f.now())),
        Err(MailboxError::AlreadyExists)
    );
    f.join(&code).unwrap();
    assert_eq!(f.join(&code).err(), Some(MailboxError::TicketUsed));
}

fn a_used_ticket(via: Via) {
    let f = Family::start(via);
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    f.join(&code).unwrap();
    assert_eq!(f.join(&code).err(), Some(MailboxError::TicketUsed));
    // Leaving the same invite again is refused too.
    let list = f.list(&f.sam);
    let authorisation = Signed::sign(
        membership::Authorisation::new(&list, &code, true, f.now()).unwrap(),
        f.sam.id,
        &f.sam.sign,
    )
    .unwrap();
    let welcome = membership::WelcomePackage {
        household: f.household,
        keys: f.sam.ring.clone(),
        members: list,
    }
    .seal(&code.wrap_key())
    .unwrap();
    let again = f.h.mailbox.leave_invite(&f.sam.authed(
        LeaveInvite {
            authorisation,
            welcome,
        },
        f.now(),
    ));
    assert_eq!(again, Err(MailboxError::TicketUsed));
}

fn an_expired_ticket(via: Via) {
    let f = Family::start(via);
    let (code, r) = f.invite(&f.sam, false);
    r.unwrap();
    f.h.clock.advance(membership::INVITE_LIFETIME_MS);
    assert_eq!(f.join(&code).err(), Some(MailboxError::Expired));
    // An authorisation that has already expired, or lasts more than a day, isn't stored.
    let list = f.list(&f.sam);
    let code = membership::InviteCode::generate();
    let mut auth = membership::Authorisation::new(&list, &code, true, f.now()).unwrap();
    auth.expires = f
        .now()
        .plus_millis(2 * membership::INVITE_LIFETIME_MS)
        .unwrap();
    let welcome = membership::WelcomePackage {
        household: f.household,
        keys: f.sam.ring.clone(),
        members: list.clone(),
    }
    .seal(&code.wrap_key())
    .unwrap();
    let signed = Signed::sign(auth.clone(), f.sam.id, &f.sam.sign).unwrap();
    let r = f.h.mailbox.leave_invite(&f.sam.authed(
        LeaveInvite {
            authorisation: signed,
            welcome: welcome.clone(),
        },
        f.now(),
    ));
    assert!(matches!(r, Err(MailboxError::BadRequest { .. })));
    auth.expires = f.now();
    let signed = Signed::sign(auth, f.sam.id, &f.sam.sign).unwrap();
    let r = f.h.mailbox.leave_invite(&f.sam.authed(
        LeaveInvite {
            authorisation: signed,
            welcome,
        },
        f.now(),
    ));
    assert_eq!(r, Err(MailboxError::Expired));
}

fn a_cancelled_invite(via: Via) {
    let f = Family::start(via);
    let jo = f.add(&f.sam, true);
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    let mut sam = f.sam.twin();
    f.remove(&mut sam, jo.id).unwrap();
    assert_eq!(f.join(&code).err(), Some(MailboxError::UnknownTicket));
    let items = f.collect_all(&f.sam);
    let DeliveryItem::Removed {
        cancelled_invites, ..
    } = &items.last().unwrap().item
    else {
        panic!("removed")
    };
    assert_eq!(cancelled_invites, &vec![code.ticket().hash()]);
}

fn a_childs_device_cant_change_who_belongs(via: Via) {
    let f = Family::start(via);
    let mut eli = f.add(&f.sam, false);
    let jo = f.add(&f.sam, true);
    assert!(!f.list(&eli).current_member(&eli.id).unwrap().adult);
    let (_, r) = f.invite(&eli, true);
    assert_eq!(r, Err(MailboxError::ChildDevice));
    let list = f.list(&eli);
    let remove = f.remove_request(&eli, &list, jo.id);
    assert_eq!(
        f.h.mailbox.remove_device(&remove),
        Err(MailboxError::ChildDevice)
    );
    eli.ring = f.sam.ring.clone();
    let set = f.set_recovery_request(&eli, &list, &RecoveryCode::generate());
    assert_eq!(
        f.h.mailbox.set_recovery(&set),
        Err(MailboxError::ChildDevice)
    );
    // An adult forwarding an authorisation a child signed is refused as well.
    let code = membership::InviteCode::generate();
    let authorisation = Signed::sign(
        membership::Authorisation::new(&list, &code, true, f.now()).unwrap(),
        eli.id,
        &eli.sign,
    )
    .unwrap();
    let welcome = membership::WelcomePackage {
        household: f.household,
        keys: f.sam.ring.clone(),
        members: list,
    }
    .seal(&code.wrap_key())
    .unwrap();
    let r = f.h.mailbox.leave_invite(&f.sam.authed(
        LeaveInvite {
            authorisation,
            welcome,
        },
        f.now(),
    ));
    assert_eq!(r, Err(MailboxError::ChildDevice));
    // A child's device holds the same data: it sends and collects like any other.
    f.send(&mut eli, 2).unwrap();
}

fn a_stale_list_version(via: Via) {
    let f = Family::start(via);
    let old = f.list(&f.sam);
    let jo = f.add(&f.sam, true);
    let current = f.list(&f.sam).version;
    let (_, r) = f.invite_against(&f.sam, &old, true);
    assert_eq!(r, Err(MailboxError::StaleList { current }));
    let set = f.set_recovery_request(&f.sam, &old, &RecoveryCode::generate());
    assert_eq!(
        f.h.mailbox.set_recovery(&set),
        Err(MailboxError::StaleList { current })
    );
    // A removal made against a list from before the last change.
    let list = f.list(&f.sam);
    let remove = f.remove_request(&f.sam, &list, jo.id);
    f.add(&f.sam, false);
    assert_eq!(
        f.h.mailbox.remove_device(&remove),
        Err(MailboxError::StaleList {
            current: current + 1
        })
    );
}

fn bad_signatures_and_unknown_devices(via: Via) {
    let f = Family::start(via);
    let req = ReadMembers {
        household: f.household,
    };
    // Signed by another key in Sam's name.
    let mut forged = f.sam.authed(req.clone(), f.now());
    forged.auth.signature = Device::new().authed(req.clone(), f.now()).auth.signature;
    assert_eq!(
        f.h.mailbox.read_members(&forged),
        Err(MailboxError::BadSignature)
    );
    // A changed body under Sam's signature.
    let mut changed = f.sam.authed(
        CollectAfter {
            household: f.household,
            after: 0,
            ack_through: None,
        },
        f.now(),
    );
    changed.request.after = 1;
    assert_eq!(
        f.h.mailbox.collect(&changed),
        Err(MailboxError::BadSignature)
    );
    // A device not on the list.
    let stranger = Device::new();
    assert_eq!(
        f.h.mailbox.read_members(&stranger.authed(req, f.now())),
        Err(MailboxError::NotAMember)
    );
    // A household nobody started.
    let nowhere = f.sam.authed(
        ReadMembers {
            household: HouseholdId::random(),
        },
        f.now(),
    );
    assert_eq!(
        f.h.mailbox.read_members(&nowhere),
        Err(MailboxError::UnknownHousehold)
    );
    // A bundle whose own signature is broken, under a good request signature.
    let mut d = f.sam.twin();
    let entries = d.entries(1, f.now());
    let mut bundle = d.seal(f.household, &entries);
    bundle.sealed[30] ^= 1;
    assert_eq!(f.send_bundle(&d, bundle), Err(MailboxError::BadSignature));
    // Another device's bundle, sent by Sam.
    let mut jo = f.add(&f.sam, true);
    let entries = jo.entries(1, f.now());
    let bundle = jo.seal(f.household, &entries);
    assert!(matches!(
        f.send_bundle(&f.sam, bundle),
        Err(MailboxError::BadRequest { .. })
    ));
}

fn a_removed_device_is_refused(via: Via) {
    let f = Family::start(via);
    let mut jo = f.add(&f.sam, true);
    f.send(&mut jo, 1).unwrap();
    let mut sam = f.sam.twin();
    f.remove(&mut sam, jo.id).unwrap();
    let req = ReadMembers {
        household: f.household,
    };
    assert_eq!(
        f.h.mailbox.read_members(&jo.authed(req, f.now())),
        Err(MailboxError::NotAMember)
    );
    assert_eq!(f.send(&mut jo, 1), Err(MailboxError::NotAMember));
    assert_eq!(f.collect_keys(&jo), Err(MailboxError::NotAMember));
    assert_eq!(f.collect_after(&jo, 0), Err(MailboxError::NotAMember));
    let (_, r) = f.invite_against(&jo, &f.list(&f.sam), true);
    assert_eq!(r, Err(MailboxError::NotAMember));
}

fn a_stale_key(via: Via) {
    let f = Family::start(via);
    let mut jo = f.add(&f.sam, true);
    let nora = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    f.remove(&mut sam, nora.id).unwrap();
    // Jo seals with key 1, not knowing about the removal.
    let entries = jo.entries(2, f.now());
    let old = jo.seal(f.household, &entries);
    assert_eq!(old.key_number, 1);
    assert_eq!(
        f.send_bundle(&jo, old),
        Err(MailboxError::StaleKey { current: 2 })
    );
    // A key number from the future.
    let mut ahead = jo.ring.clone();
    ahead.insert(HouseholdKey::generate(3));
    let future = Bundle::seal(
        f.household,
        &entries,
        ahead.get(3).unwrap(),
        jo.id,
        &jo.sign,
    )
    .unwrap();
    assert!(matches!(
        f.send_bundle(&jo, future),
        Err(MailboxError::BadRequest { .. })
    ));
    jo.take_keys(&f.collect_keys(&jo).unwrap());
    assert_eq!(jo.ring.current().unwrap().number(), 2);
    let resealed = jo.seal(f.household, &entries);
    f.send_bundle(&jo, resealed).unwrap();
}

fn an_oversized_bundle(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            max_bundle_bytes: 4000,
            ..Config::default()
        },
    );
    let mut sam = f.sam.twin();
    let entries = sam.entries_sized(1, f.now(), 5000);
    let big = sam.seal(f.household, &entries);
    assert_eq!(
        f.send_bundle(&sam, big),
        Err(MailboxError::TooLarge { limit: 4000 })
    );
    // Nothing was stored, so the same numbers go through once small enough.
    sam.next = 1;
    f.send(&mut sam, 1).unwrap();
}

fn entry_numbers_carry_on(via: Via) {
    let f = Family::start(via);
    let mut sam = f.sam.twin();
    // A first bundle must start at 1.
    sam.next = 2;
    assert_eq!(
        f.send(&mut sam, 1),
        Err(MailboxError::NumbersDontCarryOn { last_stored: 0 })
    );
    sam.next = 1;
    let entries = sam.entries(3, f.now());
    let first = sam.seal(f.household, &entries);
    let receipt = f.send_bundle(&sam, first.clone()).unwrap();
    // The same bundle again: the same number, stored once.
    f.h.clock.advance(1000);
    assert_eq!(f.send_bundle(&sam, first), Ok(receipt));
    // The same entries sealed again are a different bundle (a new nonce): the device should resend its bytes.
    assert_eq!(
        f.send_bundle(&sam, sam.seal(f.household, &entries)),
        Err(MailboxError::DifferentBundle)
    );
    // A gap: entries 5 and 6 after 3.
    sam.next = 5;
    assert_eq!(
        f.send(&mut sam, 2),
        Err(MailboxError::NumbersDontCarryOn { last_stored: 3 })
    );
    // An overlap: entries 2 to 4.
    sam.next = 2;
    assert_eq!(
        f.send(&mut sam, 3),
        Err(MailboxError::NumbersDontCarryOn { last_stored: 3 })
    );
    sam.next = 4;
    let next = f.send(&mut sam, 2).unwrap();
    assert_eq!(next.number, receipt.number + 1);
    let bundles: Vec<_> = f
        .collect_all(&sam)
        .iter()
        .filter_map(|d| d.as_stamped_bundle())
        .collect();
    assert_eq!(
        bundles
            .iter()
            .map(|b| (b.bundle.first, b.bundle.last))
            .collect::<Vec<_>>(),
        vec![(1, 3), (4, 5)]
    );
}

fn a_replayed_request(via: Via) {
    let f = Family::start(via);
    let req = f.sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    );
    f.h.mailbox.read_members(&req).unwrap();
    assert_eq!(
        f.h.mailbox.read_members(&req),
        Err(MailboxError::StaleRequest {
            mailbox_time: f.now()
        })
    );
    // Still refused a little later, within the window.
    f.h.clock.advance(60_000);
    assert!(matches!(
        f.h.mailbox.read_members(&req),
        Err(MailboxError::StaleRequest { .. })
    ));
    // A refused request is remembered too: its replay is refused for being a replay.
    let mut sam = f.sam.twin();
    sam.next = 9;
    let entries = sam.entries(1, f.now());
    let gap = sam.authed(
        SendBundle {
            bundle: sam.seal(f.household, &entries),
        },
        f.now(),
    );
    assert_eq!(
        f.h.mailbox.send_bundle(&gap),
        Err(MailboxError::NumbersDontCarryOn { last_stored: 0 })
    );
    assert!(matches!(
        f.h.mailbox.send_bundle(&gap),
        Err(MailboxError::StaleRequest { .. })
    ));
    // A request repeated, signed again, is fine.
    f.list(&f.sam);
    f.list(&f.sam);
}

fn a_timestamp_too_far_off(via: Via) {
    let f = Family::start(via);
    let skew = mailbox::MAX_REQUEST_SKEW_MS;
    for off in [skew + 1, -skew - 1, 86_400_000] {
        let req = f.sam.authed(
            ReadMembers {
                household: f.household,
            },
            f.now().plus_millis(off).unwrap(),
        );
        assert_eq!(
            f.h.mailbox.read_members(&req),
            Err(MailboxError::StaleRequest {
                mailbox_time: f.now()
            })
        );
    }
    // At the edges it is fine.
    for off in [skew, -skew] {
        let req = f.sam.authed(
            ReadMembers {
                household: f.household,
            },
            f.now().plus_millis(off).unwrap(),
        );
        f.h.mailbox.read_members(&req).unwrap();
    }
    // A device a day ahead learns the mailbox's time from the refusal and retries.
    let local = f.now().plus_millis(86_400_000).unwrap();
    let first = f.sam.authed(
        CollectKeys {
            household: f.household,
        },
        local,
    );
    let Err(MailboxError::StaleRequest { mailbox_time }) = f.h.mailbox.collect_keys(&first) else {
        panic!("stale")
    };
    let mut offset = ClockOffset::default();
    offset.learn(mailbox_time, local);
    let retry = offset
        .sign(
            CollectKeys {
                household: f.household,
            },
            f.sam.id,
            &f.sam.sign,
            local,
        )
        .unwrap();
    f.h.mailbox.collect_keys(&retry).unwrap();
}

fn over_the_storage_limit(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            max_household_bytes: 6000,
            ..Config::default()
        },
    );
    let mut sam = f.sam.twin();
    let mut full = None;
    for _ in 0..20 {
        if let Err(e) = f.send(&mut sam, 1) {
            full = Some(e);
            break;
        }
    }
    assert_eq!(full, Some(MailboxError::Full));
    let file = vec![7u8; 4000];
    let id = RowId::file(&file);
    let put = PutFile {
        household: f.household,
        address: sam.ring.file_address(&id).unwrap(),
        file: SealedFile::seal(&file, &id, sam.ring.current().unwrap()),
    };
    assert_eq!(
        f.h.mailbox.put_file(&sam.authed(put, f.now())),
        Err(MailboxError::Full)
    );
    // Membership still works: a full household can still shut out a lost phone.
    let jo = f.add(&f.sam, true);
    let mut s = f.sam.twin();
    f.remove(&mut s, jo.id).unwrap();
}

fn files(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            max_file_bytes: 10_000,
            ..Config::default()
        },
    );
    let photo = b"Biscuit at the park".to_vec();
    let id = RowId::file(&photo);
    let address = f.sam.ring.file_address(&id).unwrap();
    let sealed = SealedFile::seal(&photo, &id, f.sam.ring.current().unwrap());
    let put = PutFile {
        household: f.household,
        address,
        file: sealed.clone(),
    };
    f.h.mailbox
        .put_file(&f.sam.authed(put.clone(), f.now()))
        .unwrap();
    // Storing it again is fine, and stores nothing new.
    f.h.mailbox.put_file(&f.sam.authed(put, f.now())).unwrap();
    let mut jo = f.add(&f.sam, true);
    let got =
        f.h.mailbox
            .get_file(&jo.authed(
                GetFile {
                    household: f.household,
                    address,
                },
                f.now(),
            ))
            .unwrap();
    assert_eq!(&got.open(&id, &jo.ring).unwrap()[..], &photo[..]);
    let missing = GetFile {
        household: f.household,
        address: f.sam.ring.file_address(&RowId::file(b"none")).unwrap(),
    };
    assert_eq!(
        f.h.mailbox.get_file(&jo.authed(missing, f.now())),
        Err(MailboxError::NotFound)
    );
    let big = vec![1u8; 20_000];
    let big_id = RowId::file(&big);
    let put = PutFile {
        household: f.household,
        address: f.sam.ring.file_address(&big_id).unwrap(),
        file: SealedFile::seal(&big, &big_id, f.sam.ring.current().unwrap()),
    };
    assert_eq!(
        f.h.mailbox.put_file(&f.sam.authed(put, f.now())),
        Err(MailboxError::TooLarge { limit: 10_000 })
    );
    // A file with nothing sealed in it.
    let empty = PutFile {
        household: f.household,
        address,
        file: SealedFile {
            key_number: 1,
            sealed: vec![],
        },
    };
    assert!(matches!(
        f.h.mailbox.put_file(&f.sam.authed(empty, f.now())),
        Err(MailboxError::BadRequest { .. })
    ));
    // After a removal, a file sealed with the old key is refused like a bundle.
    let nora = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    f.remove(&mut sam, nora.id).unwrap();
    let other = b"Eli's drawing".to_vec();
    let oid = RowId::file(&other);
    let put = PutFile {
        household: f.household,
        address: jo.ring.file_address(&oid).unwrap(),
        file: SealedFile::seal(&other, &oid, jo.ring.get(1).unwrap()),
    };
    assert_eq!(
        f.h.mailbox.put_file(&jo.authed(put, f.now())),
        Err(MailboxError::StaleKey { current: 2 })
    );
    jo.take_keys(&f.collect_keys(&jo).unwrap());
    let put = PutFile {
        household: f.household,
        address: jo.ring.file_address(&oid).unwrap(),
        file: SealedFile::seal(&other, &oid, jo.ring.current().unwrap()),
    };
    f.h.mailbox.put_file(&jo.authed(put, f.now())).unwrap();
}

fn waking(via: Via) {
    let relays = Config {
        wake_relays: vec!["https://wake.example.com".into()],
        ..Config::default()
    };
    let f = Family::start_with(via, relays);
    let wake = |address: &str| {
        f.h.mailbox.set_wake(&f.sam.authed(
            SetWake {
                household: f.household,
                device: f.sam.id,
                address: address.into(),
            },
            f.now(),
        ))
    };
    assert_eq!(wake("https://wake.example.com/w/k3Jx9QaZ"), Ok(Done {}));
    // An empty address clears it.
    assert_eq!(wake(""), Ok(Done {}));
    // Only an https address at a relay the operator listed is kept.
    for refused in [
        "opaque-token",
        "http://wake.example.com/w/k3Jx9QaZ",
        "https://elsewhere.example.com/w/k3Jx9QaZ",
        "https://wake.example.com",
    ] {
        assert!(
            matches!(wake(refused), Err(MailboxError::BadRequest { .. })),
            "{refused}"
        );
    }
    let other = SetWake {
        household: f.household,
        device: DeviceId::random(),
        address: "https://wake.example.com/w/x".into(),
    };
    assert!(matches!(
        f.h.mailbox.set_wake(&f.sam.authed(other, f.now())),
        Err(MailboxError::BadRequest { .. })
    ));
    let long = format!("https://wake.example.com/w/{}", "x".repeat(600));
    assert_eq!(wake(&long), Err(MailboxError::TooLarge { limit: 512 }));
    // A mailbox with no relays listed keeps no wake address at all.
    let g = Family::start(via);
    let set = SetWake {
        household: g.household,
        device: g.sam.id,
        address: "https://wake.example.com/w/k3Jx9QaZ".into(),
    };
    assert!(matches!(
        g.h.mailbox.set_wake(&g.sam.authed(set, g.now())),
        Err(MailboxError::BadRequest { .. })
    ));
}

fn recovery(via: Via) {
    let f = Family::start(via);
    let code = RecoveryCode::generate();
    // Before recovery is set, the ticket leads nowhere.
    assert_eq!(
        f.h.mailbox.lookup_recovery(&LookupRecovery {
            ticket_hash: code.ticket().hash()
        }),
        Err(MailboxError::UnknownHousehold)
    );
    f.set_recovery(&f.sam, &code).unwrap();
    let list = f.list(&f.sam);
    assert_eq!(list.version, 2);
    assert_eq!(list.recovery, Some(code.public()));
    let lookup =
        f.h.mailbox
            .lookup_recovery(&LookupRecovery {
                ticket_hash: code.ticket().hash(),
            })
            .unwrap();
    assert_eq!((lookup.household, lookup.list_version), (f.household, 2));
    // A recovery naming an old version of the list.
    let d = Device::new();
    let stale = membership::UseRecovery::new(&code, f.household, 1, d.keys()).unwrap();
    assert_eq!(
        f.h.mailbox
            .use_recovery(&Signed::sign_self(stale, &d.sign).unwrap()),
        Err(MailboxError::StaleList { current: 2 })
    );
    // A recovery whose keys weren't signed by the recovery key.
    let wrong =
        membership::UseRecovery::new(&RecoveryCode::generate(), f.household, 2, d.keys()).unwrap();
    let mut wrong = wrong;
    wrong.ticket = code.ticket();
    assert_eq!(
        f.h.mailbox
            .use_recovery(&Signed::sign_self(wrong, &d.sign).unwrap()),
        Err(MailboxError::BadSignature)
    );
    // A removal moves the key on and seals it to the recovery key too.
    let jo = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    f.remove(&mut sam, jo.id).unwrap();
    // Removing an adult's device replaced the code (formats section 9).
    let (new, response) = f.recover(&f.current_code(&code)).unwrap();
    assert_eq!(
        new.ring
            .iter()
            .map(HouseholdKey::number)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(
        new.ring.get(2).unwrap().secret_bytes(),
        sam.ring.get(2).unwrap().secret_bytes()
    );
    assert!(response.members.current_member(&new.id).unwrap().adult);
    let items = f.collect_all(&new);
    let DeliveryItem::Joined {
        admission: Admission::Recovery { .. },
        ..
    } = &items.last().unwrap().item
    else {
        panic!("recovered")
    };
    list_from_deliveries(f.household, &items)
        .check_same(&f.list(&new))
        .unwrap();
    // Changing the code: the old one leads nowhere, the new one works.
    let code2 = RecoveryCode::generate();
    f.set_recovery(&new, &code2).unwrap();
    assert_eq!(
        f.h.mailbox.lookup_recovery(&LookupRecovery {
            ticket_hash: code.ticket().hash()
        }),
        Err(MailboxError::UnknownHousehold)
    );
    assert_eq!(f.recover(&code).err(), Some(MailboxError::UnknownHousehold));
    let (newer, _) = f.recover(&code2).unwrap();
    assert_eq!(newer.ring.iter().count(), 2);
    // Setting recovery without every household key is refused.
    let list = f.list(&f.sam);
    let mut set =
        membership::SetRecovery::build(&list, &RecoveryCode::generate(), &sam.ring).unwrap();
    set.sealed_keys.pop();
    let req = f.sam.authed(
        SetRecoveryRequest::from(Signed::sign(set, f.sam.id, &f.sam.sign).unwrap()),
        f.now(),
    );
    assert!(matches!(
        f.h.mailbox.set_recovery(&req),
        Err(MailboxError::BadRequest { .. })
    ));
}

fn recovery_lookups_are_rate_limited(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            recovery_attempts_per_window: 3,
            ..Config::default()
        },
    );
    let guess = LookupRecovery {
        ticket_hash: RecoveryCode::generate().ticket().hash(),
    };
    for _ in 0..3 {
        assert_eq!(
            f.h.mailbox.lookup_recovery(&guess),
            Err(MailboxError::UnknownHousehold)
        );
    }
    let window = Config::default().recovery_window_ms;
    assert_eq!(
        f.h.mailbox.lookup_recovery(&guess),
        Err(MailboxError::TooManyTries {
            retry_after: t0().plus_millis(window).unwrap()
        })
    );
    f.h.clock.advance(window);
    assert_eq!(
        f.h.mailbox.lookup_recovery(&guess),
        Err(MailboxError::UnknownHousehold)
    );
}

fn collecting_in_pages(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            collect_max_items: 3,
            ..Config::default()
        },
    );
    let mut sam = f.sam.twin();
    for _ in 0..7 {
        f.send(&mut sam, 1).unwrap();
    }
    let page =
        f.h.mailbox
            .collect(&sam.authed(
                CollectAfter {
                    household: f.household,
                    after: 0,
                    ack_through: None,
                },
                f.now(),
            ))
            .unwrap();
    assert_eq!(
        page.items.iter().map(|d| d.number).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert!(page.more);
    let all = f.collect_all(&sam);
    assert_eq!(
        all.iter().map(|d| d.number).collect::<Vec<_>>(),
        (1..=8).collect::<Vec<_>>()
    );
    let last =
        f.h.mailbox
            .collect(&sam.authed(
                CollectAfter {
                    household: f.household,
                    after: 8,
                    ack_through: None,
                },
                f.now(),
            ))
            .unwrap();
    assert!(last.items.is_empty());
    assert!(!last.more);
    assert_eq!(last.has_wanted, Some(false));
}

fn two_membership_requests_on_one_version(via: Via) {
    let f = Family::start(via);
    let jo = f.add(&f.sam, true);
    let nora = f.add(&f.sam, true);
    let list = f.list(&f.sam);
    // Sam removes Nora while Jo invites someone, both against the same version.
    let remove = f.remove_request(&f.sam, &list, nora.id);
    let barrier = Barrier::new(2);
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(|| {
            barrier.wait();
            f.h.mailbox.remove_device(&remove).map(|_| ())
        });
        let b = s.spawn(|| {
            barrier.wait();
            f.invite_against(&jo, &list, true).1.map(|_| ())
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    let current = f.list(&f.sam).version;
    // An invite doesn't change the list, so it can't make the removal stale; the removal can make it stale.
    assert!(a.is_ok());
    assert!(b.is_ok() || b == Err(MailboxError::StaleList { current }));
    // Two removals on the same version, in a new household: exactly one succeeds.
    let f = Family::start(via);
    let jo = f.add(&f.sam, true);
    let eli = f.add(&f.sam, true);
    let biscuit_phone = f.add(&f.sam, true);
    let list = f.list(&f.sam);
    let one = f.remove_request(&f.sam, &list, biscuit_phone.id);
    let two = f.remove_request(&eli, &list, jo.id);
    let barrier = Barrier::new(2);
    let results: Vec<_> = std::thread::scope(|s| {
        let hs = [&one, &two].map(|r| {
            let barrier = &barrier;
            let f = &f;
            s.spawn(move || {
                barrier.wait();
                f.h.mailbox.remove_device(r)
            })
        });
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(
        results.iter().filter(|r| r.is_ok()).count(),
        1,
        "{results:?}"
    );
    let after = f.list(&f.sam).version;
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(MailboxError::StaleList { current: after }))
            .count(),
        1
    );
}

fn many_devices_sending_at_once(via: Via) {
    let f = Family::start(via);
    let mut devices: Vec<Device> = (0..6).map(|_| f.add(&f.sam, true)).collect();
    let before = f.collect_all(&f.sam).len() as u64;
    std::thread::scope(|s| {
        for d in devices.iter_mut() {
            let f = &f;
            s.spawn(move || {
                for _ in 0..8 {
                    f.send(d, 2).unwrap();
                }
            });
        }
    });
    let items = f.collect_all(&f.sam);
    let numbers: Vec<u64> = items.iter().map(|d| d.number).collect();
    assert_eq!(numbers, (1..=before + 48).collect::<Vec<_>>());
    // Stamps never go backwards in number order.
    assert!(items.windows(2).all(|w| w[0].received <= w[1].received));
    for d in &devices {
        let ranges: Vec<(u64, u64)> = items
            .iter()
            .filter_map(|i| i.as_stamped_bundle())
            .filter(|b| b.bundle.device == d.id)
            .map(|b| (b.bundle.first, b.bundle.last))
            .collect();
        assert_eq!(
            ranges,
            (0..8).map(|i| (2 * i + 1, 2 * i + 2)).collect::<Vec<_>>()
        );
    }
}

fn a_removal_in_the_middle(via: Via) {
    let f = Family::start(via);
    let mut jo = f.add(&f.sam, true);
    let mut old_phone = f.add(&f.sam, true);
    let before = f.send(&mut old_phone, 1).unwrap();
    // Jo goes offline with an unsent change, sealed with key 1.
    let unsent = jo.entries(1, f.now());
    let sealed_offline = jo.seal(f.household, &unsent);
    let mut sam = f.sam.twin();
    f.remove(&mut sam, old_phone.id).unwrap();
    // Jo comes back: the bundle is refused, Jo collects the new key and seals it again.
    assert_eq!(
        f.send_bundle(&jo, sealed_offline),
        Err(MailboxError::StaleKey { current: 2 })
    );
    jo.take_keys(&f.collect_keys(&jo).unwrap());
    let accepted = f.send_bundle(&jo, jo.seal(f.household, &unsent)).unwrap();
    // The removed phone can do nothing more, and holds no key for what came after.
    assert_eq!(f.send(&mut old_phone, 1), Err(MailboxError::NotAMember));
    assert_eq!(f.collect_keys(&old_phone), Err(MailboxError::NotAMember));
    // Its bundle from before the removal is still handed to others, and still counts.
    let items = f.collect_all(&jo);
    let list = f.list(&jo);
    let old = items
        .iter()
        .find(|d| d.number == before.number)
        .unwrap()
        .as_stamped_bundle()
        .unwrap();
    assert_eq!(old.bundle.device, old_phone.id);
    old.bundle.verify(&list, Some(old.number)).unwrap();
    old.bundle.open(&jo.ring).unwrap();
    let new = items
        .iter()
        .find(|d| d.number == accepted.number)
        .unwrap()
        .as_stamped_bundle()
        .unwrap();
    assert_eq!(new.bundle.key_number, 2);
    assert!(new.bundle.open(&old_phone.ring).is_err());
}

fn a_devices_own_check_agrees(via: Via) {
    let f = Family::start(via);
    let mut sam = f.sam.twin();
    let code = RecoveryCode::generate();
    f.set_recovery(&sam, &code).unwrap();
    let mut jo = f.add(&sam, true);
    let eli = f.add(&jo, false);
    f.send(&mut jo, 3).unwrap();
    f.remove(&mut sam, eli.id).unwrap();
    let nora = f.add(&sam, false);
    f.set_recovery(&sam, &RecoveryCode::generate()).unwrap();
    let mut s2 = sam.twin();
    f.remove(&mut s2, nora.id).unwrap();
    let code3 = RecoveryCode::generate();
    f.set_recovery(&s2, &code3).unwrap();
    let (recovered, _) = f.recover(&code3).unwrap();
    let items = f.collect_all(&recovered);
    let mine = list_from_deliveries(f.household, &items);
    let theirs = f.list(&recovered);
    mine.check_same(&theirs).unwrap();
    assert_eq!(theirs.key_number, 3);
    assert_eq!(theirs.current().count(), 3);
    assert_eq!(theirs.used_invites.len(), 3);
}

fn hostile_numbers_are_refused(via: Via) {
    let f = Family::start(via);
    // A number beyond 2^53 can't be written canonically, so it never reaches the rules.
    let auth = f
        .sam
        .authed(
            CollectAfter {
                household: f.household,
                after: 0,
                ack_through: None,
            },
            f.now(),
        )
        .auth;
    let huge = Authed::new(
        CollectAfter {
            household: f.household,
            after: u64::MAX,
            ack_through: None,
        },
        auth,
    );
    let r = f.h.mailbox.collect(&huge);
    assert!(matches!(r, Err(MailboxError::BadRequest { .. })), "{r:?}");
    // Collecting far past the end is simply empty.
    let far = f.sam.authed(
        CollectAfter {
            household: f.household,
            after: 9_007_199_254_740_991,
            ack_through: None,
        },
        f.now(),
    );
    assert_eq!(f.h.mailbox.collect(&far).unwrap().items.len(), 0);
}
