//! The family address book across phones, through the real mailbox: two phones importing the same CSV make the
//! same rows, a large import travels in entries and bundles that each fit, importing again sends nothing, tags
//! added on two phones at once both stand, a household removed on one phone isn't brought back by another's
//! import unless asked, and deleting a person unlinks their households (and takes their photo likes) on every phone,
//! even a link or a like saved on a phone that hadn't heard of the deletion.

use homefellow_core::contacts::{import_id, tag_id};
use homefellow_core::contacts_csv::RowStatus;
use homefellow_core::{
    ContactsFilter, CsvImport, KindFields, NewContact, NewEntity, NewPhotoCollection, NewPhotoPick,
    SaveOptions,
};
use homefellow_protocol::{Bundle, DeviceSigningKey, HouseholdId, HouseholdKey, MAX_BUNDLE_BYTES};
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn import(csv: &str) -> CsvImport {
    CsvImport {
        csv: csv.into(),
        ..Default::default()
    }
}

const CSV: &str = "Family,Greeting,Street,Apt,City,State,Zip,Tags\r\n\
The Miller Family,Alex & Priya,12 Oak St,,Springfield,IL,62704,family; holiday_cards\r\n\
Aunt Sarah,Sarah,\"400 Lake Shore Dr, Unit 9\",,Chicago,IL,60611,family\r\n\
The Okafors,,77 Elm Ave,Apt 2B,Evanston,IL,60201,neighbors\r\n";

/// Sam's phone and Jo's, both grown-ups', in step.
fn sam_and_jo(seed: u64) -> (Sim, SimDevice, SimDevice) {
    let mut sim = Sim::new(seed, 5);
    let (mut devices, _words) = family(&mut sim, &[("jo", true)]);
    let jo = devices.pop().unwrap();
    let sam = devices.pop().unwrap();
    (sim, sam, jo)
}

fn ids(d: &mut SimDevice) -> Vec<String> {
    d.dev()
        .store()
        .contacts_list(&ContactsFilter::default())
        .unwrap()
        .into_iter()
        .map(|c| c.id.to_text())
        .collect()
}

fn unsent(d: &mut SimDevice) -> usize {
    d.dev().store().unsent().unwrap().len()
}

#[test]
fn two_phones_importing_the_same_file_apart_make_the_same_rows() {
    let (_sim, mut sam, mut jo) = sam_and_jo(41);
    // Both offline, so neither has seen the other's import.
    sam.wire.set_offline(true);
    jo.wire.set_offline(true);
    let a = sam
        .dev()
        .store_mut()
        .contacts_import_csv(&sam_p(), &import(CSV), &none())
        .unwrap();
    let b = jo
        .dev()
        .store_mut()
        .contacts_import_csv(&jo_p(), &import(CSV), &none())
        .unwrap();
    assert_eq!((a.added, b.added), (3, 3));
    sam.wire.set_offline(false);
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);

    let mut want = vec![
        import_id("Aunt Sarah", "60611").to_text(),
        import_id("The Miller Family", "62704").to_text(),
        import_id("The Okafors", "60201").to_text(),
    ];
    want.sort();
    let mut got = ids(&mut jo);
    got.sort();
    assert_eq!(got, want, "one row each, made the same on both phones");
    let millers = import_id("The Miller Family", "62704");
    let c = sam.dev().store().contact_get(&millers).unwrap().unwrap();
    assert_eq!(c.greeting.as_deref(), Some("Alex & Priya"));
    assert_eq!(c.tags, ["family", "holiday_cards"]);
    assert!(row(
        sam.dev().store(),
        "contacts_tag",
        &tag_id(&millers, "holiday_cards")
    )
    .is_some());
}

/// Whether an entry fits a bundle on its own: sealed as one, as a device sends it.
fn fits_a_bundle(e: &homefellow_protocol::Entry) -> bool {
    let key = HouseholdKey::generate(1);
    let signing = DeviceSigningKey::generate();
    Bundle::seal_all(
        HouseholdId::random(),
        std::slice::from_ref(e),
        &key,
        e.device,
        &signing,
    )
    .is_ok_and(|b| b.len() == 1)
}

/// A file of `n` households, each with a long note.
fn big_csv(n: usize) -> String {
    let mut csv = String::from("Name,Address 1,Address 2,City,State,Zip,Notes,Tags\n");
    for i in 0..n {
        csv.push_str(&format!(
            "The Family {i:04},{i} Maple Rd,,Riverton,IL,{:05},\"{}\",friends\n",
            60000 + i,
            format!("Met at the lake, year {i}. ").repeat(12)
        ));
    }
    csv
}

#[test]
fn a_large_import_travels_in_entries_and_bundles_that_each_fit_and_arrives_whole() {
    let (sim, mut sam, mut jo) = sam_and_jo(42);
    let csv = big_csv(300);
    assert!(csv.len() > 100 * 1024, "{} bytes", csv.len());
    let before = sim.bundles().len();
    let mut big = import(&csv);
    big.year = Some("2026".into());
    big.default_tag = Some("holiday_cards".into());
    let done = sam
        .dev()
        .store_mut()
        .contacts_import_csv(&sam_p(), &big, &none())
        .unwrap();
    assert_eq!(done.added, 300);
    assert!(
        done.entries.len() > 1,
        "one transaction, several entries: {}",
        done.entries.len()
    );
    for id in &done.entries {
        let e = sam.dev().store().entry(id).unwrap().unwrap();
        assert!(fits_a_bundle(&e), "entry of {} changes", e.changes.len());
    }
    // Sent through the mailbox, sealed as a device seals them: more than one bundle, each within the limit.
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let sent = &sim.bundles()[before..];
    let me = sam.dev().device_id().unwrap();
    let mine: Vec<&Bundle> = sent.iter().filter(|b| b.device == me).collect();
    assert!(mine.len() > 1, "{} bundles", mine.len());
    for b in &mine {
        assert!(b.to_bytes().unwrap().len() <= MAX_BUNDLE_BYTES);
    }
    let list = jo
        .dev()
        .store()
        .contacts_list(&ContactsFilter {
            year: Some("2026".into()),
            tag: Some("holiday_cards".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(list.len(), 300);
}

#[test]
fn importing_the_same_file_again_records_and_sends_nothing() {
    let (_sim, mut sam, mut jo) = sam_and_jo(43);
    let mut with = import(&big_csv(60));
    with.default_tag = Some("holiday_cards".into());
    with.year = Some("2026".into());
    sam.dev()
        .store_mut()
        .contacts_import_csv(&sam_p(), &with, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let snapshot = sam.snapshot();
    for (d, who) in [(&mut sam, sam_p()), (&mut jo, jo_p())] {
        let preview = d.dev().store().contacts_preview_csv(&with).unwrap();
        assert_eq!(preview.counts.unchanged, 60);
        let again = d
            .dev()
            .store_mut()
            .contacts_import_csv(&who, &with, &none())
            .unwrap();
        assert!(again.entries.is_empty());
        assert_eq!(unsent(d), 0);
    }
    let reports = settle(&mut [&mut sam, &mut jo]);
    assert!(reports.iter().all(|r| r.sent.is_empty()));
    assert_eq!(sam.snapshot(), snapshot);
}

#[test]
fn tags_added_on_two_phones_at_once_both_stand() {
    let (_sim, mut sam, mut jo) = sam_and_jo(44);
    let okafors = sam
        .dev()
        .store_mut()
        .add_contact(
            &sam_p(),
            &NewContact {
                label: "The Okafors".into(),
                postal_code: Some("60201".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    sam.dev()
        .store_mut()
        .set_contact_tags(&sam_p(), &okafors, &["holiday_cards".into()], &none())
        .unwrap();
    jo.dev()
        .store_mut()
        .set_contact_tags(&jo_p(), &okafors, &["neighbors".into()], &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        let c = d.dev().store().contact_get(&okafors).unwrap().unwrap();
        assert_eq!(c.tags, ["holiday_cards", "neighbors"], "{}", d.name);
    }
    // One phone taking a tag off takes off only that one.
    jo.dev()
        .store_mut()
        .set_contact_tags(&jo_p(), &okafors, &["neighbors".into()], &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let c = sam.dev().store().contact_get(&okafors).unwrap().unwrap();
    assert_eq!(c.tags, ["neighbors"]);
}

#[test]
fn a_household_removed_on_one_phone_is_not_brought_back_by_anothers_import_unless_asked() {
    let (_sim, mut sam, mut jo) = sam_and_jo(45);
    sam.dev()
        .store_mut()
        .contacts_import_csv(&sam_p(), &import(CSV), &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let millers = import_id("The Miller Family", "62704");
    sam.dev()
        .store_mut()
        .remove_contact(&sam_p(), &millers, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);

    let preview = jo.dev().store().contacts_preview_csv(&import(CSV)).unwrap();
    let row = preview
        .rows
        .iter()
        .find(|r| r.id.as_ref() == Some(&millers))
        .unwrap();
    assert_eq!(row.status, RowStatus::PreviouslyRemoved);
    let done = jo
        .dev()
        .store_mut()
        .contacts_import_csv(&jo_p(), &import(CSV), &none())
        .unwrap();
    assert_eq!(done.previously_removed, 1);
    assert!(done.entries.is_empty());
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        assert!(d.dev().store().contact_get(&millers).unwrap().is_none());
        assert_eq!(ids(d).len(), 2);
    }

    // Asked to, Jo's import brings it back, tags and all, on both phones.
    let mut restore = import(CSV);
    restore.restore_removed = true;
    let back = jo
        .dev()
        .store_mut()
        .contacts_import_csv(&jo_p(), &restore, &none())
        .unwrap();
    assert_eq!(back.restored, 1);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let c = sam.dev().store().contact_get(&millers).unwrap().unwrap();
    assert_eq!(c.tags, ["family", "holiday_cards"]);
}

#[test]
fn deleting_a_person_takes_their_likes_and_unlinks_their_household_on_every_phone_even_offline_ones(
) {
    let (_sim, mut sam, mut jo) = sam_and_jo(44);
    let store = sam.dev().store_mut();
    let lou = store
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
    let card = store
        .add_photo_collection(
            &sam_p(),
            &NewPhotoCollection {
                title: "2026 holiday card picks".into(),
                kind: Some("holiday_card".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let pick = |store: &mut homefellow_core::Store, asset: &str| {
        store
            .add_photo_pick(
                &sam_p(),
                &card,
                &NewPhotoPick {
                    ref_key: Some(format!("immich:{asset}")),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let snow = pick(store, "snow");
    let sledding = pick(store, "sledding");
    for p in [sam_p(), lou.clone()] {
        store
            .toggle_photo_vote(&p, &snow, Some(true), &none())
            .unwrap();
    }
    let lous = store
        .add_contact(
            &sam_p(),
            &NewContact {
                label: "Lou Rivera".into(),
                city: Some("Tucson".into()),
                person: Some(lou.clone()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);

    // Jo's phone is offline: it likes another photo as Lou and links a second household to Lou, while Sam deletes
    // Lou (added by mistake).
    jo.wire.set_offline(true);
    let jo_store = jo.dev().store_mut();
    jo_store
        .toggle_photo_vote(&lou, &sledding, Some(true), &none())
        .unwrap();
    let work = jo_store
        .add_contact(
            &jo_p(),
            &NewContact {
                label: "Lou's work".into(),
                person: Some(lou.clone()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    sam.dev()
        .store_mut()
        .delete_entity(&sam_p(), &lou, &none())
        .unwrap();
    jo.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);

    for d in [&mut sam, &mut jo] {
        let store = d.dev().store();
        let page = store.photo_collection(&card).unwrap().unwrap();
        for p in &page.picks {
            assert!(!p.voters.contains(&lou), "Lou's likes never count");
        }
        assert_eq!(page.collection.vote_count, 1, "Sam's alone");
        for h in [&lous, &work] {
            let c = store
                .contact_get(h)
                .unwrap()
                .expect("still in the address book");
            assert_eq!(c.person, None, "unlinked");
        }
    }
}

#[test]
fn a_contact_saved_from_an_open_sheet_merges_tags_and_undo_leaves_the_other_address() {
    use homefellow_core::contacts::ContactReview;
    use homefellow_core::{ContactChange, Field};
    let (sim, mut sam, mut jo) = sam_and_jo(137);
    let before = NewContact {
        label: "The Okafors".into(),
        tags: vec!["family".into(), "neighbors".into()],
        ..Default::default()
    };
    let id = sam
        .dev()
        .store_mut()
        .add_contact(&sam_p(), &before, &none())
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    let sheet = ContactChange {
        greeting: Field::Set("Chidi and Ada".into()),
        review: Some(ContactReview {
            id: id.clone(),
            before,
            tags: vec!["family".into(), "Book Club".into(), "book__club".into()],
        }),
        ..Default::default()
    };
    jo.dev()
        .store_mut()
        .change_contact(
            &jo_p(),
            &id,
            &ContactChange {
                street1: Field::Set("77 Elm Ave".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .set_contact_tags(&jo_p(), &id, &["neighbors".into(), "pool".into()], &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let at_open_save = jo.dev().store().contact_get(&id).unwrap();
    sam.wire.set_offline(true);
    let opts = SaveOptions::token("edit-from-today");
    let saved = sam
        .dev()
        .store_mut()
        .change_contact(&sam_p(), &id, &sheet, &opts)
        .unwrap();
    assert_eq!(unsent(&mut sam), 1);
    sam.wire.set_offline(false);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let edited = jo.dev().store().contact_get(&id).unwrap().unwrap();
    assert_eq!(edited.street1.as_deref(), Some("77 Elm Ave"));
    assert_eq!(edited.greeting.as_deref(), Some("Chidi and Ada"));
    assert_eq!(edited.tags, ["book_club", "pool"]);
    sam.dev()
        .store_mut()
        .undo(saved.entry.unwrap(), sam_p())
        .unwrap();
    assert!(
        sam.dev()
            .store_mut()
            .change_contact(&sam_p(), &id, &sheet, &opts)
            .unwrap()
            .repeated
    );
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    for d in [&mut sam, &mut jo] {
        let path = sim.dir().join(format!("rebuild-{}.sqlite", d.name));
        assert_eq!(d.dev().store().contact_get(&id).unwrap(), at_open_save);
        let rebuilt = d.dev().store().rebuild(&path).unwrap();
        assert_eq!(rebuilt.contact_get(&id).unwrap(), at_open_save);
    }
}

#[test]
fn a_file_preview_follows_the_reviewed_matches_and_values_until_the_atomic_import() {
    use homefellow_core::{ContactChange, CoreError, Field, Refusal};
    let (_sim, mut sam, mut jo) = sam_and_jo(142);
    let mut file = import("Name,Street,Zip,Tags\nThe Okafors,77 Elm Ave,60201,family\nThe Millers,12 Oak St,62704,school\n");
    let new = NewContact {
        label: "The Okafors".into(),
        postal_code: Some("60201".into()),
        street1: Some("1 Grove St".into()),
        ..Default::default()
    };
    let id = jo
        .dev()
        .store_mut()
        .add_contact(&jo_p(), &new, &none())
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    let first = sam.dev().store().contacts_preview_csv(&file).unwrap();
    assert_eq!(first.counts.update, 1);
    assert_eq!(first.counts.new, 1);
    file.revision = Some(first.revision.clone());
    jo.dev()
        .store_mut()
        .change_contact(
            &jo_p(),
            &id,
            &ContactChange {
                street1: Field::Set("2 Grove St".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let second = sam.dev().store().contacts_preview_csv(&file).unwrap();
    assert_eq!(first.rows, second.rows);
    assert_eq!(first.counts, second.counts);
    assert_ne!(first.revision, second.revision);
    let prior = sam.snapshot();
    assert!(matches!(
        sam.dev()
            .store_mut()
            .contacts_import_csv(&sam_p(), &file, &none()),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    assert_eq!(sam.snapshot(), prior);
    assert_eq!(unsent(&mut sam), 0);
    file.revision = Some(second.revision);
    jo.dev()
        .store_mut()
        .change_contact(
            &jo_p(),
            &id,
            &ContactChange {
                notes: Field::Set("Call on Sundays".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .set_contact_tags(&jo_p(), &id, &["pool".into()], &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let receipt = SaveOptions::token("import-agreed");
    let saved = sam
        .dev()
        .store_mut()
        .contacts_import_csv(&sam_p(), &file, &receipt)
        .unwrap();
    assert_eq!(saved.updated, 1);
    assert_eq!(saved.added, 1);
    assert!(
        sam.dev()
            .store_mut()
            .contacts_import_csv(&sam_p(), &file, &receipt)
            .unwrap()
            .repeated
    );
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let received = jo.dev().store().contact_get(&id).unwrap().unwrap();
    assert_eq!(received.notes.as_deref(), Some("Call on Sundays"));
    assert_eq!(received.street1.as_deref(), Some("77 Elm Ave"));
    assert_eq!(received.tags, ["family", "pool"]);
}
