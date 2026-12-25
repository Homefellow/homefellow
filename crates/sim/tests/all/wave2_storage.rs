//! Wave 2 storage, `KeptKey` forward-compat (`B1`), device version advertising (`B2`), and `send_files`
//! `StaleKey` retry simulation tests.

use homefellow_core::keys::{KeyItem, KeyStore};
use homefellow_protocol::{HouseholdId, RecoveryCode, RowId, Value};
use homefellow_sim::Sim;

use crate::common::*;

#[test]
fn kept_key_preserves_unknown_v2_fields_and_fails_closed_on_future_version() {
    let mut sim = Sim::new(911, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let h = sam.dev().household().unwrap().unwrap();
    let other_h = HouseholdId::random();
    let other_code = RecoveryCode::generate();

    // Inject unknown top-level & per-key v2 fields alongside another household's key into Sam's recovery_key item.
    let existing = sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&existing).unwrap();
    doc["future_top"] = serde_json::json!({"v2_flag": true});
    doc["keys"][0]["future_key_field"] = serde_json::json!("keep-me");
    doc["keys"].as_array_mut().unwrap().push(serde_json::json!({
        "household": other_h.to_text(),
        "name": "Other Family",
        "mailbox": "https://other.example",
        "number": 7,
        "words": other_code.words().to_string(),
        "future_other": 42
    }));
    sam.keys
        .put_following(
            KeyItem::RecoveryKey,
            serde_json::to_vec(&doc).unwrap().as_slice(),
        )
        .unwrap();

    // Sam rotates recovery words (rewriting KeyItem::RecoveryKey) and syncs with Jo.
    sam.dev().set_recovery().unwrap();
    settle(&mut [sam, jo]);

    // Verify kept_households includes `mailbox` and preserves BOTH the other household AND unknown v2 fields.
    let kept = sam.dev().kept_households().unwrap();
    let mine = kept.iter().find(|k| k.household == h).unwrap();
    assert_eq!(mine.mailbox.as_deref(), Some(ADDRESS));
    let other = kept.iter().find(|k| k.household == other_h).unwrap();
    assert_eq!(other.mailbox.as_deref(), Some("https://other.example"));

    let after = sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    let after_doc: serde_json::Value = serde_json::from_slice(&after).unwrap();
    assert_eq!(
        after_doc["future_top"],
        serde_json::json!({"v2_flag": true})
    );
    let mine_raw = after_doc["keys"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["household"] == h.to_text())
        .unwrap();
    assert_eq!(mine_raw["future_key_field"], serde_json::json!("keep-me"));
    let other_raw = after_doc["keys"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["household"] == other_h.to_text())
        .unwrap();
    assert_eq!(other_raw["future_other"], serde_json::json!(42));

    // Now simulate a future incompatible KeptKeys version (version = 99): reading must fail closed
    // (never returning empty and overwriting!).
    let future_bytes = serde_json::to_vec(&serde_json::json!({
        "version": 99,
        "keys": [],
        "v99_payload": "precious"
    }))
    .unwrap();
    sam.keys
        .put_following(KeyItem::RecoveryKey, &future_bytes)
        .unwrap();
    assert!(
        sam.dev().kept_households().is_err(),
        "future KeptKeys version must fail closed"
    );
    assert_eq!(
        sam.keys.get(KeyItem::RecoveryKey).unwrap().as_deref(),
        Some(&future_bytes),
        "failed read must never overwrite the synced keychain item"
    );
}

#[test]
fn devices_advertise_rules_version_and_app_version_on_join_and_upgrade() {
    let mut sim = Sim::new(912, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let sam_row = RowId::from_bytes(*sam.dev().device_id().unwrap().as_bytes());
    let jo_row = RowId::from_bytes(*jo.dev().device_id().unwrap().as_bytes());

    // Initial join advertises current rules and app_version on both devices.
    for dev in [&sam_row, &jo_row] {
        let r = sam.dev().store().row("device", dev).unwrap().unwrap();
        assert_eq!(
            r.get("rules_version"),
            &Value::Number(homefellow_protocol::RULES_VERSION.into())
        );
        assert_eq!(
            r.get("app_version").as_text(),
            Some(env!("CARGO_PKG_VERSION"))
        );
    }

    // Sam sees the rules Jo advertises after upgrading.
    jo.upgrade(homefellow_protocol::RULES_VERSION + 1);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    let jo_on_sam = sam.dev().store().row("device", &jo_row).unwrap().unwrap();
    assert_eq!(
        jo_on_sam.get("rules_version"),
        &Value::Number((homefellow_protocol::RULES_VERSION + 1).into())
    );
}

#[test]
fn send_files_recovers_from_stale_key_after_rotation() {
    let mut sim = Sim::new(913, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("eli", false)]);
    let [sam, jo, eli] = &mut d[..] else {
        unreachable!()
    };
    let eli_id = eli.dev().device_id().unwrap();

    // Jo goes offline and adds a photo queued for upload.
    jo.wire.set_offline(true);
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    jpeg.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    jpeg.extend_from_slice(&[0xFF, 0xD9]);
    let file_id = jo
        .dev()
        .add_file(
            &jo_p(),
            &jpeg,
            "photo",
            &homefellow_core::SaveOptions::default(),
        )
        .unwrap()
        .id;

    // While Jo is offline, Sam removes Eli's device, rotating the household key from 1 -> 2.
    sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
    settle(&mut [sam]);

    // Jo comes back online and calls send_files() directly BEFORE sync(): must catch up to key 2 and succeed!
    jo.wire.set_offline(false);
    let report = jo.dev().send_files().unwrap();
    assert_eq!(report.sent, vec![file_id.clone()], "{report:?}");
    assert!(report.failed.is_empty(), "{report:?}");
    assert!(report.waiting.is_empty(), "{report:?}");

    // Sam can fetch and verify the photo Jo uploaded under key 2.
    settle(&mut [sam, jo]);
    let fetched = sam.dev().fetch_file(&file_id).unwrap();
    assert_eq!(std::fs::read(fetched).unwrap(), jpeg);
}
