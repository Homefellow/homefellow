//! Recovering from the words alone, with a mailbox that may lie (review F, finding 1). The honest case, then each
//! way a mailbox can try to make up or bend the history, using only what a mailbox holds.

use homefellow_protocol::mailbox::{Delivery, DeliveryItem};
use homefellow_protocol::membership::*;
use homefellow_protocol::*;

struct Phone {
    id: DeviceId,
    sign: DeviceSigningKey,
    seal: SealingSecretKey,
}

impl Phone {
    fn new() -> Self {
        Phone {
            id: DeviceId::random(),
            sign: DeviceSigningKey::generate(),
            seal: SealingSecretKey::generate(),
        }
    }
    fn keys(&self) -> DeviceKeys {
        DeviceKeys {
            device: self.id,
            signing_key: self.sign.verifying_key(),
            sealing_key: self.seal.public_key(),
        }
    }
    fn member(&self, adult: bool, n: u64) -> Member {
        Member {
            device: self.id,
            signing_key: self.sign.verifying_key(),
            sealing_key: self.seal.public_key(),
            adult,
            joined_at: n,
            removed_at: None,
        }
    }
}

fn now() -> Moment {
    Moment::from_millis(1_000_000_000).unwrap()
}

/// What a mailbox stores: the numbered items, and the list they add up to.
struct History {
    items: Vec<Delivery>,
    list: MemberList,
    ring: KeyRing,
}

impl History {
    fn start(household: HouseholdId, first: &Phone) -> Self {
        let items = vec![Delivery {
            number: 1,
            received: now(),
            item: DeliveryItem::Started {
                member: first.member(true, 1),
            },
        }];
        History {
            items,
            list: MemberList::start(household, first.member(true, 1)),
            ring: [HouseholdKey::generate(1)].into_iter().collect(),
        }
    }
    fn next(&self) -> u64 {
        self.items.len() as u64 + 1
    }
    fn push(&mut self, item: DeliveryItem) {
        let d = Delivery {
            number: self.next(),
            received: now(),
            item,
        };
        self.list = self.list.apply(&d).expect("the honest history checks out");
        self.items.push(d);
    }
    fn invite(&mut self, by: &Phone, p: &Phone, adult: bool) {
        let code = InviteCode::generate();
        let authorisation = Signed::sign(
            Authorisation::new(&self.list, &code, adult, now()).unwrap(),
            by.id,
            &by.sign,
        )
        .unwrap();
        let keys_signature = code.sign_keys(self.list.household, &p.keys()).unwrap();
        let n = self.next();
        self.push(DeliveryItem::Joined {
            member: p.member(adult, n),
            admission: Admission::Invite {
                authorisation,
                keys_signature,
            },
        });
    }
    fn remove(&mut self, by: &Phone, p: &Phone) {
        let key = HouseholdKey::generate(self.list.key_number + 1);
        let remove = Signed::sign(
            Remove::build(&self.list, p.id, &key).unwrap(),
            by.id,
            &by.sign,
        )
        .unwrap();
        self.ring.insert(key);
        self.push(DeliveryItem::Removed {
            remove,
            cancelled_invites: vec![],
        });
    }
    fn set_recovery(&mut self, by: &Phone, code: &RecoveryCode) {
        let set = Signed::sign(
            SetRecovery::build(&self.list, code, &self.ring).unwrap(),
            by.id,
            &by.sign,
        )
        .unwrap();
        self.push(DeliveryItem::RecoverySet {
            set,
            words_for: vec![],
        });
    }
    fn bundle(&mut self, by: &Phone) {
        let title = Line::plain("todo", RowId::random(), "title").unwrap();
        let mut hlc = Hlc::default();
        let e = NewEntry::add(
            RowId::random(),
            vec![Change::new(title, "Renew the Honda's registration")],
        )
        .finish(by.id, 1, &mut hlc, now())
        .unwrap();
        let b = Bundle::seal(
            self.list.household,
            &[e],
            self.ring.current().unwrap(),
            by.id,
            &by.sign,
        )
        .unwrap();
        self.items.push(Delivery {
            number: self.next(),
            received: now(),
            item: DeliveryItem::Bundle { bundle: b },
        });
    }
    /// The recovering device's own join, signed with the words over the version the lookup reported.
    fn recover_join(&mut self, code: &RecoveryCode, new: &Phone, reported_version: u64) {
        let req =
            UseRecovery::new(code, self.list.household, reported_version, new.keys()).unwrap();
        let n = self.next();
        let item = DeliveryItem::Joined {
            member: new.member(true, n),
            admission: Admission::Recovery {
                list_version: req.list_version,
                keys_signature: req.keys_signature,
            },
        };
        self.items.push(Delivery {
            number: n,
            received: now(),
            item,
        });
    }
}

/// Sam starts; Jo, Eli (a child) and Nora's phone join; recovery is set with code A; Jo's old phone is removed;
/// the code is changed to B; Nora's phone is removed. Bundles in between.
fn family() -> (History, Phone, RecoveryCode, RecoveryCode) {
    let (sam, jo, eli, nora) = (Phone::new(), Phone::new(), Phone::new(), Phone::new());
    let mut h = History::start(HouseholdId::random(), &sam);
    h.invite(&sam, &jo, true);
    h.bundle(&sam);
    h.invite(&jo, &eli, false);
    h.invite(&sam, &nora, true);
    let (a, b) = (RecoveryCode::generate(), RecoveryCode::generate());
    h.set_recovery(&sam, &a);
    h.remove(&sam, &jo);
    h.bundle(&sam);
    h.set_recovery(&nora, &b);
    h.remove(&sam, &nora);
    (h, sam, a, b)
}

#[test]
fn the_honest_case_after_joins_removals_and_a_change_of_code() {
    let (mut h, _sam, a, b) = family();
    let new = Phone::new();
    let version = h.list.version;
    h.recover_join(&b, &new, version);
    let got = recover_from_changes(&b, h.list.household, &h.items).unwrap();
    assert!(got.list.get(&new.id).is_some());
    assert_eq!(got.list.key_number, 3);
    for k in h.ring.iter() {
        assert_eq!(
            got.keys.get(k.number()).unwrap().secret_bytes(),
            k.secret_bytes()
        );
    }
    // The replaced code can't recover: the list's recovery key is no longer the one it makes.
    assert_eq!(
        recover_from_changes(&a, h.list.household, &h.items).unwrap_err(),
        RecoveryError::CodeReplaced
    );
    // Another household's history has nothing for these words.
    assert_eq!(
        recover_from_changes(&b, HouseholdId::random(), &h.items).unwrap_err(),
        RecoveryError::NoRecoveryChange
    );
}

/// The reviewer's attack (review F): a mailbox invents a first device and a history around the real change of
/// recovery key, then "removes" its own device with a household key of its own making.
#[test]
fn a_mailbox_cannot_invent_a_history_around_the_real_recovery_change() {
    let (honest, sam, _a, b) = family();
    let household = honest.list.household;
    let real = honest
        .items
        .iter()
        .rev()
        .find_map(|d| match &d.item {
            DeliveryItem::RecoverySet { set, .. } => Some(set.clone()),
            _ => None,
        })
        .unwrap();
    let f = Phone::new();

    // Variant 1: the mailbox's own device starts, "invites" the real Sam, and "sets recovery" with the real public
    // halves and sealed keys, claiming its own list. The anchor covers the real list, not this one.
    let mut evil = History::start(household, &f);
    let code = InviteCode::generate();
    let authorisation = Signed::sign(
        Authorisation::new(&evil.list, &code, true, now()).unwrap(),
        f.id,
        &f.sign,
    )
    .unwrap();
    let keys_signature = code.sign_keys(household, &sam.keys()).unwrap();
    let n = evil.next();
    evil.push(DeliveryItem::Joined {
        member: sam.member(true, n),
        admission: Admission::Invite {
            authorisation,
            keys_signature,
        },
    });
    let mut copied = real.body.clone();
    copied.list_version = evil.list.version;
    copied.list = evil.list.clone();
    let set = Signed::sign(copied, f.id, &f.sign).unwrap();
    evil.items.push(Delivery {
        number: evil.next(),
        received: now(),
        item: DeliveryItem::RecoverySet {
            set,
            words_for: vec![],
        },
    });
    assert_eq!(
        recover_from_changes(&b, household, &evil.items).unwrap_err(),
        RecoveryError::AnchorInvalid
    );

    // Variant 2: it keeps the real body (so the anchor verifies) but signs it with its own device, then removes
    // the real members with a key of its own. Its device isn't on the anchored list, so nothing it signs counts.
    let mut evil = History::start(household, &f);
    let set = Signed::sign(real.body.clone(), f.id, &f.sign).unwrap();
    let number = real.body.list.as_of + 1;
    evil.items = vec![Delivery {
        number,
        received: now(),
        item: DeliveryItem::RecoverySet {
            set,
            words_for: vec![],
        },
    }];
    let got = recover_from_changes(&b, household, &evil.items).unwrap_err();
    assert_eq!(
        got,
        RecoveryError::ChangeRefused {
            number,
            why: MembershipError::SignerUnknown
        }
    );

    // Variant 3: the real, adult-signed change, then a removal signed by the mailbox's device.
    let mut evil_items = vec![Delivery {
        number,
        received: now(),
        item: DeliveryItem::RecoverySet {
            set: real.clone(),
            words_for: vec![],
        },
    }];
    let after = real.body.list.apply(&evil_items[0]).unwrap();
    let mut fake_list = after.clone();
    fake_list.members.push(f.member(true, 1));
    let remove = Remove::build(
        &fake_list,
        sam.id,
        &HouseholdKey::generate(after.key_number + 1),
    )
    .unwrap();
    let remove = Signed::sign(remove, f.id, &f.sign).unwrap();
    evil_items.push(Delivery {
        number: number + 1,
        received: now(),
        item: DeliveryItem::Removed {
            remove,
            cancelled_invites: vec![],
        },
    });
    let got = recover_from_changes(&b, household, &evil_items).unwrap_err();
    assert!(
        matches!(got, RecoveryError::ChangeRefused { number: n, .. } if n == number + 1),
        "{got:?}"
    );
}

#[test]
fn a_mailbox_cannot_swap_the_sealed_keys_for_its_own() {
    let (mut h, _sam, _a, b) = family();
    let pos = h
        .items
        .iter()
        .rposition(|d| matches!(d.item, DeliveryItem::RecoverySet { .. }))
        .unwrap();
    if let DeliveryItem::RecoverySet { set, .. } = &mut h.items[pos].item {
        let mine = HouseholdKey::generate(1);
        set.body.sealed_keys[0] = mine.seal_to(&b.public().sealing_key).unwrap();
    }
    assert_eq!(
        recover_from_changes(&b, h.list.household, &h.items).unwrap_err(),
        RecoveryError::AnchorInvalid
    );
}

#[test]
fn an_old_recovery_change_replayed_serves_neither_code() {
    let (h, _sam, a, b) = family();
    // The mailbox hands over the history only up to just before the change to B.
    let cut = h
        .items
        .iter()
        .rposition(|d| matches!(d.item, DeliveryItem::RecoverySet { .. }))
        .unwrap();
    let old = &h.items[..cut];
    // A device holding the new code B finds nothing for it.
    assert_eq!(
        recover_from_changes(&b, h.list.household, old).unwrap_err(),
        RecoveryError::NoRecoveryChange
    );
    // With the whole history, the replaced code A is refused.
    assert_eq!(
        recover_from_changes(&a, h.list.household, &h.items).unwrap_err(),
        RecoveryError::CodeReplaced
    );
    // What can't be detected: with the history cut short, A recovers the household as it was before the change,
    // with only the keys from then. The words alone can't tell a short history from a whole one.
    let stale = recover_from_changes(&a, h.list.household, old).unwrap();
    assert_eq!(stale.list.key_number, 2);
}

#[test]
fn a_dropped_removal_is_seen_only_when_the_reported_version_gives_it_away() {
    let (honest, _sam, _a, b) = family();
    let household = honest.list.household;
    let new = Phone::new();
    // The mailbox drops the last removal (Nora's phone), renumbers nothing after it, and reports the honest
    // version at lookup. The device's own join names that version, which the shorter history doesn't reach.
    let mut dropped = History {
        items: honest.items[..honest.items.len() - 1].to_vec(),
        list: honest.list.clone(),
        ring: honest.ring.clone(),
    };
    dropped.recover_join(&b, &new, honest.list.version);
    let n = dropped.items.last().unwrap().number;
    assert_eq!(
        recover_from_changes(&b, household, &dropped.items).unwrap_err(),
        RecoveryError::ChangeRefused {
            number: n,
            why: MembershipError::StaleList
        }
    );
    // What can't be detected: if it also reports the shorter history's version, the device recovers without the
    // newest key, so it would seal with a key the removed phone still holds.
    let mut lied = History {
        items: honest.items[..honest.items.len() - 1].to_vec(),
        list: honest.list.clone(),
        ring: honest.ring.clone(),
    };
    lied.recover_join(&b, &new, honest.list.version - 1);
    let got = recover_from_changes(&b, household, &lied.items).unwrap();
    assert_eq!(got.list.key_number, 2);
    // Gaps in the numbers are allowed (a queue hands over who belongs alone, without the bundles between), but a
    // membership change left out is still refused: the next one names a list version the shorter history
    // doesn't reach.
    let mut whole = History {
        items: honest.items.clone(),
        list: honest.list.clone(),
        ring: honest.ring.clone(),
    };
    whole.recover_join(&b, &new, honest.list.version);
    let mut gap = whole.items.clone();
    gap.remove(gap.len() - 2);
    assert!(matches!(
        recover_from_changes(&b, household, &gap),
        Err(RecoveryError::ChangeRefused {
            why: MembershipError::StaleList,
            ..
        })
    ));
    // Numbers that don't rise are refused.
    let mut back = whole.items.clone();
    let last = back.len() - 1;
    back[last].number = back[last - 1].number;
    assert!(matches!(
        recover_from_changes(&b, household, &back),
        Err(RecoveryError::ChangeRefused {
            why: MembershipError::Gap,
            ..
        })
    ));
}

#[test]
fn every_device_checks_the_anchor_when_recovery_is_set() {
    let sam = Phone::new();
    let mut h = History::start(HouseholdId::random(), &sam);
    let code = RecoveryCode::generate();
    let good = SetRecovery::build(&h.list, &code, &h.ring).unwrap();
    // Anchored by other words, or over another list, it's refused even though an adult signed it.
    let other = SetRecovery::build(&h.list, &RecoveryCode::generate(), &h.ring).unwrap();
    let mut wrong_words = good.clone();
    wrong_words.anchor = other.anchor;
    let mut wrong_list = good.clone();
    wrong_list.list.version += 1;
    wrong_list.list_version += 1;
    let set = Signed::sign(wrong_words, sam.id, &sam.sign).unwrap();
    assert_eq!(
        verify_set_recovery(&h.list, &set),
        Err(MembershipError::AnchorInvalid)
    );
    let set = Signed::sign(wrong_list, sam.id, &sam.sign).unwrap();
    assert!(verify_set_recovery(&h.list, &set).is_err());
    h.push(DeliveryItem::RecoverySet {
        set: Signed::sign(good, sam.id, &sam.sign).unwrap(),
        words_for: vec![],
    });
    assert!(h.list.recovery.is_some());
}
