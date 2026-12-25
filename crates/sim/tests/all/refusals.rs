//! Each refusal a device meets when sending, handled by name: it recovers, or, for a different bundle under
//! numbers it sent, stops and says so.

use homefellow_core::keys::{device_signing_key, key_ring};
use homefellow_core::{Event, Stop};
use homefellow_mailbox::Config;
use homefellow_protocol::mailbox::{Authed, Collected, Request, SendBundle};
use homefellow_protocol::membership::{Remove, Signed};
use homefellow_protocol::{Bundle, HouseholdKey, Mailbox};
use homefellow_sim::Sim;

use crate::common::*;

const PENDING: &str = "sync.pending";

#[test]
fn a_stale_key_is_met_by_collecting_the_new_key_and_sealing_again() {
    let mut sim = Sim::new(1, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let todo = add_todo(&mut d[0], "Change the furnace filter");
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    settle(&mut [sam, jo, eli]);
    // Sam's removal of Eli lands just after Jo has collected and before it sends: Jo seals with key 1, not
    // yet knowing, and the mailbox refuses it.
    let eli_id = eli.dev().device_id().unwrap();
    let (sam_id, sam_key) = device_signing_key(&sam.keys).unwrap().unwrap();
    let list = sam.dev().members().unwrap().unwrap();
    let remove = Signed::sign(
        Remove::build(&list, eli_id, &HouseholdKey::generate(2)).unwrap(),
        sam_id,
        &sam_key,
    )
    .unwrap();
    let mut once = Some(
        Authed::sign(
            homefellow_protocol::mailbox::RemoveRequest::from(remove),
            sam_id,
            &sam_key,
            sim.now(),
        )
        .unwrap(),
    );
    let mailbox = sim.mailbox.clone();
    jo.wire.set_tamper(Some(Box::new(move |c: &mut Collected| {
        if c.items.is_empty() {
            if let Some(r) = once.take() {
                mailbox.remove_device(&r).unwrap();
            }
        }
    })));
    rename(jo, jo_p(), &todo, "Change the furnace filter (16x25x1)");
    let mark = sim.bundles().len();
    let r = jo.dev().sync().unwrap();
    assert!(r.stopped.is_none() && !r.sent.is_empty(), "{r:?}");
    let jo_id = jo.dev().device_id().unwrap();
    let tried: Vec<u32> = sim.bundles()[mark..]
        .iter()
        .filter(|b| b.device == jo_id)
        .map(|b| b.key_number)
        .collect();
    assert_eq!(
        tried,
        vec![1, 2],
        "the bytes sealed with key 1 were refused, then sealed again with key 2"
    );
    jo.wire.set_tamper(None);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(
        title(sam, &todo).as_deref(),
        Some("Change the furnace filter (16x25x1)")
    );
}

#[test]
fn a_device_that_learns_of_a_removal_drops_its_old_key_bytes_and_seals_again() {
    let mut sim = Sim::new(8, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let todo = add_todo(&mut d[0], "Porch light");
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    settle(&mut [sam, jo, eli]);
    // Jo seals a change with key 1 and can't send it.
    jo.wire.block(&[SendBundle::PATH]);
    rename(jo, jo_p(), &todo, "Private: sealed before the removal");
    let _ = jo.dev().sync();
    jo.wire.block(&[]);
    jo.wire.set_offline(true);
    let eli_id = eli.dev().device_id().unwrap();
    sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
    jo.wire.set_offline(false);
    let r = jo.dev().catch_up().unwrap();
    assert!(r.events.iter().any(|e| matches!(e, Event::Removed { .. })));
    let mark = sim.bundles().len();
    assert!(jo.dev().sync().unwrap().stopped.is_none());
    let after = sim.bundles().split_off(mark);
    let eli_ring = key_ring(&eli.keys).unwrap();
    assert!(!after.is_empty());
    assert!(
        after
            .iter()
            .all(|b| b.key_number == 2 && b.open(&eli_ring).is_err()),
        "no bundle the removed device can open"
    );
    settle(&mut [sam, jo]);
    assert_eq!(
        title(sam, &todo).as_deref(),
        Some("Private: sealed before the removal")
    );
}

#[test]
fn a_long_upload_retries_exactly_what_was_pending_before_restart() {
    for legacy in [false, true] {
        let mut sim = Sim::new(2, 3);
        let (mut d, _) = family(&mut sim, &[("jo", true)]);
        let [sam, jo] = &mut d[..] else {
            unreachable!()
        };
        let todo = add_todo(sam, "Prepare the shopping list");
        settle(&mut [sam, jo]);
        for i in 0..42 {
            rename(
                sam,
                sam_p(),
                &todo,
                &format!("{i} {}", "Pears ".repeat(2000)),
            );
        }
        let entries = sam.dev().store().unsent().unwrap();
        let (id, signing) = device_signing_key(&sam.keys).unwrap().unwrap();
        let family = sam.dev().household().unwrap().unwrap();
        let ring = key_ring(&sam.keys).unwrap();
        let seal = |entries: &[_]| {
            Bundle::seal_all(family, entries, ring.current().unwrap(), id, &signing).unwrap()
        };
        let before = seal(&entries);
        assert!(before.len() >= 3);
        if legacy {
            // Older versions persisted every bundle, even those never attempted.
            let pending = before
                .iter()
                .map(|b| {
                    let ids: Vec<_> = entries
                        .iter()
                        .filter(|e| (b.first..=b.last).contains(&e.number))
                        .map(|e| e.id.to_text())
                        .collect();
                    serde_json::json!({"bundle": b, "ids": ids})
                })
                .collect::<Vec<_>>();
            sam.dev()
                .store_mut()
                .local_set(PENDING, &serde_json::to_string(&pending).unwrap())
                .unwrap();
        }
        let mark = sim.bundles().len();
        hide_own_bundles(sam);
        sam.wire.lose_answers(&[SendBundle::PATH]);
        assert_eq!(sam.dev().sync().unwrap().stopped, Some(Stop::Offline));
        let saved = sam.dev().store().local_get(PENDING).unwrap().unwrap();
        let waiting: Vec<serde_json::Value> = serde_json::from_str(&saved).unwrap();
        assert_eq!(waiting.len(), if legacy { before.len() } else { 1 });
        assert_eq!(waiting[0]["bundle"], serde_json::json!(sim.bundles()[mark]));
        assert_eq!(sam.dev().store().unsent().unwrap(), entries);
        sam.restart();
        sam.wire.lose_answers(&[]);
        rename(sam, sam_p(), &todo, "Pears and bananas");
        let all = sam.dev().store().unsent().unwrap();
        let report = sam.dev().sync().unwrap();
        assert!(report.stopped.is_none(), "{report:?}");
        assert_eq!(report.sent, all.iter().map(|e| e.id).collect::<Vec<_>>());
        let sent = &sim.bundles()[mark..];
        assert_eq!(sent[0], sent[1]);
        if legacy {
            assert_eq!(sent[1..=before.len()], before);
            assert_eq!(sent.len(), before.len() + 2);
        } else {
            let spans = |bundles: &[Bundle]| {
                bundles
                    .iter()
                    .map(|b| (b.first, b.last))
                    .collect::<Vec<_>>()
            };
            assert_eq!(spans(&sent[1..]), spans(&seal(&all)));
        }
        assert_eq!(sam.dev().store().unsent_count().unwrap(), 0);
        assert!(sam.dev().store().local_get(PENDING).unwrap().is_none());
        sam.wire.set_tamper(None);
        settle(&mut [sam, jo]);
        agree(&mut [sam, jo]);
        assert_eq!(title(jo, &todo).as_deref(), Some("Pears and bananas"));
    }
}

#[test]
fn numbers_that_dont_carry_on_send_only_what_is_missing() {
    let mut sim = Sim::new(2, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let todo = add_todo(&mut d[0], "Renew the Honda's registration");
    let (sam, jo) = d.split_first_mut().unwrap();
    let jo = &mut jo[0];
    settle(&mut [sam, jo]);
    // Jo's bundle is stored, the answer is lost, and Jo loses the bytes it kept, so it never learns.
    rename(jo, jo_p(), &todo, "Renew the registration by March");
    jo.wire.lose_answers(&[SendBundle::PATH]);
    hide_own_bundles(jo);
    let first = jo.dev().sync().unwrap();
    assert_eq!(first.stopped, Some(Stop::Offline));
    jo.wire.lose_answers(&[]);
    jo.dev().store_mut().local_remove(PENDING).unwrap();
    rename(jo, jo_p(), &todo, "Renew the registration by March 1");
    let mark = sim.bundles().len();
    let r = jo.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    let jo_id = jo.dev().device_id().unwrap();
    let ranges: Vec<(u64, u64)> = sim.bundles()[mark..]
        .iter()
        .filter(|b| b.device == jo_id)
        .map(|b| (b.first, b.last))
        .collect();
    // All three unsent as far as Jo knew, refused, then only the last one sent.
    assert_eq!(ranges.len(), 2, "{ranges:?}");
    assert_eq!(ranges[0].1, ranges[1].1);
    assert_eq!(ranges[1].0, ranges[1].1);
    assert!(ranges[0].0 < ranges[1].0);
    jo.wire.set_tamper(None);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(
        title(sam, &todo).as_deref(),
        Some("Renew the registration by March 1")
    );
    assert!(jo.dev().store().unsent().unwrap().is_empty());
}

#[test]
fn a_mailbox_that_confirms_and_loses_a_bundle_is_told_what_is_missing() {
    let mut sim = Sim::new(3, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let todo = add_todo(&mut d[0], "Book Biscuit's grooming");
    let (sam, jo) = d.split_first_mut().unwrap();
    let jo = &mut jo[0];
    settle(&mut [sam, jo]);
    jo.wire.fake_receipts(1);
    rename(jo, jo_p(), &todo, "Book Biscuit's grooming for June");
    assert!(jo.dev().sync().unwrap().stopped.is_none());
    assert!(
        jo.dev().store().unsent().unwrap().is_empty(),
        "Jo believes it was stored"
    );
    // Jo's next bundle doesn't carry on from what the mailbox has: Jo sends the lost entry again with it.
    rename(jo, jo_p(), &todo, "Book Biscuit's grooming for June 3");
    settle(&mut [jo, sam]);
    agree(&mut [sam, jo]);
    assert_eq!(
        title(sam, &todo).as_deref(),
        Some("Book Biscuit's grooming for June 3")
    );
}

#[test]
fn a_different_bundle_under_stored_numbers_stops_sending_and_is_reported_never_looped() {
    let mut sim = Sim::new(4, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let todo = add_todo(&mut d[0], "Call the plumber");
    let (sam, jo) = d.split_first_mut().unwrap();
    let jo = &mut jo[0];
    settle(&mut [sam, jo]);
    rename(jo, jo_p(), &todo, "Call the plumber about the water heater");
    jo.wire.lose_answers(&[SendBundle::PATH]);
    hide_own_bundles(jo);
    assert_eq!(jo.dev().sync().unwrap().stopped, Some(Stop::Offline));
    jo.wire.lose_answers(&[]);
    // The kept bytes are lost: sealing the same entries again makes a different bundle.
    jo.dev().store_mut().local_remove(PENDING).unwrap();
    let mark = sim.bundles().len();
    let r = jo.dev().sync().unwrap();
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::DifferentBundle { .. })),
        "{r:?}"
    );
    assert_eq!(sim.bundles().len() - mark, 1, "one try, not a loop");
    // Once Jo sees its own bundle come back, the entries are known to be there and it's settled.
    jo.wire.set_tamper(None);
    settle(&mut [jo, sam]);
    agree(&mut [sam, jo]);
    assert!(jo.dev().store().unsent().unwrap().is_empty());
    assert_eq!(
        title(sam, &todo).as_deref(),
        Some("Call the plumber about the water heater")
    );
}

#[test]
fn a_stale_request_teaches_the_mailboxs_time_which_is_kept() {
    let mut sim = Sim::new(5, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let (sam, jo) = d.split_first_mut().unwrap();
    let jo = &mut jo[0];
    let todo = add_todo(sam, "Pay the water bill");
    settle(&mut [sam, jo]);
    jo.set_clock_offset(-2 * 3_600_000);
    rename(jo, jo_p(), &todo, "Pay the water bill online");
    let r = jo.dev().sync().unwrap();
    assert!(r.stopped.is_none() && !r.sent.is_empty());
    let kept: i64 = jo
        .dev()
        .store()
        .local_get("sync.clock_offset_ms")
        .unwrap()
        .unwrap()
        .parse()
        .unwrap();
    assert!((kept - 2 * 3_600_000).abs() < 1_000, "{kept}");
    // The mailbox's clock jumps instead: the device learns again.
    sim.set_mailbox_offset(3 * 3_600_000);
    jo.restart();
    assert!(jo.dev().sync().unwrap().stopped.is_none());
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
}

#[test]
fn too_many_tries_waits_until_the_time_given() {
    // Room for one sync's signed requests against the real mailbox, which counts its queue requests (saying how
    // far, what's wanted) like any other; the stand-in didn't, and 6 was enough for it.
    let config = Config {
        nonces_per_device: 8,
        collect_max_items: 50,
        ..Config::default()
    };
    let mut sim = Sim::with_config(6, config);
    let mut sam = sim.device("sam");
    sam.dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    let todo = add_todo(&mut sam, "Order furnace filters");
    let mut waited = None;
    for i in 0..20 {
        rename(
            &mut sam,
            sam_p(),
            &todo,
            &format!("Order furnace filters ({i})"),
        );
        if let Some(Stop::WaitUntil(t)) = sam.dev().sync().unwrap().stopped {
            waited = Some(t);
            break;
        }
    }
    let until = waited.expect("the mailbox asked to wait");
    // Before then, sync doesn't knock at all.
    let before = sim.bundles().len();
    assert_eq!(
        sam.dev().sync().unwrap().stopped,
        Some(Stop::WaitUntil(until))
    );
    assert_eq!(sim.bundles().len(), before);
    sim.advance(until.as_millis() - sim.now().as_millis() + 1);
    let r = sam.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(sam.dev().store().unsent().unwrap().is_empty());
}

#[test]
fn no_answer_means_try_again_later() {
    let mut sim = Sim::new(7, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let (sam, jo) = d.split_first_mut().unwrap();
    let jo = &mut jo[0];
    sam.wire.set_offline(true);
    let todo = add_todo(sam, "Take out the recycling");
    assert_eq!(sam.dev().sync().unwrap().stopped, Some(Stop::Offline));
    assert_eq!(sam.dev().store().unsent().unwrap().len(), 1);
    sam.wire.set_offline(false);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert!(title(jo, &todo).is_some());
}

#[test]
fn too_many_tries_never_silences_a_device_for_more_than_an_hour_even_across_restarts() {
    let mut sim = Sim::new(9, 50);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let years = homefellow_protocol::Moment::from_millis(sim.now().as_millis() + 3650 * 86_400_000)
        .unwrap();
    sam.wire.refuse_once(
        homefellow_protocol::mailbox::CollectAfter::PATH,
        homefellow_protocol::MailboxError::TooManyTries { retry_after: years },
    );
    let Some(Stop::WaitUntil(until)) = sam.dev().sync().unwrap().stopped else {
        panic!("asked to wait")
    };
    assert!(until.as_millis() <= sim.now().as_millis() + 3_600_000);
    sam.restart();
    assert!(matches!(sam.dev().sync().unwrap().stopped, Some(Stop::WaitUntil(t)) if t == until));
    // The device's clock jumps back a day: still no more than an hour from its now.
    sam.set_clock_offset(-86_400_000);
    let Some(Stop::WaitUntil(t)) = sam.dev().sync().unwrap().stopped else {
        panic!("still waiting")
    };
    assert!(t.as_millis() <= sam.now().as_millis() + 3_600_000);
    sam.set_clock_offset(0);
    sim.advance(3_600_001);
    sam.restart();
    assert!(sam.dev().sync().unwrap().stopped.is_none());
}
