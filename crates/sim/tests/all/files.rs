//! Files through real devices and the real mailbox: a photo as Sam's picture reaches Jo's phone; every step
//! stopped and done again; a wrong or cut-short file refused; files after a change of household key, for a device
//! that joins later.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use homefellow_core::home::{KindFields, NewEntity, PersonFields};
use homefellow_core::{
    fixed_mailbox, Device, Field, FileProblem, MemoryKeyStore, SaveOptions, StoreOptions,
    SyncError, MAX_FILE_BYTES,
};
use homefellow_protocol::mailbox::*;
use homefellow_protocol::{Mailbox, MailboxError, MemberList, Moment, RowId};
use homefellow_sim::{Sim, SimDevice, START};

use crate::common::*;

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn photo(n: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(n))
        .collect()
}

fn sams_entity(sam: &mut SimDevice) -> RowId {
    let me = NewEntity {
        name: "Sam".into(),
        picture: None,
        fields: KindFields::Person(PersonFields {
            role: Field::Set("adult".into()),
            ..Default::default()
        }),
    };
    sam.dev()
        .store_mut()
        .add_entity(&sam_p(), &me, &none())
        .unwrap()
        .id
}

fn household(seed: u64) -> (Sim, SimDevice, SimDevice) {
    let mut sim = Sim::new(seed, 3);
    let (mut devices, _) = family(&mut sim, &[("jo", true)]);
    let jo = devices.pop().unwrap();
    let sam = devices.pop().unwrap();
    (sim, sam, jo)
}

#[test]
fn only_the_reviewed_photo_reaches_the_other_device() {
    use homefellow_core::{CoreError, Refusal, StoredEvents};
    use homefellow_protocol::FullDate;

    let (_sim, mut sam, mut jo) = household(860);
    let me = sams_entity(&mut sam);
    settle(&mut [&mut sam, &mut jo]);
    let page = |phone: &mut SimDevice| {
        let store = phone.dev().store();
        store
            .entity_page(
                &me,
                FullDate::parse("2026-12-16").unwrap(),
                &StoredEvents(store),
            )
            .unwrap()
            .unwrap()
    };
    let initial = page(&mut sam);
    let earlier = photo(1, 700);
    let later = photo(2, 800);
    let first = jo
        .dev()
        .set_photo_if(
            &jo_p(),
            &me,
            &earlier,
            Some(&initial.edit_revision),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert!(matches!(
        sam.dev()
            .set_photo_if(&sam_p(), &me, &later, Some(&initial.edit_revision), &none()),
        Err(SyncError::Core(CoreError::Refused(Refusal::RecordChanged)))
    ));
    assert!(sam.dev().file_path(&RowId::file(&later)).is_none());
    assert!(sam.dev().send_files().unwrap().sent.is_empty());
    let reviewed = page(&mut sam);
    assert_eq!(reviewed.picture, Some(RowId::file(&earlier).to_text()));
    let token = SaveOptions::token("sam-portrait");
    let replace = |phone: &mut SimDevice| {
        phone
            .dev()
            .set_photo_if(&sam_p(), &me, &later, Some(&reviewed.edit_revision), &token)
            .unwrap()
    };
    let saved = replace(&mut sam);
    assert!(replace(&mut sam).repeated);
    assert_eq!(
        sam.dev().send_files().unwrap().sent,
        vec![RowId::file(&later)]
    );
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo).picture, Some(RowId::file(&later).to_text()));
    sam.dev()
        .store_mut()
        .undo(saved.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo).picture, reviewed.picture);
    jo.dev()
        .store_mut()
        .undo(first.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut sam).picture, None);
    agree(&mut [&mut sam, &mut jo]);
}

#[test]
fn a_photo_as_sams_picture_reaches_jos_phone() {
    let (_sim, mut sam, mut jo) = household(80);
    let me = sams_entity(&mut sam);
    let pic = photo(1, 300_000);
    let done = sam.dev().set_photo(&sam_p(), &me, &pic, &none()).unwrap();
    let file = RowId::file(&pic);
    assert_eq!(
        sam.dev()
            .store()
            .row("entity", &me)
            .unwrap()
            .unwrap()
            .get("picture")
            .as_text(),
        Some(file.to_text().as_str())
    );
    // Jo collects the row before Sam has sent the file: it's waiting.
    settle(&mut [&mut sam, &mut jo]);
    let early = jo.dev().fetch_files().unwrap();
    assert_eq!(early.waiting, vec![file.clone()]);
    let sent = sam.dev().send_files().unwrap();
    assert_eq!(sent.sent, vec![file.clone()]);
    assert!(
        sam.dev().send_files().unwrap().sent.is_empty(),
        "nothing left to send"
    );
    let got = jo.dev().fetch_files().unwrap();
    assert_eq!(got.fetched, vec![file.clone()]);
    let path = jo.dev().file_path(&file).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), pic);
    // Held now: nothing is fetched again, even with the mailbox out of reach.
    jo.wire.set_offline(true);
    assert_eq!(jo.dev().fetch_file(&file).unwrap(), path);
    assert!(jo.dev().fetch_files().unwrap().fetched.is_empty());
    jo.wire.set_offline(false);
    // One undo takes back the picture and the file's row together.
    sam.dev()
        .store_mut()
        .undo(done.entry.unwrap(), sam_p())
        .unwrap();
    assert!(sam.dev().store().row("file", &file).unwrap().is_none());
    assert_eq!(
        sam.dev()
            .store()
            .row("entity", &me)
            .unwrap()
            .unwrap()
            .get("picture"),
        &homefellow_protocol::Value::Null
    );
}

#[test]
fn every_step_stopped_and_done_again() {
    let (_sim, mut sam, mut jo) = household(81);
    let pic = photo(2, 50_000);
    let file = RowId::file(&pic);
    // Stopped after the file was written to the folder, before the row was saved: a leftover part file and the
    // whole file are there; adding again saves the row once.
    let dir = sam.dev().files_dir();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{file}.part")), b"half").unwrap();
    std::fs::write(dir.join(file.to_text()), &pic).unwrap();
    let a = sam
        .dev()
        .add_file(&sam_p(), &pic, "photo", &SaveOptions::token("photo-1"))
        .unwrap();
    assert!(a.entry.is_some());
    // The same command again, after a restart: saved once.
    sam.restart();
    let b = sam
        .dev()
        .add_file(&sam_p(), &pic, "photo", &SaveOptions::token("photo-1"))
        .unwrap();
    assert!(b.repeated);
    assert_eq!(a.entry, b.entry);
    // The same photo added again without the token: one file, no new entry.
    assert_eq!(
        sam.dev()
            .add_file(&sam_p(), &pic, " photo ", &none())
            .unwrap()
            .entry,
        None
    );
    let same_file = SaveOptions::token("already-here");
    let duplicate = sam
        .dev()
        .add_file(&sam_p(), &pic, "photo", &same_file)
        .unwrap();
    assert!(!duplicate.repeated && duplicate.entry.is_none());
    // Saved, not sent, and offline: it waits, across a restart.
    sam.wire.set_offline(true);
    assert_eq!(sam.dev().send_files().unwrap().waiting, vec![file.clone()]);
    sam.restart();
    sam.wire.set_offline(false);
    // The mailbox stores it and the answer is lost: still waiting; sending again is harmless.
    sam.wire.lose_answers(&[PutFile::PATH]);
    assert_eq!(sam.dev().send_files().unwrap().waiting, vec![file.clone()]);
    sam.wire.lose_answers(&[]);
    assert_eq!(sam.dev().send_files().unwrap().sent, vec![file.clone()]);
    // A late reply for the duplicate file mustn't queue another upload.
    sam.restart();
    let retry = sam
        .dev()
        .add_file(&sam_p(), &pic, "photo", &same_file)
        .unwrap();
    assert!(retry.repeated && retry.entry.is_none());
    assert_eq!(retry.id, file);
    assert!(sam.dev().send_files().unwrap().sent.is_empty());
    // Jo's fetch loses its answer, stops, restarts with a part file left over, and fetches it whole.
    settle(&mut [&mut sam, &mut jo]);
    jo.wire.lose_answers(&[GetFile::PATH]);
    assert_eq!(jo.dev().fetch_files().unwrap().waiting, vec![file.clone()]);
    jo.restart();
    jo.wire.lose_answers(&[]);
    let jdir = jo.dev().files_dir();
    std::fs::create_dir_all(&jdir).unwrap();
    std::fs::write(jdir.join(format!("{file}.part")), b"partial bytes").unwrap();
    assert_eq!(jo.dev().fetch_files().unwrap().fetched, vec![file.clone()]);
    assert_eq!(
        std::fs::read(jo.dev().file_path(&file).unwrap()).unwrap(),
        pic
    );
    agree(&mut [&mut sam, &mut jo]);
}

#[test]
fn files_refused_by_size_and_kind() {
    let (_sim, mut sam, _jo) = household(82);
    let refused = |r: Result<homefellow_core::Done, SyncError>| match r {
        Err(SyncError::File(p)) => p,
        other => panic!("expected a file refusal, got {other:?}"),
    };
    assert_eq!(
        refused(sam.dev().add_file(&sam_p(), &[], "photo", &none())),
        FileProblem::Empty
    );
    assert_eq!(
        refused(
            sam.dev()
                .add_file(&sam_p(), &vec![0; MAX_FILE_BYTES + 1], "photo", &none())
        ),
        FileProblem::TooLarge {
            limit: MAX_FILE_BYTES
        }
    );
    assert_eq!(
        refused(sam.dev().add_file(&sam_p(), b"x", " ", &none())),
        FileProblem::BadKind
    );
    assert_eq!(
        refused(sam.dev().add_file(&sam_p(), b"x", &"k".repeat(65), &none())),
        FileProblem::BadKind
    );
    // A file taken out of the folder before it was sent can't be sent.
    sam.dev()
        .add_file(&sam_p(), b"gone soon", "photo", &none())
        .unwrap();
    std::fs::remove_file(
        sam.dev()
            .files_dir()
            .join(RowId::file(b"gone soon").to_text()),
    )
    .unwrap();
    assert_eq!(
        sam.dev().send_files().unwrap().failed,
        vec![(RowId::file(b"gone soon"), FileProblem::NotHeld)]
    );
}

/// What a mailbox in the middle does to the files it hands back.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spoil {
    Nothing,
    CutShort,
    OtherFile,
    Swollen,
}

/// The real mailbox, behind a middle that can spoil files on the way back.
struct Middle {
    inner: Arc<homefellow_sim::queue::Service>,
    spoil: Mutex<Spoil>,
    last_file: Mutex<Option<SealedFile>>,
}

impl Mailbox for Middle {
    fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
        self.inner.start(r)
    }
    fn join(&self, r: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        self.inner.join(r)
    }
    fn leave_invite(&self, r: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        self.inner.leave_invite(r)
    }
    fn remove_device(&self, r: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        self.inner.remove_device(r)
    }
    fn read_members(&self, r: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        self.inner.read_members(r)
    }
    fn collect_keys(&self, r: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        self.inner.collect_keys(r)
    }
    fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        self.inner.send_bundle(r)
    }
    fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        self.inner.collect(r)
    }
    fn put_file(&self, r: &Authed<PutFile>) -> Result<Done, MailboxError> {
        self.inner.put_file(r)
    }
    fn get_file(&self, r: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        let mut f = self.inner.get_file(r)?;
        let spoil = *self.spoil.lock().unwrap();
        let previous = self.last_file.lock().unwrap().replace(f.clone());
        match spoil {
            Spoil::Nothing => {}
            Spoil::CutShort => {
                let n = f.sealed.len() / 2;
                f.sealed.truncate(n);
            }
            Spoil::OtherFile => f = previous.expect("a file fetched before"),
            Spoil::Swollen => f.sealed.extend(std::iter::repeat_n(0, 1000)),
        }
        Ok(f)
    }
    fn set_wake(&self, r: &Authed<SetWake>) -> Result<Done, MailboxError> {
        self.inner.set_wake(r)
    }
    fn set_recovery(&self, r: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        self.inner.set_recovery(r)
    }
    fn lookup_recovery(&self, r: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        self.inner.lookup_recovery(r)
    }
    fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        self.inner.use_recovery(r)
    }
}

/// A device that joins through the middle, on the sim's clock.
fn join_through(sim: &Sim, middle: Arc<Middle>, invite: &str, name: &str) -> Device {
    let tick = Arc::new(AtomicI64::new(0));
    let base = sim.now().as_millis().max(START);
    let options = StoreOptions {
        rules_version: homefellow_protocol::RULES_VERSION,
        now: Arc::new(move || {
            Moment::from_millis(base + tick.fetch_add(1, Ordering::SeqCst)).unwrap()
        }),
    };
    let path = sim.dir().join(format!("{name}.sqlite"));
    let mut d = Device::open(
        &path,
        options,
        Box::new(MemoryKeyStore::new()),
        fixed_mailbox(middle),
    )
    .unwrap();
    d.join(invite, name, None.into()).unwrap();
    d
}

#[test]
fn a_wrong_or_cut_short_file_is_refused() {
    let (sim, mut sam, _jo) = household(83);
    let first = photo(3, 4000);
    let second = photo(4, 4000);
    sam.dev()
        .add_file(&sam_p(), &first, "photo", &none())
        .unwrap();
    sam.dev()
        .add_file(&sam_p(), &second, "photo", &none())
        .unwrap();
    sam.dev().send_files().unwrap();
    sam.dev().sync().unwrap();
    let middle = Arc::new(Middle {
        inner: sim.mailbox.clone(),
        spoil: Mutex::new(Spoil::Nothing),
        last_file: Mutex::new(None),
    });
    let invite = sam.dev().invite(true).unwrap().to_text();
    let mut nora = join_through(&sim, middle.clone(), &invite, "nora");
    nora.sync().unwrap();
    let (a, b) = (RowId::file(&first), RowId::file(&second));
    nora.fetch_file(&a).unwrap();
    for (spoil, want) in [
        (Spoil::CutShort, FileProblem::Damaged),
        (Spoil::OtherFile, FileProblem::Damaged),
        (
            Spoil::Swollen,
            FileProblem::TooLarge {
                limit: MAX_FILE_BYTES,
            },
        ),
    ] {
        // Fetch `a` again, untouched, so the middle's last file is `a`: "the other file" is `a` sealed.
        *middle.spoil.lock().unwrap() = Spoil::Nothing;
        std::fs::remove_file(nora.file_path(&a).unwrap()).unwrap();
        nora.fetch_file(&a).unwrap();
        *middle.spoil.lock().unwrap() = spoil;
        match nora.fetch_file(&b) {
            Err(SyncError::File(p)) => assert!(p == want, "spoiled {p:?}"),
            other => panic!("expected {want:?}, got {other:?}"),
        }
        assert!(
            nora.file_path(&b).is_none(),
            "nothing kept from a spoiled file"
        );
    }
    *middle.spoil.lock().unwrap() = Spoil::Nothing;
    nora.fetch_file(&b).unwrap();
    assert_eq!(std::fs::read(nora.file_path(&b).unwrap()).unwrap(), second);
}

#[test]
fn files_after_a_change_of_key_and_for_a_device_that_joins_later() {
    let (mut sim, mut sam, mut jo) = household(84);
    let before = photo(5, 2000);
    sam.dev()
        .add_file(&sam_p(), &before, "photo", &none())
        .unwrap();
    sam.dev().send_files().unwrap();
    // A third device joins and is removed: the household key moves to 2.
    let invite = sam.dev().invite(true).unwrap().to_text();
    let mut eli = sim.device("eli");
    eli.dev().join(&invite, "eli", None.into()).unwrap();
    settle(&mut [&mut sam, &mut jo, &mut eli]);
    let eli_id = eli.dev().device_id().unwrap();
    sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(jo.dev().members().unwrap().unwrap().key_number, 2);
    // A photo added after the change is sealed with key 2, at the address key 1 makes.
    let after = photo(6, 2000);
    jo.dev()
        .add_file(&jo_p(), &after, "photo", &none())
        .unwrap();
    assert_eq!(jo.dev().send_files().unwrap().sent.len(), 1);
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        sam.dev().fetch_files().unwrap().fetched,
        vec![RowId::file(&after)]
    );
    // Nora joins now: her welcome package holds every key, so she opens both, the one sealed under key 1 too.
    let invite = sam.dev().invite(true).unwrap().to_text();
    let mut nora = sim.device("nora");
    nora.dev().join(&invite, "nora", None.into()).unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora]);
    let mut fetched = nora.dev().fetch_files().unwrap().fetched;
    fetched.sort();
    let mut want = vec![RowId::file(&before), RowId::file(&after)];
    want.sort();
    assert_eq!(fetched, want);
    // The removed device can't fetch anything.
    assert!(eli.dev().fetch_file(&RowId::file(&after)).is_err());
}

#[test]
fn one_lost_or_damaged_file_doesnt_stop_the_others() {
    // The reviewer's case: the file with the lower id leaves Sam's folder; the other must still reach Jo.
    let (_sim, mut sam, mut jo) = household(85);
    let f1: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
    let f2: Vec<u8> = (0..6000u32).map(|i| (i % 241) as u8).collect();
    let f3 = photo(9, 7000);
    let (i1, i2, i3) = (RowId::file(&f1), RowId::file(&f2), RowId::file(&f3));
    for f in [&f1, &f2, &f3] {
        sam.dev().add_file(&sam_p(), f, "photo", &none()).unwrap();
    }
    settle(&mut [&mut sam, &mut jo]);
    let mut ids = [i1.clone(), i2.clone(), i3.clone()];
    ids.sort();
    let (lost, damaged, kept) = (ids[0].clone(), ids[1].clone(), ids[2].clone());
    let dir = sam.dev().files_dir();
    std::fs::remove_file(dir.join(lost.to_text())).unwrap();
    // A held file damaged on disk isn't sent as if it were the file named.
    std::fs::write(dir.join(damaged.to_text()), b"not the photo").unwrap();
    let r = sam.dev().send_files().unwrap();
    assert_eq!(r.sent, vec![kept.clone()]);
    let mut failed = r.failed.clone();
    failed.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        failed,
        vec![
            (lost.clone(), FileProblem::NotHeld),
            (damaged.clone(), FileProblem::Damaged)
        ]
    );
    // Tried again next time, and reported again; the kept one isn't sent twice.
    let again = sam.dev().send_files().unwrap();
    assert!(again.sent.is_empty());
    assert_eq!(again.failed.len(), 2);
    // Added again from the original, the lost one is sent.
    let original = if lost == i1 {
        f1.clone()
    } else if lost == i2 {
        f2.clone()
    } else {
        f3.clone()
    };
    sam.dev()
        .add_file(&sam_p(), &original, "photo", &none())
        .unwrap();
    assert_eq!(sam.dev().send_files().unwrap().sent, vec![lost.clone()]);
    // Jo fetches what's there; the damaged one isn't at the mailbox, so it waits.
    let got = jo.dev().fetch_files().unwrap();
    let mut fetched = got.fetched.clone();
    fetched.sort();
    let mut want = vec![lost.clone(), kept.clone()];
    want.sort();
    assert_eq!(fetched, want);
    assert_eq!(got.waiting, vec![damaged.clone()]);
    // A held file damaged in Jo's folder is fetched again, not handed over as it is.
    let jdir = jo.dev().files_dir();
    std::fs::write(jdir.join(kept.to_text()), b"bit rot").unwrap();
    let p = jo.dev().fetch_file(&kept).unwrap();
    let kept_bytes = if kept == i1 {
        &f1
    } else if kept == i2 {
        &f2
    } else {
        &f3
    };
    assert_eq!(&std::fs::read(p).unwrap(), kept_bytes);
}

#[test]
fn a_spoiled_file_doesnt_stop_the_others_being_fetched() {
    let (sim, mut sam, _jo) = household(86);
    let pics: Vec<Vec<u8>> = (0..3).map(|n| photo(20 + n, 3000)).collect();
    for p in &pics {
        sam.dev().add_file(&sam_p(), p, "photo", &none()).unwrap();
    }
    sam.dev().send_files().unwrap();
    sam.dev().sync().unwrap();
    let middle = Arc::new(Middle {
        inner: sim.mailbox.clone(),
        spoil: Mutex::new(Spoil::CutShort),
        last_file: Mutex::new(None),
    });
    let invite = sam.dev().invite(true).unwrap().to_text();
    let mut nora = join_through(&sim, middle.clone(), &invite, "nora2");
    nora.sync().unwrap();
    // Every file comes back spoiled: each is a typed failure, none stops the rest, and nothing is kept.
    let r = nora.fetch_files().unwrap();
    assert_eq!(r.failed.len(), 3);
    assert!(r.failed.iter().all(|(_, p)| *p == FileProblem::Damaged));
    assert!(r.fetched.is_empty());
    // Tried again later, through an honest line, they arrive.
    *middle.spoil.lock().unwrap() = Spoil::Nothing;
    assert_eq!(nora.fetch_files().unwrap().fetched.len(), 3);
}
