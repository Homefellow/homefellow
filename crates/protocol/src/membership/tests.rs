use std::collections::BTreeSet;

use zeroize::Zeroizing;

use super::invites::{invite_claim, JOIN_KEYS_CONTEXT};
use super::recovery::{RECOVERY_ANCHOR_CONTEXT, RECOVERY_KEYS_CONTEXT};
use super::*;
use crate::keys::{KeyRing, RecoveryCode, SealingSecretKey};
use crate::mailbox::{Delivery, DeliveryItem};
use crate::value::Moment;

pub(crate) struct Phone {
    pub id: DeviceId,
    pub sign: DeviceSigningKey,
    pub seal: SealingSecretKey,
}

impl Phone {
    pub fn new() -> Self {
        Phone {
            id: DeviceId::random(),
            sign: DeviceSigningKey::generate(),
            seal: SealingSecretKey::generate(),
        }
    }
    pub fn keys(&self) -> DeviceKeys {
        DeviceKeys {
            device: self.id,
            signing_key: self.sign.verifying_key(),
            sealing_key: self.seal.public_key(),
        }
    }
    pub fn member(&self, adult: bool, joined_at: u64) -> Member {
        Member {
            device: self.id,
            signing_key: self.sign.verifying_key(),
            sealing_key: self.seal.public_key(),
            adult,
            joined_at,
            removed_at: None,
        }
    }
}

fn now() -> Moment {
    Moment::parse("2026-12-02T19:10:44.031Z").unwrap()
}

#[test]
fn invite_code_both_sides_agree_and_codes_differ() {
    let code = InviteCode::generate();
    let text = code.to_text();
    assert_eq!(text.len(), 32);
    let theirs = InviteCode::parse(&text.to_uppercase()).unwrap();
    assert_eq!(code.ticket(), theirs.ticket());
    assert_eq!(code.ticket().hash(), theirs.ticket().hash());
    assert_eq!(code.wrap_key().0, theirs.wrap_key().0);
    assert_ne!(code.ticket().0, *code.wrap_key().0);
    let other = InviteCode::generate();
    assert_ne!(other.ticket(), code.ticket());
    assert_ne!(other.wrap_key().0, code.wrap_key().0);
    assert!(InviteCode::parse("abc").is_err());
    assert!(InviteCode::parse("0000000000000000000000000000000!").is_err());
}

#[test]
fn invite_code_known_answers() {
    let code = InviteCode::from_bytes([0u8; 20]);
    assert_eq!(&*code.to_text(), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    let code = InviteCode::from_bytes(*b"Homefellow invite!!!");
    assert_eq!(&*code.to_text(), "jbxw2zlgmvwgy33xebuw45tjorsscijb");
    assert_eq!(
        hex::encode(code.ticket().0),
        "91869a62357fa4e72cded063d86ff0a8da48e672bdbc4a419e75873ddae771e4"
    );
    assert_eq!(
        hex::encode(*code.wrap_key().0),
        "63dd36639b77889759fba8426c61bcba06b895544ad2dd122389fdc77ab7c1bc"
    );
    // Checked against Python's `cryptography`: HKDF-SHA-256 seed, then the Ed25519 public key.
    assert_eq!(
        hex::encode(code.invite_public().to_bytes()),
        "12b33800d98ac8d9659b4f77e3d1969696ac82f91424bd6db06cb77f71cf6a13"
    );
}

#[test]
fn recovery_public_halves_known_answers() {
    let code = RecoveryCode(Zeroizing::new([0u8; 32]));
    let public = code.public();
    assert_eq!(
        hex::encode(public.signing_key.to_bytes()),
        "80c660e03daaa51f1dc68dad58be52fa79d4504336eab108922fec20c70b4847"
    );
    assert_eq!(
        hex::encode(public.sealing_key.to_bytes()),
        "1b37a9a772a8643ea47f1af316be673a1c3367a6cb0ad72960a282f9ab45cc58"
    );
}

#[test]
fn welcome_package_opens_only_with_the_same_code() {
    let household = HouseholdId::random();
    let keys: KeyRing = [HouseholdKey::generate(1), HouseholdKey::generate(2)]
        .into_iter()
        .collect();
    let code = InviteCode::generate();
    let mut members = MemberList::start(household, Phone::new().member(true, 1));
    members.key_number = 2;
    let sealed = WelcomePackage {
        household,
        keys: keys.clone(),
        members: members.clone(),
    }
    .seal(&code.wrap_key())
    .unwrap();
    // A package missing a key, or with one the list doesn't know, isn't opened.
    for wrong in [1, 3] {
        let mut m = members.clone();
        m.key_number = wrong;
        let bad = WelcomePackage {
            household,
            keys: keys.clone(),
            members: m,
        }
        .seal(&code.wrap_key())
        .unwrap();
        assert!(bad.open(&code.wrap_key()).is_err());
    }
    let opened = sealed
        .open(&InviteCode::parse(&code.to_text()).unwrap().wrap_key())
        .unwrap();
    assert_eq!(opened.household, household);
    assert_eq!(opened.members, members);
    let numbers: Vec<u32> = opened.keys.iter().map(HouseholdKey::number).collect();
    assert_eq!(numbers, vec![1, 2]);
    assert_eq!(
        opened.keys.get(2).unwrap().secret_bytes(),
        keys.get(2).unwrap().secret_bytes()
    );
    assert!(sealed.open(&InviteCode::generate().wrap_key()).is_err());
    let json = serde_json::to_string(&sealed).unwrap();
    assert_eq!(
        serde_json::from_str::<SealedWelcome>(&json).unwrap(),
        sealed
    );
}

fn list_of(members: Vec<Member>) -> MemberList {
    MemberList {
        household: HouseholdId::random(),
        version: 3,
        key_number: 1,
        key_changed_at: 1,
        as_of: 3,
        members,
        recovery: None,
        used_invites: BTreeSet::new(),
    }
}

#[test]
fn authorisation_signed_and_expiry() {
    let sam = Phone::new();
    let list = list_of(vec![sam.member(true, 1)]);
    let code = InviteCode::generate();
    let auth = Signed::sign(
        Authorisation::new(&list, &code, true, now()).unwrap(),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    let body = auth.verify(&sam.sign.verifying_key()).unwrap();
    assert_eq!(
        (body.list_version, body.invite_key),
        (3, code.invite_public())
    );
    assert!(!body.is_expired(now()));
    assert!(!body.is_expired(now().plus_millis(INVITE_LIFETIME_MS - 1).unwrap()));
    assert!(body.is_expired(now().plus_millis(INVITE_LIFETIME_MS).unwrap()));
    // The join carries the ticket whose hash the authorisation signs.
    let jo = Phone::new();
    let join = Signed::sign_self(
        Join::new(list.household, &code, jo.keys()).unwrap(),
        &jo.sign,
    )
    .unwrap();
    assert_eq!(join.verify_self().unwrap().ticket.hash(), body.ticket_hash);
    // Changing the body or signing with another key fails.
    let mut forged = auth.clone();
    forged.body.adult = false;
    assert!(forged.verify(&sam.sign.verifying_key()).is_err());
    assert!(auth.verify(&jo.sign.verifying_key()).is_err());
    let json = serde_json::to_string(&auth).unwrap();
    assert_eq!(
        serde_json::from_str::<Signed<Authorisation>>(&json).unwrap(),
        auth
    );
}

#[test]
fn self_signed_bodies_prove_the_key() {
    let jo = Phone::new();
    let start = Signed::sign_self(
        Start {
            household: HouseholdId::random(),
            keys: jo.keys(),
        },
        &jo.sign,
    )
    .unwrap();
    assert!(start.verify_self().is_ok());
    let other = Phone::new();
    assert!(Signed::sign_self(
        Start {
            household: HouseholdId::random(),
            keys: jo.keys()
        },
        &other.sign
    )
    .is_err());
    let mut swapped = start.clone();
    swapped.body.keys.signing_key = other.sign.verifying_key();
    assert!(swapped.verify_self().is_err());
    let mut wrong_signer = start;
    wrong_signer.signer = other.id;
    assert!(wrong_signer.verify_self().is_err());
}

/// Sam invites with `code`; the mailbox, having checked the ticket, makes the `Joined` change for `joiner`.
fn invite_join(
    list: &MemberList,
    inviter: &Phone,
    code: &InviteCode,
    joiner: &Phone,
    adult: bool,
) -> (Member, Admission) {
    let authorisation = Signed::sign(
        Authorisation::new(list, code, adult, now()).unwrap(),
        inviter.id,
        &inviter.sign,
    )
    .unwrap();
    let join = Join::new(list.household, code, joiner.keys()).unwrap();
    (
        joiner.member(adult, 4),
        Admission::Invite {
            authorisation,
            keys_signature: join.keys_signature,
        },
    )
}

#[test]
fn a_valid_invite_chain_passes() {
    let sam = Phone::new();
    let list = list_of(vec![sam.member(true, 1)]);
    let (jo, code) = (Phone::new(), InviteCode::generate());
    let (member, admission) = invite_join(&list, &sam, &code, &jo, true);
    assert_eq!(verify_join(&list, &member, &admission, now()), Ok(()));
    // A child's device, invited as a child, also passes.
    let eli = Phone::new();
    let (member, admission) = invite_join(&list, &sam, &InviteCode::generate(), &eli, false);
    assert_eq!(verify_join(&list, &member, &admission, now()), Ok(()));
    let json = serde_json::to_string(&admission).unwrap();
    assert_eq!(serde_json::from_str::<Admission>(&json).unwrap(), admission);
}

#[test]
fn a_join_with_the_attackers_keys_fails() {
    let sam = Phone::new();
    let list = list_of(vec![sam.member(true, 1)]);
    let (jo, attacker, code) = (Phone::new(), Phone::new(), InviteCode::generate());
    let (mut member, admission) = invite_join(&list, &sam, &code, &jo, true);
    member.signing_key = attacker.sign.verifying_key();
    assert_eq!(
        verify_join(&list, &member, &admission, now()),
        Err(MembershipError::BadKeysSignature)
    );
    let (mut member, admission) = invite_join(&list, &sam, &code, &jo, true);
    member.sealing_key = attacker.seal.public_key();
    assert_eq!(
        verify_join(&list, &member, &admission, now()),
        Err(MembershipError::BadKeysSignature)
    );
    let (mut member, admission) = invite_join(&list, &sam, &code, &jo, true);
    member.device = attacker.id;
    assert_eq!(
        verify_join(&list, &member, &admission, now()),
        Err(MembershipError::BadKeysSignature)
    );
    // Invited as a child, presented as an adult.
    let (mut member, admission) = invite_join(&list, &sam, &code, &jo, false);
    member.adult = true;
    assert_eq!(
        verify_join(&list, &member, &admission, now()),
        Err(MembershipError::WrongAdult)
    );
}

#[test]
fn an_authorisation_from_a_child_a_removed_or_unknown_device_fails() {
    let (sam, eli, old, stranger) = (Phone::new(), Phone::new(), Phone::new(), Phone::new());
    let mut om = old.member(true, 2);
    om.removed_at = Some(3);
    let list = list_of(vec![sam.member(true, 1), eli.member(false, 2), om]);
    let jo = Phone::new();
    for (signer, want) in [
        (&eli, MembershipError::SignerNotAdult),
        (&old, MembershipError::SignerRemoved),
        (&stranger, MembershipError::SignerUnknown),
    ] {
        let (member, admission) = invite_join(&list, signer, &InviteCode::generate(), &jo, true);
        assert_eq!(verify_join(&list, &member, &admission, now()), Err(want));
    }
    // Sam's id, a stranger's key.
    let (member, mut admission) = invite_join(&list, &sam, &InviteCode::generate(), &jo, true);
    if let Admission::Invite { authorisation, .. } = &mut admission {
        *authorisation = Signed::sign(authorisation.body.clone(), sam.id, &stranger.sign).unwrap();
    }
    assert_eq!(
        verify_join(&list, &member, &admission, now()),
        Err(MembershipError::BadSignature)
    );
}

#[test]
fn expiry_household_list_version_and_rejoining_are_checked() {
    let sam = Phone::new();
    let list = list_of(vec![sam.member(true, 1)]);
    let (jo, code) = (Phone::new(), InviteCode::generate());
    let (member, admission) = invite_join(&list, &sam, &code, &jo, true);
    let late = now().plus_millis(INVITE_LIFETIME_MS).unwrap();
    assert_eq!(
        verify_join(&list, &member, &admission, late),
        Err(MembershipError::Expired)
    );
    let mut other_home = list.clone();
    other_home.household = HouseholdId::random();
    assert_eq!(
        verify_join(&other_home, &member, &admission, now()),
        Err(MembershipError::OtherHousehold)
    );
    let mut earlier = list.clone();
    earlier.version = 2;
    assert_eq!(
        verify_join(&earlier, &member, &admission, now()),
        Err(MembershipError::FromALaterList)
    );
    let mut already = list.clone();
    already.members.push(member.clone());
    assert_eq!(
        verify_join(&already, &member, &admission, now()),
        Err(MembershipError::AlreadyMember)
    );
}

#[test]
fn a_mailbox_without_the_code_cannot_fabricate_a_join() {
    // The mailbox holds everything it is ever sent: the authorisation, the ticket, the welcome package.
    let sam = Phone::new();
    let list = list_of(vec![sam.member(true, 1)]);
    let code = InviteCode::generate();
    let authorisation = Signed::sign(
        Authorisation::new(&list, &code, true, now()).unwrap(),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    let rogue = Phone::new();
    let member = rogue.member(true, 4);
    // It can sign the keys with any key it has, but not the invite's.
    for key in [&rogue.sign, &sam.sign] {
        let keys_signature = key.sign(
            JOIN_KEYS_CONTEXT,
            &invite_claim(list.household, &rogue.keys()).unwrap(),
        );
        let admission = Admission::Invite {
            authorisation: authorisation.clone(),
            keys_signature,
        };
        assert_eq!(
            verify_join(&list, &member, &admission, now()),
            Err(MembershipError::BadKeysSignature)
        );
    }
    // Replaying a real join's signature for its own device fails too.
    let jo = Phone::new();
    let real = Join::new(list.household, &code, jo.keys()).unwrap();
    let admission = Admission::Invite {
        authorisation: authorisation.clone(),
        keys_signature: real.keys_signature,
    };
    assert_eq!(
        verify_join(&list, &member, &admission, now()),
        Err(MembershipError::BadKeysSignature)
    );
    // A recovery join with no recovery key set, or a made-up signature, fails.
    let fake = Admission::Recovery {
        list_version: 3,
        keys_signature: rogue.sign.sign(RECOVERY_KEYS_CONTEXT, b"x"),
    };
    assert_eq!(
        verify_join(&list, &member, &fake, now()),
        Err(MembershipError::NoRecoveryKey)
    );
    let mut with_recovery = list.clone();
    with_recovery.recovery = Some(RecoveryCode::generate().public());
    assert_eq!(
        verify_join(&with_recovery, &member, &fake, now()),
        Err(MembershipError::BadKeysSignature)
    );
}

#[test]
fn removal_seals_the_new_key_to_each_remaining_device_and_recovery() {
    let (sam, jo, old, eli) = (Phone::new(), Phone::new(), Phone::new(), Phone::new());
    let recovery = RecoveryCode::generate();
    let mut list = list_of(vec![
        sam.member(true, 1),
        jo.member(true, 2),
        old.member(true, 3),
        eli.member(false, 4),
    ]);
    list.recovery = Some(recovery.public());
    let gone = Phone::new();
    let mut gm = gone.member(true, 5);
    gm.removed_at = Some(6);
    list.members.push(gm);

    let new_key = HouseholdKey::generate(2);
    let signed = Signed::sign(
        Remove::build(&list, old.id, &new_key).unwrap(),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    assert_eq!(verify_removal(&list, &signed), Ok(()));
    let body = &signed.body;
    assert_eq!(body.sealed_keys.len(), 3);
    for (phone, s) in [
        (&sam, &body.sealed_keys[0]),
        (&jo, &body.sealed_keys[1]),
        (&eli, &body.sealed_keys[2]),
    ] {
        assert_eq!(s.device, phone.id);
        assert_eq!(
            s.key.open(&phone.seal).unwrap().secret_bytes(),
            new_key.secret_bytes()
        );
        assert!(s.key.open(&old.seal).is_err());
    }
    let rk = body
        .recovery_key
        .as_ref()
        .unwrap()
        .open(&recovery.recovery_key())
        .unwrap();
    assert_eq!(rk.secret_bytes(), new_key.secret_bytes());

    // Stale version, wrong key number, a missing device or recovery copy: all seen from the data.
    let mut stale = list.clone();
    stale.version = 4;
    assert!(body.check(&stale).is_err());
    assert_eq!(
        verify_removal(&stale, &signed),
        Err(MembershipError::BadRemoval)
    );
    assert!(Remove::build(&list, old.id, &HouseholdKey::generate(3)).is_err());
    let mut missing = body.clone();
    missing.sealed_keys.pop();
    assert!(missing.check(&list).is_err());
    let mut no_recovery = body.clone();
    no_recovery.recovery_key = None;
    assert!(no_recovery.check(&list).is_err());
    // Only a current adult's device can remove.
    assert!(Remove::build(&list, gone.id, &new_key).is_err());
    let by_gone = Signed::sign(body.clone(), gone.id, &gone.sign).unwrap();
    assert_eq!(
        verify_removal(&list, &by_gone),
        Err(MembershipError::SignerRemoved)
    );
    let by_child = Signed::sign(body.clone(), eli.id, &eli.sign).unwrap();
    assert_eq!(
        verify_removal(&list, &by_child),
        Err(MembershipError::SignerNotAdult)
    );
}

#[test]
fn recovery_set_and_used() {
    let (sam, eli) = (Phone::new(), Phone::new());
    let mut list = list_of(vec![sam.member(true, 1), eli.member(false, 2)]);
    list.key_number = 2;
    let keys: KeyRing = [HouseholdKey::generate(1), HouseholdKey::generate(2)]
        .into_iter()
        .collect();
    let code = RecoveryCode::generate();
    let set = Signed::sign(
        SetRecovery::build(&list, &code, &keys).unwrap(),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    assert_eq!(verify_set_recovery(&list, &set), Ok(()));
    let by_child = Signed::sign(set.body.clone(), eli.id, &eli.sign).unwrap();
    assert_eq!(
        verify_set_recovery(&list, &by_child),
        Err(MembershipError::SignerNotAdult)
    );
    // The mailbox applies it: the public halves go on the list.
    list.recovery = Some(set.body.recovery_key.clone());

    // Later, every device lost, on a new phone, from the words alone.
    let again = RecoveryCode::parse(&code.words()).unwrap();
    let new = Phone::new();
    let req = Signed::sign_self(
        UseRecovery::new(&again, list.household, list.version, new.keys()).unwrap(),
        &new.sign,
    )
    .unwrap();
    let body = req.verify_self().unwrap();
    assert_eq!(body.ticket.hash(), set.body.ticket_hash);
    let opened: Vec<HouseholdKey> = set
        .body
        .sealed_keys
        .iter()
        .map(|k| k.open(&again.recovery_key()).unwrap())
        .collect();
    assert_eq!(
        opened[1].secret_bytes(),
        keys.get(2).unwrap().secret_bytes()
    );
    // Every other device checks the `Joined` change against the recovery key on the list.
    let admission = Admission::Recovery {
        list_version: list.version,
        keys_signature: body.keys_signature,
    };
    assert_eq!(
        verify_join(&list, &new.member(true, 5), &admission, now()),
        Ok(())
    );
    assert_eq!(
        verify_join(&list, &new.member(false, 5), &admission, now()),
        Err(MembershipError::WrongAdult)
    );
    let mut swapped = new.member(true, 5);
    swapped.signing_key = Phone::new().sign.verifying_key();
    assert_eq!(
        verify_join(&list, &swapped, &admission, now()),
        Err(MembershipError::BadKeysSignature)
    );
    // After the code is changed, the old code's signature no longer passes.
    list.recovery = Some(RecoveryCode::generate().public());
    assert_eq!(
        verify_join(&list, &new.member(true, 5), &admission, now()),
        Err(MembershipError::BadKeysSignature)
    );
}

#[test]
fn member_list_senders_and_round_trip() {
    let (sam, old) = (Phone::new(), Phone::new());
    let mut om = old.member(true, 2);
    om.removed_at = Some(10);
    let mut list = list_of(vec![sam.member(true, 1), om]);
    list.recovery = Some(RecoveryCode::generate().public());
    assert!(list.sender_at(&old.id, Some(9)).is_ok());
    assert!(list.sender_at(&old.id, Some(11)).is_err());
    assert!(list.sender_at(&old.id, None).is_err());
    assert!(list.sender_at(&DeviceId::random(), Some(1)).is_err());
    assert!(list.sender_at(&sam.id, None).is_ok());
    let json = serde_json::to_string(&list).unwrap();
    assert_eq!(serde_json::from_str::<MemberList>(&json).unwrap(), list);
}

fn at(n: u64, item: DeliveryItem) -> Delivery {
    Delivery {
        number: n,
        received: now(),
        item,
    }
}

#[test]
fn an_invite_from_before_a_key_change_is_refused_even_if_the_mailbox_lets_it_through() {
    let (sam, jo, old) = (Phone::new(), Phone::new(), Phone::new());
    let mut v3 = list_of(vec![sam.member(true, 1), old.member(true, 2)]);
    v3.as_of = 2;
    let code = InviteCode::generate();
    let (member, admission) = invite_join(&v3, &sam, &code, &jo, true);
    assert_eq!(verify_join(&v3, &member, &admission, now()), Ok(()));
    // A removal makes version 4 and changes the key.
    let remove = Signed::sign(
        Remove::build(&v3, old.id, &HouseholdKey::generate(2)).unwrap(),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    let v4 = v3
        .apply(&at(
            3,
            DeliveryItem::Removed {
                remove,
                cancelled_invites: vec![code.ticket().hash()],
            },
        ))
        .unwrap();
    assert_eq!(
        (v4.version, v4.key_number, v4.key_changed_at, v4.as_of),
        (4, 2, 4, 3)
    );
    assert_eq!(v4.get(&old.id).unwrap().removed_at, Some(3));
    // The join on the version-3 authorisation is refused.
    assert_eq!(
        verify_join(&v4, &member, &admission, now()),
        Err(MembershipError::InviteCancelled)
    );
    let mut member = member;
    member.joined_at = 4;
    assert_eq!(
        v4.apply(&at(4, DeliveryItem::Joined { member, admission })),
        Err(MembershipError::InviteCancelled)
    );
    // An invite made against version 4 is fine.
    let (mut member, admission) = invite_join(&v4, &sam, &InviteCode::generate(), &jo, true);
    member.joined_at = 4;
    assert_eq!(
        v4.apply(&at(4, DeliveryItem::Joined { member, admission }))
            .unwrap()
            .version,
        5
    );
}

#[test]
fn a_joiner_checks_the_mailboxs_list_against_its_welcome_package() {
    let sam = Phone::new();
    let household = HouseholdId::random();
    let start = MemberList::start(household, sam.member(true, 1));
    // Sam invites Jo; the package holds the list as Sam knows it.
    let code = InviteCode::generate();
    let keys: KeyRing = [HouseholdKey::generate(1)].into_iter().collect();
    let package = WelcomePackage {
        household,
        keys,
        members: start.clone(),
    }
    .seal(&code.wrap_key())
    .unwrap()
    .open(&code.wrap_key())
    .unwrap();
    // Then a bundle, a change of recovery key, and Jo's own join.
    let jo = Phone::new();
    let set = Signed::sign(
        SetRecovery::build(&start, &RecoveryCode::generate(), &package.keys).unwrap(),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    let after_set = start
        .apply(&at(
            3,
            DeliveryItem::RecoverySet {
                set: set.clone(),
                words_for: vec![],
            },
        ))
        .unwrap();
    let (mut member, admission) = invite_join(&after_set, &sam, &code, &jo, true);
    member.joined_at = 4;
    let bundle = crate::Bundle::seal(
        household,
        &[{
            let mut e = crate::entry::tests::plate_entry(1);
            e.device = sam.id;
            e.clock = crate::Clock::new(1, 0, sam.id).unwrap();
            e
        }],
        &HouseholdKey::generate(1),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    let collected = vec![
        at(
            1,
            DeliveryItem::Started {
                member: sam.member(true, 1),
            },
        ),
        at(2, DeliveryItem::Bundle { bundle }),
        at(
            3,
            DeliveryItem::RecoverySet {
                set,
                words_for: vec![],
            },
        ),
        at(4, DeliveryItem::Joined { member, admission }),
    ];
    let worked_out = package.members.catch_up(&collected).unwrap();
    assert_eq!(
        (
            worked_out.version,
            worked_out.as_of,
            worked_out.members.len()
        ),
        (3, 4, 2)
    );
    assert!(worked_out.recovery.is_some());
    // The honest mailbox's list matches.
    assert_eq!(worked_out.check_same(&worked_out.clone()), Ok(()));
    // A mailbox that slips in a device nobody invited is caught.
    let mut forged = worked_out.clone();
    forged.members.push(Phone::new().member(true, 4));
    assert_eq!(
        worked_out.check_same(&forged),
        Err(MembershipError::ListMismatch)
    );
    // So is one that hides the recovery key.
    let mut forged = worked_out.clone();
    forged.recovery = None;
    assert_eq!(
        worked_out.check_same(&forged),
        Err(MembershipError::ListMismatch)
    );
    // A forged join in the collected items, or a missing number, fails while catching up.
    let rogue = Phone::new();
    let fake = Admission::Recovery {
        list_version: 3,
        keys_signature: rogue.sign.sign(RECOVERY_KEYS_CONTEXT, b"x"),
    };
    let mut bad = collected.clone();
    bad.push(at(
        5,
        DeliveryItem::Joined {
            member: rogue.member(true, 5),
            admission: fake,
        },
    ));
    assert_eq!(
        package.members.catch_up(&bad),
        Err(MembershipError::BadKeysSignature)
    );
    let mut gap = collected.clone();
    gap.remove(1);
    assert_eq!(package.members.catch_up(&gap), Err(MembershipError::Gap));
    // A second start, or a recovery change made against an old list, is refused.
    assert_eq!(
        start.apply(&at(
            2,
            DeliveryItem::Started {
                member: sam.member(true, 2)
            }
        )),
        Err(MembershipError::UnexpectedStart)
    );
    let stale = Signed::sign(
        SetRecovery::build(&start, &RecoveryCode::generate(), &package.keys).unwrap(),
        sam.id,
        &sam.sign,
    )
    .unwrap();
    assert_eq!(
        after_set.apply(&at(
            5,
            DeliveryItem::RecoverySet {
                set: stale,
                words_for: vec![]
            }
        )),
        Err(MembershipError::StaleList)
    );
    assert_eq!(
        after_set.apply(&at(
            3,
            DeliveryItem::Bundle {
                bundle: match &collected[1].item {
                    DeliveryItem::Bundle { bundle } => bundle.clone(),
                    _ => unreachable!(),
                }
            }
        )),
        Err(MembershipError::OutOfOrder)
    );
}

#[test]
fn one_invite_lets_in_one_device_through_apply_and_catch_up() {
    // The review's probe: one child invite, two devices, both accepted.
    let (adult, a, b) = (Phone::new(), Phone::new(), Phone::new());
    let base = MemberList::start(HouseholdId::random(), adult.member(true, 1));
    let code = InviteCode::generate();
    let joined = |list: &MemberList, p: &Phone, n: u64| {
        let authorisation = Signed::sign(
            Authorisation::new(&base, &code, false, now()).unwrap(),
            adult.id,
            &adult.sign,
        )
        .unwrap();
        let keys_signature = code.sign_keys(list.household, &p.keys()).unwrap();
        at(
            n,
            DeliveryItem::Joined {
                member: p.member(false, n),
                admission: Admission::Invite {
                    authorisation,
                    keys_signature,
                },
            },
        )
    };
    let first = joined(&base, &a, 2);
    let second = joined(&base, &b, 3);
    let after_first = base.apply(&first).unwrap();
    assert!(after_first.used_invites.contains(&code.ticket().hash()));
    assert_eq!(after_first.apply(&second), Err(MembershipError::InviteUsed));
    assert_eq!(
        base.catch_up(&[first.clone(), second]),
        Err(MembershipError::InviteUsed)
    );
    // The used set travels in the welcome package's list and is part of what `check_same` compares.
    let mut forgetful = after_first.clone();
    forgetful.used_invites.clear();
    assert_eq!(
        after_first.check_same(&forgetful),
        Err(MembershipError::ListMismatch)
    );
    let package = WelcomePackage {
        household: base.household,
        keys: [HouseholdKey::generate(1)].into_iter().collect(),
        members: after_first.clone(),
    }
    .seal(&code.wrap_key())
    .unwrap()
    .open(&code.wrap_key())
    .unwrap();
    assert_eq!(package.members.used_invites, after_first.used_invites);
}

#[test]
fn recovery_must_come_with_every_household_key() {
    // The review's probe: recovery set with no keys at all was accepted.
    let p = Phone::new();
    let mut list = MemberList::start(HouseholdId::random(), p.member(true, 1));
    let code = RecoveryCode::generate();
    assert!(SetRecovery::build(&list, &code, &KeyRing::new()).is_err());
    list.key_number = 3;
    let all: KeyRing = (1..=3).map(HouseholdKey::generate).collect();
    let good = SetRecovery::build(&list, &code, &all).unwrap();
    let some: KeyRing = [1, 3].into_iter().map(HouseholdKey::generate).collect();
    assert!(SetRecovery::build(&list, &code, &some).is_err());
    let extra: KeyRing = (1..=4).map(HouseholdKey::generate).collect();
    assert!(SetRecovery::build(&list, &code, &extra).is_err());
    // Tampered key sets, signed by a real adult, are refused by every device.
    let k = |n: u32| {
        all.get(n)
            .unwrap()
            .seal_to(&code.public().sealing_key)
            .unwrap()
    };
    for sealed_keys in [
        vec![],
        vec![k(1), k(2)],
        vec![k(1), k(2), k(2)],
        vec![k(1), k(2), k(2), k(3)],
        vec![k(1), k(2), k(3), k(3)],
    ] {
        let set = Signed::sign(
            SetRecovery {
                sealed_keys,
                ..good.clone()
            },
            p.id,
            &p.sign,
        )
        .unwrap();
        assert_eq!(
            verify_set_recovery(&list, &set),
            Err(MembershipError::BadKeySet)
        );
        assert_eq!(
            list.apply(&at(
                2,
                DeliveryItem::RecoverySet {
                    set,
                    words_for: vec![]
                }
            )),
            Err(MembershipError::BadKeySet)
        );
    }
    let set = Signed::sign(good, p.id, &p.sign).unwrap();
    assert!(list
        .apply(&at(
            2,
            DeliveryItem::RecoverySet {
                set,
                words_for: vec![]
            }
        ))
        .unwrap()
        .recovery
        .is_some());
}

#[test]
fn a_removal_carries_exactly_the_keys_it_must() {
    let (sam, jo, old) = (Phone::new(), Phone::new(), Phone::new());
    let mut list = list_of(vec![
        sam.member(true, 1),
        jo.member(true, 2),
        old.member(true, 3),
    ]);
    list.recovery = Some(RecoveryCode::generate().public());
    let good = Remove::build(&list, old.id, &HouseholdKey::generate(2)).unwrap();
    let mut dup = good.clone();
    dup.sealed_keys.push(dup.sealed_keys[0].clone());
    let mut wrong_number = good.clone();
    wrong_number.sealed_keys[0].key.key_number = 3;
    let mut to_removed = good.clone();
    to_removed.sealed_keys[0].device = old.id;
    let mut recovery_wrong_number = good.clone();
    if let Some(k) = recovery_wrong_number.recovery_key.as_mut() {
        k.key_number = 1;
    }
    for bad in [dup, wrong_number, to_removed, recovery_wrong_number] {
        assert!(bad.check(&list).is_err());
        assert_eq!(
            verify_removal(&list, &Signed::sign(bad, sam.id, &sam.sign).unwrap()),
            Err(MembershipError::BadRemoval)
        );
    }
    assert_eq!(
        verify_removal(&list, &Signed::sign(good, sam.id, &sam.sign).unwrap()),
        Ok(())
    );
}

#[test]
fn a_recovery_signature_is_tied_to_its_household_and_list_version() {
    let sam = Phone::new();
    let mut list = list_of(vec![sam.member(true, 1)]);
    let code = RecoveryCode::generate();
    list.recovery = Some(code.public());
    let new = Phone::new();
    let req = UseRecovery::new(&code, list.household, list.version, new.keys()).unwrap();
    let admission = Admission::Recovery {
        list_version: req.list_version,
        keys_signature: req.keys_signature,
    };
    assert_eq!(
        verify_join(&list, &new.member(true, 4), &admission, now()),
        Ok(())
    );
    // Replayed after the list moved on, or in another household with the same code, it fails.
    let mut later = list.clone();
    later.version = 4;
    assert_eq!(
        verify_join(&later, &new.member(true, 4), &admission, now()),
        Err(MembershipError::StaleList)
    );
    let mut elsewhere = list.clone();
    elsewhere.household = HouseholdId::random();
    assert_eq!(
        verify_join(&elsewhere, &new.member(true, 4), &admission, now()),
        Err(MembershipError::BadKeysSignature)
    );
    let lying = Admission::Recovery {
        list_version: 4,
        keys_signature: req.keys_signature,
    };
    assert_eq!(
        verify_join(&later, &new.member(true, 4), &lying, now()),
        Err(MembershipError::BadKeysSignature)
    );
}

#[test]
fn a_member_with_a_low_order_sealing_key_cannot_be_read() {
    // The review's probe enrolled the zero point; now it can't even be read from JSON.
    let p = Phone::new();
    let mut json = serde_json::to_value(p.member(true, 2)).unwrap();
    json["sealing_key"] = serde_json::Value::from(crate::b64::encode(&[0u8; 32]));
    assert!(serde_json::from_value::<Member>(json).is_err());
}

#[test]
fn recovery_anchor_bytes_known_answer() {
    let household = HouseholdId::parse("48000000000000000000000000000001").unwrap();
    let sam = Member {
        device: DeviceId::parse("7f3a0000000000000000000000000001").unwrap(),
        signing_key: DeviceSigningKey::from_secret_bytes(&[0x5a; 32]).verifying_key(),
        sealing_key: SealingSecretKey::from_secret_bytes(&[0x5b; 32]).public_key(),
        adult: true,
        joined_at: 1,
        removed_at: None,
    };
    let list = MemberList::start(household, sam);
    let code = RecoveryCode(Zeroizing::new([0u8; 32]));
    let sealed = [SealedHouseholdKey {
        key_number: 1,
        sealed: vec![7; crate::keys::SEALED_KEY_BYTES],
    }];
    let bytes = recovery_anchor_bytes(household, &list, &code.public(), &sealed).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(
        text.starts_with(
            r#"{"household":"48000000000000000000000000000001","list":{"as_of":1,"household":"#
        ),
        "{text}"
    );
    use sha2::Digest;
    assert_eq!(
        hex::encode(sha2::Sha256::digest(&bytes)),
        "0c3b041d69376a2a1cbb30f6871db078834874f75c5373b40b4c2d32f8719825"
    );
    // And the anchor itself, Ed25519 being deterministic.
    let anchor = code.signing_key().sign(RECOVERY_ANCHOR_CONTEXT, &bytes);
    assert_eq!(
        hex::encode(anchor.0),
        "0ca42771134d2dce95f9bbdbb5bc893ebafbc5b8f546259f050136d93330a168dc6e06625f0c6e526696082c1f069cbf6b1d6e7559f21833daa7e5eb151da301"
    );
}
