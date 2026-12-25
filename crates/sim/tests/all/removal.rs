//! Removing a device: an offline device's changes still arrive under the new key; the removed device, holding
//! everything it ever had, can read nothing sent after, and nothing it sends after is accepted by anyone.

use homefellow_core::keys::{device_signing_key, key_ring};
use homefellow_core::{BundleProblem, Event, Status, Stop, SyncError};
use homefellow_protocol::mailbox::{Authed, Collected, DeliveryItem, SendBundle};
use homefellow_protocol::membership::{Remove, Signed};
use homefellow_protocol::{Bundle, HouseholdKey, Mailbox, MailboxError};
use homefellow_sim::Sim;

use crate::common::*;

#[test]
fn after_a_removal_the_removed_device_reads_nothing_new_and_is_believed_by_no_one() {
    let mut sim = Sim::new(11, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let household = d[0].dev().household().unwrap().unwrap();
    let todo = add_todo(&mut d[0], "Fix the porch light");
    {
        let mut all: Vec<&mut _> = d.iter_mut().collect();
        settle(&mut all);
    }
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    let (sam_id, eli_id) = (
        sam.dev().device_id().unwrap(),
        eli.dev().device_id().unwrap(),
    );
    // Jo goes offline with an unsent change; Eli's last change never gets out.
    jo.wire.set_offline(true);
    rename(
        jo,
        jo_p(),
        &todo,
        "Fix the porch light (bulb is in the garage)",
    );
    rename(eli, jo_p(), &todo, "Eli was here");
    eli.wire.set_offline(true);
    let mark = sim.bundles().len();
    sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
    rename(sam, sam_p(), &todo, "Fix the porch light this weekend");
    jo.wire.set_offline(false);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    let after: Vec<Bundle> = sim.bundles().split_off(mark);
    let jo_id = jo.dev().device_id().unwrap();
    assert!(
        after.iter().any(|b| b.device == jo_id && b.key_number == 2),
        "Jo's offline change went out under the new key"
    );
    assert!(
        after.iter().all(|b| b.key_number == 2),
        "nothing new is sealed with a key Eli holds"
    );
    // Eli holds every key it ever had, and opens none of it.
    let eli_ring = key_ring(&eli.keys).unwrap();
    assert!(eli_ring.get(1).is_ok());
    for b in &after {
        assert!(b.open(&eli_ring).is_err());
    }
    // Eli comes back: the mailbox turns it away.
    eli.wire.set_offline(false);
    let r = eli.dev().sync().unwrap();
    assert_eq!(r.stopped, Some(Stop::NotAMember));
    assert!(r.events.contains(&Event::RefusedAsNotAMember));
    // Eli signs a bundle of its own after its removal: the mailbox refuses it.
    let (_, eli_key) = device_signing_key(&eli.keys).unwrap().unwrap();
    let entries = eli.dev().store().unsent().unwrap();
    let forged = Bundle::seal(
        household,
        &entries,
        eli_ring.get(1).unwrap(),
        eli_id,
        &eli_key,
    )
    .unwrap();
    let send = Authed::sign(
        SendBundle {
            bundle: forged.clone(),
        },
        eli_id,
        &eli_key,
        sim.now(),
    )
    .unwrap();
    assert_eq!(
        sim.mailbox.send_bundle(&send),
        Err(MailboxError::NotAMember)
    );
    // A mailbox that hands it over anyway, in place of one of Sam's: Jo refuses it, and gets Sam's on a
    // second look once the mailbox behaves.
    let mut once = Some(forged);
    jo.wire.set_tamper(Some(Box::new(move |c: &mut Collected| {
        for item in &mut c.items {
            if matches!(&item.item, DeliveryItem::Bundle { bundle } if bundle.device == sam_id) {
                if let Some(f) = once.take() {
                    item.item = DeliveryItem::Bundle { bundle: f };
                }
            }
        }
    })));
    rename(sam, sam_p(), &todo, "Fix the porch light on Saturday");
    settle(&mut [sam]);
    let r = jo.dev().sync().unwrap();
    assert!(r.events.iter().any(|e| matches!(e, Event::BundleRejected { device, problem: BundleProblem::NotAMember, .. } if *device == eli_id)), "{r:?}");
    rename(sam, sam_p(), &todo, "Fix the porch light on Sunday");
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(
        title(jo, &todo).as_deref(),
        Some("Fix the porch light on Sunday")
    );
    assert!(jo
        .dev()
        .store()
        .history(&homefellow_protocol::Line::plain("todo", todo.clone(), "title").unwrap())
        .unwrap()
        .iter()
        .all(|h| h.device != eli_id || h.value != t("Eli was here")));
}

#[test]
fn two_adults_removing_at_once_one_meets_a_stale_list_collects_and_tries_again() {
    let mut sim = Sim::new(12, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false), ("nora", false)]);
    let [sam, jo, eli, nora] = &mut d[..] else {
        unreachable!()
    };
    let (eli_id, nora_id) = (
        eli.dev().device_id().unwrap(),
        nora.dev().device_id().unwrap(),
    );
    // Jo's removal of Nora is made now and lands just after Sam has read the list.
    let (jo_id, jo_key) = device_signing_key(&jo.keys).unwrap().unwrap();
    let list = jo.dev().members().unwrap().unwrap();
    let remove = Signed::sign(
        Remove::build(&list, nora_id, &HouseholdKey::generate(2)).unwrap(),
        jo_id,
        &jo_key,
    )
    .unwrap();
    let request = Authed::sign(
        homefellow_protocol::mailbox::RemoveRequest::from(remove),
        jo_id,
        &jo_key,
        sim.now(),
    )
    .unwrap();
    let mailbox = sim.mailbox.clone();
    let mut once = Some(request);
    sam.wire
        .set_tamper(Some(Box::new(move |_c: &mut Collected| {
            if let Some(r) = once.take() {
                mailbox.remove_device(&r).unwrap();
            }
        })));
    let r = sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
    assert!(r.stopped.is_none());
    sam.wire.set_tamper(None);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    let list = sam.dev().members().unwrap().unwrap();
    assert_eq!(list.key_number, 3);
    assert!(
        list.get(&eli_id).unwrap().removed_at.is_some()
            && list.get(&nora_id).unwrap().removed_at.is_some()
    );
    assert_eq!(sam.dev().key_numbers().unwrap(), vec![1, 2, 3]);
    assert_eq!(jo.dev().key_numbers().unwrap(), vec![1, 2, 3]);
}

#[test]
fn a_childs_device_cant_invite_or_remove() {
    let mut sim = Sim::new(13, 3);
    let (mut d, _) = family(&mut sim, &[("eli", false)]);
    let sam_id = d[0].dev().device_id().unwrap();
    assert!(matches!(
        d[1].status(),
        Status::Member {
            adult: Some(false),
            ..
        }
    ));
    assert!(matches!(d[1].dev().invite(true), Err(SyncError::NotAdult)));
    assert!(matches!(
        d[1].dev().remove_device(sam_id, None),
        Err(SyncError::NotAdult)
    ));
    assert!(matches!(
        d[1].dev().set_recovery(),
        Err(SyncError::NotAdult)
    ));
}

#[test]
fn an_old_phone_hands_over_to_a_new_one_and_removes_itself() {
    let mut sim = Sim::new(14, 3);
    let (mut d, _) = family(&mut sim, &[("sam-new", true)]);
    let [old, new] = &mut d[..] else {
        unreachable!()
    };
    let old_id = old.dev().device_id().unwrap();
    let r = old.dev().remove_device(old_id, Some(sam_p())).unwrap();
    assert_eq!(r.stopped, Some(Stop::Removed));
    assert!(matches!(old.status(), Status::Removed { .. }));
    assert_eq!(old.dev().sync().unwrap().stopped, Some(Stop::Removed));
    let reports = settle(&mut [new]);
    assert!(reports
        .iter()
        .flat_map(|r| &r.events)
        .any(|e| matches!(e, Event::Removed { device, .. } if *device == old_id)));
    assert_eq!(new.dev().key_numbers().unwrap(), vec![1, 2]);
    // Invited again, the old phone joins as a new device.
    let text = new.dev().invite(true).unwrap().to_text();
    old.dev()
        .join(&text, "Sam's old iPhone, again", Some(sam_p()).into())
        .unwrap();
    assert_ne!(old.dev().device_id().unwrap(), old_id);
    settle(&mut [new, old]);
    agree(&mut [new, old]);
}

#[test]
fn a_phone_removed_by_another_adult_learns_it_and_can_be_invited_again_as_a_new_device() {
    let mut sim = Sim::new(15, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let todo = add_todo(&mut d[0], "Clean the bikes");
    {
        let mut all: Vec<&mut _> = d.iter_mut().collect();
        settle(&mut all);
    }
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    let eli_id = eli.dev().device_id().unwrap();
    // Eli has a change it never got to send.
    eli.wire.set_offline(true);
    let unsent = rename(eli, jo_p(), &todo, "Eli's unsent change");
    eli.wire.set_offline(false);
    sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
    let r = eli.dev().sync().unwrap();
    assert!(r.events.contains(&Event::RefusedAsNotAMember), "{r:?}");
    assert!(matches!(eli.status(), Status::Removed { .. }));
    // Kept across a restart; sync no longer knocks.
    eli.restart();
    assert!(matches!(eli.status(), Status::Removed { .. }));
    assert_eq!(eli.dev().sync().unwrap().stopped, Some(Stop::Removed));
    let text = sam.dev().invite(false).unwrap().to_text();
    eli.dev()
        .join(&text, "Eli's iPad, again", None.into())
        .unwrap();
    assert_ne!(eli.dev().device_id().unwrap(), eli_id);
    assert!(
        eli.dev().store().entry(&unsent).unwrap().is_none(),
        "nothing unsent from the old identity is kept"
    );
    settle(&mut [sam, jo, eli]);
    agree(&mut [sam, jo, eli]);
    assert_eq!(title(sam, &todo).as_deref(), Some("Clean the bikes"));
}
