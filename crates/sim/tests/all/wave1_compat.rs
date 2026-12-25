//! Wave 1 wire & forward-compatibility simulation tests:
//! - Unknown `DeliveryItem` type halts collection fail-closed without advancing `collected_to` or acking.
//! - Future `Bundle` format version halts collection fail-closed without `BundleRejected` deadlock.
//! - Unknown `DeliveryItem` halts `recover_from_changes` with `Stop::UpgradeRequired`.
//! - Adult backups carry `recovery_signature` and verify offline with only the 24 words.

use homefellow_core::Stop;
use homefellow_protocol::copy::{verify_backup_offline, CopyReader};
use homefellow_protocol::mailbox::{Collected, DeliveryItem};
use homefellow_sim::Sim;

use crate::common::*;

fn pos(d: &mut homefellow_sim::SimDevice) -> u64 {
    d.dev()
        .store()
        .local_get("sync.collected_to")
        .unwrap()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

#[test]
fn unknown_delivery_item_halts_sync_without_advancing_position() {
    let mut sim = Sim::new(901, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_id = sam.dev().device_id().unwrap();
    let _todo = add_todo(sam, "Pick up stamps");
    settle(&mut [sam, jo]);
    let before = pos(jo);

    // Sam writes one more change; the wire replaces that delivery with an unknown future DeliveryItem type.
    let _todo2 = add_todo(sam, "Water the ferns");
    settle(&mut [sam]);
    jo.wire.set_tamper(Some(Box::new(move |c: &mut Collected| {
        for item in &mut c.items {
            if matches!(&item.item, DeliveryItem::Bundle { bundle } if bundle.device == sam_id) {
                item.item = DeliveryItem::Unknown {
                    kind: "mailbox_moved".into(),
                    raw: serde_json::json!({
                        "type": "mailbox_moved",
                        "new_url": "https://hub.example"
                    }),
                };
            }
        }
    })));

    let report = jo.dev().sync().unwrap();
    assert_eq!(report.stopped, Some(Stop::UpgradeRequired), "{report:?}");
    assert_eq!(pos(jo), before);

    // Once the unknown item is gone (e.g. after updating), Jo catches up cleanly from `before`.
    jo.wire.set_tamper(None);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
}

#[test]
fn unsupported_bundle_version_halts_sync_without_bundle_rejected() {
    let mut sim = Sim::new(902, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_id = sam.dev().device_id().unwrap();
    let _todo = add_todo(sam, "Check tire pressure");
    settle(&mut [sam, jo]);
    let before = pos(jo);

    let _todo2 = add_todo(sam, "Buy apples");
    settle(&mut [sam]);
    jo.wire.set_tamper(Some(Box::new(move |c: &mut Collected| {
        for item in &mut c.items {
            if matches!(&item.item, DeliveryItem::Bundle { bundle } if bundle.device == sam_id) {
                item.item = DeliveryItem::UnsupportedBundle {
                    version: 2,
                    raw: serde_json::json!({
                        "type": "bundle",
                        "bundle": { "version": 2, "ext": "v2" }
                    }),
                };
            }
        }
    })));

    let report = jo.dev().sync().unwrap();
    assert_eq!(report.stopped, Some(Stop::UpgradeRequired), "{report:?}");
    assert!(
        !report
            .events
            .iter()
            .any(|e| matches!(e, homefellow_core::Event::BundleRejected { .. })),
        "future bundle version must not emit BundleRejected: {report:?}"
    );
    assert_eq!(pos(jo), before);
}

#[test]
fn adult_backup_carries_recovery_signature_and_verifies_offline() {
    let mut sim = Sim::new(903, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let _todo = add_todo(sam, "Renew library card");
    settle(&mut [sam, jo]);

    let words = sam
        .dev()
        .recovery_words()
        .unwrap()
        .expect("adult holds recovery words");
    let code = homefellow_protocol::RecoveryCode::parse(&words).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("household.hfbackup");
    sam.dev().write_backup(&path).unwrap();

    let info = jo.dev().backup_info(&path).unwrap();
    assert!(info.this_household);
    assert!(info.current_key);
    assert!(info.maker_belongs);
    assert!(info.recovery_signed);

    // Offline verification succeeds using only the 24 recovery words.
    let bytes = std::fs::read(&path).unwrap();
    let mut reader = CopyReader::new();
    reader.feed(&bytes).unwrap();
    let signed = reader.header().expect("header parsed");
    verify_backup_offline(signed, &code.public()).unwrap();
}
