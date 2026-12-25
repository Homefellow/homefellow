//! The second review of Q1's probes (a to g), each a test of what must now hold, and its property harness (p): a
//! plain run, one with removals, joins, side by side and recoveries, and one with a mailbox that lies within its
//! bound and withholds. Each case failed before the fix it names (formats sections 5, 9, 10, 14 to 16).

use homefellow_core::{CopyState, Event, KeyStore, Person, Status, SyncError, Write};
use homefellow_protocol::mailbox::{Collected, Delivery, DeliveryItem, QueueSettings, DAY_MS};
use homefellow_protocol::{Kind, MailboxError, RowId};
use homefellow_sim::{Rng, Sim, SimDevice};

use crate::common::*;

fn household(d: &mut SimDevice) -> homefellow_protocol::HouseholdId {
    d.dev().household().unwrap().unwrap()
}
fn pos(d: &mut SimDevice) -> u64 {
    d.dev()
        .store()
        .local_get("sync.collected_to")
        .ok()
        .flatten()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// a t1 (finding 6): one phone; its last bundle reaches the mailbox, the receipt is lost, a month idle. The
/// mailbox keeps that bundle's head: sent again, it gets the same number back, and nothing is missing.
#[test]
fn a1_a_lone_phone_that_lost_its_receipt_has_no_gap() {
    let mut sim = Sim::new(1, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    for i in 0..3 {
        add_todo(sam, &format!("Before {i}"));
    }
    settle(&mut [sam]);
    sam.wire.lose_answers(&["/v1/send"]);
    hide_own_bundles(sam);
    let mine = add_todo(sam, "Sent, receipt lost");
    let _ = sam.dev().sync();
    sam.wire.set_offline(true);
    sam.wire.lose_answers(&[]);
    sam.wire.set_tamper(None);
    let path = sim.dir().join("receipt-lost.hfbackup");
    let (_, before) = sam.dev().write_backup_with_coverage(&path).unwrap();
    assert_eq!(before.unconfirmed, 1);
    assert!(!before.complete && before.refresh);
    assert!(sam.dev().backup_wanted().unwrap());
    sim.advance(31 * DAY_MS);
    sim.queue.prune();
    sam.wire.set_offline(false);
    for _ in 0..3 {
        let _ = sam.dev().sync();
    }
    sim.advance(2 * DAY_MS);
    let _ = sam.dev().sync();
    assert_eq!(
        sam.dev().copy_state().unwrap(),
        CopyState::Filled,
        "nothing is missing: all that was dropped was its own"
    );
    assert_eq!(title(sam, &mine).as_deref(), Some("Sent, receipt lost"));
    let replacement = sim.dir().join("acknowledged.hfbackup");
    let (_, after) = sam.dev().write_backup_with_coverage(&replacement).unwrap();
    assert_eq!(after.unconfirmed, 0);
    assert!(after.complete && !after.refresh);
    assert!(!sam.dev().backup_wanted().unwrap());
    assert!(sam.dev().store().unsent().unwrap().is_empty());
}

/// a t2 (finding 1): Jo's removal of Sam's phone doesn't get through; Kim sets a new code meanwhile (sealed to every
/// adult, Sam's phone included); Jo tries again. The removal carries its own new code: Sam's phone can't get back.
#[test]
fn a2_an_interrupted_removal_then_another_code_never_lets_the_removed_phone_back() {
    let mut sim = Sim::new(2, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("kim", true)]);
    let [sam, jo, kim] = &mut d[..] else {
        unreachable!()
    };
    let h = household(sam);
    let s = sam.dev().device_id().unwrap();
    jo.wire.block(&["/v1/remove"]);
    assert!(jo.dev().remove_device(s, Some(jo_p())).is_err());
    jo.wire.block(&[]);
    let kims = kim.dev().set_recovery().unwrap().to_string();
    kim.dev().recovery_shown().unwrap();
    let _ = sam.dev().sync();
    let _ = jo.dev().sync();
    jo.dev().remove_device(s, Some(jo_p())).unwrap();
    settle(&mut [jo, kim]);
    let jos = jo.dev().recovery_words().unwrap().unwrap().to_string();
    assert_ne!(jos, kims, "the removal carried a new code");
    assert_eq!(
        kim.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(jos.as_str()),
        "sealed to the adults that remain"
    );
    let after = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add(
            "todo",
            [("title", t("After Sam's phone was removed"))],
        )],
    )
    .ids[0]
        .clone();
    settle(&mut [jo, kim]);
    let _ = sam.dev().sync();
    sam.dev().forget_household(false).unwrap();
    let r = sam
        .dev()
        .recover_with_kept_key(ADDRESS, h, "the thief", Person::Nobody, true);
    for _ in 0..3 {
        let _ = sam.dev().sync();
        let _ = jo.dev().sync();
    }
    assert!(r.is_err() || !matches!(sam.status(), Status::Member { .. }));
    assert!(
        title(sam, &after).is_none(),
        "a removed adult's device read what was made after its removal"
    );
}

/// Finding 1, the other way: the removed phone sets a code itself between Jo's two tries.
#[test]
fn a2b_the_removed_phone_setting_a_code_between_two_tries_gets_nothing() {
    let mut sim = Sim::new(21, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let h = household(sam);
    let s = sam.dev().device_id().unwrap();
    jo.wire.block(&["/v1/remove"]);
    assert!(jo.dev().remove_device(s, Some(jo_p())).is_err());
    jo.wire.block(&[]);
    let sams = sam.dev().set_recovery().unwrap().to_string();
    sam.dev().recovery_shown().unwrap();
    let _ = jo.dev().sync();
    jo.dev().remove_device(s, Some(jo_p())).unwrap();
    settle(&mut [jo]);
    assert_ne!(
        jo.dev().recovery_words().unwrap().unwrap().to_string(),
        sams
    );
    let after = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("After"))])],
    )
    .ids[0]
        .clone();
    settle(&mut [jo]);
    let _ = sam.dev().sync();
    sam.dev().forget_household(false).unwrap();
    let r = sam
        .dev()
        .recover(ADDRESS, &sams, "the thief", Person::Nobody);
    let r2 = sam
        .dev()
        .recover_with_kept_key(ADDRESS, h, "the thief", Person::Nobody, true);
    for _ in 0..3 {
        let _ = sam.dev().sync();
        let _ = jo.dev().sync();
    }
    assert!(r.is_err() || r2.is_err() || !matches!(sam.status(), Status::Member { .. }));
    assert!(title(sam, &after).is_none());
}

/// b t3 (finding 3): Sam away 40 days; Jo's phone adds on day 1 and day 21, then is lost. Day 1 is past the limit.
/// Once Sam carries on past the gap, day 21's entry (which it holds) is shown.
#[test]
fn b3_entries_after_a_gap_that_can_never_fill_are_shown() {
    let mut sim = Sim::new(3, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    sam.wire.set_offline(true);
    let early = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo, day 1"))])],
    )
    .ids[0]
        .clone();
    settle(&mut [jo]);
    sim.advance(20 * DAY_MS);
    let late = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo, day 21"))])],
    )
    .ids[0]
        .clone();
    settle(&mut [jo]);
    sim.advance(15 * DAY_MS);
    sim.queue.prune();
    sam.wire.set_offline(false);
    let _ = sam.dev().sync().unwrap();
    sim.advance(DAY_MS + 60_000);
    let _ = sam.dev().sync().unwrap();
    assert!(matches!(
        sam.dev().copy_state().unwrap(),
        CopyState::Gap { .. }
    ));
    assert!(
        title(sam, &early).is_none(),
        "day 1 is gone with Jo's phone"
    );
    assert_eq!(
        title(sam, &late).as_deref(),
        Some("Jo, day 21"),
        "held, so shown"
    );
    // And still after removing Jo's lost phone.
    let j = jo.dev().device_id().unwrap();
    sam.dev().remove_device(j, Some(sam_p())).unwrap();
    for _ in 0..3 {
        sam.dev().sync().unwrap();
    }
    assert_eq!(title(sam, &late).as_deref(), Some("Jo, day 21"));
}

/// b t5 (finding 9): joining by a link whose copy can't be fetched at that moment, in a pruned household: the copy
/// is fetched again while it sits at the mailbox.
#[test]
fn b5_an_invites_copy_cut_off_is_fetched_again() {
    let mut sim = Sim::new(5, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let first = add_todo(sam, "Old");
    settle(&mut [sam]);
    sim.advance(10 * DAY_MS);
    sim.queue.prune();
    add_todo(sam, "Newer");
    settle(&mut [sam]);
    let text = sam.dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    jo.wire.block(&["/v1/copy/invite/get"]);
    let _ = jo.dev().join(&text, "jo", None.into());
    jo.wire.block(&[]);
    for _ in 0..3 {
        let _ = jo.dev().sync();
    }
    assert_eq!(title(&mut jo, &first).as_deref(), Some("Old"));
    assert_eq!(jo.dev().copy_state().unwrap(), CopyState::Filled);
    settle(&mut [sam, &mut jo]);
    agree(&mut [sam, &mut jo]);
}

/// c t6 (finding 7): an answer cut off part way is tried again.
#[test]
fn c6_an_answer_cut_off_part_way_is_tried_again() {
    let mut sim = Sim::new(6, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    jo.wire.set_offline(true);
    let mut last = None;
    for i in 0..30 {
        last = Some(add_todo(sam, &format!("While Jo was away {i}")));
    }
    settle(&mut [sam]);
    sim.advance(31 * DAY_MS);
    add_todo(sam, "A month on");
    settle(&mut [sam]);
    sim.queue.prune();
    jo.wire.set_offline(false);
    let _ = jo.dev().sync().unwrap();
    sam.dev().set_copy_part_bytes(512);
    sam.wire.set_budget(Some(6));
    let _ = sam.dev().sync();
    sam.wire.set_budget(None);
    for _ in 0..4 {
        sam.dev().sync().unwrap();
        jo.dev().sync().unwrap();
    }
    assert!(
        title(jo, last.as_ref().unwrap()).is_some(),
        "Sam is right there and answers the request again"
    );
    assert_eq!(jo.dev().copy_state().unwrap(), CopyState::Filled);
}

/// d t4 (finding 5): what an app built from main makes of a recovery change from this build. Main's build has no
/// `words_for`: it reads the change without it, and the change still checks out, since the words travel beside
/// what's signed.
#[test]
fn d4_an_earlier_build_checks_a_change_of_recovery_key() {
    let mut sim = Sim::new(4, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let seen: std::sync::Arc<std::sync::Mutex<Vec<Delivery>>> = Default::default();
    let s2 = seen.clone();
    jo.wire.set_tamper(Some(Box::new(move |c: &mut Collected| {
        s2.lock().unwrap().extend(c.items.iter().cloned())
    })));
    let before = jo.dev().members().unwrap().unwrap();
    sam.dev().set_recovery().unwrap();
    sam.dev().recovery_shown().unwrap();
    jo.dev().sync().unwrap();
    let got = seen.lock().unwrap().clone();
    let d = got
        .iter()
        .find(|d| matches!(d.item, DeliveryItem::RecoverySet { .. }))
        .expect("jo collected the change");
    let DeliveryItem::RecoverySet { set, words_for } = &d.item else {
        unreachable!()
    };
    assert_eq!(words_for.len(), 1, "Jo's box, beside the change");
    // The signed change holds nothing an earlier build doesn't know.
    let body = serde_json::to_value(set).unwrap();
    assert!(body["body"].get("words_for").is_none());
    // As an earlier build reads it: the field beside it dropped.
    let mut old = serde_json::to_value(d).unwrap();
    old["item"].as_object_mut().unwrap().remove("words_for");
    let old: Delivery = serde_json::from_value(old).unwrap();
    assert!(
        before.apply(&old).is_ok(),
        "an earlier build accepts the change, and every change after it"
    );
}

/// e t7 (finding 4): the way to move to a new phone (side by side, then remove the old one) changes the recovery
/// key, and nobody is left unaware: the new phone writes a new backup, says the written words changed, and an old
/// backup is refused by name.
#[test]
fn e7_a_new_phone_then_removing_the_old_one_is_never_silent() {
    let mut sim = Sim::new(7, 4);
    let (mut d, _) = family(&mut sim, &[]);
    let old = &mut d[0];
    add_todo(old, "Something");
    settle(&mut [old]);
    let paper = old.dev().recovery_words().unwrap().unwrap().to_string();
    let backup = sim.dir().join("icloud.backup");
    old.dev().write_backup(&backup).unwrap();
    let mut new = sim.device("new");
    let hello = new.dev().near_hello("New iPhone", b"qr").unwrap();
    let file = sim.dir().join("near.copy");
    let a = old.dev().admit_near(&hello, b"qr", true, &file).unwrap();
    new.dev()
        .join_near(
            &a.invite_sealed.unwrap(),
            &file,
            "New iPhone",
            Person::Existing(sam_p()),
        )
        .unwrap();
    settle(&mut [old, &mut new]);
    let o = old.dev().device_id().unwrap();
    let r = new.dev().remove_device(o, Some(sam_p())).unwrap();
    let mut events = r.events;
    for r in settle(&mut [&mut new]) {
        events.extend(r.events);
    }
    let now = new.dev().recovery_words().unwrap().unwrap().to_string();
    assert_ne!(now, paper, "removing an adult's phone changes the key");
    assert!(
        new.dev().backup_wanted().unwrap(),
        "the phone that changed it writes a new backup"
    );
    assert!(
        new.dev().recovery_words_changed().unwrap(),
        "and says the written words have changed"
    );
    let _ = events;
    assert!(!new.dev().backup_info(&backup).unwrap().current_key);
    assert!(matches!(
        new.dev().load_backup(&backup, None),
        Err(SyncError::BackupFromEarlierKey)
    ));
    let fresh = sim.dir().join("new.backup");
    new.dev().write_backup(&fresh).unwrap();
    assert!(!new.dev().backup_wanted().unwrap());
    new.dev().recovery_change_seen().unwrap();
    assert!(!new.dev().recovery_words_changed().unwrap());
    // The new phone is lost too: the old words open nothing; the new ones and the new backup do.
    let mut third = sim.device("third");
    assert!(third
        .dev()
        .recover(ADDRESS, &paper, "Third", Person::Existing(sam_p()))
        .is_err());
    let mut fourth = sim.device("fourth");
    fourth
        .dev()
        .recover(ADDRESS, &now, "Fourth", Person::Existing(sam_p()))
        .unwrap();
    assert!(fourth.dev().load_backup(&fresh, Some(&now)).is_ok());
}

/// f t8 (finding 2): one false "too far behind", within its bound: it doesn't stick.
#[test]
fn f8_one_false_too_far_behind_never_sticks() {
    let mut sim = Sim::new(8, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let a = add_todo(sam, "One");
    let b = add_todo(sam, "Two");
    settle(&mut [sam]);
    let p = pos(jo);
    jo.wire.refuse_once(
        "/v1/collect",
        MailboxError::TooFarBehind {
            held_after: p + 1,
            last: p + 2,
        },
    );
    let _ = jo.dev().sync().unwrap();
    for _ in 0..3 {
        jo.dev().sync().unwrap();
        sam.dev().sync().unwrap();
    }
    assert!(
        !jo.dev().waiting_for_copy().unwrap(),
        "it holds everything and isn't waiting"
    );
    assert!(title(jo, &a).is_some() && title(jo, &b).is_some());
}

/// g t9 (finding 2): three false claims, each within its bound, then honest: Sam gets Jo's changes.
#[test]
fn g9_a_forged_gap_heals_once_the_mailbox_is_honest() {
    let mut sim = Sim::new(9, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let j1 = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo 1"))])],
    )
    .ids[0]
        .clone();
    jo.dev().sync().unwrap();
    let n = pos(sam) + 1;
    let lie = |n: u64| MailboxError::TooFarBehind {
        held_after: n,
        last: n,
    };
    sam.wire.refuse_once("/v1/collect", lie(n));
    let _ = sam.dev().sync().unwrap();
    sim.advance(DAY_MS + 60_000);
    sam.wire.refuse_once("/v1/collect", lie(n));
    let _ = sam.dev().sync().unwrap();
    let j2 = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Jo 2"))])],
    )
    .ids[0]
        .clone();
    jo.dev().sync().unwrap();
    sam.wire.refuse_once("/v1/collect", lie(n + 1));
    let _ = sam.dev().sync().unwrap();
    for round in 0..6 {
        if round == 3 {
            sim.advance(2 * DAY_MS);
        }
        sam.dev().sync().unwrap();
        jo.dev().sync().unwrap();
    }
    assert!(
        title(sam, &j1).is_some() && title(sam, &j2).is_some(),
        "Sam gets Jo's changes"
    );
    assert!(!sam.dev().waiting_for_copy().unwrap());
    assert_eq!(sam.dev().copy_state().unwrap(), CopyState::Filled);
}

/// Finding 10, as committed then revealed: the digits come from the hello, the secret and the nonce the member
/// device sends after it has the hello; both screens show the same ones.
#[test]
fn the_confirmation_code_both_screens_show() {
    let mut sim = Sim::new(10, 4);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", b"the secret").unwrap();
    let check = sam.dev().near_check(&hello, b"the secret").unwrap();
    let shown = homefellow_core::Device::near_confirmation(&hello, b"the secret", &check.nonce);
    assert_eq!(check.confirmation, shown);
    assert_eq!(shown.len(), 7);
    // Each check sends a fresh nonce.
    assert_ne!(
        sam.dev().near_check(&hello, b"the secret").unwrap().nonce,
        check.nonce
    );
}

/// Finding 8: an adult's invite carries no words; the new adult's device gets them from another adult's device once
/// its join is collected, and says so until then.
#[test]
fn a_new_adults_device_gets_the_words_after_its_join() {
    let mut sim = Sim::new(11, 4);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let words = sam.dev().recovery_words().unwrap().unwrap().to_string();
    let text = sam.dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    jo.dev().join(&text, "jo", None.into()).unwrap();
    assert!(
        jo.dev().recovery_key_pending().unwrap(),
        "The recovery key will arrive from another phone"
    );
    assert!(jo.dev().recovery_words().unwrap().is_none());
    settle(&mut [sam, &mut jo]);
    assert!(!jo.dev().recovery_key_pending().unwrap());
    assert_eq!(
        jo.dev()
            .recovery_words()
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some(words.as_str())
    );
    assert!(
        !jo.dev().recovery_words_changed().unwrap(),
        "sharing the same key is no change"
    );
    // A change of key: Jo is told, until seen; Sam, who made it, writes a new backup.
    sam.dev().set_recovery().unwrap();
    sam.dev().recovery_shown().unwrap();
    assert!(sam.dev().backup_wanted().unwrap());
    let r = jo.dev().sync().unwrap();
    assert!(r.events.contains(&Event::RecoveryWordsChanged), "{r:?}");
    assert!(jo.dev().recovery_words_changed().unwrap());
    jo.dev().recovery_change_seen().unwrap();
    assert!(!jo.dev().recovery_words_changed().unwrap());
}

/// The app's builder's B and C: joining side by side with neither a person nor a name asks "Which one are you?"
/// after; the kept key names its household, one per household.
#[test]
fn kept_keys_name_their_households_one_each() {
    let mut sim = Sim::new(12, 4);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    settle(&mut [sam]);
    let kept = sam.dev().kept_households().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].name.as_deref(), Some("The Riveras"));
    // A second household on the same phone's keychain (it followed the person): both are kept.
    let mut other = sim.device("other");
    let item = sam
        .keys
        .get(homefellow_core::KeyItem::RecoveryKey)
        .unwrap()
        .unwrap();
    other
        .keys
        .put(homefellow_core::KeyItem::RecoveryKey, &item)
        .unwrap();
    other
        .dev()
        .start_household(
            ADDRESS,
            "The Lakes",
            "Sam's other phone",
            Some(sam_p()).into(),
        )
        .unwrap();
    settle(&mut [&mut other]);
    let names: Vec<Option<String>> = other
        .dev()
        .kept_households()
        .unwrap()
        .into_iter()
        .map(|k| k.name)
        .collect();
    assert!(
        names.contains(&Some("The Riveras".into())) && names.contains(&Some("The Lakes".into())),
        "{names:?}"
    );
    // Side by side with no person or name: joined, and asked after.
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", b"s").unwrap();
    let file = sim.dir().join("n.copy");
    let a = sam.dev().admit_near(&hello, b"s", false, &file).unwrap();
    nora.dev()
        .join_near(
            &a.invite_sealed.unwrap(),
            &file,
            "Nora's iPad",
            Person::Later,
        )
        .unwrap();
    assert!(matches!(nora.status(), Status::Member { .. }));
}

// ----- the property harness (probe p) -----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Plain,
    Members,
    Lying,
}

fn member(d: &mut SimDevice) -> bool {
    matches!(d.status(), Status::Member { .. })
}

fn run(seed: u64, steps: usize, n: usize, mode: Mode) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::new(seed, 1 + rng.below(4));
    sim.queue.set_settings(Some(QueueSettings::default()));
    let all = [("jo", true), ("eli", false), ("kim", true), ("max", false)];
    let (mut d, _) = family(&mut sim, &all[..n - 1]);
    let mut backup: Option<std::path::PathBuf> = None;
    let mut made = 0usize;
    let mut lost_entries = false;
    for step in 0..steps {
        if d.is_empty() {
            break;
        }
        let i = rng.below(d.len());
        let todos: Vec<RowId> = d[i]
            .dev()
            .store()
            .rows("todo", false)
            .unwrap()
            .into_iter()
            .map(|r| RowId::parse(&r.id).unwrap())
            .collect();
        let who = homefellow_core::Who::person(sam_p());
        let op = rng.below(if mode == Mode::Plain { 12 } else { 18 });
        match op {
            0 | 1 => {
                let _ = d[i].dev().store_mut().save(
                    who,
                    Kind::Add,
                    vec![Write::add("todo", [("title", t(&format!("New {step}")))])],
                );
            }
            2 | 3 if !todos.is_empty() => {
                let todo = todos[rng.below(todos.len())].clone();
                let _ = d[i].dev().store_mut().save(
                    who,
                    Kind::Edit,
                    vec![Write::set(
                        "todo",
                        todo,
                        [("title", t(&format!("Renamed {step}")))],
                    )],
                );
            }
            4 => {
                let off = rng.chance(60);
                d[i].wire.set_offline(off)
            }
            5 => d[i].restart(),
            6 => sim.advance(rng.below(3_600_000) as i64),
            7 if rng.chance(25) => {
                sim.advance(((4 + rng.below(30)) as i64) * DAY_MS);
                sim.queue.prune();
            }
            8 if rng.chance(30) => {
                let j = rng.below(d.len());
                if j != i {
                    let secret = format!("code {seed} {step}");
                    if let Ok(hello) = d[i].dev().near_hello("x", secret.as_bytes()) {
                        let file = sim.dir().join(format!("refill-{step}.copy"));
                        if d[j]
                            .dev()
                            .admit_near(&hello, secret.as_bytes(), false, &file)
                            .is_ok()
                        {
                            let _ = d[i].dev().load_near(&file);
                        }
                        let _ = std::fs::remove_file(&file);
                    }
                }
            }
            12 if mode == Mode::Members && d.len() > 2 && rng.chance(40) => {
                let j = rng.below(d.len());
                if j != i {
                    let id = d[j].dev().device_id().unwrap();
                    if d[i].dev().remove_device(id, Some(sam_p())).is_ok() {
                        lost_entries = true;
                        d.remove(j);
                    }
                }
            }
            13 if mode == Mode::Members && d.len() < 6 && rng.chance(50) => {
                let adult = rng.chance(50);
                if let Ok(inv) = d[i].dev().invite(adult) {
                    made += 1;
                    let name = format!("new{made}");
                    let mut nd = sim.device(&name);
                    let _ = nd
                        .dev()
                        .join(&inv.to_text(), &name, Person::Existing(sam_p()));
                    if member(&mut nd) {
                        d.push(nd);
                    }
                }
            }
            14 if mode == Mode::Members && d.len() < 6 && rng.chance(50) => {
                made += 1;
                let name = format!("near{made}");
                let mut nd = sim.device(&name);
                let secret = format!("near {seed} {step}");
                if let Ok(hello) = nd.dev().near_hello(&name, secret.as_bytes()) {
                    let file = sim.dir().join(format!("near-{step}.copy"));
                    if let Ok(a) =
                        d[i].dev()
                            .admit_near(&hello, secret.as_bytes(), rng.chance(50), &file)
                    {
                        if let Some(inv) = a.invite_sealed {
                            let _ =
                                nd.dev()
                                    .join_near(&inv, &file, &name, Person::Existing(sam_p()));
                            if member(&mut nd) {
                                d.push(nd);
                            }
                        }
                    }
                    let _ = std::fs::remove_file(&file);
                }
            }
            15 if mode == Mode::Members && rng.chance(50) => {
                let file = sim.dir().join(format!("b-{step}.backup"));
                if d[i].dev().write_backup(&file).is_ok() {
                    backup = Some(file);
                }
            }
            16 if mode == Mode::Members && d.len() < 6 && rng.chance(40) => {
                let words = d.iter_mut().find_map(|x| {
                    x.dev()
                        .recovery_words()
                        .ok()
                        .flatten()
                        .map(|w| w.to_string())
                });
                if let Some(words) = words {
                    made += 1;
                    let name = format!("rec{made}");
                    let mut nd = sim.device(&name);
                    let _ = nd
                        .dev()
                        .recover(ADDRESS, &words, &name, Person::Existing(sam_p()));
                    if member(&mut nd) {
                        if let Some(b) = &backup {
                            let _ = nd.dev().load_backup(b, Some(&words));
                        }
                        d.push(nd);
                    }
                }
            }
            12 | 13 if mode == Mode::Lying => {
                // The mailbox says "too far behind" up to a number some device really has reached.
                let top = d.iter_mut().map(pos).max().unwrap_or(0);
                let p = pos(&mut d[i]);
                if top > p {
                    let held = p + 1 + rng.below((top - p) as usize) as u64;
                    d[i].wire.refuse_once(
                        "/v1/collect",
                        MailboxError::TooFarBehind {
                            held_after: held,
                            last: top,
                        },
                    );
                }
            }
            14 | 15 if mode == Mode::Lying => {
                // The mailbox withholds the tail of what it hands this device, for a while.
                if rng.chance(50) {
                    let keep = rng.below(3);
                    d[i].wire
                        .set_tamper(Some(Box::new(move |c: &mut Collected| {
                            if c.items.len() > keep {
                                c.items.truncate(keep);
                                c.more = false;
                            }
                        })));
                } else {
                    d[i].wire.set_tamper(None);
                }
            }
            _ => {
                let _ = d[i].dev().sync();
            }
        }
    }
    // Honest from here on.
    for dev in d.iter_mut() {
        dev.wire.set_offline(false);
        dev.wire.set_tamper(None);
    }
    for dev in d.iter_mut() {
        let _ = dev.dev().sync();
    }
    let mut k = 0;
    while k < d.len() {
        if member(&mut d[k]) {
            k += 1
        } else {
            d.remove(k);
        }
    }
    let mut stopped = Vec::new();
    for spell in 0..5 {
        if spell > 0 {
            sim.advance(DAY_MS + 60_000);
        }
        for _round in 0..8 {
            stopped.clear();
            for dev in d.iter_mut() {
                for _ in 0..3 {
                    match dev.dev().sync() {
                        Ok(r) => {
                            if let Some(s) = r.stopped {
                                stopped.push(format!("{} {:?}", dev.name, s));
                            }
                        }
                        Err(e) => stopped.push(format!("{} ERR {e}", dev.name)),
                    }
                }
            }
        }
        if stopped.is_empty() {
            break;
        }
    }
    if !stopped.is_empty() {
        return Err(format!("still stopped: {stopped:?}"));
    }
    for dev in d.iter_mut() {
        if dev.dev().waiting_for_copy().unwrap() {
            return Err(format!("{} still waiting for a copy", dev.name));
        }
        if !dev.dev().store().unsent().unwrap().is_empty() {
            return Err(format!("{} has unsent", dev.name));
        }
    }
    if d.is_empty() {
        return Ok(());
    }
    let a = d[0].snapshot();
    let an = d[0].name.clone();
    for dev in d.iter_mut().skip(1) {
        let b = dev.snapshot();
        if a != b {
            return Err(format!(
                "{} differs from {an} in {:?}",
                dev.name,
                a.differences(&b)
            ));
        }
    }
    for dev in d.iter_mut() {
        if let CopyState::Gap { gaps, .. } = dev.dev().copy_state().unwrap() {
            if !lost_entries {
                return Err(format!("{} is left with a gap {gaps:?} though every device that made anything is still here", dev.name));
            }
        }
    }
    Ok(())
}

#[test]
fn p_plain_any_interleaving_ends_equal() {
    crate::histories::check(
        "review_q2::p_plain_",
        70_000..70_060,
        1..=5,
        |seed, steps, devices| run(seed, steps, devices, Mode::Plain),
    );
}

#[test]
fn p_members_with_removals_joins_side_by_side_and_recoveries() {
    crate::histories::check(
        "review_q2::p_members_",
        80_000..80_060,
        1..=5,
        |seed, steps, devices| run(seed, steps, devices, Mode::Members),
    );
}

/// The mailbox lies within its bound and withholds; once honest, devices end with equal records, and none is
/// left waiting.
#[test]
fn p_a_misbehaving_mailbox_ends_equal_and_nobody_waits() {
    crate::histories::check(
        "review_q2::p_a_misbehaving_",
        90_000..90_300,
        1..=5,
        |seed, steps, devices| run(seed, steps, devices, Mode::Lying),
    );
}

/// The app's builder's A: the wake address is kept, sent, held, and sent again for a new household.
#[test]
fn the_wake_address_is_kept_and_sent_again() {
    let config = homefellow_mailbox::Config {
        collect_max_items: 4,
        wake_relays: vec!["https://wake.example".into()],
        ..Default::default()
    };
    let mut sim = Sim::with_config(13, config);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let address = "https://wake.example/w/2f9c0a1b";
    sam.dev().set_wake(address).unwrap();
    assert_eq!(sam.dev().wake_address().unwrap().as_deref(), Some(address));
    assert_eq!(sam.dev().wake_held().unwrap().as_deref(), Some(address));
    // Not a relay this mailbox rings: refused once, and not sent again until it changes.
    let r = sam.dev().set_wake("https://elsewhere.example/w/1").unwrap();
    assert!(r.events.contains(&Event::WakeRefused));
    assert!(sam.dev().wake_held().unwrap().is_none());
    assert!(!sam
        .dev()
        .sync()
        .unwrap()
        .events
        .contains(&Event::WakeRefused));
    sam.dev().set_wake(address).unwrap();
    // A new household on the same phone: kept, and sent there too.
    sam.dev().forget_household(true).unwrap();
    assert_eq!(sam.dev().wake_address().unwrap().as_deref(), Some(address));
    assert!(sam.dev().wake_held().unwrap().is_none());
    sam.dev()
        .start_household(ADDRESS, "The Lakes", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    sam.dev().sync().unwrap();
    assert_eq!(sam.dev().wake_held().unwrap().as_deref(), Some(address));
    // Cleared.
    sam.dev().set_wake("").unwrap();
    assert!(sam.dev().wake_held().unwrap().is_none());
}
