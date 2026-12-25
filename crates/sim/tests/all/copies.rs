//! The household travels by copy (formats sections 14 to 17), with the queue dropping what everyone has: joining
//! by the invite's copy, joining and then asking, a device too far behind, a one-device household restoring
//! from its backup, a removal between a copy's making and its loading, two devices answering one request, a copy
//! made by a device itself behind, an old copy picked up late, files asked for, side by side, and an older
//! mailbox that knows none of it.

use homefellow_core::keys::KeyItem;
use homefellow_core::{CopyState, Event, KeyStore, Person, SaveOptions, Status, Stop, SyncError};

const SECRET: &[u8] = b"one-time secret from the code";
use homefellow_protocol::mailbox::{GetInviteCopy, PutWantedCopy, QueueSettings, Request, DAY_MS};
use homefellow_protocol::{Kind, MailboxError, RowId};
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

/// A household of Sam, Jo (adult) and any others, with a few to-dos, on a queue that drops what everyone holds.
fn queued(seed: u64, others: &[(&str, bool)]) -> (Sim, Vec<SimDevice>, String) {
    let mut sim = Sim::new(seed, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, words) = family(&mut sim, others);
    for i in 0..5 {
        add_todo(&mut d[0], &format!("Before {i}"));
    }
    {
        let mut all: Vec<&mut SimDevice> = d.iter_mut().collect();
        settle(&mut all);
    }
    (sim, d, words)
}

/// `away` misses changes Sam makes, then a month passes and the queue drops them by its limit: `away` is too
/// far behind. The others stay in step.
fn left_behind(
    sim: &Sim,
    sam: &mut SimDevice,
    away: &mut SimDevice,
    others: &mut [&mut SimDevice],
) {
    away.wire.set_offline(true);
    for i in 0..3 {
        add_todo(sam, &format!("While away {i}"));
    }
    let mut all: Vec<&mut SimDevice> = vec![sam];
    all.extend(others.iter_mut().map(|d| &mut **d));
    settle(&mut all);
    sim.advance(31 * DAY_MS);
    add_todo(all[0], "A month on");
    settle(&mut all);
    sim.queue.prune();
    away.wire.set_offline(false);
}

/// Lets the queue drop everything everyone has stored: noted now, dropped once the grace has passed.
fn drop_what_all_hold(sim: &Sim) {
    sim.queue.prune();
    sim.advance(4 * DAY_MS);
    sim.queue.prune();
}

fn household(d: &mut SimDevice) -> homefellow_protocol::HouseholdId {
    d.dev().household().unwrap().unwrap()
}

fn copy_loaded(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::CopyLoaded { .. }))
}

#[test]
fn joining_by_the_invites_copy_on_a_household_whose_history_is_gone() {
    let (mut sim, mut d, _) = queued(300, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    drop_what_all_hold(&sim);
    let h = household(sam);
    assert!(
        sim.queue.held_after(&h) > 0,
        "the queue dropped the household's bundles"
    );
    let (invite, left) = sam.dev().invite_with_copy(true, true).unwrap();
    assert!(left, "the copy was left with the invite");
    let mut nora = sim.device("nora");
    let r = nora
        .dev()
        .join(&invite.to_text(), "Nora's iPad", None.into())
        .unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(copy_loaded(&r.events), "{r:?}");
    settle(&mut [sam, jo, &mut nora]);
    agree(&mut [sam, jo, &mut nora]);
    // Once Nora said how far she has stored, the invite's copy is gone.
    let nora_id = nora.dev().device_id().unwrap();
    assert!(sim.queue.position(&h, &nora_id).is_some());
    let get = homefellow_protocol::mailbox::Authed::sign(
        GetInviteCopy {
            household: h,
            index: 0,
        },
        nora_id,
        &homefellow_core::keys::device_signing_key(&nora.keys)
            .unwrap()
            .unwrap()
            .1,
        sim.now(),
    )
    .unwrap();
    assert_eq!(
        homefellow_protocol::Mailbox::get_invite_copy(&*sim.queue, &get),
        Err(MailboxError::NotFound)
    );
}

#[test]
fn joining_with_no_copy_asks_and_waits_for_another_device() {
    let (mut sim, mut d, _) = queued(301, &[]);
    let sam = &mut d[0];
    drop_what_all_hold(&sim);
    let (invite, _) = sam.dev().invite_with_copy(true, false).unwrap();
    let mut nora = sim.device("nora");
    let r = nora
        .dev()
        .join(&invite.to_text(), "Nora's iPad", None.into())
        .unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy), "{r:?}");
    assert!(r
        .events
        .iter()
        .any(|e| matches!(e, Event::TooFarBehind { .. })));
    assert_eq!(sim.queue.wanted_count(&household(sam)), 1);
    // Asking again while it waits is the same request, not a second.
    assert_eq!(
        nora.dev().sync().unwrap().stopped,
        Some(Stop::WaitingForCopy)
    );
    assert_eq!(sim.queue.wanted_count(&household(sam)), 1);
    // Sam's phone opens: it answers.
    let r = sam.dev().sync().unwrap();
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::CopyAnswered { .. })),
        "{r:?}"
    );
    let r = nora.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(copy_loaded(&r.events));
    settle(&mut [sam, &mut nora]);
    agree(&mut [sam, &mut nora]);
}

#[test]
fn a_device_too_far_behind_gets_a_copy_and_keeps_what_it_made_offline() {
    let (sim, mut d, _) = queued(302, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    // Jo's phone goes in a drawer with a change not sent.
    jo.wire.set_offline(true);
    let jos = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![homefellow_core::Write::add(
            "todo",
            [("title", t("Made in the drawer"))],
        )],
    )
    .ids[0]
        .clone();
    for i in 0..4 {
        add_todo(sam, &format!("While Jo was away {i}"));
    }
    settle(&mut [sam]);
    sim.advance(31 * DAY_MS);
    add_todo(sam, "A month on");
    settle(&mut [sam]);
    sim.queue.prune();
    jo.wire.set_offline(false);
    let r = jo.dev().sync().unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy), "{r:?}");
    sam.dev().sync().unwrap();
    let r = jo.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(copy_loaded(&r.events));
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(
        title(sam, &jos).as_deref(),
        Some("Made in the drawer"),
        "Jo's change made offline reached Sam"
    );
}

#[test]
fn a_one_device_household_restores_from_its_backup() {
    let (mut sim, mut d, _) = queued(303, &[]);
    let sam = &mut d[0];
    let vet = add_todo(sam, "Vet");
    settle(&mut [sam]);
    let backup = sim.dir().join("riveras.backup");
    let made = sam.dev().write_backup(&backup).unwrap();
    assert!(made.records > 0);
    // The recovery key was made when the household started and is kept on Sam's phone; it follows Sam to the new
    // phone (the platform's keychain), so nothing is typed.
    let key = sam
        .keys
        .get(KeyItem::RecoveryKey)
        .unwrap()
        .expect("the recovery key is kept");
    drop_what_all_hold(&sim);
    // The phone is lost.
    let mut new = sim.device("sam2");
    new.keys.put(KeyItem::RecoveryKey, &key).unwrap();
    // The app asked which household and who they are first.
    let h = household(sam);
    let r = new
        .dev()
        .recover_with_kept_key(
            ADDRESS,
            h,
            "Sam's new iPhone",
            Person::Existing(sam_p()),
            true,
        )
        .unwrap();
    assert_eq!(
        r.stopped,
        Some(Stop::WaitingForCopy),
        "nobody else to answer (the old phone is still listed): {r:?}"
    );
    // The old phone made it and still belongs: it can be loaded (before the old phone is removed).
    assert!(new.dev().backup_info(&backup).unwrap().maker_belongs);
    let loaded = new.dev().load_backup(&backup, None).unwrap();
    assert_eq!(loaded.state, CopyState::Filled, "the backup was current");
    let r = new.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(title(&mut new, &vet).as_deref(), Some("Vet"));
    assert!(matches!(
        new.status(),
        Status::Member {
            adult: Some(true),
            ..
        }
    ));
    // A backup opens only with the recovery key.
    let other = homefellow_protocol::RecoveryCode::generate().words();
    assert!(matches!(
        new.dev().load_backup(&backup, Some(&other)),
        Err(SyncError::Core(_))
    ));
}

#[test]
fn an_older_backup_says_what_was_lost() {
    let (mut sim, mut d, words) = queued(304, &[]);
    let sam = &mut d[0];
    let backup = sim.dir().join("old.backup");
    sam.dev().write_backup(&backup).unwrap();
    let later = add_todo(sam, "After the backup");
    settle(&mut [sam]);
    drop_what_all_hold(&sim);
    let mut new = sim.device("sam2");
    let r = new
        .dev()
        .recover(
            ADDRESS,
            &words,
            "Sam's new iPhone",
            Person::Existing(sam_p()),
        )
        .unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy));
    let loaded = new.dev().load_backup(&backup, Some(&words)).unwrap();
    assert!(
        matches!(loaded.state, CopyState::Waiting { .. }),
        "{loaded:?}"
    );
    let waiting = sim.dir().join("waiting.hfbackup");
    let (_, receipt) = new.dev().write_backup_with_coverage(&waiting).unwrap();
    assert!(!receipt.complete && receipt.waiting_for_copy && receipt.refresh);
    // Nobody else can help (Sam's old phone is gone): the person says to carry on.
    let r = new.dev().carry_on_without_copy().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::CarriedOn { missing, .. } if *missing > 0)),
        "{r:?}"
    );
    assert!(
        matches!(
            new.dev().copy_state().unwrap(),
            CopyState::Gap {
                before: Some(_),
                ..
            }
        ),
        "{:?}",
        new.dev().copy_state()
    );
    let partial = sim.dir().join("gap.hfbackup");
    let (_, receipt) = new.dev().write_backup_with_coverage(&partial).unwrap();
    assert!(!receipt.complete && !receipt.waiting_for_copy && receipt.refresh);
    assert!(!receipt.gaps.is_empty());
    assert!(
        title(&mut new, &later).is_none(),
        "what came after the backup and is gone from the queue is lost"
    );
}

#[test]
fn a_removal_between_the_copy_and_its_loading() {
    let (sim, mut d, _) = queued(305, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    left_behind(&sim, sam, jo, &mut [eli]);
    assert_eq!(jo.dev().sync().unwrap().stopped, Some(Stop::WaitingForCopy));
    // Sam answers with a copy sealed under key 1, then removes Eli: key 2, which Jo must take from the removal.
    sam.dev().sync().unwrap();
    let e = eli.dev().device_id().unwrap();
    sam.dev().remove_device(e, Some(sam_p())).unwrap();
    let after = add_todo(sam, "After Eli left");
    settle(&mut [sam]);
    let r = jo.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(jo.dev().key_numbers().unwrap(), vec![1, 2]);
    assert_eq!(title(jo, &after).as_deref(), Some("After Eli left"));
}

#[test]
fn two_devices_answer_one_request_and_the_first_whole_answer_counts() {
    let (sim, mut d, _) = queued(306, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    left_behind(&sim, sam, eli, &mut [jo]);
    assert_eq!(
        eli.dev().sync().unwrap().stopped,
        Some(Stop::WaitingForCopy)
    );
    // Sam's answer is held on the way; Jo answers meanwhile; then Sam's arrives, after Jo's.
    sam.wire.hold(&[PutWantedCopy::PATH]);
    let _ = sam.dev().sync();
    let r = jo.dev().sync().unwrap();
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::CopyAnswered { .. })),
        "{r:?}"
    );
    sam.wire.flush();
    sam.wire.hold(&[]);
    assert_eq!(sim.queue.answers_left(), 1);
    // Sam sees nothing left to answer, and no error.
    let r = sam.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    let r = eli.dev().sync().unwrap();
    assert!(copy_loaded(&r.events), "{r:?}");
    let jo_id = jo.dev().device_id().unwrap();
    assert!(r
        .events
        .iter()
        .any(|e| matches!(e, Event::CopyLoaded { made_by, .. } if *made_by == jo_id)));
    settle(&mut [sam, jo, eli]);
    agree(&mut [sam, jo, eli]);
}

#[test]
fn a_copy_made_by_a_device_itself_behind_is_caught_up_from_the_queue() {
    let (sim, mut d, _) = queued(307, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    left_behind(&sim, sam, eli, &mut [jo]);
    assert_eq!(
        eli.dev().sync().unwrap().stopped,
        Some(Stop::WaitingForCopy)
    );
    // Sam adds more; Jo's collecting is cut short before it, so Jo thinks it's caught up when it answers.
    let newest = add_todo(sam, "Newest");
    settle(&mut [sam]);
    let cut = sim.queue.held_after(&household(sam));
    let jos_position = jo
        .dev()
        .store()
        .local_get("sync.collected_to")
        .unwrap()
        .unwrap()
        .parse::<u64>()
        .unwrap();
    assert!(cut <= jos_position);
    jo.wire.set_tamper(Some(Box::new(
        move |c: &mut homefellow_protocol::mailbox::Collected| {
            c.items.retain(|d| d.number <= jos_position);
            c.more = false;
        },
    )));
    jo.dev().sync().unwrap();
    jo.wire.set_tamper(None);
    let r = eli.dev().sync().unwrap();
    assert!(copy_loaded(&r.events), "{r:?}");
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(
        title(eli, &newest).as_deref(),
        Some("Newest"),
        "what came after the copy came from the queue"
    );
    settle(&mut [sam, jo, eli]);
    agree(&mut [sam, jo, eli]);
}

#[test]
fn an_answer_picked_up_late_and_one_picked_up_too_late() {
    let (sim, mut d, _) = queued(308, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    left_behind(&sim, sam, jo, &mut []);
    assert_eq!(jo.dev().sync().unwrap().stopped, Some(Stop::WaitingForCopy));
    sam.dev().sync().unwrap();
    // A day and more passes: the answer is gone, and Jo has waited a day: it carries on with a gap, keeping
    // everything, and its request stands.
    sim.advance(DAY_MS + 60_000);
    let r = jo.dev().sync().unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::CarriedOn { missing, .. } if *missing > 0)),
        "{r:?}"
    );
    assert!(matches!(
        jo.dev().copy_state().unwrap(),
        CopyState::Gap { .. }
    ));
    assert_eq!(
        sim.queue.wanted_count(&household(sam)),
        1,
        "the request stands"
    );
    sam.dev().sync().unwrap();
    // Twenty hours on, with changes since the answer: still taken, the gap filled, and caught up from the queue.
    sim.advance(20 * 3_600_000);
    let since = add_todo(sam, "Since the answer");
    settle(&mut [sam]);
    let r = jo.dev().sync().unwrap();
    assert!(copy_loaded(&r.events), "{r:?}");
    assert_eq!(jo.dev().copy_state().unwrap(), CopyState::Filled);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(title(jo, &since).as_deref(), Some("Since the answer"));
}

#[test]
fn a_file_gone_from_the_queue_is_asked_for_and_stored_again() {
    let (sim, mut d, _) = queued(309, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let pic: Vec<u8> = (0..40_000u32).map(|i| (i % 251) as u8).collect();
    let me = homefellow_core::home::NewEntity {
        name: "Biscuit".into(),
        picture: None,
        fields: homefellow_core::home::KindFields::Animal(Default::default()),
    };
    let biscuit = sam
        .dev()
        .store_mut()
        .add_entity(&sam_p(), &me, &SaveOptions::default())
        .unwrap()
        .id;
    sam.dev()
        .set_photo(&sam_p(), &biscuit, &pic, &SaveOptions::default())
        .unwrap();
    sam.dev().send_files().unwrap();
    settle(&mut [sam, jo]);
    let file = RowId::file(&pic);
    let h = household(sam);
    let address = jo.dev().file_address(&file).unwrap();
    sim.queue.drop_file(h, address);
    // Jo doesn't have it and the mailbox no longer does: it's waiting, never an error, and asked for.
    let got = jo.dev().fetch_files().unwrap();
    assert_eq!(got.waiting, vec![file.clone()]);
    assert_eq!(sim.queue.files_wanted(&h), vec![address]);
    // Sam's phone opens and stores it again; Jo fetches it.
    sam.dev().sync().unwrap();
    assert!(sim.queue.files_wanted(&h).is_empty());
    assert_eq!(jo.dev().fetch_files().unwrap().fetched, vec![file]);
}

#[test]
fn side_by_side_a_new_device_and_a_refill() {
    let (mut sim, mut d, _) = queued(310, &[]);
    let sam = &mut d[0];
    drop_what_all_hold(&sim);
    // The new phone sends its hello inside the channel; Sam's shows who it is, admits it and writes a copy for it.
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", SECRET).unwrap();
    let check = sam.dev().near_check(&hello, SECRET).unwrap();
    assert_eq!((check.name.as_str(), check.belongs), ("Nora's iPad", false));
    let out = sim.dir().join("for-nora.copy");
    let admitted = sam.dev().admit_near(&hello, SECRET, true, &out).unwrap();
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(admitted.copy.bytes, bytes.len() as u64);
    assert_eq!(
        admitted.copy.sha256,
        homefellow_protocol::copy::NearHello::pairing(&bytes),
        "the SHA-256 of the file"
    );
    let received = sim.dir().join("from-sam.copy");
    std::fs::rename(&out, &received).unwrap();
    let r = nora
        .dev()
        .join_near(
            admitted.invite_sealed.as_deref().unwrap(),
            &received,
            "Nora's iPad",
            Person::Nobody,
        )
        .unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert!(copy_loaded(&r.events), "{r:?}");
    assert!(!received.exists(), "the copy file is deleted once loaded");
    settle(&mut [sam, &mut nora]);
    agree(&mut [sam, &mut nora]);
    // A copy made for another hello isn't taken, and a hello that isn't one is refused.
    let mut other = sim.device("other");
    let other_hello = other.dev().near_hello("Other", SECRET).unwrap();
    let x = sim.dir().join("x.copy");
    let for_other = sam
        .dev()
        .admit_near(&other_hello, SECRET, true, &x)
        .unwrap();
    let mut third = sim.device("third");
    third.dev().near_hello("Third", SECRET).unwrap();
    assert!(third
        .dev()
        .join_near(
            for_other.invite_sealed.as_deref().unwrap(),
            &x,
            "x",
            Person::Nobody
        )
        .is_err());
    let mut forged = other_hello.clone();
    let at = forged.len() / 2;
    forged[at] ^= 1;
    assert!(sam.dev().near_check(&forged, SECRET).is_err());
    // Nora falls far behind; Sam refills her side by side: no admission, only a copy.
    left_behind(&sim, sam, &mut nora, &mut []);
    let later = add_todo(sam, "While Nora was away");
    settle(&mut [sam]);
    assert_eq!(
        nora.dev().sync().unwrap().stopped,
        Some(Stop::WaitingForCopy)
    );
    let hello = nora.dev().near_hello("Nora's iPad", SECRET).unwrap();
    assert!(sam.dev().near_check(&hello, SECRET).unwrap().belongs);
    let refill = sim.dir().join("refill.copy");
    let admitted = sam
        .dev()
        .admit_near(&hello, SECRET, false, &refill)
        .unwrap();
    assert!(admitted.invite_sealed.is_none());
    let r = nora.dev().load_near(&refill).unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    assert_eq!(
        title(&mut nora, &later).as_deref(),
        Some("While Nora was away")
    );
    settle(&mut [sam, &mut nora]);
    agree(&mut [sam, &mut nora]);
}

#[test]
fn an_older_mailbox_that_knows_no_queue_still_works() {
    let mut sim = Sim::new(311, 4);
    sim.queue.set_knows_queue(false);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    add_todo(sam, "Vet");
    settle(&mut [sam, jo]);
    let (invite, left) = sam.dev().invite_with_copy(true, true).unwrap();
    assert!(
        !left,
        "no copy left with a mailbox that doesn't know copies"
    );
    let mut nora = sim.device("nora");
    let r = nora
        .dev()
        .join(&invite.to_text(), "Nora's iPad", None.into())
        .unwrap();
    assert!(r.stopped.is_none(), "{r:?}");
    settle(&mut [sam, jo, &mut nora]);
    agree(&mut [sam, jo, &mut nora]);
    // A backup is still written and read: it needs nothing of the mailbox.
    let backup = sim.dir().join("b.backup");
    assert!(sam.dev().write_backup(&backup).unwrap().records > 0);
}

#[test]
fn the_recovery_key_is_made_at_the_start_and_its_words_shown_on_request() {
    let mut sim = Sim::new(312, 4);
    let mut sam = sim.device("sam");
    sam.dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    settle(&mut [&mut sam]);
    assert!(
        sam.dev().has_recovery_code().unwrap(),
        "set when the household started"
    );
    assert!(
        !sam.dev().recovery_waiting().unwrap(),
        "nobody is asked to write it down"
    );
    let words = sam
        .dev()
        .recovery_words()
        .unwrap()
        .expect("shown on request");
    assert_eq!(words.split(' ').count(), 24);
    assert!(sam.keys.get(KeyItem::RecoveryKey).unwrap().is_some());
    assert!(KeyItem::RecoveryKey.follows_person() && !KeyItem::Identity.follows_person());
    // A child's device never shows them.
    let text = sam.dev().invite(false).unwrap().to_text();
    let mut eli = sim.device("eli");
    eli.dev().join(&text, "Eli's iPad", None.into()).unwrap();
    eli.keys
        .put(KeyItem::RecoveryKey, words.as_bytes())
        .unwrap();
    settle(&mut [&mut sam, &mut eli]);
    assert!(eli.dev().recovery_words().unwrap().is_none());
    // Replacing it keeps the new key, and the words follow.
    let new_words = sam.dev().set_recovery().unwrap();
    sam.dev().recovery_shown().unwrap();
    assert_eq!(
        sam.dev().recovery_words().unwrap().as_deref(),
        Some(&*new_words)
    );
}

#[test]
fn a_copy_fetched_in_many_parts_carries_on_after_a_cut() {
    let (sim, mut d, _) = queued(313, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    left_behind(&sim, sam, jo, &mut []);
    assert_eq!(jo.dev().sync().unwrap().stopped, Some(Stop::WaitingForCopy));
    sam.dev().set_copy_part_bytes(512);
    sam.dev().sync().unwrap();
    // The line drops part way through fetching, and the app is killed.
    let mut stopped_at = None;
    for budget in 1..40 {
        jo.wire.set_budget(Some(budget));
        let _ = jo.dev().sync();
        jo.wire.set_budget(None);
        let stage = jo.dev().store().local_get("sync.copy_stage").unwrap();
        if stage.is_some() {
            stopped_at = stage;
            break;
        }
        jo.restart();
    }
    let stage = stopped_at.expect("cut part way through the copy");
    assert!(!stage.contains("\"parts\":0"), "{stage}");
    let before = jo.snapshot();
    jo.restart();
    assert!(
        jo.snapshot() == before,
        "nothing of a copy half fetched is taken"
    );
    let r = jo.dev().sync().unwrap();
    assert!(copy_loaded(&r.events), "{r:?}");
    assert!(jo
        .dev()
        .store()
        .local_get("sync.copy_stage")
        .unwrap()
        .is_none());
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
}

#[test]
fn a_damaged_copy_changes_nothing_and_a_good_one_then_loads() {
    let (mut sim, mut d, _) = queued(314, &[]);
    let sam = &mut d[0];
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", SECRET).unwrap();
    let out = sim.dir().join("for-nora.copy");
    let admitted = sam.dev().admit_near(&hello, SECRET, true, &out).unwrap();
    let r = nora
        .dev()
        .join_near(
            admitted.invite_sealed.as_deref().unwrap(),
            &out,
            "Nora's iPad",
            Person::Nobody,
        )
        .unwrap();
    assert!(r.stopped.is_none());
    settle(&mut [sam, &mut nora]);
    let before = nora.snapshot();
    // A refill (a new code, so a new secret) cut short, then one with a byte changed: refused, the file deleted,
    // Nora's household as it was.
    let hello = nora
        .dev()
        .near_hello("Nora's iPad", b"the second code")
        .unwrap();
    let refill = sim.dir().join("refill.copy");
    sam.dev()
        .admit_near(&hello, b"the second code", false, &refill)
        .unwrap();
    // The same hello is acted on once.
    assert!(matches!(
        sam.dev().near_check(&hello, b"the second code"),
        Err(SyncError::BadHello)
    ));
    let good = std::fs::read(&refill).unwrap();
    std::fs::write(&refill, &good[..good.len() - 7]).unwrap();
    assert!(matches!(
        nora.dev().load_near(&refill),
        Err(SyncError::Core(_))
    ));
    assert!(!refill.exists());
    assert!(nora.snapshot() == before);
    let mut bad = good.clone();
    let at = bad.len() / 2;
    bad[at] ^= 1;
    std::fs::write(&refill, &bad).unwrap();
    assert!(nora.dev().load_near(&refill).is_err());
    assert!(nora.snapshot() == before);
    // Sent again whole: taken.
    std::fs::write(&refill, &good).unwrap();
    let r = nora.dev().load_near(&refill).unwrap();
    assert!(copy_loaded(&r.events));
    settle(&mut [sam, &mut nora]);
    agree(&mut [sam, &mut nora]);
}

#[test]
fn a_stale_or_foreign_hello_is_refused_and_a_failed_transfer_cancels_its_invite() {
    let (mut sim, mut d, _) = queued(315, &[]);
    let sam = &mut d[0];
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", SECRET).unwrap();
    // Another secret's (someone else's code), or more than ten minutes old.
    assert!(matches!(
        sam.dev().near_check(&hello, b"another code"),
        Err(SyncError::BadHello)
    ));
    sim.advance(11 * 60_000);
    assert!(matches!(
        sam.dev().near_check(&hello, SECRET),
        Err(SyncError::BadHello)
    ));
    // A fresh one is admitted; the transfer fails; the invite is cancelled, so joining with it is refused.
    let hello = nora.dev().near_hello("Nora's iPad", SECRET).unwrap();
    let out = sim.dir().join("for-nora.copy");
    let admitted = sam.dev().admit_near(&hello, SECRET, true, &out).unwrap();
    sam.dev().cancel_near().unwrap();
    assert!(nora
        .dev()
        .join_near(
            admitted.invite_sealed.as_deref().unwrap(),
            &out,
            "Nora's iPad",
            Person::Nobody
        )
        .is_err());
    assert!(!out.exists());
    // An invite side by side lasts ten minutes.
    let mut eli = sim.device("eli");
    let hello = eli.dev().near_hello("Eli's iPad", b"eli").unwrap();
    let out = sim.dir().join("for-eli.copy");
    let admitted = sam.dev().admit_near(&hello, b"eli", false, &out).unwrap();
    sim.advance(11 * 60_000);
    assert!(eli
        .dev()
        .join_near(
            admitted.invite_sealed.as_deref().unwrap(),
            &out,
            "Eli's iPad",
            Person::Nobody
        )
        .is_err());
}

#[test]
fn every_adults_device_holds_the_recovery_key_and_a_childs_never() {
    let (_sim, mut d, _) = queued(316, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    let words = sam.dev().recovery_words().unwrap().unwrap().to_string();
    assert_eq!(
        jo.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(words.as_str()),
        "from its welcome"
    );
    assert!(eli.dev().recovery_words().unwrap().is_none());
    assert!(eli.keys.get(KeyItem::RecoveryKey).unwrap().is_none());
    // Set again: sealed to Jo's device in the same change.
    let new = sam.dev().set_recovery().unwrap().to_string();
    sam.dev().recovery_shown().unwrap();
    settle(&mut [sam, jo, eli]);
    assert_eq!(
        jo.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(new.as_str())
    );
    assert!(eli.dev().recovery_words().unwrap().is_none());
    // Removing a child's device leaves the key; removing an adult's replaces it.
    let e = eli.dev().device_id().unwrap();
    sam.dev().remove_device(e, Some(sam_p())).unwrap();
    settle(&mut [sam, jo]);
    assert_eq!(
        sam.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(new.as_str())
    );
    let j = jo.dev().device_id().unwrap();
    sam.dev().remove_device(j, Some(sam_p())).unwrap();
    settle(&mut [sam]);
    let after = sam.dev().recovery_words().unwrap().unwrap().to_string();
    assert_ne!(after, new);
    let _ = jo.dev().sync();
    assert!(jo.dev().recovery_words().unwrap().is_none());
}

#[test]
fn photos_follow_a_copy_side_by_side() {
    let (mut sim, mut d, _) = queued(317, &[]);
    let sam = &mut d[0];
    let pic: Vec<u8> = (0..30_000u32).map(|i| (i % 241) as u8).collect();
    let me = homefellow_core::home::NewEntity {
        name: "Biscuit".into(),
        picture: None,
        fields: homefellow_core::home::KindFields::Animal(Default::default()),
    };
    let biscuit = sam
        .dev()
        .store_mut()
        .add_entity(&sam_p(), &me, &SaveOptions::default())
        .unwrap()
        .id;
    sam.dev()
        .set_photo(&sam_p(), &biscuit, &pic, &SaveOptions::default())
        .unwrap();
    settle(&mut [sam]);
    let file = RowId::file(&pic);
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", SECRET).unwrap();
    let out = sim.dir().join("for-nora.copy");
    let admitted = sam.dev().admit_near(&hello, SECRET, true, &out).unwrap();
    nora.dev()
        .join_near(
            admitted.invite_sealed.as_deref().unwrap(),
            &out,
            "Nora's iPad",
            Person::Nobody,
        )
        .unwrap();
    let owed = nora.dev().files_owed().unwrap();
    assert_eq!(
        owed,
        vec![file.clone()],
        "the photo is owed until it arrives"
    );
    let dir = sim.dir();
    let missing = RowId::file(b"a photo nobody has");
    let handed = sam
        .dev()
        .near_files(&[owed[0].clone(), missing.clone()], &dir)
        .unwrap();
    assert_eq!(handed.not_held, vec![missing.clone()]);
    assert_eq!(handed.files.len(), 1);
    let arrived = sim.dir().join("arrived.near");
    std::fs::rename(&handed.files[0].path, &arrived).unwrap();
    assert_eq!(nora.dev().take_near_file(&arrived).unwrap(), file);
    assert!(!arrived.exists());
    assert!(nora.dev().files_owed().unwrap().is_empty());
    assert_eq!(
        std::fs::read(nora.dev().file_path(&file).unwrap()).unwrap(),
        pic
    );
    nora.dev().near_files_not_held(&[missing]).unwrap();
}
