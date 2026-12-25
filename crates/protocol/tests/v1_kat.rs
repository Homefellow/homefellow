//! Frozen v1.0 wire, backup, `iroh://` hub address, and `hub.rs` signature known-answer tests (`B7`).

use std::net::SocketAddr;

use homefellow_protocol::copy::{
    check_header, verify_backup_offline, BodyPlan, CopyKey, CopyOpener, CopyReader, CopyRecord,
    CopySeal, CopyWriter, COPY_FORMAT, COPY_MAGIC,
};
use homefellow_protocol::hub::{
    open_hub_request_body, request_message, seal_hub_request_body, seal_hub_response,
    unseal_hub_response, verify_hub_signature, AnswerTo, IrohHubAddress, SignedHubRequest,
    TunnelRelay, REQUEST_CONTEXT,
};
use homefellow_protocol::membership::{Member, MemberList, Signed};
use homefellow_protocol::{
    Audience, Change, Clock, Column, DeviceId, DeviceSigningKey, Entry, EntryId, HouseholdId,
    HouseholdKey, KeyRing, Kind, Line, Moment, RecoveryCode, RowId, SealingSecretKey, Value,
};

const FIXTURE_BACKUP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/v1.0-backup.hfbackup"
);

/// Standard 24-word BIP-39 all-zero entropy test phrase (never a real household key).
const TEST_WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon \
    abandon abandon abandon abandon abandon abandon abandon abandon \
    abandon abandon abandon abandon abandon abandon abandon art";

fn test_household() -> HouseholdId {
    HouseholdId::from_bytes([0x11; 16])
}

fn test_maker_id() -> DeviceId {
    DeviceId::from_bytes([0x22; 16])
}

fn test_maker_signing() -> DeviceSigningKey {
    DeviceSigningKey::from_secret_bytes(&[0x33; 32])
}

fn test_maker_sealing() -> SealingSecretKey {
    SealingSecretKey::from_secret_bytes(&[0x44; 32])
}

fn test_recovery_code() -> RecoveryCode {
    RecoveryCode::parse(TEST_WORDS).expect("valid BIP-39 24-word test vector")
}

fn test_member_list(maker_removed: bool) -> MemberList {
    let code = test_recovery_code();
    let maker = Member {
        device: test_maker_id(),
        signing_key: test_maker_signing().verifying_key(),
        sealing_key: test_maker_sealing().public_key(),
        adult: true,
        joined_at: 1,
        removed_at: if maker_removed { Some(9) } else { None },
    };
    let other_device = DeviceId::from_bytes([0x55; 16]);
    let other_signing = DeviceSigningKey::from_secret_bytes(&[0x66; 32]);
    let other_sealing = SealingSecretKey::from_secret_bytes(&[0x77; 32]);
    let other = Member {
        device: other_device,
        signing_key: other_signing.verifying_key(),
        sealing_key: other_sealing.public_key(),
        adult: true,
        joined_at: 2,
        removed_at: None,
    };
    let mut list = MemberList::start(test_household(), maker);
    list.version = if maker_removed { 3 } else { 2 };
    list.members.push(other);
    list.recovery = Some(code.public());
    list
}

fn sample_records() -> Vec<CopyRecord> {
    let sam = RowId::from_bytes([0x5a; 16]);
    let entry = Entry {
        id: EntryId::from_bytes([0xaa; 16]),
        kind: Kind::Add,
        by: Some(sam.clone()),
        actor: None,
        device: test_maker_id(),
        number: 1,
        at: Moment::from_millis(1_796_238_600_000).unwrap(),
        clock: Clock::new(1_796_238_600_000, 0, test_maker_id()).unwrap(),
        undoes: None,
        needs: 1,
        audience: Audience::Household,
        rank: 0,
        changes: vec![Change::new(
            Line::new("entity", sam, Column::parse("name").unwrap()).unwrap(),
            Value::text("Sam Rivera"),
        )],
    };
    let known =
        CopyRecord::known(&entry, 4, Moment::from_millis(1_796_238_601_000).unwrap()).unwrap();
    let future_entry = Entry {
        id: EntryId::from_bytes([0xbb; 16]),
        kind: Kind::Add,
        by: Some(RowId::from_bytes([0x5a; 16])),
        actor: None,
        device: test_maker_id(),
        number: 2,
        at: Moment::from_millis(1_796_238_602_000).unwrap(),
        clock: Clock::new(1_796_238_602_000, 0, test_maker_id()).unwrap(),
        undoes: None,
        needs: 2,
        audience: Audience::Household,
        rank: 0,
        changes: vec![],
    };
    let held_json = serde_json::to_string(&future_entry).unwrap();
    let held = CopyRecord::held(
        &held_json,
        5,
        Moment::from_millis(1_796_238_602_000).unwrap(),
    )
    .unwrap();
    vec![known, held]
}

fn build_v1_backup_bytes() -> Vec<u8> {
    let code = test_recovery_code();
    let records = sample_records();
    let lines: Vec<Vec<u8>> = records.iter().map(|r| r.line().unwrap()).collect();
    let mut plan = BodyPlan::new();
    for line in &lines {
        plan.add(line);
    }
    let copy_key = CopyKey::generate();
    let sealed_key = copy_key.seal_to(&code.public().sealing_key).unwrap();
    let mut header = plan.header(
        test_household(),
        test_maker_id(),
        Moment::from_millis(1_796_238_605_000).unwrap(),
        5,
        2,
        1,
        CopySeal::Recovery {
            recovery_key: code.public().sealing_key,
            key: sealed_key,
        },
    );
    header.sign_recovery(&code.signing_key()).unwrap();
    let mut writer =
        CopyWriter::new(header, test_maker_id(), &test_maker_signing(), copy_key).unwrap();
    let mut out = writer.start();
    for line in &lines {
        out.extend_from_slice(&writer.push(line).unwrap());
    }
    out.extend_from_slice(&writer.finish().unwrap());
    out
}

/// Regenerates `tests/fixtures/v1.0-backup.hfbackup`. Run once before freezing v1.0:
/// `cargo test --locked -p homefellow-protocol --test v1_kat write_v1_backup_fixture -- --ignored`
#[test]
#[ignore]
fn write_v1_backup_fixture() {
    let bytes = build_v1_backup_bytes();
    let path = std::path::Path::new(FIXTURE_BACKUP);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, &bytes).unwrap();
}

#[test]
fn opens_and_verifies_frozen_v1_backup_fixture_offline_and_with_removed_maker() {
    let bytes = std::fs::read(FIXTURE_BACKUP).expect("v1.0-backup.hfbackup fixture must exist");
    assert!(bytes.starts_with(COPY_MAGIC), "must start with HFCOPY1\\n");

    let code = test_recovery_code();
    let mut reader = CopyReader::new();
    let first = reader.feed(&bytes).unwrap();
    assert!(first.is_empty(), "body must stay locked until unlock()");

    let signed = reader.header().expect("header parsed").clone();
    assert_eq!(signed.body.version, COPY_FORMAT);
    assert_eq!(signed.body.household, test_household());
    assert_eq!(signed.body.made_by, test_maker_id());
    assert_eq!(signed.body.records, 2);
    assert!(
        signed.body.recovery_signature.is_some(),
        "frozen v1.0 backup must carry recovery_signature"
    );

    // 1. Offline verification with ONLY the 24 recovery words.
    verify_backup_offline(&signed, &code.public()).unwrap();

    // 2. Member-list verification passes both when maker belongs AND after maker is removed (R3),
    //    because the header carries a valid recovery_signature under the current recovery key.
    let list_with_maker = test_member_list(false);
    check_header(&signed, &test_household(), &list_with_maker).unwrap();
    let list_maker_removed = test_member_list(true);
    check_header(&signed, &test_household(), &list_maker_removed).unwrap();

    // 3. Without recovery_signature, a removed maker's backup MUST be rejected (S1).
    let mut unsigned_header = signed.body.clone();
    unsigned_header.recovery_signature = None;
    let unsigned = Signed::sign(unsigned_header, test_maker_id(), &test_maker_signing()).unwrap();
    assert!(
        check_header(&unsigned, &test_household(), &list_maker_removed).is_err(),
        "unsigned backup from removed maker must fail check_header"
    );

    // 4. Decrypting and checking body hash/record count succeeds with the 24 words.
    reader
        .unlock(CopyOpener::Recovery(&code.recovery_key()))
        .unwrap();
    let records = reader.feed(&[]).unwrap();
    reader.finish().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].mailbox, 4);
    assert!(matches!(
        records[0].received().unwrap(),
        homefellow_protocol::Received::Known(_)
    ));
    assert_eq!(records[1].mailbox, 5);
    assert!(matches!(
        records[1].received().unwrap(),
        homefellow_protocol::Received::Held(_)
    ));

    // 5. Flipping a byte in the ciphertext must fail verification.
    let mut tampered = bytes.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    let mut bad_reader = CopyReader::new();
    bad_reader.feed(&tampered).unwrap();
    bad_reader
        .unlock(CopyOpener::Recovery(&code.recovery_key()))
        .unwrap();
    let err = bad_reader.feed(&[]).and_then(|_| bad_reader.finish());
    assert!(err.is_err(), "tampered backup ciphertext must be rejected");
}

#[test]
fn iroh_hub_address_kat_and_forward_compat_tolerance() {
    let endpoint = DeviceSigningKey::from_secret_bytes(&[0x42; 32])
        .verifying_key()
        .to_bytes();
    let expected_endpoint_hex = hex::encode(endpoint);

    let canonical = IrohHubAddress {
        endpoint,
        relay: TunnelRelay::Default,
        addrs: vec!["192.0.2.10:4433".parse::<SocketAddr>().unwrap()],
    };
    let expected_wire = format!("iroh://{expected_endpoint_hex}?addr=192.0.2.10:4433");
    assert_eq!(canonical.to_text(), expected_wire);
    assert_eq!(IrohHubAddress::parse(&expected_wire), Some(canonical));

    let custom_relay = IrohHubAddress {
        endpoint,
        relay: TunnelRelay::Url("https://relay2.homefellow.org".into()),
        addrs: vec![],
    };
    let custom_wire = format!("iroh://{expected_endpoint_hex}?relay=https://relay2.homefellow.org");
    assert_eq!(custom_relay.to_text(), custom_wire);
    assert_eq!(IrohHubAddress::parse(&custom_wire), Some(custom_relay));

    // Wave 1 forward-compatibility: unknown query parameters and extra relay= fallbacks are tolerated.
    let future_wire = format!(
        "iroh://{expected_endpoint_hex}?relay=https://relay1.homefellow.org&relay=https://relay2.homefellow.org&future_hint=v2&addr=192.0.2.10:4433"
    );
    let parsed = IrohHubAddress::parse(&future_wire).expect("future hints must be tolerated");
    assert_eq!(parsed.endpoint, endpoint);
    assert_eq!(
        parsed.relay,
        TunnelRelay::Url("https://relay1.homefellow.org".into())
    );
    assert_eq!(
        parsed.addrs,
        vec!["192.0.2.10:4433".parse::<SocketAddr>().unwrap()]
    );
    assert_eq!(
        expected_endpoint_hex,
        "2152f8d19b791d24453242e15f2eab6cb7cffa7b6a5ed30097960e069881db12"
    );
}

#[test]
fn hub_request_signature_and_sealing_kat() {
    let device = DeviceId::from_bytes([0x12; 16]);
    let hub = DeviceId::from_bytes([0x34; 16]);
    let key = DeviceSigningKey::from_secret_bytes(&[0x56; 32]);
    let at = Moment::from_millis(1_796_238_600_000).unwrap();
    let nonce = [0xab; 16];
    let body = br#"{"question":"When is soccer?"}"#;

    let msg = request_message("POST", "/v1/ask?stream=0", &hub, at, &nonce, body);
    let expected_msg = concat!(
        "homefellow/v1/hub-request\n",
        "POST\n",
        "/v1/ask?stream=0\n",
        "34343434343434343434343434343434\n",
        "2026-12-02T19:10:00.000Z\n",
        "abababababababababababababababab\n",
        "6fdd05724e9db69fef57bf8ab2c702e6258ff716a99f1a56a7c4dbab5a18dc94",
    );
    assert_eq!(REQUEST_CONTEXT, "homefellow/v1/hub-request");
    assert_eq!(std::str::from_utf8(&msg).unwrap(), expected_msg);

    // Deterministic Ed25519 signature over the exact v1 request message.
    let raw_signing = ed25519_dalek::SigningKey::from_bytes(&key.to_secret_bytes());
    let sig_bytes = ed25519_dalek::Signer::sign(&raw_signing, &msg).to_bytes();
    assert_eq!(
        hex::encode(sig_bytes),
        "5ed8948da4a9d87329670500cefcc80ca70e4780af55268f9708733aec04706f\
         3b3ea0ffd018a12fa4d157dd45a07e3b2eebcc96422465c5881366572fd9d306"
    );

    verify_hub_signature(
        &key.verifying_key(),
        "POST",
        "/v1/ask?stream=0",
        &hub,
        at,
        &nonce,
        body,
        &sig_bytes,
    )
    .unwrap();

    // Tampered target must fail verification.
    assert!(verify_hub_signature(
        &key.verifying_key(),
        "POST",
        "/v1/ask?stream=1",
        &hub,
        at,
        &nonce,
        body,
        &sig_bytes,
    )
    .is_err());

    // Sealed request body + sealed hub response round-trip and AAD binding.
    let ring: KeyRing = [HouseholdKey::from_bytes(1, &[0x78; 32])]
        .into_iter()
        .collect();
    let sealed_req = seal_hub_request_body(
        &ring,
        &hub,
        &device,
        "POST",
        "/v1/ask",
        "application/json",
        body,
    )
    .unwrap();
    assert_eq!(&sealed_req[..4], &1u32.to_be_bytes());
    let opened_req =
        open_hub_request_body(&ring, &hub, &device, "POST", "/v1/ask", &sealed_req).unwrap();
    assert_eq!(opened_req.content_type, "application/json");
    assert_eq!(&*opened_req.body, body);
    // Bound to hub id: another hub id cannot open it.
    assert!(open_hub_request_body(
        &ring,
        &DeviceId::from_bytes([0x99; 16]),
        &device,
        "POST",
        "/v1/ask",
        &sealed_req
    )
    .is_err());

    let signed_req = SignedHubRequest {
        device,
        hub,
        method: "POST".into(),
        target: "/v1/ask".into(),
        at,
        nonce,
        signature: sig_bytes,
    };
    let sealed_resp = seal_hub_response(
        &ring,
        &hub,
        AnswerTo {
            device: &device,
            method: "POST",
            target: "/v1/ask",
            nonce: &nonce,
        },
        "application/json",
        br#"{"answer":"Saturday at 9am"}"#,
    )
    .unwrap();
    let opened_resp = unseal_hub_response(
        &ring,
        &signed_req,
        sealed_resp.key_number,
        &sealed_resp.body,
    )
    .unwrap();
    assert_eq!(opened_resp.content_type, "application/json");
    assert_eq!(&*opened_resp.body, br#"{"answer":"Saturday at 9am"}"#);
}
