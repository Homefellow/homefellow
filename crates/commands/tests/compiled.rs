#[path = "../examples/contract/schema.rs"]
mod schema;

#[test]
fn the_offline_manifest_matches_the_compiler() {
    assert_eq!(
        schema::render(),
        include_str!("../contract.json"),
        "Regenerate with cargo run --locked -p homefellow-commands --example contract -- --write"
    );
}

#[test]
fn every_original_refusal_is_still_understood() {
    let doc: serde_json::Value = serde_json::from_str(&schema::render()).unwrap();
    let known = doc["refusals"].as_array().unwrap();
    for old in include_str!("fixtures/refusals-v1.txt").lines() {
        assert!(known.iter().any(|code| code == old), "lost V1 code {old}");
    }
}

#[test]
fn native_and_browser_writers_match_the_independent_export_fixture() {
    use homefellow_commands::backup::{BackupReceipt, PreparedBackup};
    use homefellow_core::{copy::CopyMade, BackupCoverage};
    use serde_json::{to_value, Value};
    let sample: Value =
        serde_json::from_str(include_str!("../../ffi/tests/fixtures/backup.json")).unwrap();
    let mut coverage = BackupCoverage {
        complete: true,
        unconfirmed: 0,
        omitted: 0,
        gaps: vec![],
        waiting_for_copy: false,
        list_version: 5,
        key_number: 3,
        recovery_signed: true,
        current_key: true,
        maker_belongs: true,
        refresh: false,
        photos: false,
        device_data: false,
    };
    let made = CopyMade {
        position: 24,
        records: 5,
        bytes: 160,
        sha256: "a".repeat(64),
        unconfirmed: 0,
        omitted: 0,
    };
    let receipt = BackupReceipt::new("Riveras.hfbackup".as_ref(), made, coverage.clone());
    assert_eq!(to_value(receipt).unwrap(), sample["native"]);
    let prepared =
        |status: &BackupCoverage| to_value(PreparedBackup::new(24, status, true)).unwrap();
    assert_eq!(prepared(&coverage), sample["prepared"]);
    coverage.gaps.push([7, 9]);
    assert_eq!(prepared(&coverage)["ready"], false);
}
