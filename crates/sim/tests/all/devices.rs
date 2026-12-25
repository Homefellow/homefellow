//! A phone restored from a backup, a phone that lost its newest saves, collecting cut off and taken again,
//! and secrets that must never reach a file or a log.

use homefellow_core::{keys::KeyItem, Event, KeyStore, Status, SyncError};
use homefellow_sim::Sim;

use crate::common::*;

#[test]
fn a_phone_restored_from_a_backup_must_be_invited_again_and_joins_as_a_new_device() {
    let mut sim = Sim::new(31, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let todo = add_todo(&mut d[0], "Schedule the furnace service");
    {
        let mut all: Vec<&mut _> = d.iter_mut().collect();
        settle(&mut all);
    }
    let jo_old = d[1].dev().device_id().unwrap();
    // Jo has a change that never got out when the backup was taken.
    d[1].wire.set_offline(true);
    let unsent = rename(
        &mut d[1],
        jo_p(),
        &todo,
        "Schedule the furnace service (old phone)",
    );
    let mut restored = d[1].restored_copy(&mut sim, "jo-restored");
    assert_eq!(restored.status(), Status::NeedsInvite);
    assert!(matches!(restored.dev().sync(), Err(SyncError::NeedsInvite)));
    // Its data can still be read while it waits.
    assert_eq!(
        title(&mut restored, &todo).as_deref(),
        Some("Schedule the furnace service (old phone)")
    );
    let text = d[0].dev().invite(true).unwrap().to_text();
    restored
        .dev()
        .join(&text, "Jo's iPhone (restored)", Some(jo_p()).into())
        .unwrap();
    let new_id = restored.dev().device_id().unwrap();
    assert_ne!(new_id, jo_old);
    assert!(
        restored.dev().store().entry(&unsent).unwrap().is_none(),
        "nothing unsent from the old identity is kept"
    );
    let (sam, _) = d.split_first_mut().unwrap();
    settle(&mut [sam, &mut restored]);
    agree(&mut [sam, &mut restored]);
    assert_eq!(
        title(sam, &todo).as_deref(),
        Some("Schedule the furnace service")
    );
    assert!(matches!(
        restored.status(),
        Status::Member {
            adult: Some(true),
            ..
        }
    ));
}

#[test]
fn a_phone_that_lost_its_newest_save_after_sending_it_takes_it_back_and_says_what_was_displaced() {
    let mut sim = Sim::new(32, 3);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let todo = add_todo(sam, "Order a birthday cake for Nora");
    settle(&mut [sam, jo]);
    let backup = jo.backup();
    let sent = rename(jo, jo_p(), &todo, "Order a chocolate cake for Nora");
    settle(&mut [jo, sam]);
    // The phone loses that save; its keys are still there. It makes another change under the same number.
    jo.restore_file(&backup);
    let lost = rename(jo, jo_p(), &todo, "Order a lemon cake for Nora");
    let r = jo.settle(20).unwrap();
    assert!(
        r.events.contains(&Event::OwnEntryDisplaced { entry: lost }),
        "{r:?}"
    );
    assert!(
        jo.dev().store().entry(&sent).unwrap().is_some(),
        "it took back what it had sent"
    );
    settle(&mut [sam, jo]);
    // Every table agrees; Jo's record also keeps the entry it lost, marked displaced, which counts nowhere.
    let (a, b) = (sam.snapshot(), jo.snapshot());
    let differ: Vec<String> = a.differences(&b);
    assert!(
        differ
            .iter()
            .all(|t| ["log", "change", "entry_state"].contains(&t.as_str())),
        "{differ:?}"
    );
    assert_eq!(
        title(sam, &todo).as_deref(),
        Some("Order a chocolate cake for Nora")
    );
    assert_eq!(
        title(jo, &todo).as_deref(),
        Some("Order a chocolate cake for Nora")
    );
    // Told once.
    assert!(!jo
        .dev()
        .sync()
        .unwrap()
        .events
        .iter()
        .any(|e| matches!(e, Event::OwnEntryDisplaced { .. })));
}

#[test]
fn collecting_cut_off_after_any_item_and_taken_again_changes_nothing() {
    let mut sim = Sim::new(33, 1);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    d[1].wire.set_offline(true);
    let todo = add_todo(&mut d[0], "Paint the fence");
    for i in 0..4 {
        rename(
            &mut d[0],
            sam_p(),
            &todo,
            &format!("Paint the fence, coat {i}"),
        );
        d[0].settle(5).unwrap();
    }
    let eli_id = d[2].dev().device_id().unwrap();
    d[0].dev().remove_device(eli_id, Some(sam_p())).unwrap();
    rename(&mut d[0], sam_p(), &todo, "Paint the fence white");
    d[0].settle(5).unwrap();
    // Jo collects one item at a time and the line drops after each. Each time, the app is killed and, on
    // opening, takes the last item again, as after a crash just before its place was kept.
    let jo = &mut d[1];
    jo.wire.set_offline(false);
    let collected = |jo: &mut homefellow_sim::SimDevice| -> u64 {
        jo.dev()
            .store()
            .local_get("sync.collected_to")
            .unwrap()
            .unwrap()
            .parse()
            .unwrap()
    };
    let mut cuts = 0;
    loop {
        let before = collected(jo);
        jo.wire.set_budget(Some(1));
        let _ = jo.dev().catch_up().unwrap();
        let after = collected(jo);
        if after == before {
            break;
        }
        let snap = jo.snapshot();
        jo.restart();
        jo.dev()
            .store_mut()
            .local_set("sync.collected_to", &(after - 1).to_string())
            .unwrap();
        jo.wire.set_budget(Some(1));
        let again = jo.dev().catch_up().unwrap();
        assert!(
            !again.events.iter().any(|e| matches!(
                e,
                Event::BundleRejected { .. } | Event::MembershipRejected { .. }
            )),
            "{again:?}"
        );
        assert_eq!(collected(jo), after);
        assert!(
            jo.snapshot() == snap,
            "taking item {after} again changed something"
        );
        cuts += 1;
    }
    jo.wire.set_budget(None);
    assert!(cuts >= 6, "{cuts}");
    assert_eq!(jo.dev().key_numbers().unwrap(), vec![1, 2]);
    let (sam, rest) = d.split_first_mut().unwrap();
    settle(&mut [sam, &mut rest[0]]);
    agree(&mut [sam, &mut rest[0]]);
}

#[test]
fn no_key_or_recovery_word_reaches_a_database_file_or_a_log() {
    let mut sim = Sim::new(34, 3);
    let (mut d, words) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let mut log = String::new();
    let todo = add_todo(&mut d[0], "Renew passports");
    {
        let mut all: Vec<&mut _> = d.iter_mut().collect();
        settle(&mut all);
    }
    let eli_id = d[2].dev().device_id().unwrap();
    log += &format!(
        "{:?}",
        d[0].dev().remove_device(eli_id, Some(sam_p())).unwrap()
    );
    rename(&mut d[1], jo_p(), &todo, "Renew passports before the trip");
    {
        let mut all: Vec<&mut _> = d.iter_mut().take(2).collect();
        for r in settle(&mut all) {
            log += &format!("{r:?}");
        }
    }
    let words2 = d[0].dev().set_recovery().unwrap();
    log += &format!("{:?}", d[0].dev().invite(true).unwrap());
    let mut found = sim.device("found");
    log += &format!(
        "{:?}",
        found
            .dev()
            .recover(ADDRESS, &words2, "Found phone", None.into())
            .unwrap()
    );
    log += &format!("{:?}", found.dev());
    log += &format!("{:?}", found.keys);
    // Every secret any device holds: signing and sealing keys, household keys, recovery words.
    let mut secrets: Vec<Vec<u8>> = vec![words.as_bytes().to_vec(), words2.as_bytes().to_vec()];
    for dev in d.iter().chain(std::iter::once(&found)) {
        for item in dev.keys.all_secret_bytes() {
            // The kept recovery key is JSON (its household, its number and its words): the words are the secret;
            // the household's id is no secret, and is in every database. Parse rather than checking `first() == b'{'`
            // because a random binary key starts with 0x7b 1 in 256 times.
            if let Ok(kept) = serde_json::from_slice::<serde_json::Value>(&item) {
                if let Some(keys) = kept.get("keys").and_then(|v| v.as_array()) {
                    // One key per household (formats section 9).
                    for k in keys {
                        secrets.push(k["words"].as_str().unwrap().as_bytes().to_vec());
                    }
                    continue;
                }
            }
            match item.len() {
                80 => {
                    secrets.push(item[16..48].to_vec());
                    secrets.push(item[48..80].to_vec());
                }
                n if n % 36 == 0 => secrets.extend(item.chunks(36).map(|c| c[4..].to_vec())),
                _ => secrets.push(item.to_vec()),
            }
        }
    }
    assert!(secrets.len() > 10);
    let mut files = Vec::new();
    for entry in std::fs::read_dir(sim.dir()).unwrap() {
        let path = entry.unwrap().path();
        files.push((path.display().to_string(), std::fs::read(&path).unwrap()));
    }
    assert!(files.iter().any(|(p, _)| p.ends_with(".sqlite")));
    // Each secret raw, and written as hex or base64; every file and the log searched once for all of them.
    let needles: Vec<Vec<u8>> = secrets
        .iter()
        .flat_map(|s| [s.clone(), hex(s).into_bytes(), base64(s).into_bytes()])
        .collect();
    assert!(
        contains_any(
            &[b"planted:".to_vec(), secrets[3].clone()].concat(),
            &needles
        ),
        "the search finds a planted secret"
    );
    for (path, bytes) in files
        .iter()
        .chain(std::iter::once(&("the log".to_string(), log.into_bytes())))
    {
        assert!(!contains_any(bytes, &needles), "a secret is in {path}");
    }
}

/// Whether any needle (each at least 8 bytes) occurs in `hay`, in one pass over it.
fn contains_any(hay: &[u8], needles: &[Vec<u8>]) -> bool {
    let mut by_prefix: std::collections::HashMap<[u8; 8], Vec<&[u8]>> =
        std::collections::HashMap::new();
    for n in needles {
        assert!(n.len() >= 8);
        by_prefix
            .entry(n[..8].try_into().unwrap())
            .or_default()
            .push(n);
    }
    hay.windows(8).enumerate().any(|(i, w)| {
        by_prefix
            .get(w)
            .is_some_and(|ns| ns.iter().any(|n| hay[i..].starts_with(n)))
    })
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..(c.len() + 1) {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn a_conflicting_invite_is_not_success_even_after_a_lost_answer() {
    use homefellow_protocol::mailbox::{LeaveInvite, MailboxError, Request};
    let mut sim = Sim::new(36, 3);
    let (mut devices, _) = family(&mut sim, &[]);
    let sam = &mut devices[0];
    sam.wire.refuse_once(
        LeaveInvite::PATH,
        MailboxError::Transport {
            message: "offline".into(),
        },
    );
    sam.wire
        .refuse_once(LeaveInvite::PATH, MailboxError::AlreadyExists);
    assert!(matches!(
        sam.dev().invite(false),
        Err(SyncError::Mailbox(MailboxError::AlreadyExists))
    ));
}

#[test]
fn lost_answers_to_starting_inviting_and_joining_are_asked_again_with_the_same_keys() {
    use homefellow_protocol::mailbox::{JoinRequest, LeaveInvite, Request, StartRequest};
    let mut sim = Sim::new(35, 3);
    let mut sam = sim.device("sam");
    sam.wire.lose_answers(&[StartRequest::PATH]);
    assert!(homefellow_sim::is_offline(
        &sam.dev()
            .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
            .unwrap_err()
    ));
    sam.wire.lose_answers(&[]);
    let household = sam
        .dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    assert_eq!(sam.dev().household().unwrap(), Some(household));
    // An invite whose answers never come back is made again: the first one is left unused and expires.
    sam.wire.lose_answers(&[LeaveInvite::PATH]);
    assert!(homefellow_sim::is_offline(
        &sam.dev().invite(true).unwrap_err()
    ));
    sam.wire.lose_answers(&[]);
    let text = sam.dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    let id = jo.dev().device_id().unwrap();
    jo.wire.lose_answers(&[JoinRequest::PATH]);
    assert!(homefellow_sim::is_offline(
        &jo.dev()
            .join(&text, "Jo's iPhone", Some(jo_p()).into())
            .unwrap_err()
    ));
    jo.wire.lose_answers(&[]);
    jo.dev()
        .join(&text, "Jo's iPhone", Some(jo_p()).into())
        .unwrap();
    assert_eq!(jo.dev().device_id().unwrap(), id);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let list = sam.dev().members().unwrap().unwrap();
    assert_eq!(list.members.len(), 2);
    assert_eq!(list.household, household);
}

#[test]
fn changing_the_recovery_code_makes_new_words_and_never_brings_back_a_replaced_code() {
    let mut sim = Sim::new(36, 50);
    let mut sam = sim.device("sam");
    sam.dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    let w1 = sam.dev().set_recovery().unwrap().to_string();
    // Sam never taps "written down", and asks to change the code: new words.
    let w1b = sam.dev().set_recovery().unwrap().to_string();
    assert_ne!(w1b, w1);
    let text = sam.dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    jo.dev().join(&text, "Jo's iPhone", None.into()).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let w2 = jo.dev().set_recovery().unwrap().to_string();
    jo.dev().recovery_shown().unwrap();
    settle(&mut [&mut sam, &mut jo]);
    // Sam's earlier words were still on screen when Jo changed them.
    assert!(!sam.dev().recovery_waiting().unwrap());
    assert!(sam
        .dev()
        .recovery_words()
        .unwrap()
        .is_some_and(|w| *w == w2));
    let w3 = sam.dev().set_recovery().unwrap().to_string();
    assert!(w3 != w1 && w3 != w1b && w3 != w2);
    settle(&mut [&mut sam, &mut jo]);
    let code = homefellow_protocol::RecoveryCode::parse(&w3).unwrap();
    assert_eq!(
        jo.dev().members().unwrap().unwrap().recovery,
        Some(code.public())
    );
}

#[test]
fn an_unregistered_recovery_code_is_only_for_retry_even_after_restart() {
    use homefellow_protocol::mailbox::{Request, SetRecoveryRequest};
    let mut sim = Sim::new(371, 50);
    let mut sam = sim.device("sam");
    sam.wire.block(&[SetRecoveryRequest::PATH]);
    sam.dev()
        .start_household(ADDRESS, "The Riveras", "Sam's phone", Some(sam_p()).into())
        .unwrap();
    assert!(!sam.dev().has_recovery_code().unwrap());
    assert!(sam.dev().set_recovery().is_err());
    let pending = sam.keys.get(KeyItem::RecoveryWords).unwrap().unwrap();
    sam.restart();
    assert!(!sam.dev().recovery_waiting().unwrap());
    assert!(sam.dev().recovery_words().unwrap().is_none());
    // A late dismissal from an old sheet cannot discard the retry.
    sam.dev().recovery_shown().unwrap();
    sam.wire.block(&[]);
    let confirmed = sam.dev().set_recovery().unwrap();
    assert!(confirmed.as_bytes() == pending.as_slice());
    assert!(sam.dev().has_recovery_code().unwrap());
    assert!(sam.dev().recovery_waiting().unwrap());
    let words = sam.dev().recovery_words().unwrap().unwrap();
    assert!(*words == *confirmed);
    sam.dev().recovery_shown().unwrap();
    assert!(!sam.dev().recovery_waiting().unwrap());
    let mut replacement = sim.device("replacement");
    replacement
        .dev()
        .recover(ADDRESS, &words, "Replacement", Some(sam_p()).into())
        .unwrap();
    settle(&mut [&mut sam, &mut replacement]);
    assert!(matches!(
        replacement.status(),
        Status::Member {
            adult: Some(true),
            ..
        }
    ));
    assert!(sam.dev().household().unwrap() == replacement.dev().household().unwrap());
}

#[test]
fn a_restored_copy_without_device_identity_cannot_display_recovery_words() {
    let mut sim = Sim::new(373, 50);
    let (mut devices, words) = family(&mut sim, &[]);
    let mut restored = devices[0].restored_copy(&mut sim, "replacement");
    // A matching kept key may follow its owner before the replacement joins.
    let kept = devices[0].keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    restored.keys.put(KeyItem::RecoveryKey, &kept).unwrap();
    assert_eq!(restored.status(), Status::NeedsInvite);
    assert!(restored.dev().recovery_words().unwrap().is_none());
    restored
        .keys
        .put(KeyItem::RecoveryWords, words.as_bytes())
        .unwrap();
    assert!(!restored.dev().recovery_waiting().unwrap());
    assert!(restored.dev().recovery_words().unwrap().is_none());
}

#[test]
fn unreadable_display_words_do_not_hide_the_confirmed_household_key() {
    let mut sim = Sim::new(372, 50);
    let (mut devices, words) = family(&mut sim, &[]);
    let sam = &mut devices[0];
    for bytes in [b"incomplete".as_slice(), &[0xff]] {
        sam.keys.put(KeyItem::RecoveryWords, bytes).unwrap();
        sam.restart();
        assert!(!sam.dev().recovery_waiting().unwrap());
        assert!(sam
            .dev()
            .recovery_words()
            .unwrap()
            .is_some_and(|w| *w == words));
    }
}

#[test]
fn a_retry_whose_first_try_arrived_and_was_replaced_makes_new_words() {
    use homefellow_protocol::mailbox::{Request, SetRecoveryRequest};
    let mut sim = Sim::new(37, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    // Sam's request arrives, its answer is lost and then the line drops, so Sam doesn't know.
    sam.wire.lose_answers(&[SetRecoveryRequest::PATH]);
    sam.wire.set_budget(Some(2));
    let lost = sam.dev().set_recovery();
    assert!(lost.is_err());
    sam.wire.lose_answers(&[]);
    sam.wire.set_budget(None);
    // The interrupted request must survive privately until a collect confirms it.
    let kept = sam.keys.get(KeyItem::RecoveryWords).unwrap().unwrap();
    assert!(!sam.dev().recovery_waiting().unwrap());
    assert!(sam.dev().recovery_words().unwrap().is_none());
    settle(&mut [jo]);
    let jos = jo.dev().set_recovery().unwrap().to_string();
    // Sam asks again: the words it kept were set and then replaced by Jo; they must not come back.
    let again = sam.dev().set_recovery().unwrap().to_string();
    assert!(again.as_bytes() != kept.as_slice());
    assert_ne!(again, jos);
    settle(&mut [sam, jo]);
    let code = homefellow_protocol::RecoveryCode::parse(&again).unwrap();
    assert_eq!(
        sam.dev().members().unwrap().unwrap().recovery,
        Some(code.public())
    );
}

#[test]
fn a_recovering_device_ignores_the_keys_the_mailbox_hands_back() {
    use homefellow_core::keys::key_ring;
    use homefellow_protocol::HouseholdKey;
    for extra in [false, true] {
        let mut sim = Sim::new(38, 50);
        let (mut d, words) = family(&mut sim, &[("jo", true)]);
        add_todo(&mut d[0], "Water the plants");
        d[0].settle(5).unwrap();
        let public = homefellow_protocol::RecoveryCode::parse(&words)
            .unwrap()
            .public();
        let mut found = sim.device("found");
        found.wire.set_recovery_tamper(Some(Box::new(
            move |r: &mut homefellow_protocol::mailbox::RecoveryResponse| {
                if extra {
                    // The real keys, and one more of the mailbox's own making.
                    r.keys.push(
                        HouseholdKey::generate(7)
                            .seal_to(&public.sealing_key)
                            .unwrap(),
                    );
                } else {
                    // A first key of the mailbox's own making instead of the real one.
                    r.keys = vec![HouseholdKey::generate(1)
                        .seal_to(&public.sealing_key)
                        .unwrap()];
                }
            },
        )));
        let r = found
            .dev()
            .recover(ADDRESS, &words, "Found phone", None.into())
            .unwrap();
        assert!(r.stopped.is_none(), "extra={extra}: {r:?}");
        // The keys held are exactly the household's, from the changes the words check.
        let real = key_ring(&d[0].keys).unwrap();
        let held = key_ring(&found.keys).unwrap();
        assert_eq!(
            held.iter()
                .map(|k| (k.number(), *k.secret_bytes()))
                .collect::<Vec<_>>(),
            real.iter()
                .map(|k| (k.number(), *k.secret_bytes()))
                .collect::<Vec<_>>()
        );
        let (sam, _) = d.split_first_mut().unwrap();
        settle(&mut [sam, &mut found]);
        agree(&mut [sam, &mut found]);
    }
}
