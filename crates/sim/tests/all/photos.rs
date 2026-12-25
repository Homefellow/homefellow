//! Shared photo picks across phones, through the real mailbox: two parents picking the same photo apart make one
//! pick and one file, likes from two phones at once both count, taking a photo out of one collection keeps its file
//! for another while its last pick (or removing its collection) frees it on every phone, a picture someone shows
//! keeps it, and a proof over the limit is refused before anything is kept or sent.

use homefellow_core::photos::{file_ref_key, pick_id, PHOTO_PICK_MAX_BYTES};
use homefellow_core::{
    CoreError, KindFields, NewEntity, NewPhotoCollection, NewPhotoPick, Refusal, SaveOptions,
    SyncError,
};
use homefellow_protocol::RowId;
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

fn none() -> SaveOptions {
    SaveOptions::default()
}

/// A downscaled proof's bytes.
fn proof(n: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(37).wrapping_add(n))
        .collect()
}

/// Sam's phone and Jo's, both grown-ups', in step.
fn sam_and_jo(seed: u64) -> (Sim, SimDevice, SimDevice) {
    let mut sim = Sim::new(seed, 5);
    let (mut devices, _words) = family(&mut sim, &[("jo", true)]);
    let jo = devices.pop().unwrap();
    let sam = devices.pop().unwrap();
    (sim, sam, jo)
}

fn collection(d: &mut SimDevice, title: &str, kind: &str) -> RowId {
    d.dev()
        .store_mut()
        .add_photo_collection(
            &sam_p(),
            &NewPhotoCollection {
                title: title.into(),
                kind: Some(kind.into()),
                year: Some("2026".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id
}

fn live(d: &mut SimDevice, table: &str, id: &RowId) -> bool {
    row(d.dev().store(), table, id)
        .is_some_and(|r| r.get("gone") != &homefellow_protocol::Value::Bool(true))
}

#[test]
fn two_parents_picking_the_same_photo_apart_make_one_pick_and_one_file() {
    let (_sim, mut sam, mut jo) = sam_and_jo(61);
    let card = collection(&mut sam, "2026 holiday card picks", "holiday_card");
    settle(&mut [&mut sam, &mut jo]);
    // The same shot, shared to both phones, picked on each while neither has heard from the other.
    let lake = proof(1, 600_000);
    sam.wire.set_offline(true);
    jo.wire.set_offline(true);
    let a = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &card, &lake, &NewPhotoPick::default(), &none())
        .unwrap();
    let b = jo
        .dev()
        .add_photo_pick_file(
            &jo_p(),
            &card,
            &lake,
            &NewPhotoPick {
                caption: Some("At the lake".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let file = RowId::file(&lake);
    assert_eq!(a.id, b.id);
    assert_eq!(a.id, pick_id(&card, &file_ref_key(&file)));
    sam.wire.set_offline(false);
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);

    for d in [&mut sam, &mut jo] {
        let page = d.dev().store().photo_collection(&card).unwrap().unwrap();
        assert_eq!(page.picks.len(), 1, "one pick");
        assert_eq!(page.picks[0].file, Some(file.clone()));
        assert_eq!(page.picks[0].caption.as_deref(), Some("At the lake"));
        assert_eq!(
            d.dev().store().rows("file", false).unwrap().len(),
            1,
            "one file"
        );
    }
    // Either phone sends the proof; the mailbox keeps one, and both hold it.
    assert_eq!(sam.dev().send_files().unwrap().sent, vec![file.clone()]);
    jo.dev().send_files().unwrap();
    assert!(jo.dev().fetch_files().unwrap().failed.is_empty());
    assert_eq!(
        std::fs::read(jo.dev().file_path(&file).unwrap()).unwrap(),
        lake
    );
}

#[test]
fn likes_from_two_phones_at_once_both_count() {
    let (_sim, mut sam, mut jo) = sam_and_jo(62);
    let card = collection(&mut sam, "2026 holiday card picks", "holiday_card");
    let pick = sam
        .dev()
        .store_mut()
        .add_photo_pick(
            &sam_p(),
            &card,
            &NewPhotoPick {
                ref_key: Some("immich:3f2a-91".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    sam.wire.set_offline(true);
    jo.wire.set_offline(true);
    assert!(
        sam.dev()
            .store_mut()
            .toggle_photo_vote(&sam_p(), &pick, None, &none())
            .unwrap()
            .voted
    );
    assert!(
        jo.dev()
            .store_mut()
            .toggle_photo_vote(&jo_p(), &pick, None, &none())
            .unwrap()
            .voted
    );
    sam.wire.set_offline(false);
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        let page = d.dev().store().photo_collection(&card).unwrap().unwrap();
        assert_eq!(page.picks[0].votes, 2);
        assert_eq!(page.collection.vote_count, 2);
    }
    // Jo stops liking it while Sam, offline, likes it again: Sam's like still stands, Jo's is gone.
    sam.wire.set_offline(true);
    jo.dev()
        .store_mut()
        .toggle_photo_vote(&jo_p(), &pick, Some(false), &none())
        .unwrap();
    assert!(sam
        .dev()
        .store_mut()
        .toggle_photo_vote(&sam_p(), &pick, Some(true), &none())
        .unwrap()
        .done
        .entry
        .is_none());
    sam.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let page = sam.dev().store().photo_collection(&card).unwrap().unwrap();
    assert_eq!(page.picks[0].voters, vec![sam_p()]);
}

#[test]
fn a_proof_stays_while_another_collection_shows_it_and_goes_with_its_last_pick_on_every_phone() {
    let (_sim, mut sam, mut jo) = sam_and_jo(63);
    let card = collection(&mut sam, "2026 holiday card picks", "holiday_card");
    let frame = collection(&mut sam, "Kitchen frame", "frame");
    let porch = proof(2, 300_000);
    let file = RowId::file(&porch);
    let in_card = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &card, &porch, &NewPhotoPick::default(), &none())
        .unwrap()
        .id;
    let in_frame = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &frame, &porch, &NewPhotoPick::default(), &none())
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    sam.dev().send_files().unwrap();
    jo.dev().fetch_files().unwrap();
    assert!(jo.dev().file_path(&file).is_some());

    // Jo takes it out of the card picks.
    jo.dev()
        .store_mut()
        .remove_photo_pick(&jo_p(), &in_card, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        assert!(!live(d, "photos_pick", &in_card));
        assert!(live(d, "photos_pick", &in_frame));
        assert!(live(d, "file", &file), "the frame still shows it");
        // Letting go of gone files keeps it on the phone.
        d.dev().forget_gone_files().unwrap();
        assert!(d.dev().file_path(&file).is_some());
    }
    // And out of the frame too: nothing shows it now, so it goes with its last pick, on every phone.
    sam.dev()
        .store_mut()
        .remove_photo_pick(&sam_p(), &in_frame, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        assert!(!live(d, "file", &file));
        assert!(d
            .dev()
            .store()
            .photo_collection(&frame)
            .unwrap()
            .unwrap()
            .picks
            .is_empty());
        // Keeping in step lets go of gone files; asking again finds nothing more.
        d.dev().forget_gone_files().unwrap();
        assert!(d.dev().file_path(&file).is_none(), "freed on the phone");
    }
    // Picked again from its bytes: the same pick, and the file back.
    sam.dev()
        .add_photo_pick_file(&sam_p(), &frame, &porch, &NewPhotoPick::default(), &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert!(live(&mut jo, "photos_pick", &in_frame));
    assert!(live(&mut jo, "file", &file));
}

#[test]
fn removing_a_collection_lets_go_of_its_proofs_on_every_phone_but_keeps_a_picture_someone_shows() {
    let (_sim, mut sam, mut jo) = sam_and_jo(64);
    let card = collection(&mut sam, "2026 holiday card picks", "holiday_card");
    let porch = proof(3, 200_000);
    let face = proof(4, 200_000);
    let (porch_id, face_id) = (RowId::file(&porch), RowId::file(&face));
    for bytes in [&porch, &face] {
        sam.dev()
            .add_photo_pick_file(&sam_p(), &card, bytes, &NewPhotoPick::default(), &none())
            .unwrap();
    }
    // Cousin Lou's picture is the same photo as one of the picks.
    let lou = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Cousin Lou".into(),
                picture: None,
                fields: KindFields::Person(Default::default()),
            },
            &none(),
        )
        .unwrap()
        .id;
    sam.dev().set_photo(&sam_p(), &lou, &face, &none()).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    sam.dev().send_files().unwrap();
    jo.dev().fetch_files().unwrap();
    assert!(jo.dev().file_path(&porch_id).is_some() && jo.dev().file_path(&face_id).is_some());

    jo.dev()
        .store_mut()
        .remove_photo_collection(&jo_p(), &card, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        assert!(!live(d, "file", &porch_id), "only the card showed it");
        assert!(live(d, "file", &face_id), "Lou's picture shows it");
        d.dev().forget_gone_files().unwrap();
        assert!(d.dev().file_path(&porch_id).is_none());
        assert!(d.dev().file_path(&face_id).is_some());
    }

    // The card's picks are in a gone collection, so they no longer keep Lou's picture when Lou is deleted.
    sam.dev()
        .store_mut()
        .delete_entity(&sam_p(), &lou, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        assert!(!live(d, "file", &face_id));
        d.dev().forget_gone_files().unwrap();
        assert!(d.dev().file_path(&face_id).is_none());
    }
}

#[test]
fn a_proof_over_the_limit_is_refused_before_anything_is_kept_or_sent() {
    let (_sim, mut sam, mut jo) = sam_and_jo(64);
    let card = collection(&mut sam, "2026 holiday card picks", "holiday_card");
    settle(&mut [&mut sam, &mut jo]);
    let full_size = proof(3, PHOTO_PICK_MAX_BYTES + 1);
    let err = sam
        .dev()
        .add_photo_pick_file(
            &sam_p(),
            &card,
            &full_size,
            &NewPhotoPick::default(),
            &none(),
        )
        .unwrap_err();
    assert!(
        matches!(
            err,
            SyncError::Core(CoreError::Refused(Refusal::TooLong {
                field: "file",
                max: PHOTO_PICK_MAX_BYTES
            }))
        ),
        "{err:?}"
    );
    let file = RowId::file(&full_size);
    assert!(sam.dev().file_path(&file).is_none(), "nothing kept");
    assert!(row(sam.dev().store(), "file", &file).is_none());
    assert!(
        sam.dev().send_files().unwrap().sent.is_empty(),
        "nothing to send"
    );
    assert!(sam
        .dev()
        .store()
        .photo_collection(&card)
        .unwrap()
        .unwrap()
        .picks
        .is_empty());
    // One just within it is taken.
    let ok = proof(4, PHOTO_PICK_MAX_BYTES);
    sam.dev()
        .add_photo_pick_file(&sam_p(), &card, &ok, &NewPhotoPick::default(), &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
}

#[test]
fn repeating_a_duplicate_proof_after_another_phone_removed_it_does_not_add_it_back() {
    let (_sim, mut sam, mut jo) = sam_and_jo(671);
    let album = collection(&mut sam, "Lake trip", "collection");
    let lake = proof(17, 18_000);
    let pick = NewPhotoPick::default();
    let choice = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &album, &lake, &pick, &none())
        .unwrap()
        .id;
    let delivery = SaveOptions::token("duplicate-photo");
    let duplicate = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &album, &lake, &pick, &delivery)
        .unwrap();
    assert!(duplicate.entry.is_none() && !duplicate.repeated);
    settle(&mut [&mut sam, &mut jo]);
    jo.dev()
        .store_mut()
        .remove_photo_pick(&jo_p(), &choice, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let retry = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &album, &lake, &pick, &delivery)
        .unwrap();
    assert!(retry.repeated && retry.entry.is_none());
    assert_eq!(retry.id, choice);
    settle(&mut [&mut sam, &mut jo]);
    for phone in [&mut sam, &mut jo] {
        assert!(!live(phone, "photos_pick", &choice));
        assert!(phone
            .dev()
            .store()
            .photo_collection(&album)
            .unwrap()
            .unwrap()
            .picks
            .is_empty());
    }
}

#[test]
fn photo_review_merges_a_note_but_never_redirects_a_pending_file_to_a_frame() {
    use homefellow_core::{Field, PhotoCollectionChange, PhotoReview};
    let (_sim, mut sam, mut jo) = sam_and_jo(672);
    let card = collection(&mut sam, "Lake trip", "collection");
    settle(&mut [&mut sam, &mut jo]);
    let read = |phone: &mut SimDevice| {
        phone
            .dev()
            .store()
            .photo_collection(&card)
            .unwrap()
            .unwrap()
            .collection
    };
    let first = read(&mut sam);
    let original = PhotoReview {
        id: card.clone(),
        before: NewPhotoCollection {
            title: first.title.clone(),
            kind: Some(first.kind.clone()),
            year: first.year.clone(),
            ..Default::default()
        },
        revision: first.revision.clone(),
    };
    let proof_for = NewPhotoPick {
        destination: Some(first.destination.clone()),
        ..Default::default()
    };
    let note = PhotoCollectionChange {
        note: Field::Set("Choose a card".into()),
        review: Some(original.clone()),
        ..Default::default()
    };
    jo.dev()
        .store_mut()
        .change_photo_collection(&jo_p(), &card, &note, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(read(&mut sam).destination, first.destination);
    let title = PhotoCollectionChange {
        title: Field::Set("At the lake".into()),
        review: Some(original.clone()),
        ..Default::default()
    };
    let conflict = PhotoCollectionChange {
        note: Field::Clear,
        ..title.clone()
    };
    assert!(matches!(
        sam.dev()
            .store_mut()
            .change_photo_collection(&sam_p(), &card, &conflict, &none()),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    assert_eq!(read(&mut sam).title, first.title);
    let changed = sam
        .dev()
        .store_mut()
        .change_photo_collection(&sam_p(), &card, &title, &none())
        .unwrap();
    let after = read(&mut sam);
    assert_eq!(after.note.as_deref(), Some("Choose a card"));
    assert_ne!(after.destination, first.destination);
    sam.dev()
        .store_mut()
        .undo(changed.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(read(&mut jo).destination, first.destination);
    assert_eq!(read(&mut jo).note.as_deref(), Some("Choose a card"));

    let frame = PhotoCollectionChange {
        kind: Field::Set("frame".into()),
        review: Some(PhotoReview {
            revision: read(&mut jo).revision,
            ..original
        }),
        ..Default::default()
    };
    jo.dev()
        .store_mut()
        .change_photo_collection(&jo_p(), &card, &frame, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let picture = proof(32, 23000);
    let file = RowId::file(&picture);
    let stale = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &card, &picture, &proof_for, &none());
    assert!(matches!(
        stale,
        Err(SyncError::Core(CoreError::Refused(Refusal::RecordChanged)))
    ));
    assert!(sam.dev().file_path(&file).is_none());
    assert!(row(sam.dev().store(), "file", &file).is_none());
    assert!(sam.dev().send_files().unwrap().sent.is_empty());
    assert_eq!(read(&mut jo).pick_count, 0);

    let approved = read(&mut sam);
    let fresh = NewPhotoPick {
        destination: Some(approved.destination.clone()),
        ..Default::default()
    };
    let pick = sam
        .dev()
        .add_photo_pick_file(&sam_p(), &card, &picture, &fresh, &none())
        .unwrap();
    sam.dev()
        .add_photo_pick_file(&sam_p(), &card, &proof(33, 16000), &fresh, &none())
        .unwrap();
    let selected = read(&mut sam);
    assert_eq!(selected.pick_count, 2);
    assert_ne!(selected.revision, approved.revision);
    assert_eq!(selected.destination, approved.destination);
    settle(&mut [&mut sam, &mut jo]);
    jo.dev()
        .store_mut()
        .toggle_photo_vote(&jo_p(), &pick.id, Some(true), &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(read(&mut sam).revision, selected.revision);
    assert_eq!(read(&mut sam).vote_count, 1);
    let removed = sam
        .dev()
        .store_mut()
        .remove_photo_collection_if_current(&sam_p(), &card, Some(&selected.revision), &none())
        .unwrap();
    sam.dev()
        .store_mut()
        .undo(removed.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(read(&mut jo).revision, selected.revision);
    assert_eq!(read(&mut jo).vote_count, 1);
    agree(&mut [&mut sam, &mut jo]);
}
