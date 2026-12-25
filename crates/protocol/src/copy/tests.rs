//! A copy written and read back, sealed each of its three ways; every way a copy can be wrong refused; a copy
//! read in pieces of any size; and the queue's rule.

use super::*;
use crate::entry::tests::{plate_entry, sams_phone};
use crate::keys::SealingSecretKey;
use crate::mailbox::{QueueSettings, DAY_MS};
use crate::membership::Member;

fn sam_key() -> DeviceSigningKey {
    DeviceSigningKey::from_secret_bytes(&[0x5a; 32])
}
fn household() -> HouseholdId {
    HouseholdId::parse("48000000000000000000000000000001").unwrap()
}
fn list() -> MemberList {
    let sealing = SealingSecretKey::from_secret_bytes(&[0x5b; 32]).public_key();
    MemberList {
        household: household(),
        version: 3,
        key_number: 1,
        key_changed_at: 1,
        as_of: 3,
        members: vec![Member {
            device: sams_phone(),
            signing_key: sam_key().verifying_key(),
            sealing_key: sealing,
            adult: true,
            joined_at: 1,
            removed_at: None,
        }],
        recovery: None,
        used_invites: Default::default(),
    }
}
fn at(s: &str) -> Moment {
    Moment::parse(s).unwrap()
}

/// `n` records: Sam's entries, one per mailbox number, the last one held (it needs newer rules).
fn records(n: u64) -> Vec<CopyRecord> {
    let mut out: Vec<CopyRecord> = (1..=n)
        .map(|i| {
            CopyRecord::known(
                &plate_entry(1 + i % 90),
                i + 1,
                at("2026-12-02T19:10:44.031Z"),
            )
            .unwrap()
        })
        .collect();
    if let Some(last) = out.last_mut() {
        last.entry["needs"] = 2.into();
        last.entry["standing"] = "suggested".into();
    }
    out
}

/// A copy of `recs` sealed by `seal` (its key given by `key`), as bytes.
fn write(recs: &[CopyRecord], seal: CopySeal, key: CopyKey) -> Vec<u8> {
    let lines: Vec<Vec<u8>> = recs.iter().map(|r| r.line().unwrap()).collect();
    let mut plan = BodyPlan::new();
    for l in &lines {
        plan.add(l);
    }
    let header = plan.header(
        household(),
        sams_phone(),
        at("2026-12-03T08:00:00.000Z"),
        recs.last().map_or(0, |r| r.mailbox),
        3,
        1,
        seal,
    );
    let mut w = CopyWriter::new(header, sams_phone(), &sam_key(), key).unwrap();
    let mut out = w.start();
    for l in &lines {
        out.extend(w.push(l).unwrap());
    }
    out.extend(w.finish().unwrap());
    out
}

/// Reads a copy fed in pieces of `piece` bytes, unlocking with `opener`.
fn read(bytes: &[u8], piece: usize, opener: CopyOpener<'_>) -> Result<Vec<CopyRecord>, Error> {
    let mut r = CopyReader::new();
    let mut got = Vec::new();
    let mut opener = Some(opener);
    for chunk in bytes.chunks(piece.max(1)) {
        got.extend(r.feed(chunk)?);
        if r.header().is_some() {
            if let Some(o) = opener.take() {
                check_header(r.header().unwrap(), &household(), &list())?;
                r.unlock(o)?;
                got.extend(r.feed(&[])?);
            }
        }
    }
    r.finish()?;
    Ok(got)
}

fn to_device(device: &SealingSecretKey) -> (CopySeal, CopyKey) {
    let key = CopyKey::generate();
    let sealed = key.seal_to(&device.public_key()).unwrap();
    (
        CopySeal::Device {
            device: sams_phone(),
            key: sealed,
            pairing: None,
        },
        key,
    )
}

#[test]
fn a_copy_sealed_to_a_device_reads_back_whole_in_pieces_of_any_size() {
    let jo = SealingSecretKey::generate();
    // Enough records for several chunks, with one entry held unread.
    let recs = records(900);
    let (seal, key) = to_device(&jo);
    let bytes = write(&recs, seal, key);
    assert!(bytes.len() > 3 * COPY_CHUNK);
    for piece in [1, 7, 4096, COPY_CHUNK + 3, bytes.len()] {
        assert_eq!(
            read(&bytes, piece, CopyOpener::Device(&jo)).unwrap(),
            recs,
            "pieces of {piece}"
        );
    }
    let got = read(&bytes, 4096, CopyOpener::Device(&jo)).unwrap();
    assert!(matches!(got[0].received().unwrap(), Received::Known(_)));
    assert!(matches!(got.last().unwrap().received().unwrap(), Received::Held(h) if h.needs == 2));
    // Another device's key, or the wrong kind of opener, doesn't open it.
    assert!(read(
        &bytes,
        4096,
        CopyOpener::Device(&SealingSecretKey::generate())
    )
    .is_err());
    assert!(read(&bytes, 4096, CopyOpener::Recovery(&jo)).is_err());
}

#[test]
fn an_empty_copy_has_one_empty_chunk() {
    let jo = SealingSecretKey::generate();
    let (seal, key) = to_device(&jo);
    let bytes = write(&[], seal, key);
    assert_eq!(read(&bytes, 100, CopyOpener::Device(&jo)).unwrap(), vec![]);
}

#[test]
fn a_copy_with_an_invite_opens_only_with_that_invites_code() {
    let code = InviteCode::generate();
    let recs = records(5);
    let bytes = write(
        &recs,
        CopySeal::Invite {
            ticket_hash: code.ticket().hash(),
        },
        CopyKey::for_invite(&code),
    );
    assert_eq!(read(&bytes, 64, CopyOpener::Invite(&code)).unwrap(), recs);
    assert!(read(&bytes, 64, CopyOpener::Invite(&InviteCode::generate())).is_err());
}

#[test]
fn a_backup_opens_only_with_the_recovery_key() {
    let code = crate::RecoveryCode::generate();
    let recovery = code.recovery_key();
    let key = CopyKey::generate();
    let sealed = key.seal_to(&recovery.public_key()).unwrap();
    let recs = records(3);
    let bytes = write(
        &recs,
        CopySeal::Recovery {
            recovery_key: recovery.public_key(),
            key: sealed,
        },
        key,
    );
    assert_eq!(
        read(
            &bytes,
            9,
            CopyOpener::Recovery(
                &crate::RecoveryCode::parse(&code.words())
                    .unwrap()
                    .recovery_key()
            )
        )
        .unwrap(),
        recs
    );
    assert!(read(
        &bytes,
        9,
        CopyOpener::Recovery(&crate::RecoveryCode::generate().recovery_key())
    )
    .is_err());
}

#[test]
fn every_way_a_copy_can_be_wrong_is_refused() {
    let jo = SealingSecretKey::generate();
    let recs = records(900);
    let (seal, key) = to_device(&jo);
    let good = write(&recs, seal, key);
    // Any byte changed, anywhere: the header's signature, or a chunk's seal, or the magic.
    for at in [0, 9, 40, 300, good.len() / 2, good.len() - 1] {
        let mut bad = good.clone();
        bad[at] ^= 1;
        assert!(
            read(&bad, 512, CopyOpener::Device(&jo)).is_err(),
            "byte {at}"
        );
    }
    // Cut short anywhere (at a chunk's end too): never whole.
    for cut in [10, 200, good.len() - 1, good.len() - 30] {
        assert!(
            read(&good[..cut], 512, CopyOpener::Device(&jo)).is_err(),
            "cut at {cut}"
        );
    }
    // A chunk dropped, or two swapped: the associated data names each chunk's place.
    let header_len = 12 + u32::from_be_bytes(good[8..12].try_into().unwrap()) as usize;
    let mut chunks = Vec::new();
    let mut at = header_len;
    while at < good.len() {
        let len = u32::from_be_bytes(good[at..at + 4].try_into().unwrap()) as usize;
        chunks.push(good[at..at + 4 + len].to_vec());
        at += 4 + len;
    }
    assert!(chunks.len() >= 3);
    let rebuild = |order: &[usize]| -> Vec<u8> {
        let mut b = good[..header_len].to_vec();
        for i in order {
            b.extend(&chunks[*i]);
        }
        b
    };
    let n = chunks.len();
    let mut swapped: Vec<usize> = (0..n).collect();
    swapped.swap(0, 1);
    assert!(read(&rebuild(&swapped), 512, CopyOpener::Device(&jo)).is_err());
    let dropped: Vec<usize> = (0..n).filter(|i| *i != 1).collect();
    assert!(read(&rebuild(&dropped), 512, CopyOpener::Device(&jo)).is_err());
    // Bytes after the last chunk.
    let mut extra = good.clone();
    extra.extend(&chunks[0]);
    assert!(read(&extra, 512, CopyOpener::Device(&jo)).is_err());
    // A header that is another household's, signed by a device that doesn't belong, or naming a list ahead.
    let mut r = CopyReader::new();
    r.feed(&good[..header_len]).unwrap();
    let h = r.header().unwrap().clone();
    assert!(check_header(&h, &HouseholdId::random(), &list()).is_err());
    let mut gone = list();
    gone.members[0].removed_at = Some(2);
    assert!(check_header(&h, &household(), &gone).is_err());
    let mut behind = list();
    behind.version = 2;
    assert!(check_header(&h, &household(), &behind).is_err());
    // The writer refuses to write other than what its header says.
    let mut plan = BodyPlan::new();
    plan.add(&recs[0].line().unwrap());
    let header = plan.header(
        household(),
        sams_phone(),
        at_now(),
        2,
        3,
        1,
        CopySeal::Invite {
            ticket_hash: InviteCode::generate().ticket().hash(),
        },
    );
    let mut w = CopyWriter::new(
        header.clone(),
        sams_phone(),
        &sam_key(),
        CopyKey::generate(),
    )
    .unwrap();
    assert!(w.push(&recs[0].line().unwrap()).is_ok());
    assert!(w.push(&recs[1].line().unwrap()).is_err());
    let w = CopyWriter::new(
        header.clone(),
        sams_phone(),
        &sam_key(),
        CopyKey::generate(),
    )
    .unwrap();
    assert!(w.finish().is_err());
    assert!(CopyWriter::new(header, DeviceId::random(), &sam_key(), CopyKey::generate()).is_err());
}

fn at_now() -> Moment {
    at("2026-12-03T08:00:00.000Z")
}

#[test]
fn bounds_on_what_comes_from_elsewhere() {
    // A header length past the limit, a chunk length past the limit, a line too long: refused, not held.
    let mut bad = COPY_MAGIC.to_vec();
    bad.extend(((MAX_COPY_HEADER + 1) as u32).to_be_bytes());
    assert!(CopyReader::new().feed(&bad).is_err());
    assert!(CopyReader::new().feed(b"NOTACOPY\0\0\0\x01x").is_err());
    let big = CopyRecord {
        entry: serde_json::json!({"x": "y".repeat(MAX_COPY_RECORD)}),
        mailbox: 1,
        stamp: at_now(),
    };
    assert!(big.line().is_err());
    let zero = CopyRecord {
        entry: serde_json::json!({}),
        mailbox: 0,
        stamp: at_now(),
    };
    assert!(zero.line().is_err());
}

#[test]
fn the_queue_drops_after_the_grace_or_the_limit_and_never_with_keep_everything() {
    let s = QueueSettings::default();
    let received = at("2026-12-01T00:00:00.000Z");
    let day = |d: i64| received.plus_millis(d * DAY_MS).unwrap();
    // Not stored by everyone: kept until the limit, then gone.
    assert!(!s.may_drop(received, None, false, day(29)));
    assert!(s.may_drop(received, None, false, day(30)));
    // Stored by everyone on day 2: gone three days later.
    assert!(!s.may_drop(received, Some(day(2)), false, day(4)));
    assert!(s.may_drop(received, Some(day(2)), false, day(5)));
    // Pinned by a waiting copy: kept, but never past the limit.
    assert!(!s.may_drop(received, Some(day(2)), true, day(10)));
    assert!(s.may_drop(received, Some(day(2)), true, day(30)));
    // Keep everything: never.
    assert!(!QueueSettings::keep_everything().may_drop(received, Some(day(2)), false, day(4000)));
}

#[test]
fn wake_addresses() {
    use crate::mailbox::wake_address_ok;
    assert!(wake_address_ok(""));
    assert!(wake_address_ok("https://wake.example/a/2f9c"));
    for bad in [
        "http://wake.example/a",
        "https://",
        "https:///x",
        "https://a b",
        "opaque-token",
        &format!("https://{}", "a".repeat(600)),
    ] {
        assert!(!wake_address_ok(bad), "{bad}");
    }
}

#[test]
fn a_hello_ground_for_one_nonces_digits_misses_another_nonces() {
    // Someone who photographed the code grinds a hello of their own whose digits match the real one's, for a nonce
    // they guess; the member device's fresh nonce makes the match chance again.
    let secret = b"the code's secret";
    let real = b"the real hello".to_vec();
    let guessed = [7u8; NEAR_NONCE_BYTES];
    let target = NearHello::confirmation(&real, secret, &guessed);
    let mut ground = None;
    for i in 0u64..20_000_000 {
        let candidate = format!("forged hello {i}").into_bytes();
        if NearHello::confirmation(&candidate, secret, &guessed) == target {
            ground = Some(candidate);
            break;
        }
    }
    let ground = ground.expect("six digits are found by grinding");
    // Every other nonce: the ground hello's digits match the real one's only by chance.
    let mut matched = 0;
    for k in 0u8..200 {
        let nonce = [k ^ 0x5a; NEAR_NONCE_BYTES];
        if nonce != guessed
            && NearHello::confirmation(&ground, secret, &nonce)
                == NearHello::confirmation(&real, secret, &nonce)
        {
            matched += 1;
        }
    }
    assert_eq!(matched, 0);
}

#[test]
fn recovery_signature_authenticates_backup_offline_and_across_removed_maker() {
    use crate::keys::RecoveryCode;

    let code = RecoveryCode::generate();
    let other_code = RecoveryCode::generate();
    let mut l = list();
    l.recovery = Some(code.public());

    let recs = records(3);
    let mut plan = BodyPlan::new();
    for r in &recs {
        plan.add(&r.line().unwrap());
    }
    let key = CopyKey::generate();
    let seal = CopySeal::Recovery {
        recovery_key: code.public().sealing_key,
        key: key.seal_to(&code.public().sealing_key).unwrap(),
    };
    let mut header = plan.header(
        household(),
        sams_phone(),
        at("2026-12-02T19:10:44.031Z"),
        4,
        l.version,
        l.key_number,
        seal,
    );
    header.sign_recovery(&code.signing_key()).unwrap();
    assert!(header.recovery_signature.is_some());

    let mut writer = CopyWriter::new(header, sams_phone(), &sam_key(), key).unwrap();
    let mut bytes = writer.start();
    for r in &recs {
        bytes.extend(writer.push(&r.line().unwrap()).unwrap());
    }
    bytes.extend(writer.finish().unwrap());

    let mut reader = CopyReader::new();
    reader.feed(&bytes).unwrap();
    let signed = reader.header().unwrap().clone();

    // Offline verification succeeds with ONLY the 24 words' public half, and rejects wrong words.
    verify_backup_offline(&signed, &code.public()).unwrap();
    assert!(verify_backup_offline(&signed, &other_code.public()).is_err());

    // Tampering with any header field invalidates recovery_signature.
    let mut tampered = signed.clone();
    tampered.body.position += 1;
    assert!(verify_backup_offline(&tampered, &code.public()).is_err());

    // If the making device is removed while the same recovery key remains in force, check_header still
    // accepts the backup via recovery_signature.
    let mut maker_removed = l.clone();
    maker_removed.members[0].removed_at = Some(5);
    check_header(&signed, &household(), &maker_removed).unwrap();

    // Once the recovery key rotates, check_header rejects the backup.
    let mut rotated = maker_removed.clone();
    rotated.recovery = Some(other_code.public());
    assert!(check_header(&signed, &household(), &rotated).is_err());
}
