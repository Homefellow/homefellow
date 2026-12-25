//! A mailbox that misbehaves: it invents a join, replays an old bundle under a new number, withholds one
//! device's bundles from another, reorders two bundles of one device, or hands over a bundle from a device
//! before it joined. Each time the devices either notice (a typed event) or are unaffected; they never end up
//! with different tables without noticing.

use homefellow_core::keys::{device_signing_key, key_ring};
use homefellow_core::{BundleProblem, Event, Stop};
use homefellow_protocol::mailbox::{
    Authed, CollectAfter, Collected, Delivery, DeliveryItem, Request,
};
use homefellow_protocol::membership::DeviceKeys;
use homefellow_protocol::{
    Admission, Bundle, Change, DeviceId, DeviceSigningKey, Hlc, HouseholdId, Line, Mailbox, Member,
    MembershipError, NewEntry, SealingSecretKey,
};
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

/// Every item at the mailbox, read directly with `by`'s key.
fn everything(sim: &Sim, by: &SimDevice, household: HouseholdId) -> Vec<Delivery> {
    let (id, key) = device_signing_key(&by.keys).unwrap().unwrap();
    let mut all = Vec::new();
    let mut after = 0;
    loop {
        let page = sim
            .mailbox
            .collect(
                &Authed::sign(
                    CollectAfter {
                        household,
                        after,
                        ack_through: None,
                    },
                    id,
                    &key,
                    sim.now(),
                )
                .unwrap(),
            )
            .unwrap();
        all.extend(page.items.iter().cloned());
        match page.items.last() {
            Some(last) if page.more => after = last.number,
            _ => return all,
        }
    }
}

/// Replaces, once each, the first of `of`'s bundles the victim collects with each of `with`, in turn.
fn replace(victim: &mut SimDevice, of: DeviceId, with: Vec<DeliveryItem>) {
    let mut with = with.into_iter();
    victim
        .wire
        .set_tamper(Some(Box::new(move |c: &mut Collected| {
            for item in &mut c.items {
                if matches!(&item.item, DeliveryItem::Bundle { bundle } if bundle.device == of) {
                    if let Some(w) = with.next() {
                        item.item = w;
                    }
                }
            }
        })));
}

fn two(seed: u64) -> (Sim, Vec<SimDevice>) {
    let mut sim = Sim::new(seed, 50);
    let (d, _) = family(&mut sim, &[("jo", true)]);
    (sim, d)
}

#[test]
fn an_invented_join_is_refused_and_nothing_from_that_device_is_believed() {
    let (sim, mut d) = two(21);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_id = sam.dev().device_id().unwrap();
    let household = sam.dev().household().unwrap().unwrap();
    // The mailbox reuses Jo's admission for a device of its own making, and sends as that device.
    let jos = everything(&sim, sam, household)
        .into_iter()
        .find_map(|d| match d.item {
            DeliveryItem::Joined {
                admission: a @ Admission::Invite { .. },
                ..
            } => Some(a),
            _ => None,
        })
        .unwrap();
    let (sign, seal) = (DeviceSigningKey::generate(), SealingSecretKey::generate());
    let fake = DeviceKeys {
        device: DeviceId::random(),
        signing_key: sign.verifying_key(),
        sealing_key: seal.public_key(),
    };
    let todo = add_todo(sam, "Buy a new garden hose");
    settle(&mut [sam]);
    let next = everything(&sim, sam, household).last().unwrap().number + 1;
    let member = Member {
        device: fake.device,
        signing_key: fake.signing_key,
        sealing_key: fake.sealing_key.clone(),
        adult: true,
        joined_at: next - 1,
        removed_at: None,
    };
    let line = Line::plain("todo", todo.clone(), "title").unwrap();
    let entry = NewEntry::edit(jo_p(), vec![Change::new(line, "Hose: never mind")])
        .finish(fake.device, 1, &mut Hlc::default(), sim.now())
        .unwrap();
    let ring = key_ring(&sam.keys).unwrap();
    let theirs = Bundle::seal(
        household,
        &[entry],
        ring.get(1).unwrap(),
        fake.device,
        &sign,
    )
    .unwrap();
    replace(
        jo,
        sam_id,
        vec![
            DeliveryItem::Joined {
                member,
                admission: jos,
            },
            DeliveryItem::Bundle {
                bundle: theirs.clone(),
            },
        ],
    );
    rename(sam, sam_p(), &todo, "Buy a 50 ft garden hose");
    settle(&mut [sam]);
    let r = jo.dev().sync().unwrap();
    assert!(
        r.events.iter().any(|e| matches!(
            e,
            Event::MembershipRejected {
                error: MembershipError::InviteUsed,
                ..
            }
        )),
        "{r:?}"
    );
    // Collection halted fail-closed on the rejected membership item (`B3`) before reaching the fake bundle.
    assert!(r.stopped.is_some(), "{r:?}");
    assert!(jo
        .dev()
        .members()
        .unwrap()
        .unwrap()
        .get(&fake.device)
        .is_none());
    assert_ne!(title(jo, &todo).as_deref(), Some("Hose: never mind"));
    // Even if the mailbox serves the fake device's bundle directly, it is rejected as NotAMember.
    replace(jo, sam_id, vec![DeliveryItem::Bundle { bundle: theirs }]);
    let r2 = jo.dev().sync().unwrap();
    assert!(
        r2.events.iter().any(|e| matches!(
            e,
            Event::BundleRejected {
                device,
                problem: BundleProblem::NotAMember,
                ..
            } if *device == fake.device
        )),
        "{r2:?}"
    );
    assert_ne!(title(jo, &todo).as_deref(), Some("Hose: never mind"));
    // Once the mailbox behaves, Jo finds the bundles of Sam's it never got.
    jo.wire.set_tamper(None);
    rename(sam, sam_p(), &todo, "Buy a 50 ft garden hose, green");
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
}

#[test]
fn an_old_bundle_replayed_under_a_new_number_is_refused() {
    let (sim, mut d) = two(22);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_id = sam.dev().device_id().unwrap();
    let todo = add_todo(sam, "Clean the gutters");
    settle(&mut [sam, jo]);
    let old: Bundle = sim
        .bundles()
        .into_iter()
        .rev()
        .find(|b| b.device == sam_id)
        .unwrap();
    replace(jo, sam_id, vec![DeliveryItem::Bundle { bundle: old }]);
    rename(sam, sam_p(), &todo, "Clean the gutters before the rain");
    settle(&mut [sam]);
    let r = jo.dev().sync().unwrap();
    assert!(
        r.events.iter().any(|e| matches!(
            e,
            Event::BundleRejected {
                problem: BundleProblem::OutOfOrder,
                ..
            }
        )),
        "{r:?}"
    );
    // The replay changed nothing, and a second look found what really stood at that number.
    agree(&mut [sam, jo]);
    assert_eq!(
        title(jo, &todo).as_deref(),
        Some("Clean the gutters before the rain")
    );
    jo.wire.set_tamper(None);
    rename(sam, sam_p(), &todo, "Clean the gutters on Saturday");
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
}

#[test]
fn withholding_one_devices_bundles_from_another_is_noticed() {
    let (_sim, mut d) = two(23);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_id = sam.dev().device_id().unwrap();
    let todo = add_todo(sam, "Return the library books");
    settle(&mut [sam]);
    jo.wire.set_tamper(Some(Box::new(move |c: &mut Collected| {
        c.items.retain(
            |i| !matches!(&i.item, DeliveryItem::Bundle { bundle } if bundle.device == sam_id),
        );
    })));
    // Jo's own change goes in after Sam's, so leaving Sam's out leaves a hole in the count.
    add_todo(jo, "Pick up the dry cleaning");
    let r = jo.dev().sync().unwrap();
    assert_eq!(r.stopped, Some(Stop::Gap), "{r:?}");
    assert!(r.events.iter().any(|e| matches!(e, Event::Gap { .. })));
    assert!(title(jo, &todo).is_none());
    jo.wire.set_tamper(None);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
}

#[test]
fn two_bundles_of_one_device_handed_over_reordered_are_noticed() {
    let (_sim, mut d) = two(24);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_id = sam.dev().device_id().unwrap();
    let todo = add_todo(sam, "Mow the lawn");
    settle(&mut [sam]);
    rename(sam, sam_p(), &todo, "Mow the front lawn");
    settle(&mut [sam]);
    jo.wire.set_tamper(Some(Box::new(move |c: &mut Collected| {
        let at: Vec<usize> = c.items.iter().enumerate().filter(|(_, i)| matches!(&i.item, DeliveryItem::Bundle { bundle } if bundle.device == sam_id)).map(|(n, _)| n).collect();
        if let [.., a, b] = at[..] {
            let first = c.items[a].item.clone();
            c.items[a].item = c.items[b].item.clone();
            c.items[b].item = first;
        }
    })));
    let r = jo.dev().sync().unwrap();
    assert!(
        r.events.iter().any(|e| matches!(
            e,
            Event::BundleRejected {
                problem: BundleProblem::OutOfOrder,
                ..
            }
        )),
        "{r:?}"
    );
}

#[test]
fn a_bundle_from_a_device_before_it_joined_is_refused() {
    let mut sim = Sim::new(25, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let (sam_id, jo_id) = (
        sam.dev().device_id().unwrap(),
        jo.dev().device_id().unwrap(),
    );
    add_todo(jo, "Water the tomatoes");
    settle(&mut [jo, sam]);
    let jos_first: Bundle = sim
        .bundles()
        .into_iter()
        .find(|b| b.device == jo_id)
        .unwrap();
    // A new device joins with no copy (it collects from the first item), and the mailbox hands it Jo's bundle in
    // place of Sam's first, before Jo joined.
    let text = sam.dev().invite_with_copy(true, false).unwrap().0.to_text();
    let mut nora = sim.device("nora");
    replace(
        &mut nora,
        sam_id,
        vec![DeliveryItem::Bundle { bundle: jos_first }],
    );
    let r = nora.dev().join(&text, "Nora's iPad", None.into()).unwrap();
    assert!(r.events.iter().any(|e| matches!(e, Event::BundleRejected { device, problem: BundleProblem::NotAMember, .. } if *device == jo_id)), "{r:?}");
    settle(&mut [&mut nora, sam, jo]);
    agree(&mut [&mut nora, sam, jo]);
}

#[test]
fn a_bundle_sealed_with_the_old_key_after_the_key_changed_is_refused() {
    let mut sim = Sim::new(26, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let todo = add_todo(&mut d[0], "Porch light");
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    settle(&mut [sam, jo, eli]);
    let sam_id = sam.dev().device_id().unwrap();
    // Jo seals a change with key 1 that never arrives.
    jo.wire
        .block(&[homefellow_protocol::mailbox::SendBundle::PATH]);
    rename(jo, jo_p(), &todo, "Jo's change, sealed with the old key");
    let _ = jo.dev().sync();
    let stale = sim.bundles().last().unwrap().clone();
    assert_eq!(stale.key_number, 1);
    jo.wire.block(&[]);
    jo.wire.set_offline(true);
    let eli_id = eli.dev().device_id().unwrap();
    sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
    // The mailbox hands Sam Jo's old-key bundle in place of Sam's next one, after the removal.
    replace(sam, sam_id, vec![DeliveryItem::Bundle { bundle: stale }]);
    rename(sam, sam_p(), &todo, "Porch light: new bulb");
    let r = sam.dev().sync().unwrap();
    assert!(
        r.events.iter().any(|e| matches!(
            e,
            Event::BundleRejected {
                problem: BundleProblem::StaleKey,
                ..
            }
        )),
        "{r:?}"
    );
    assert_eq!(title(sam, &todo).as_deref(), Some("Porch light: new bulb"));
    sam.wire.set_tamper(None);
    jo.wire.set_offline(false);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
}

#[test]
fn the_list_compared_after_joining_differs_from_the_mailboxs_and_is_reported() {
    let mut sim = Sim::new(27, 50);
    let (mut d, _) = family(&mut sim, &[]);
    let text = d[0].dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    jo.wire
        .set_members_tamper(Some(Box::new(|l: &mut homefellow_protocol::MemberList| {
            l.recovery = None
        })));
    let r = jo.dev().join(&text, "Jo's iPhone", None.into()).unwrap();
    assert!(r.events.contains(&Event::ListMismatch), "{r:?}");
}
