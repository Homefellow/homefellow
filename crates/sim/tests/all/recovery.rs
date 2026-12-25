//! Recovering: finishing it safely at any stop, giving up a refused one, a mailbox that roots the real recovery
//! change under a start of its own, and what the words can't show (ported from the review of the recovery
//! redesign).

use std::sync::{Arc, Mutex};

use homefellow_core::keys::key_ring;
use homefellow_core::{
    Abandoned, Device, Event, KeyItem, KeyStore, KeyStoreError, MemoryKeyStore, Status, Stop,
    StoreOptions, SyncError, Who, Write,
};
use homefellow_protocol::mailbox::{Collected, Delivery, DeliveryItem};
use homefellow_protocol::membership::*;
use homefellow_protocol::*;
use homefellow_sim::{Sim, SimDevice};
use zeroize::Zeroizing;

use crate::common::*;

fn same_keys(a: &SimDevice, b: &SimDevice) -> bool {
    let ring = |d: &SimDevice| {
        key_ring(&d.keys)
            .unwrap()
            .iter()
            .map(|k| (k.number(), *k.secret_bytes()))
            .collect::<Vec<_>>()
    };
    ring(a) == ring(b)
}

/// After a stop, the next launch finishes: the same list and keys as Sam, the words forgotten, and it can send.
fn finishes(sam: &mut SimDevice, found: &mut SimDevice, tag: &str) {
    found.restart();
    let r = found.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{tag}: {r:?}");
    assert!(
        matches!(
            found.status(),
            Status::Member {
                adult: Some(true),
                ..
            }
        ),
        "{tag}"
    );
    assert!(
        found
            .keys
            .get(KeyItem::RecoveryCodeInUse)
            .unwrap()
            .is_none(),
        "{tag}: the words are still kept"
    );
    assert!(
        found
            .dev()
            .store()
            .local_get("sync.recovering")
            .unwrap()
            .is_none(),
        "{tag}"
    );
    assert!(same_keys(sam, found), "{tag}");
    save(
        found,
        sam_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t(tag))])],
    );
    assert!(
        !found.dev().sync().unwrap().sent.is_empty(),
        "{tag}: it can send"
    );
    settle(&mut [sam, found]);
    agree(&mut [sam, found]);
}

#[test]
fn finishing_a_recovery_stopped_between_any_two_steps_completes_on_the_next_launch() {
    let mut sim = Sim::new(41, 3);
    let (mut d, words) = family(&mut sim, &[("eli", false)]);
    let [sam, eli] = &mut d[..] else {
        unreachable!()
    };
    add_todo(sam, "Vet");
    let e = eli.dev().device_id().unwrap();
    sam.dev().remove_device(e, Some(sam_p())).unwrap();
    settle(&mut [sam]);
    let mut found = sim.device("found");
    found
        .dev()
        .recover(ADDRESS, &words, "found", None.into())
        .unwrap();
    settle(&mut [sam, &mut found]);
    // Finishing is: keys, list, place, clear the flag, forget the words. Each state a stop between two of these
    // leaves, made by hand on the recovered device, and the next launch finishing from it.
    let put_back = |f: &mut SimDevice, flag: bool, list: bool, keys: bool| {
        let mut ks = f.keys.clone();
        ks.put(KeyItem::RecoveryCodeInUse, words.as_bytes())
            .unwrap();
        if flag {
            f.dev()
                .store_mut()
                .local_set("sync.recovering", "1")
                .unwrap();
        }
        if !list {
            f.dev().store_mut().local_remove("sync.members").unwrap();
        }
        if !keys {
            ks.put(KeyItem::HouseholdKeys, &[]).unwrap();
        }
    };
    put_back(&mut found, false, true, true);
    finishes(sam, &mut found, "stopped before forgetting the words");
    put_back(&mut found, true, true, true);
    finishes(sam, &mut found, "stopped before clearing the flag");
    put_back(&mut found, true, false, true);
    finishes(sam, &mut found, "stopped before keeping the list");
    put_back(&mut found, true, false, false);
    finishes(sam, &mut found, "stopped before keeping the keys");
}

/// Secure storage where the app is killed right after the words are deleted (the delete took effect).
struct KilledAfterDelete {
    inner: MemoryKeyStore,
    armed: Arc<Mutex<bool>>,
}
impl KeyStore for KilledAfterDelete {
    fn get(&self, i: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        self.inner.get(i)
    }
    fn put(&mut self, i: KeyItem, b: &[u8]) -> Result<(), KeyStoreError> {
        self.inner.put(i, b)
    }
    fn delete(&mut self, i: KeyItem) -> Result<(), KeyStoreError> {
        self.inner.delete(i)?;
        let mut armed = self.armed.lock().unwrap();
        if i == KeyItem::RecoveryCodeInUse && *armed {
            *armed = false;
            return Err(KeyStoreError::Io(std::io::ErrorKind::Other));
        }
        Ok(())
    }
}

#[test]
fn killed_just_after_forgetting_the_words_the_recovered_device_carries_on() {
    let mut sim = Sim::new(42, 1000);
    let (mut d, words) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    add_todo(sam, "Vet");
    settle(&mut [sam, jo]);
    let helper = sim.device("found");
    let mut path = helper.path.clone();
    path.set_extension("raw.sqlite");
    let keys = MemoryKeyStore::new();
    let armed = Arc::new(Mutex::new(false));
    let now = sim.now();
    let open = |armed: &Arc<Mutex<bool>>| {
        let ks = KilledAfterDelete {
            inner: keys.clone(),
            armed: armed.clone(),
        };
        Device::open(
            &path,
            StoreOptions {
                rules_version: homefellow_protocol::RULES_VERSION,
                now: Arc::new(move || now),
            },
            Box::new(ks),
            homefellow_core::fixed_mailbox(helper.wire.clone()),
        )
        .unwrap()
    };
    let mut dev = open(&armed);
    helper.wire.set_budget(Some(2)); // lookup, use recovery; then the line drops
    let _ = dev.recover(ADDRESS, &words, "found", None.into());
    helper.wire.set_budget(None);
    *armed.lock().unwrap() = true;
    assert!(dev.sync().is_err(), "killed at the last step");
    drop(dev);
    let mut dev = open(&armed);
    let r = dev.sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(matches!(
        dev.status().unwrap(),
        Status::Member {
            adult: Some(true),
            ..
        }
    ));
    assert!(keys.get(KeyItem::RecoveryCodeInUse).unwrap().is_none());
    dev.store_mut()
        .save(
            Who::person(sam_p()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("x"))])],
        )
        .unwrap();
    assert!(!dev.sync().unwrap().sent.is_empty());
}

/// Admitted, then the code is changed before the device collects: the recovery is refused, and abandoned.
fn refused_then_abandoned(seed: u64) -> (Sim, Vec<SimDevice>, SimDevice, String, Abandoned) {
    let mut sim = Sim::new(seed, 1000);
    let (mut d, words) = family(&mut sim, &[("jo", true)]);
    add_todo(&mut d[0], "Vet");
    {
        let mut all: Vec<&mut SimDevice> = d.iter_mut().collect();
        settle(&mut all);
    }
    let mut found = sim.device("found");
    found.wire.set_budget(Some(2));
    let _ = found.dev().recover(ADDRESS, &words, "found", None.into());
    found.wire.set_budget(None);
    let admitted = found.dev().device_id().unwrap();
    let w2 = d[1].dev().set_recovery().unwrap().to_string();
    d[1].dev().recovery_shown().unwrap();
    let r = found.dev().sync().unwrap();
    assert_eq!(r.stopped, Some(Stop::RecoveryRefused));
    assert!(
        r.events.contains(&Event::RecoveryRefused {
            error: RecoveryError::CodeReplaced
        }),
        "{r:?}"
    );
    // Starting again without giving it up is refused by name.
    assert!(matches!(
        found.dev().recover(ADDRESS, &w2, "found", None.into()),
        Err(SyncError::RecoveryInProgress)
    ));
    let abandoned = found.dev().abandon_recovery().unwrap();
    assert_eq!(abandoned.still_listed, admitted);
    assert_eq!(Some(abandoned.household), d[0].dev().household().unwrap());
    // Forgotten: the words, the keys, the identity; a new device id; nothing collected for it.
    for item in [
        KeyItem::RecoveryCodeInUse,
        KeyItem::RecoveryWords,
        KeyItem::HouseholdKeys,
        KeyItem::Identity,
    ] {
        assert!(
            found.keys.get(item).unwrap().is_none(),
            "{item:?} left in secure storage"
        );
    }
    assert_eq!(found.status(), Status::NotSetUp);
    assert_ne!(found.dev().device_id().unwrap(), admitted);
    assert!(found.dev().members().unwrap().is_none());
    assert!(matches!(
        found.dev().abandon_recovery(),
        Err(SyncError::NotRecovering)
    ));
    // The mailbox still lists the admitted device; the family removes it like any device they don't know.
    settle(&mut [&mut d[0]]);
    assert!(d[0]
        .dev()
        .members()
        .unwrap()
        .unwrap()
        .current_member(&admitted)
        .is_ok());
    (sim, d, found, w2, abandoned)
}

#[test]
fn a_refused_recovery_abandoned_then_recovered_with_the_new_words() {
    let (_sim, mut d, mut found, w2, abandoned) = refused_then_abandoned(43);
    let r = found
        .dev()
        .recover(ADDRESS, &w2, "found", None.into())
        .unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    sam.dev()
        .remove_device(abandoned.still_listed, Some(sam_p()))
        .unwrap();
    settle(&mut [sam, jo, &mut found]);
    agree(&mut [sam, jo, &mut found]);
}

#[test]
fn a_refused_recovery_abandoned_then_joined_by_invite() {
    let (_sim, mut d, mut found, _w2, abandoned) = refused_then_abandoned(44);
    let text = d[0].dev().invite(true).unwrap().to_text();
    found.dev().join(&text, "found", None.into()).unwrap();
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    sam.dev()
        .remove_device(abandoned.still_listed, Some(sam_p()))
        .unwrap();
    settle(&mut [sam, jo, &mut found]);
    agree(&mut [sam, jo, &mut found]);
}

#[test]
fn a_recovery_stopped_before_its_household_was_recorded_leaves_nothing_a_join_trips_over() {
    let mut sim = Sim::new(45, 1000);
    let (mut d, words) = family(&mut sim, &[]);
    let mut found = sim.device("found");
    found.wire.set_budget(Some(2));
    let _ = found.dev().recover(ADDRESS, &words, "found", None.into());
    found.wire.set_budget(None);
    // As if killed after the flag and before the household: put the store back that way.
    found
        .dev()
        .store_mut()
        .local_remove("sync.household")
        .unwrap();
    assert_eq!(found.status(), Status::NotSetUp);
    let text = d[0].dev().invite(true).unwrap().to_text();
    found.dev().join(&text, "found", None.into()).unwrap();
    assert!(found
        .keys
        .get(KeyItem::RecoveryCodeInUse)
        .unwrap()
        .is_none());
    let sam = &mut d[0];
    settle(&mut [sam, &mut found]);
    agree(&mut [sam, &mut found]);
}

/// A refused attempt, then an honest mailbox: nothing left behind that the next attempt trusts.
#[test]
fn a_recovery_stopped_before_its_household_was_recorded_is_finished_by_recovering_again() {
    let mut sim = Sim::new(46, 1000);
    let (mut d, words) = family(&mut sim, &[]);
    let mut found = sim.device("found");
    found.wire.set_budget(Some(2));
    let _ = found.dev().recover(ADDRESS, &words, "found", None.into());
    found.wire.set_budget(None);
    let admitted = found.dev().device_id().unwrap();
    found
        .dev()
        .store_mut()
        .local_remove("sync.household")
        .unwrap();
    let r = found
        .dev()
        .recover(ADDRESS, &words, "found", None.into())
        .unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(
        found.dev().device_id().unwrap(),
        admitted,
        "the same identity, let in as already there"
    );
    let sam = &mut d[0];
    settle(&mut [sam, &mut found]);
    agree(&mut [sam, &mut found]);
}

#[test]
fn d8_refused_then_honest() {
    for variant in [
        "swap sealed key",
        "invented start",
        "cut before anchor",
        "drop a change",
    ] {
        let mut sim = Sim::new(13, 3);
        let (mut d, words) = family(&mut sim, &[("jo", true), ("eli", false)]);
        let [sam, jo, eli] = &mut d[..] else {
            unreachable!()
        };
        let todo = add_todo(sam, "Vet");
        settle(&mut [sam, jo, eli]);
        let e = eli.dev().device_id().unwrap();
        sam.dev().remove_device(e, Some(sam_p())).unwrap();
        settle(&mut [sam, jo]);
        let public = RecoveryCode::parse(&words).unwrap().public();
        let mut found = sim.device("found");
        let v = variant.to_string();
        found
            .wire
            .set_tamper(Some(Box::new(move |c: &mut Collected| match v.as_str() {
                "swap sealed key" => {
                    for d in c.items.iter_mut() {
                        if let DeliveryItem::RecoverySet { set, .. } = &mut d.item {
                            set.body.sealed_keys[0] = HouseholdKey::generate(1)
                                .seal_to(&public.sealing_key)
                                .unwrap();
                        }
                    }
                }
                "invented start" => {
                    for d in c.items.iter_mut() {
                        if let DeliveryItem::Started { member } = &mut d.item {
                            member.signing_key = DeviceSigningKey::generate().verifying_key();
                        }
                        if let DeliveryItem::RecoverySet { set, .. } = &mut d.item {
                            set.body.list.members[0].signing_key =
                                DeviceSigningKey::generate().verifying_key();
                        }
                    }
                }
                "cut before anchor" => {
                    c.items.retain(|d| d.number < 2);
                    c.more = false;
                }
                _ => {
                    c.items
                        .retain(|d| !matches!(d.item, DeliveryItem::Removed { .. }));
                }
            })));
        let r = found
            .dev()
            .recover(ADDRESS, &words, "found", None.into())
            .unwrap();
        assert_eq!(r.stopped, Some(Stop::RecoveryRefused));
        let dev = found.dev();
        assert!(dev.members().unwrap().is_none());
        assert!(dev.key_numbers().unwrap().is_empty());
        assert!(dev.store().row("todo", &todo).unwrap().is_none());
        for k in [
            "sync.members",
            "sync.recovery_pages",
            "sync.recovery_page.0",
            "sync.carried",
            "sync.pending",
        ] {
            assert!(
                dev.store().local_get(k).unwrap().is_none(),
                "[{variant}] {k} left behind"
            );
        }
        assert_eq!(dev.store().rows("device", true).unwrap().len(), 0);
        dev.store_mut()
            .save(
                Who::person(sam_p()),
                Kind::Add,
                vec![Write::add("todo", [("title", t("private"))])],
            )
            .unwrap();
        let before = sim.bundles().len();
        let r = found.dev().sync().unwrap();
        assert_eq!(r.stopped, Some(Stop::RecoveryRefused));
        assert_eq!(sim.bundles().len(), before, "something was sealed and sent");
        found.restart();
        found.wire.set_tamper(None);
        settle(&mut [sam, jo, &mut found]);
        agree(&mut [sam, jo, &mut found]);
        assert_eq!(found.dev().members().unwrap(), sam.dev().members().unwrap());
        assert_eq!(found.dev().key_numbers().unwrap(), vec![1, 2]);
    }
}

// ----- At the protocol's level: what `recover_from_changes` accepts from a mailbox choosing what to hand over.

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

#[derive(Clone)]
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
    /// An invite made now, to be used later.
    fn make_invite(
        &self,
        by: &Phone,
        p: &Phone,
        adult: bool,
    ) -> (Signed<Authorisation>, Signature) {
        let code = InviteCode::generate();
        let authorisation = Signed::sign(
            Authorisation::new(&self.list, &code, adult, now()).unwrap(),
            by.id,
            &by.sign,
        )
        .unwrap();
        (
            authorisation,
            code.sign_keys(self.list.household, &p.keys()).unwrap(),
        )
    }
    fn joined(
        &self,
        p: &Phone,
        adult: bool,
        inv: (Signed<Authorisation>, Signature),
        n: u64,
    ) -> DeliveryItem {
        DeliveryItem::Joined {
            member: p.member(adult, n),
            admission: Admission::Invite {
                authorisation: inv.0,
                keys_signature: inv.1,
            },
        }
    }
    fn invite(&mut self, by: &Phone, p: &Phone, adult: bool) {
        let inv = self.make_invite(by, p, adult);
        let it = self.joined(p, adult, inv, self.next());
        self.push(it);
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
        let e = NewEntry::add(RowId::random(), vec![Change::new(title, "x")])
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
}

/// Question 5: the attack the project's tests don't contain. The mailbox keeps the real change of recovery key
/// whole (so its anchor verifies, and the versions match), but roots it under a first device of its own, which
/// "signs" that change and then hands the household a key of the mailbox's making.
#[test]
fn q5_real_anchor_rooted_under_the_mailboxs_own_start() {
    let sam = Phone::new();
    let mut real = History::start(HouseholdId::random(), &sam);
    let code = RecoveryCode::generate();
    real.set_recovery(&sam, &code); // set straight after starting, as the app does: anchored list is version 1
    real.bundle(&sam);
    let hh = real.list.household;
    let DeliveryItem::RecoverySet { set, .. } = &real.items[1].item else {
        unreachable!()
    };
    let f = Phone::new();
    let mut evil = History::start(hh, &f);
    let forged = Signed::sign(set.body.clone(), f.id, &f.sign).unwrap();
    evil.items.push(Delivery {
        number: 2,
        received: now(),
        item: DeliveryItem::RecoverySet {
            set: forged,
            words_for: vec![],
        },
    });
    // what the list would be if the device started from the mailbox's Started item
    let mut l = evil.list.clone();
    l.version = 2;
    l.as_of = 2;
    l.recovery = Some(code.public());
    let new = Phone::new();
    let req = UseRecovery::new(&code, hh, l.version, new.keys()).unwrap();
    evil.items.push(Delivery {
        number: 3,
        received: now(),
        item: DeliveryItem::Joined {
            member: new.member(true, 3),
            admission: Admission::Recovery {
                list_version: l.version,
                keys_signature: req.keys_signature,
            },
        },
    });
    l.members.push(new.member(true, 3));
    l.version = 3;
    l.as_of = 3;
    let evil_key = HouseholdKey::generate(2);
    let remove = Signed::sign(Remove::build(&l, f.id, &evil_key).unwrap(), f.id, &f.sign).unwrap();
    evil.items.push(Delivery {
        number: 4,
        received: now(),
        item: DeliveryItem::Removed {
            remove,
            cancelled_invites: vec![],
        },
    });
    let got = recover_from_changes(&code, hh, &evil.items);
    assert!(
        got.is_err(),
        "the device took the mailbox's key as the household's"
    );
}

/// Accepted without a fault: every number from the anchored change on shifted by the same amount. Nothing signs
/// the mailbox's numbering (a known limit, left for later), so the words can't tell.
#[test]
fn numbers_shifted_consistently_from_the_anchor_are_accepted() {
    let (sam, jo) = (Phone::new(), Phone::new());
    let mut h = History::start(HouseholdId::random(), &sam);
    h.invite(&sam, &jo, true);
    let code = RecoveryCode::generate();
    h.set_recovery(&sam, &code);
    h.bundle(&sam);
    h.remove(&sam, &jo);
    let hh = h.list.household;
    let mut v = h.items.clone();
    for d in v.iter_mut().skip(2) {
        d.number += 1000;
        if let DeliveryItem::Joined { member, .. } = &mut d.item {
            member.joined_at += 1000;
        }
    }
    let r = recover_from_changes(&code, hh, &v).unwrap();
    assert_eq!(r.list.key_number, h.list.key_number);
    assert_eq!(r.list.version, h.list.version);
    assert_ne!(
        r.list.as_of, h.list.as_of,
        "the numbers differ from the household's, unnoticed"
    );
}

/// Accepted without a fault: two invites wait at once and both are used, and the mailbox leaves out the first
/// join. That device is then simply not on the recovering device's list (its bundles are refused as from a
/// non-member). It depends on the mailbox's numbering not being signed (a known limit, left for later).
#[test]
fn one_of_two_waiting_invite_joins_left_out_is_accepted() {
    let sam = Phone::new();
    let (x, y) = (Phone::new(), Phone::new());
    let mut h = History::start(HouseholdId::random(), &sam);
    let code = RecoveryCode::generate();
    h.set_recovery(&sam, &code);
    let ix = h.make_invite(&sam, &x, true);
    let iy = h.make_invite(&sam, &y, false);
    let mut holed = h.clone();
    let it = holed.joined(&y, false, iy, holed.next());
    holed.push(it);
    let _ = ix;
    let r = recover_from_changes(&code, h.list.household, &holed.items).unwrap();
    assert!(r.list.get(&x.id).is_none());
    assert!(r.list.get(&y.id).is_some());
}
