//! The review of the app's side of copies: the core's parts. Photos owed go down by any route; the kept recovery
//! key is touched only by a current adult's device, and used only with the person's word that the phone is a
//! grown-up's; a transfer is bounded before it is read; after a failed transfer both sides can tell whether the
//! device joined; the words-changed notice says why.

use homefellow_core::keys::KeyItem;
use homefellow_core::{KeyStore, Person, SaveOptions, SyncError};
use homefellow_protocol::RowId;
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

fn household(d: &mut SimDevice) -> homefellow_protocol::HouseholdId {
    d.dev().household().unwrap().unwrap()
}

fn photo(sam: &mut SimDevice, n: u8) -> RowId {
    let pic: Vec<u8> = (0..20_000u32).map(|i| (i % 239) as u8 ^ n).collect();
    let me = homefellow_core::home::NewEntity {
        name: format!("Biscuit {n}"),
        picture: None,
        fields: homefellow_core::home::KindFields::Animal(Default::default()),
    };
    let e = sam
        .dev()
        .store_mut()
        .add_entity(&sam_p(), &me, &SaveOptions::default())
        .unwrap()
        .id;
    sam.dev()
        .set_photo(&sam_p(), &e, &pic, &SaveOptions::default())
        .unwrap();
    RowId::file(&pic)
}

/// 2: owed photos go down when they come from the mailbox; a device that belongs asks for "the rest" side by
/// side, with no admission.
#[test]
fn files_owed_go_down_by_any_route_and_the_rest_comes_side_by_side() {
    let mut sim = Sim::new(31, 4);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let a = photo(sam, 1);
    let b = photo(sam, 2);
    sam.dev().send_files().unwrap();
    settle(&mut [sam]);
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", b"s").unwrap();
    let file = sim.dir().join("n.copy");
    let adm = sam.dev().admit_near(&hello, b"s", true, &file).unwrap();
    nora.dev()
        .join_near(
            &adm.invite_sealed.unwrap(),
            &file,
            "Nora's iPad",
            Person::Later,
        )
        .unwrap();
    assert_eq!(nora.dev().files_owed().unwrap().len(), 2);
    // One comes from the mailbox: owed goes down.
    nora.dev().fetch_file(&a).unwrap();
    assert_eq!(nora.dev().files_owed().unwrap(), vec![b.clone()]);
    // The rest, side by side, from a device that belongs, with no admission.
    let rest = nora.dev().missing_files().unwrap();
    assert_eq!(rest, vec![b.clone()]);
    let handed = sam.dev().near_files(&rest, &sim.dir()).unwrap();
    nora.dev().take_near_file(&handed.files[0].path).unwrap();
    assert!(nora.dev().files_owed().unwrap().is_empty());
    assert!(nora.dev().missing_files().unwrap().is_empty());
}

/// 3: only a current adult's device writes the kept key; a child's never does, even seeing it; a kept key never
/// makes an adult's device without the person's word; "follows" is what the app reported.
#[test]
fn the_kept_key_is_touched_only_by_a_current_adults_device() {
    let mut sim = Sim::new(32, 4);
    let (mut d, _) = family(&mut sim, &[("eli", false)]);
    let [sam, eli] = &mut d[..] else {
        unreachable!()
    };
    let h = household(sam);
    // Eli's iPad, on a parent's account, sees Sam's item through the keychain.
    let item = sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    eli.keys.put(KeyItem::RecoveryKey, &item).unwrap();
    sam.dev().set_recovery().unwrap();
    sam.dev().recovery_shown().unwrap();
    settle(&mut [sam, eli]);
    assert_eq!(
        eli.keys.get(KeyItem::RecoveryKey).unwrap().unwrap(),
        item,
        "a child's device never changes it"
    );
    // A kept key never makes an adult's device without the person's own answer.
    let mut new = sim.device("new");
    new.keys
        .put(
            KeyItem::RecoveryKey,
            &sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap(),
        )
        .unwrap();
    assert!(matches!(
        new.dev()
            .recover_with_kept_key(ADDRESS, h, "x", Person::Later, false),
        Err(SyncError::NotAdult)
    ));
    // Follows: only what the app reported.
    assert_eq!(sam.dev().recovery_key_follows().unwrap(), None);
    sam.dev().set_key_sync(false).unwrap();
    assert_eq!(sam.dev().recovery_key_follows().unwrap(), Some(false));
    sam.dev().set_key_sync(true).unwrap();
    assert_eq!(sam.dev().recovery_key_follows().unwrap(), Some(true));
}

/// 3: a removed adult's device leaves the kept item alone (the person's other devices share it).
#[test]
fn a_removed_device_never_writes_the_kept_key() {
    let mut sim = Sim::new(33, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let before = sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    let s = sam.dev().device_id().unwrap();
    jo.dev().remove_device(s, Some(jo_p())).unwrap();
    settle(&mut [jo]);
    let _ = sam.dev().sync();
    assert_eq!(sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap(), before);
    // Removing itself (handing over to a new phone) leaves it too.
    let mut sim = Sim::new(34, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, _jo] = &mut d[..] else {
        unreachable!()
    };
    let before = sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    let s = sam.dev().device_id().unwrap();
    sam.dev().remove_device(s, Some(sam_p())).unwrap();
    assert_eq!(sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap(), before);
}

/// 4: the caps are known before anything is written, and a copy past them is refused before it's read.
#[test]
fn a_transfer_past_the_cap_is_refused_before_it_is_read() {
    let mut sim = Sim::new(35, 4);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let limits = homefellow_core::CopyLimits::get();
    assert_eq!(limits.copy_bytes, homefellow_protocol::copy::MAX_COPY_BYTES);
    assert!(limits.file_bytes > homefellow_core::MAX_FILE_BYTES as u64);
    let hello = sam.dev().near_hello("Sam's iPhone", b"s").unwrap();
    let _ = hello;
    let huge = sim.dir().join("huge.copy");
    std::fs::File::create(&huge)
        .unwrap()
        .set_len(limits.copy_bytes + 1)
        .unwrap();
    let started = std::time::Instant::now();
    assert!(matches!(
        sam.dev().load_near(&huge),
        Err(SyncError::Core(_))
    ));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "refused without reading it"
    );
    assert!(!huge.exists(), "and deleted");
}

/// 5: after a failed transfer, both sides can say whether the device joined.
#[test]
fn after_a_failed_transfer_both_sides_know_whether_the_device_joined() {
    let mut sim = Sim::new(36, 4);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let mut nora = sim.device("nora");
    let hello = nora.dev().near_hello("Nora's iPad", b"s").unwrap();
    let check = sam.dev().near_check(&hello, b"s").unwrap();
    let file = sim.dir().join("n.copy");
    let adm = sam.dev().admit_near(&hello, b"s", true, &file).unwrap();
    assert!(!sam.dev().near_joined(check.device).unwrap());
    assert!(!nora.dev().near_am_i_in().unwrap());
    // The copy file is damaged on the way: the device joins all the same.
    let mut bytes = std::fs::read(&file).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 1;
    std::fs::write(&file, &bytes).unwrap();
    let _ = nora.dev().join_near(
        &adm.invite_sealed.unwrap(),
        &file,
        "Nora's iPad",
        Person::Later,
    );
    assert!(nora.dev().near_am_i_in().unwrap());
    assert!(
        sam.dev().near_joined(check.device).unwrap(),
        "the member device never says it wasn't added when it was"
    );
    // A hash the carrier needn't work out itself.
    let other = sim.dir().join("o.copy");
    std::fs::write(&other, b"some bytes").unwrap();
    let (len, sha) = homefellow_core::Device::copy_hash(&other).unwrap();
    assert_eq!(len, 10);
    assert_eq!(sha.len(), 64);
}

/// 6: the words-changed notice says why: a phone removed (which), or new words chosen (by whom).
#[test]
fn the_words_changed_notice_says_why() {
    let mut sim = Sim::new(37, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true), ("kim", true)]);
    let [sam, jo, kim] = &mut d[..] else {
        unreachable!()
    };
    jo.dev().set_recovery().unwrap();
    jo.dev().recovery_shown().unwrap();
    settle(&mut [sam, jo, kim]);
    let c = sam
        .dev()
        .recovery_words_change()
        .unwrap()
        .expect("a notice");
    assert!(!c.removed);
    assert_eq!(c.device, jo.dev().device_id().unwrap());
    sam.dev().recovery_change_seen().unwrap();
    assert!(sam.dev().recovery_words_change().unwrap().is_none());
    let k = kim.dev().device_id().unwrap();
    jo.dev().remove_device(k, Some(jo_p())).unwrap();
    settle(&mut [sam, jo]);
    let c = sam
        .dev()
        .recovery_words_change()
        .unwrap()
        .expect("a notice");
    assert!(c.removed, "{c:?}");
    assert_eq!(c.device, k);
    assert_eq!(c.name.as_deref(), Some("kim"));
}
