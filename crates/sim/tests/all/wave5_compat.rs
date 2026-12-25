//! Compatibility checks for offline recovery and membership changes.
//! - Multi-rotation offline + `too_far_behind` with unsent local edits converges cleanly.
//! - A rejected membership item halts collection without advancing `collected_to`.
//! - Recovery-key authenticated backup verifies offline and restores cleanly, while mandatory recovery-key
//!   rotation on adult removal invalidates earlier backups.

use homefellow_core::{Event, Stop, SyncError};
use homefellow_protocol::copy::{verify_backup_offline, CopyReader};
use homefellow_protocol::mailbox::{Collected, DeliveryItem, QueueSettings, DAY_MS};
use homefellow_protocol::{Kind, RecoveryCode};
use homefellow_sim::{retry, Sim, SimDevice};

use crate::common::*;

fn pos(d: &mut SimDevice) -> u64 {
    d.dev()
        .store()
        .local_get("sync.collected_to")
        .unwrap()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

#[test]
fn multi_rotation_offline_too_far_behind_preserves_unsent_edits() {
    let mut sim = Sim::new(951, 4);
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false), ("nora", false)]);
    let [sam, jo, eli, nora] = &mut d[..] else {
        unreachable!()
    };
    let eli_id = eli.dev().device_id().unwrap();
    let nora_id = nora.dev().device_id().unwrap();
    let _before = add_todo(sam, "Pack raincoats");
    settle(&mut [sam, jo, eli, nora]);

    // Jo goes offline and saves a local change under key 1.
    jo.wire.set_offline(true);
    let offline_todo = save(
        jo,
        jo_p(),
        Kind::Add,
        vec![homefellow_core::Write::add(
            "todo",
            [("title", t("Jo's offline note across two rotations"))],
        )],
    )
    .ids[0]
        .clone();

    // While Jo is offline, Sam removes two devices (rotating household keys 1 -> 2 -> 3)
    // and writes new entries under each rotated key.
    retry(20, || sam.dev().remove_device(eli_id, Some(sam_p()))).unwrap();
    let under_key2 = add_todo(sam, "Added under key 2");
    settle(&mut [sam]);

    retry(20, || sam.dev().remove_device(nora_id, Some(sam_p()))).unwrap();
    let under_key3 = add_todo(sam, "Added under key 3");
    settle(&mut [sam]);

    // More than 30 days pass and the mailbox prunes past Jo's last collected position.
    sim.advance(31 * DAY_MS);
    let month_later = add_todo(sam, "Month later under key 3");
    settle(&mut [sam]);
    sim.queue.prune();

    // Jo comes back online: hits TooFarBehind / WaitingForCopy, Sam provides a copy, Jo catches up
    // across both rotations and sends its offline edit under key 3.
    jo.wire.set_offline(false);
    let r = jo.dev().sync().unwrap();
    assert_eq!(r.stopped, Some(Stop::WaitingForCopy), "{r:?}");
    assert!(
        r.events
            .iter()
            .any(|e| matches!(e, Event::TooFarBehind { .. })),
        "expected TooFarBehind event: {r:?}"
    );

    sam.dev().sync().unwrap();
    let r2 = jo.dev().sync().unwrap();
    assert!(r2.stopped.is_none(), "{r2:?}");
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);

    assert_eq!(
        title(sam, &offline_todo).as_deref(),
        Some("Jo's offline note across two rotations"),
        "Jo's unsent local edit must survive multiple key rotations and too_far_behind"
    );
    assert_eq!(title(jo, &under_key2).as_deref(), Some("Added under key 2"));
    assert_eq!(title(jo, &under_key3).as_deref(), Some("Added under key 3"));
    assert_eq!(
        title(jo, &month_later).as_deref(),
        Some("Month later under key 3")
    );
}

#[test]
fn rejected_membership_item_halts_collection_fail_closed() {
    let mut sim = Sim::new(952, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    let eli_id = eli.dev().device_id().unwrap();
    settle(&mut [sam, jo, eli]);
    let before = pos(jo);

    // Sam removes Eli (producing a real membership item), then writes a follow-up todo.
    retry(20, || sam.dev().remove_device(eli_id, Some(sam_p()))).unwrap();
    let after_removal = add_todo(sam, "After Eli's removal");
    settle(&mut [sam]);

    // Tamper with the membership removal item in transit so its signature fails verification.
    jo.wire.set_tamper(Some(Box::new(|c: &mut Collected| {
        for item in &mut c.items {
            if let DeliveryItem::Removed { remove, .. } = &mut item.item {
                remove.body.list_version += 1;
            }
        }
    })));

    let report = jo.dev().sync().unwrap();
    assert!(
        report
            .events
            .iter()
            .any(|e| matches!(e, Event::MembershipRejected { .. })),
        "corrupted membership item must emit MembershipRejected: {report:?}"
    );
    assert_eq!(
        pos(jo),
        before,
        "rejected membership item must halt collection fail-closed without advancing collected_to"
    );

    // Once the wire delivers the untampered stream, Jo catches up cleanly from `before`.
    jo.wire.set_tamper(None);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(
        title(jo, &after_removal).as_deref(),
        Some("After Eli's removal")
    );
}

#[test]
fn backup_authenticated_by_recovery_key_and_invalidated_on_adult_removal() {
    let mut sim = Sim::new(953, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_id = sam.dev().device_id().unwrap();
    let todo = add_todo(sam, "Service the water heater");
    settle(&mut [sam, jo]);

    let words_v1 = sam
        .dev()
        .recovery_words()
        .unwrap()
        .expect("adult holds recovery words");
    let code_v1 = RecoveryCode::parse(&words_v1).unwrap();

    // Sam writes a backup authenticated with `recovery_signature`.
    let backup_path = sim.dir().join("riveras-v1.hfbackup");
    sam.dev().write_backup(&backup_path).unwrap();

    // Offline verification succeeds with only the 24 words.
    let bytes = std::fs::read(&backup_path).unwrap();
    let mut reader = CopyReader::new();
    reader.feed(&bytes).unwrap();
    verify_backup_offline(reader.header().unwrap(), &code_v1.public()).unwrap();

    // A brand-new replacement device recovers with the 24 words and loads the backup cleanly.
    let mut recovered = sim.device("sam-new");
    recovered
        .dev()
        .recover(ADDRESS, &words_v1, "Sam's new iPhone", Some(sam_p()).into())
        .unwrap();
    settle(&mut [jo, &mut recovered]);
    let loaded = recovered
        .dev()
        .load_backup(&backup_path, Some(&words_v1))
        .unwrap();
    assert!(loaded.position > 0);
    assert_eq!(
        title(&mut recovered, &todo).as_deref(),
        Some("Service the water heater")
    );

    // Now Jo removes Sam's old adult device: mandatory recovery-key rotation invalidates the old backup.
    retry(20, || jo.dev().remove_device(sam_id, Some(jo_p()))).unwrap();
    settle(&mut [jo, &mut recovered]);
    let info_after = recovered.dev().backup_info(&backup_path).unwrap();
    assert!(info_after.this_household);
    assert!(!info_after.maker_belongs);
    assert!(!info_after.current_key);
    assert!(
        matches!(
            recovered.dev().load_backup(&backup_path, Some(&words_v1)),
            Err(SyncError::BackupFromEarlierKey)
        ),
        "backup sealed before mandatory adult-removal recovery rotation must be rejected"
    );
}
