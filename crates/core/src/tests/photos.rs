//! Shared photo picks and Ask's address book: collections made and changed, photos picked from household files
//! and from elsewhere, the proof and count caps, likes that count once per person, the rules a child's phone and a
//! family screen meet (at the typed calls and at the door), a proof going with its last pick or collection (and
//! staying while anything else shows it), a deleted person's likes and address-book link going with them, and the
//! `address_book` lookup's answers.

use homefellow_protocol::{FullDate, Kind, RowId, Value};

use super::harness::{sam, World};
use crate::due::StoredEvents;
use crate::edits::Refusal;
use crate::family_screen::DeviceSettingsChange;
use crate::limits::Role;
use crate::lookups::{Answer, MAX_ANSWER};
use crate::photos::{
    file_ref_key, pick_id, vote_id, MAX_PICKS_PER_COLLECTION, PHOTO_PICK_MAX_BYTES,
};
use crate::{
    CardYearChange, CoreError, Field, NewContact, NewPhotoCollection, NewPhotoPick,
    PhotoCollectionChange, PhotoCollectionsFilter, SaveOptions, Who, Write,
};

const SAM: usize = 0;
const NORA_IPAD: usize = 1;
const SCREEN: usize = 2;
const JO: usize = 3;

fn nora() -> RowId {
    RowId::from_bytes([0x40; 16])
}
fn jo() -> RowId {
    RowId::from_bytes([0x70; 16])
}

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn refusal<T: std::fmt::Debug>(r: crate::Result<T>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn own_row(w: &mut World, d: usize, adult: bool, person: Option<RowId>) {
    let me = RowId::from_bytes(*w.store(d).device_id().unwrap().as_bytes());
    let mut values = vec![
        ("name", Value::text(&format!("device {d}"))),
        ("adult", Value::Bool(adult)),
    ];
    if let Some(p) = &person {
        values.push(("person", Value::text(&p.to_text())));
    }
    let who = person.map_or(Who::actor("homefellow"), Who::person);
    w.store(d)
        .save_membership(
            who,
            Kind::Join,
            vec![Write::add_with_id("device", me, values)],
        )
        .unwrap();
}

/// The Riveras: phones for Sam and Jo, Nora's iPad (a child's) and the kitchen screen (shared), all in step.
fn riveras() -> World {
    let mut w = World::new(&[sam(), nora(), sam(), jo()]);
    let person = |id: RowId, name: &str, role: &str| {
        vec![
            Write::add_with_id(
                "entity",
                id.clone(),
                [("type", Value::text("person")), ("name", Value::text(name))],
            ),
            Write::set("person", id, [("role", Value::text(role))]),
        ]
    };
    let mut writes = person(sam(), "Sam", "adult");
    writes.extend(person(jo(), "Jo", "adult"));
    writes.extend(person(nora(), "Nora", "child"));
    w.save(SAM, Kind::Add, writes);
    own_row(&mut w, SAM, true, Some(sam()));
    own_row(&mut w, JO, true, Some(jo()));
    own_row(&mut w, NORA_IPAD, false, Some(nora()));
    own_row(&mut w, SCREEN, false, None);
    w.store(SCREEN)
        .local_set(crate::limits::SHARED_SETTING, "1")
        .unwrap();
    let kitchen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    w.store(SAM)
        .set_device_settings(
            &Who::person(sam()),
            &kitchen,
            &DeviceSettingsChange {
                shared: Some(true),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    assert_eq!(w.store(NORA_IPAD).role().unwrap(), Role::Child);
    assert_eq!(w.store(SCREEN).role().unwrap(), Role::Shared);
    w
}

/// A household file's row, as a phone that kept its bytes saves it.
fn file(w: &mut World, d: usize, n: u8, size: i64) -> RowId {
    let id = RowId::from_bytes([n; 16]);
    w.save(
        d,
        Kind::Add,
        vec![Write::add_with_id(
            "file",
            id.clone(),
            [
                ("kind", Value::text("photo")),
                ("size", Value::number(size).unwrap()),
            ],
        )],
    );
    id
}

fn collection(w: &mut World, title: &str, kind: &str) -> RowId {
    w.store(SAM)
        .add_photo_collection(
            &sam(),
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

fn pick_file(f: &RowId) -> NewPhotoPick {
    NewPhotoPick {
        file: Some(f.clone()),
        ..Default::default()
    }
}

fn elsewhere(asset: &str) -> NewPhotoPick {
    NewPhotoPick {
        ref_key: Some(format!("immich:{asset}")),
        ..Default::default()
    }
}

fn live(w: &mut World, d: usize, table: &str, id: &RowId) -> bool {
    w.store(d).live(table, id).unwrap()
}

#[test]
fn collections_picks_and_likes_on_two_phones_converge() {
    let mut w = riveras();
    let card = collection(&mut w, "2026 holiday card picks", "holiday_card");
    let lake = file(&mut w, SAM, 0xa1, 400_000);
    w.sync();

    // Sam and Jo pick the same photo at once: one pick.
    let a = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &pick_file(&lake), &none())
        .unwrap();
    let b = w
        .store(JO)
        .add_photo_pick(
            &jo(),
            &card,
            &NewPhotoPick {
                caption: Some("At the lake".into()),
                ..pick_file(&lake)
            },
            &none(),
        )
        .unwrap();
    assert_eq!(a.id, b.id);
    assert_eq!(a.id, pick_id(&card, &file_ref_key(&lake)));
    // An asset kept elsewhere, with no proof; and with a proof.
    let patch = w
        .store(JO)
        .add_photo_pick(&jo(), &card, &elsewhere("3f2a-91"), &none())
        .unwrap()
        .id;
    let thumb = file(&mut w, JO, 0xa2, 60_000);
    let porch = w
        .store(JO)
        .add_photo_pick(
            &jo(),
            &card,
            &NewPhotoPick {
                file: Some(thumb.clone()),
                taken_on: Some(homefellow_protocol::Date::parse("2026-10").unwrap()),
                ..elsewhere("77")
            },
            &none(),
        )
        .unwrap()
        .id;
    w.sync();
    w.assert_converged();

    // Two people like the lake at once; Jo likes the porch, then doesn't.
    let liked = w
        .store(SAM)
        .toggle_photo_vote(&sam(), &a.id, None, &none())
        .unwrap();
    assert!(liked.voted);
    assert!(
        w.store(JO)
            .toggle_photo_vote(&jo(), &a.id, Some(true), &none())
            .unwrap()
            .voted
    );
    w.store(JO)
        .toggle_photo_vote(&jo(), &porch, None, &none())
        .unwrap();
    let off = w
        .store(JO)
        .toggle_photo_vote(&jo(), &porch, None, &none())
        .unwrap();
    assert!(!off.voted);
    let again = w
        .store(JO)
        .toggle_photo_vote(&jo(), &porch, Some(false), &none())
        .unwrap();
    assert!(!again.voted && again.done.entry.is_none());
    w.sync();
    w.assert_converged();

    let page = w.store(JO).photo_collection(&card).unwrap().unwrap();
    assert_eq!(page.collection.pick_count, 3);
    assert_eq!(page.collection.vote_count, 2);
    assert_eq!(page.collection.cover, Some(lake.clone()));
    assert_eq!(page.picks[0].id, a.id, "the most liked first");
    assert_eq!(page.picks[0].voters, {
        let mut v = vec![sam(), jo()];
        v.sort();
        v
    });
    assert_eq!(
        page.picks[0].caption.as_deref(),
        Some("At the lake"),
        "one pick: Jo's caption stands beside Sam's add"
    );
    let p = page.picks.iter().find(|p| p.id == porch).unwrap();
    assert_eq!(
        (p.source.as_str(), p.file.as_ref(), p.taken_on.as_deref()),
        ("immich", Some(&thumb), Some("2026-10"))
    );
    assert_eq!(p.added_by, Some(jo()));
    assert!(page.picks.iter().any(|p| p.id == patch && p.file.is_none()));
    assert!(live(&mut w, SAM, "photos_vote", &vote_id(&a.id, &jo())));

    // Change and list.
    w.store(JO)
        .change_photo_collection(
            &jo(),
            &card,
            &PhotoCollectionChange {
                note: Field::Set("Pick by Dec 1".into()),
                year: Field::Clear,
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    assert_eq!(
        refusal(w.store(JO).change_photo_collection(
            &jo(),
            &card,
            &PhotoCollectionChange {
                title: Field::Clear,
                ..Default::default()
            },
            &none()
        )),
        Refusal::Blank { field: "title" }
    );
    let frame = collection(&mut w, "Kitchen frame", "frame");
    let list = w
        .store(SAM)
        .photo_collections(&PhotoCollectionsFilter::default())
        .unwrap();
    assert_eq!(list.len(), 2);
    let only = w
        .store(SAM)
        .photo_collections(&PhotoCollectionsFilter {
            kind: Some("frame".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(only.iter().map(|c| &c.id).collect::<Vec<_>>(), [&frame]);
    assert_eq!(
        refusal(w.store(SAM).photo_collections(&PhotoCollectionsFilter {
            year: Some("26".into()),
            ..Default::default()
        })),
        Refusal::OutOfRange { field: "year" }
    );
}

#[test]
fn proofs_and_collections_are_capped_and_references_checked() {
    let mut w = riveras();
    let card = collection(&mut w, "2026 holiday card picks", "holiday_card");
    // A person's full-size picture isn't a proof.
    let big = file(&mut w, SAM, 0xb1, PHOTO_PICK_MAX_BYTES as i64 + 1);
    assert_eq!(
        refusal(
            w.store(SAM)
                .add_photo_pick(&sam(), &card, &pick_file(&big), &none())
        ),
        Refusal::TooLong {
            field: "file",
            max: PHOTO_PICK_MAX_BYTES
        }
    );
    // Nor as an asset's proof.
    assert!(matches!(
        refusal(w.store(SAM).add_photo_pick(
            &sam(),
            &card,
            &NewPhotoPick {
                file: Some(big.clone()),
                ..elsewhere("1")
            },
            &none()
        )),
        Refusal::TooLong { .. }
    ));
    let exact = file(&mut w, SAM, 0xb2, PHOTO_PICK_MAX_BYTES as i64);
    w.store(SAM)
        .add_photo_pick(&sam(), &card, &pick_file(&exact), &none())
        .unwrap();
    // A file that isn't there; a reference that isn't one; a file: reference naming another file; nothing.
    assert!(matches!(
        refusal(w.store(SAM).add_photo_pick(
            &sam(),
            &card,
            &pick_file(&RowId::from_bytes([0xee; 16])),
            &none()
        )),
        Refusal::NotThere { table: "file", .. }
    ));
    for key in ["immich", "im mich:x", ":x", "file:nope"] {
        assert!(
            matches!(
                refusal(w.store(SAM).add_photo_pick(
                    &sam(),
                    &card,
                    &NewPhotoPick {
                        ref_key: Some(key.into()),
                        ..Default::default()
                    },
                    &none()
                )),
                Refusal::Unreadable { .. }
            ),
            "{key}"
        );
    }
    assert!(matches!(
        refusal(w.store(SAM).add_photo_pick(
            &sam(),
            &card,
            &NewPhotoPick {
                ref_key: Some(file_ref_key(&big)),
                file: Some(exact.clone()),
                ..Default::default()
            },
            &none()
        )),
        Refusal::Unreadable { .. }
    ));
    assert_eq!(
        refusal(
            w.store(SAM)
                .add_photo_pick(&sam(), &card, &NewPhotoPick::default(), &none())
        ),
        Refusal::Blank { field: "file" }
    );
    assert!(matches!(
        refusal(w.store(SAM).add_photo_pick(
            &sam(),
            &RowId::from_bytes([0xcc; 16]),
            &elsewhere("1"),
            &none()
        )),
        Refusal::NotThere {
            table: "photos_collection",
            ..
        }
    ));

    // Sixty picks, then no more; taking one out makes room.
    for n in 1..MAX_PICKS_PER_COLLECTION {
        w.store(SAM)
            .add_photo_pick(&sam(), &card, &elsewhere(&n.to_string()), &none())
            .unwrap();
    }
    assert_eq!(
        refusal(
            w.store(SAM)
                .add_photo_pick(&sam(), &card, &elsewhere("61"), &none())
        ),
        Refusal::TooMany {
            what: "picks",
            max: MAX_PICKS_PER_COLLECTION
        }
    );
    // One already in is still no change, not a refusal.
    let first = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &elsewhere("1"), &none())
        .unwrap();
    assert!(first.entry.is_none());
    w.store(SAM)
        .remove_photo_pick(&sam(), &first.id, &none())
        .unwrap();
    w.store(SAM)
        .add_photo_pick(&sam(), &card, &elsewhere("61"), &none())
        .unwrap();
    // A collection's year is four digits.
    assert_eq!(
        refusal(w.store(SAM).add_photo_collection(
            &sam(),
            &NewPhotoCollection {
                title: "Old".into(),
                year: Some("1850".into()),
                ..Default::default()
            },
            &none()
        )),
        Refusal::OutOfRange { field: "year" }
    );
    assert!(matches!(
        w.store(SAM).add_photo_collection(
            &sam(),
            &NewPhotoCollection {
                title: "Odd".into(),
                kind: Some("scrapbook".into()),
                ..Default::default()
            },
            &none()
        ),
        Err(CoreError::UnknownWord { .. })
    ));
}

/// A person in Home without a phone of their own, with a picture if given.
fn cousin(w: &mut World, n: u8, name: &str, picture: Option<&RowId>) -> RowId {
    let id = RowId::from_bytes([n; 16]);
    let mut values = vec![("type", Value::text("person")), ("name", Value::text(name))];
    values.extend(picture.map(|f| ("picture", Value::from(f))));
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add_with_id("entity", id.clone(), values)],
    );
    id
}

/// Marks an entity as having left the household (not deleted): it stays in Home, under No longer here.
fn moved_out(w: &mut World, id: &RowId) {
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set(
            "entity",
            id.clone(),
            [(
                homefellow_protocol::GroupKind::EntityLeft.column(),
                homefellow_protocol::EntityLeft {
                    gone: Some(true),
                    gone_on: None,
                    gone_why: Some("moved out".into()),
                }
                .to_value(),
            )],
        )],
    );
}

/// Whether an entry marks a row's `gone` line.
fn marks_gone(
    w: &mut World,
    entry: &homefellow_protocol::EntryId,
    table: &str,
    id: &RowId,
) -> bool {
    w.store(SAM)
        .entry(entry)
        .unwrap()
        .unwrap()
        .changes
        .iter()
        .any(|c| {
            c.line.table() == table
                && c.line.row() == id
                && c.line.column().to_text() == "gone"
                && c.value == Value::Bool(true)
        })
}

#[test]
fn a_proof_goes_with_its_last_pick_and_stays_while_anything_else_shows_it() {
    let mut w = riveras();
    let card = collection(&mut w, "2026 holiday card picks", "holiday_card");
    let frame = collection(&mut w, "Kitchen frame", "frame");
    let lake = file(&mut w, SAM, 0xc1, 300_000);
    let in_card = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &pick_file(&lake), &none())
        .unwrap()
        .id;
    let in_frame = w
        .store(SAM)
        .add_photo_pick(&sam(), &frame, &pick_file(&lake), &none())
        .unwrap()
        .id;
    w.store(SAM)
        .remove_photo_pick(&sam(), &in_card, &none())
        .unwrap();
    assert!(!live(&mut w, SAM, "photos_pick", &in_card));
    assert!(live(&mut w, SAM, "file", &lake), "the frame still shows it");

    // Its last pick taken out: the proof goes in the same entry, and one Undo brings both back.
    let last = w
        .store(SAM)
        .remove_photo_pick(&sam(), &in_frame, &none())
        .unwrap();
    assert!(
        !live(&mut w, SAM, "file", &lake),
        "nothing shows it any more"
    );
    let entry = last.entry.unwrap();
    assert!(marks_gone(&mut w, &entry, "photos_pick", &in_frame));
    assert!(marks_gone(&mut w, &entry, "file", &lake));
    w.sync();
    assert!(!live(&mut w, JO, "file", &lake), "on every phone");
    w.store(SAM).undo(entry, sam()).unwrap();
    assert!(live(&mut w, SAM, "photos_pick", &in_frame));
    assert!(live(&mut w, SAM, "file", &lake));
    let page = w.store(SAM).photo_collection(&frame).unwrap().unwrap();
    assert_eq!(page.picks[0].file, Some(lake.clone()));

    // Someone's picture showing the same file keeps it when its last pick goes.
    let lou = cousin(&mut w, 0x91, "Cousin Lou", Some(&lake));
    w.store(SAM)
        .remove_photo_pick(&sam(), &in_frame, &none())
        .unwrap();
    assert!(live(&mut w, SAM, "file", &lake), "Lou's picture shows it");
    // And deleting Lou then lets it go, since no live pick shows it.
    w.store(SAM).delete_entity(&sam(), &lou, &none()).unwrap();
    assert!(!live(&mut w, SAM, "file", &lake));

    // An entity that left (a sold car, someone who moved out) still shows its picture on its page: kept.
    let porch = file(&mut w, SAM, 0xc2, 100_000);
    let gran = cousin(&mut w, 0x92, "Abuela Rosa", Some(&porch));
    moved_out(&mut w, &gran);
    let porch_pick = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &pick_file(&porch), &none())
        .unwrap()
        .id;
    w.store(SAM)
        .remove_photo_pick(&sam(), &porch_pick, &none())
        .unwrap();
    assert!(live(&mut w, SAM, "file", &porch), "her page still shows it");

    // A photo kept elsewhere whose proof went is brought back with none kept.
    let thumb = file(&mut w, SAM, 0xc3, 50_000);
    let ducks = NewPhotoPick {
        file: Some(thumb.clone()),
        ..elsewhere("ducks")
    };
    let p = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &ducks, &none())
        .unwrap()
        .id;
    w.store(SAM).remove_photo_pick(&sam(), &p, &none()).unwrap();
    assert!(!live(&mut w, SAM, "file", &thumb));
    w.store(SAM)
        .add_photo_pick(&sam(), &card, &elsewhere("ducks"), &none())
        .unwrap();
    let page = w.store(SAM).photo_collection(&card).unwrap().unwrap();
    let back = page.picks.iter().find(|q| q.id == p).unwrap();
    assert_eq!(back.file, None, "no proof kept");
    w.sync();
    w.assert_converged();
}

#[test]
fn removing_a_collection_lets_go_of_the_proofs_only_it_shows_and_no_longer_keeps_a_picture() {
    let mut w = riveras();
    let card = collection(&mut w, "2026 holiday card picks", "holiday_card");
    let frame = collection(&mut w, "Kitchen frame", "frame");
    let porch = file(&mut w, SAM, 0xe1, 200_000);
    let lake = file(&mut w, SAM, 0xe2, 200_000);
    let face = file(&mut w, SAM, 0xe3, 200_000);
    for f in [&porch, &lake, &face] {
        w.store(SAM)
            .add_photo_pick(&sam(), &card, &pick_file(f), &none())
            .unwrap();
    }
    w.store(SAM)
        .add_photo_pick(&sam(), &frame, &pick_file(&lake), &none())
        .unwrap();
    let lou = cousin(&mut w, 0x93, "Cousin Lou", Some(&face));
    w.sync();

    let done = w
        .store(SAM)
        .remove_photo_collection(&sam(), &card, &none())
        .unwrap();
    let entry = done.entry.unwrap();
    assert!(marks_gone(&mut w, &entry, "photos_collection", &card));
    assert!(
        marks_gone(&mut w, &entry, "file", &porch),
        "only the card showed it"
    );
    assert!(live(&mut w, SAM, "file", &lake), "the frame still shows it");
    assert!(live(&mut w, SAM, "file", &face), "Lou's picture shows it");
    w.sync();
    assert!(!live(&mut w, JO, "file", &porch));

    // A pick in a gone collection never keeps a file: deleting Lou lets their picture go.
    w.store(JO).delete_entity(&jo(), &lou, &none()).unwrap();
    assert!(!live(&mut w, JO, "file", &face));

    // Undo of the removal brings the collection and its proof back.
    w.store(SAM).undo(entry, sam()).unwrap();
    assert!(live(&mut w, SAM, "photos_collection", &card));
    assert!(live(&mut w, SAM, "file", &porch));
    w.sync();
    w.assert_converged();
}

#[test]
fn a_deleted_persons_likes_and_address_book_link_go_even_when_saved_on_a_phone_that_hadnt_heard() {
    let mut w = riveras();
    let card = collection(&mut w, "2026 holiday card picks", "holiday_card");
    let pick = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &elsewhere("snow"), &none())
        .unwrap()
        .id;
    let lou = cousin(&mut w, 0x94, "Cousin Lou", None);
    let gran = cousin(&mut w, 0x95, "Abuela Rosa", None);
    for p in [&sam(), &lou, &gran] {
        w.store(SAM)
            .toggle_photo_vote(p, &pick, Some(true), &none())
            .unwrap();
    }
    let linked = |w: &mut World, label: &str, p: &RowId| {
        w.store(SAM)
            .add_contact(
                &sam(),
                &NewContact {
                    label: label.into(),
                    person: Some(p.clone()),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let lous = linked(&mut w, "Lou Rivera", &lou);
    let rosas = linked(&mut w, "Abuela Rosa", &gran);
    moved_out(&mut w, &gran);
    let sledding = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &elsewhere("sledding"), &none())
        .unwrap()
        .id;
    w.sync();
    let votes_for = |w: &mut World, d: usize, pick: &RowId| {
        w.store(d)
            .photo_collection(&card)
            .unwrap()
            .unwrap()
            .picks
            .into_iter()
            .find(|p| p.id == *pick)
            .map(|p| (p.votes, p.voters))
            .unwrap()
    };
    let votes = |w: &mut World, d: usize| votes_for(w, d, &pick);
    assert_eq!(votes(&mut w, JO).0, 3);

    // Sam deletes Lou: their like goes in the same entry, and the household stays, unlinked.
    let done = w.store(SAM).delete_entity(&sam(), &lou, &none()).unwrap();
    let entry = done.entry.unwrap();
    assert!(marks_gone(
        &mut w,
        &entry,
        "photos_vote",
        &vote_id(&pick, &lou)
    ));
    assert_eq!(votes(&mut w, SAM).0, 2);
    let c = w.store(SAM).contact_get(&lous).unwrap().unwrap();
    assert_eq!(c.person, None, "unlinked, and still in the address book");
    // Jo's phone, not yet hearing of it, likes another photo as Lou and links a second household to Lou.
    w.store(JO)
        .toggle_photo_vote(&lou, &sledding, Some(true), &none())
        .unwrap();
    let other = w
        .store(JO)
        .add_contact(
            &jo(),
            &NewContact {
                label: "Lou's work".into(),
                person: Some(lou.clone()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(JO)
        .toggle_photo_vote(&jo(), &pick, Some(true), &none())
        .unwrap();
    w.sync();
    for d in [SAM, JO] {
        let (n, voters) = votes(&mut w, d);
        assert_eq!(n, 3, "Sam, Jo and Rosa");
        assert!(!voters.contains(&lou));
        assert_eq!(
            votes_for(&mut w, d, &sledding).0,
            0,
            "Lou's like never counts"
        );
        for h in [&lous, &other] {
            assert_eq!(w.store(d).contact_get(h).unwrap().unwrap().person, None);
        }
        // Someone who left is still in Home: still liked, still linked.
        assert!(voters.contains(&gran));
        assert_eq!(
            w.store(d).contact_get(&rosas).unwrap().unwrap().person,
            Some(gran.clone())
        );
    }

    // One Undo brings Lou back, liked and linked.
    w.store(SAM).undo(entry, sam()).unwrap();
    w.sync();
    assert!(votes(&mut w, JO).1.contains(&lou));
    assert_eq!(
        w.store(JO).contact_get(&lous).unwrap().unwrap().person,
        Some(lou.clone())
    );
    w.assert_converged();
}

#[test]
fn a_personal_tablet_reads_only_frames_until_it_leaves_the_family_screen() {
    let mut w = riveras();
    let card = collection(&mut w, "2026 holiday card picks", "holiday_card");
    let frame = collection(&mut w, "Kitchen frame", "frame");
    let ipad = RowId::from_bytes(*w.store(NORA_IPAD).device_id().unwrap().as_bytes());
    for enabled in [true, false] {
        w.store(SAM)
            .set_device_settings(
                &Who::person(sam()),
                &ipad,
                &DeviceSettingsChange {
                    family_screen: Some(enabled),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
        w.sync();
        let store = w.store(NORA_IPAD);
        assert_eq!(store.role().unwrap(), Role::Child);
        assert!(store.photo_collection(&frame).unwrap().is_some());
        let visible = store
            .photo_collections(&PhotoCollectionsFilter::default())
            .unwrap();
        if enabled {
            assert_eq!(visible.len(), 1);
            assert_eq!(visible[0].id, frame);
            assert_eq!(
                refusal(store.photo_collection(&card)),
                Refusal::NotOnAScreen
            );
        } else {
            assert_eq!(visible.len(), 2);
            assert!(store.photo_collection(&card).unwrap().is_some());
        }
    }
    w.assert_converged();
}

#[test]
fn a_childs_phone_picks_and_likes_as_themselves_and_a_family_screen_sees_only_its_frames() {
    let mut w = riveras();
    let card = collection(&mut w, "2026 holiday card picks", "holiday_card");
    let frame = collection(&mut w, "Kitchen frame", "frame");
    let lake = file(&mut w, SAM, 0xd1, 200_000);
    let sams = w
        .store(SAM)
        .add_photo_pick(&sam(), &card, &pick_file(&lake), &none())
        .unwrap()
        .id;
    w.sync();

    // Nora reads, picks and likes.
    assert_eq!(
        w.store(NORA_IPAD)
            .photo_collections(&PhotoCollectionsFilter::default())
            .unwrap()
            .len(),
        2
    );
    let noras = w
        .store(NORA_IPAD)
        .add_photo_pick(&nora(), &card, &elsewhere("ducks"), &none())
        .unwrap()
        .id;
    assert!(
        w.store(NORA_IPAD)
            .toggle_photo_vote(&nora(), &sams, None, &none())
            .unwrap()
            .voted
    );
    // Everything else is a grown-up's.
    assert_eq!(
        refusal(w.store(NORA_IPAD).add_photo_collection(
            &nora(),
            &NewPhotoCollection {
                title: "Nora's".into(),
                ..Default::default()
            },
            &none()
        )),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(w.store(NORA_IPAD).change_photo_collection(
            &nora(),
            &card,
            &PhotoCollectionChange {
                title: Field::Set("Mine".into()),
                ..Default::default()
            },
            &none()
        )),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(
            w.store(NORA_IPAD)
                .remove_photo_collection(&nora(), &card, &none())
        ),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(
            w.store(NORA_IPAD)
                .remove_photo_pick(&nora(), &noras, &none())
        ),
        Refusal::ChildsDevice
    );
    // At the door too: a like as Sam, Sam's like taken back, a pick taken out, a collection renamed.
    let door = |w: &mut World, writes: Vec<Write>| {
        w.store(NORA_IPAD)
            .save_with(Who::person(nora()), Kind::Edit, writes, &none())
    };
    let as_sam = door(
        &mut w,
        vec![Write::add(
            "photos_vote",
            [
                ("pick", Value::from(&noras)),
                ("person", Value::from(&sam())),
            ],
        )],
    );
    assert!(matches!(
        as_sam,
        Err(CoreError::Refused(Refusal::ChildsDevice))
    ));
    w.store(SAM)
        .toggle_photo_vote(&sam(), &sams, Some(true), &none())
        .unwrap();
    w.sync();
    let sams_like = door(
        &mut w,
        vec![Write::gone("photos_vote", vote_id(&sams, &sam()))],
    );
    assert!(matches!(
        sams_like,
        Err(CoreError::Refused(Refusal::ChildsDevice))
    ));
    let out = door(&mut w, vec![Write::gone("photos_pick", sams.clone())]);
    assert!(matches!(
        out,
        Err(CoreError::Refused(Refusal::ChildsDevice))
    ));
    let renamed = door(
        &mut w,
        vec![Write::set(
            "photos_collection",
            card.clone(),
            [("title", Value::text("Mine"))],
        )],
    );
    assert!(matches!(
        renamed,
        Err(CoreError::Refused(Refusal::ChildsDevice))
    ));
    // Nora's own like, taken back at the door, is hers.
    door(
        &mut w,
        vec![Write::gone("photos_vote", vote_id(&sams, &nora()))],
    )
    .unwrap();
    w.sync();
    w.assert_converged();

    // The kitchen screen reads its frame only, and changes nothing.
    let seen: Vec<RowId> = w
        .store(SCREEN)
        .photo_collections(&PhotoCollectionsFilter::default())
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(seen, std::slice::from_ref(&frame));
    assert!(w.store(SCREEN).photo_collection(&frame).unwrap().is_some());
    assert_eq!(
        refusal(w.store(SCREEN).photo_collection(&card)),
        Refusal::NotOnAScreen
    );
    let kitchen = w.store(SCREEN).device_id().unwrap();
    let screen = RowId::from_bytes(*kitchen.as_bytes());
    assert_eq!(
        refusal(
            w.store(SCREEN)
                .add_photo_pick(&screen, &frame, &elsewhere("9"), &none())
        ),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(
            w.store(SCREEN)
                .toggle_photo_vote(&screen, &sams, None, &none())
        ),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(w.store(SCREEN).add_photo_collection(
            &screen,
            &NewPhotoCollection {
                title: "Screen".into(),
                ..Default::default()
            },
            &none()
        )),
        Refusal::NotOnAScreen
    );
}

#[test]
fn photos_is_a_household_app_on_once_there_are_collections() {
    let mut w = riveras();
    assert_eq!(
        w.store(SAM).household_apps().unwrap().get("photos"),
        Some(&false)
    );
    collection(&mut w, "Kitchen frame", "frame");
    assert_eq!(
        w.store(SAM).household_apps().unwrap().get("photos"),
        Some(&true)
    );
}

// ----- Ask's address book -----

fn ask(w: &mut World, d: usize, args: serde_json::Value) -> crate::Result<Answer> {
    let store = w.store(d);
    let today = FullDate::parse("2026-11-28").unwrap();
    let a = store.lookup("address_book", &args, today, &StoredEvents(store))?;
    assert!(
        a.to_text().len() <= MAX_ANSWER,
        "{} bytes",
        a.to_text().len()
    );
    Ok(a)
}

fn names(a: &Answer) -> Vec<String> {
    a.result["households"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The Riveras' address book: the Millers and the Okafors on the 2026 card list (the Millers' card sent, the
/// Okafors' received), Aunt Sarah on it without a full address, and the Garcias not on it.
fn address_book(w: &mut World) {
    let add = |w: &mut World, new: NewContact| {
        w.store(SAM).add_contact(&sam(), &new, &none()).unwrap().id
    };
    let full = |label: &str, street: &str, city: &str, postal: &str, tags: &[&str]| NewContact {
        label: label.into(),
        street1: Some(street.into()),
        city: Some(city.into()),
        region: Some("IL".into()),
        postal_code: Some(postal.into()),
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        ..Default::default()
    };
    let millers = add(
        w,
        NewContact {
            greeting: Some("Alex & Priya".into()),
            members: Some("Alex, Priya, Leo, Maya".into()),
            phone: Some("555-0142".into()),
            ..full(
                "The Miller Family",
                "12 Oak St",
                "Springfield",
                "62704",
                &["family", "holiday_cards"],
            )
        },
    );
    let okafors = add(
        w,
        full(
            "The Okafors",
            "77 Elm Ave",
            "Evanston",
            "60201",
            &["neighbors", "holiday_cards"],
        ),
    );
    let sarah = add(
        w,
        NewContact {
            label: "Aunt Sarah".into(),
            city: Some("Chicago".into()),
            tags: vec!["family".into()],
            ..Default::default()
        },
    );
    add(
        w,
        full("The Garcias", "5 Birch Ln", "Peoria", "61602", &["school"]),
    );
    let card = |w: &mut World, id: &RowId, change: CardYearChange| {
        w.store(SAM)
            .set_card_year(&sam(), id, "2026", &change, &none())
            .unwrap();
    };
    let on = || CardYearChange {
        include: Field::Set(true),
        ..Default::default()
    };
    let day = |s: &str| Field::Set(FullDate::parse(s).unwrap());
    card(
        w,
        &millers,
        CardYearChange {
            sent_on: day("2026-11-20"),
            ..on()
        },
    );
    card(
        w,
        &okafors,
        CardYearChange {
            received_on: day("2026-11-25"),
            ..on()
        },
    );
    card(w, &sarah, on());
}

#[test]
fn ask_finds_households_by_name_card_list_and_missing_address() {
    let mut w = riveras();
    assert_eq!(
        ask(&mut w, SAM, serde_json::json!({})).unwrap().result["note"],
        "the address book is empty"
    );
    address_book(&mut w);
    w.sync();

    // "Millers" finds the Miller Family, with everything about them.
    let a = ask(&mut w, SAM, serde_json::json!({"query": "Millers"})).unwrap();
    assert_eq!(names(&a), ["The Miller Family"]);
    let h = &a.result["households"][0];
    assert_eq!(h["address"], "12 Oak St, Springfield, IL 62704");
    assert_eq!(h["greeting"], "Alex & Priya");
    assert_eq!(h["phone"], "555-0142");
    assert_eq!(h["tags"], serde_json::json!(["family", "holiday_cards"]));
    assert!(h.get("card").is_none(), "no year, no card");
    // A bare string is the query too.
    assert_eq!(
        names(&ask(&mut w, SAM, serde_json::json!("okafor")).unwrap()),
        ["The Okafors"]
    );

    // Did we send the Millers a card, did the Okafors send one?
    let a = ask(
        &mut w,
        SAM,
        serde_json::json!({"query": "Millers", "year": "2026"}),
    )
    .unwrap();
    assert_eq!(a.result["households"][0]["card"]["sent"], "2026-11-20");
    assert_eq!(a.result["households"][0]["card"]["received"], "not yet");
    let a = ask(
        &mut w,
        SAM,
        serde_json::json!({"query": "Okafors", "year": "2026"}),
    )
    .unwrap();
    assert_eq!(a.result["households"][0]["card"]["received"], "2026-11-25");
    // The Garcias aren't on the list, and a query still finds them, saying so.
    let a = ask(
        &mut w,
        SAM,
        serde_json::json!({"query": "Garcia", "year": "2026"}),
    )
    .unwrap();
    assert_eq!(a.result["households"][0]["card"]["on_the_list"], false);

    // The 2026 card list, and who on it is missing an address.
    let a = ask(&mut w, SAM, serde_json::json!({"year": "2026"})).unwrap();
    assert_eq!(
        names(&a),
        ["Aunt Sarah", "The Miller Family", "The Okafors"]
    );
    assert_eq!(
        a.result["cards"],
        serde_json::json!({"year": "2026", "on_the_list": 3, "sent": 1, "received": 1, "missing_an_address": 1})
    );
    let a = ask(
        &mut w,
        SAM,
        serde_json::json!({"year": "2026", "missing_address": "yes"}),
    )
    .unwrap();
    assert_eq!(names(&a), ["Aunt Sarah"]);
    assert_eq!(
        a.result["households"][0]["missing"],
        serde_json::json!(["street", "postal code"])
    );
    assert_eq!(
        a.matched.as_deref(),
        Some("the 2026 card list, missing an address")
    );
    // By tag; and nothing found says what was searched.
    assert_eq!(
        names(&ask(&mut w, SAM, serde_json::json!({"tag": "Holiday Cards"})).unwrap()),
        ["The Miller Family", "The Okafors"]
    );
    let a = ask(
        &mut w,
        SAM,
        serde_json::json!({"query": "Zhang", "tag": "family"}),
    )
    .unwrap();
    assert!(names(&a).is_empty());
    assert!(a.result["note"]
        .as_str()
        .unwrap()
        .contains("\"Zhang\", tag family"));
    assert_eq!(
        ask(&mut w, SAM, serde_json::json!({"year": "26"}))
            .unwrap()
            .result["note"],
        "a year is four digits: 2026"
    );

    // Nora's iPad reads it; the kitchen screen is refused.
    assert_eq!(
        names(&ask(&mut w, NORA_IPAD, serde_json::json!({"query": "Millers"})).unwrap()).len(),
        1
    );
    assert!(matches!(
        ask(&mut w, SCREEN, serde_json::json!({"query": "Millers"})),
        Err(CoreError::Refused(Refusal::NotOnAScreen))
    ));
}

#[test]
fn ask_cuts_a_long_address_book_to_fit() {
    let mut w = riveras();
    for i in 0..120 {
        w.store(SAM)
            .add_contact(
                &sam(),
                &NewContact {
                    label: format!("The Family {i:03}"),
                    street1: Some(format!("{i} Maple Rd")),
                    city: Some("Riverton".into()),
                    postal_code: Some(format!("{:05}", 60000 + i)),
                    notes: Some("Met at the lake. ".repeat(20)),
                    tags: vec!["friends".into()],
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
    }
    let a = ask(&mut w, SAM, serde_json::json!({"tag": "friends"})).unwrap();
    assert!(a.truncated);
    assert_eq!(a.result["count"], 120);
    let shown = names(&a);
    assert!(!shown.is_empty() && shown.len() < 120);
    assert_eq!(shown[0], "The Family 000");
}

#[test]
fn retrying_an_already_selected_photo_or_like_cannot_reverse_a_later_removal() {
    let mut w = riveras();
    let id = collection(&mut w, "Our lake trip", "collection");
    let pick = elsewhere("boat");
    let db = w.store(SAM);
    let choice = db.add_photo_pick(&sam(), &id, &pick, &none()).unwrap().id;
    let choose = SaveOptions::token("already-chosen");
    let like = SaveOptions::token("already-liked");
    let change = SaveOptions::token("keep-the-trip");
    let empty = PhotoCollectionChange::default();
    assert!(db
        .change_photo_collection(&sam(), &id, &empty, &change)
        .unwrap()
        .entry
        .is_none());
    assert!(db
        .add_photo_pick(&sam(), &id, &pick, &choose)
        .unwrap()
        .entry
        .is_none());
    db.toggle_photo_vote(&sam(), &choice, Some(true), &none())
        .unwrap();
    let no_op = db
        .toggle_photo_vote(&sam(), &choice, Some(true), &like)
        .unwrap();
    assert!(no_op.done.entry.is_none() && no_op.voted);
    db.toggle_photo_vote(&sam(), &choice, Some(false), &none())
        .unwrap();
    let still_off = db
        .toggle_photo_vote(&sam(), &choice, Some(true), &like)
        .unwrap();
    assert!(still_off.done.repeated && still_off.done.entry.is_none());
    assert!(!still_off.voted);
    db.remove_photo_pick(&sam(), &choice, &none()).unwrap();
    let retry = db.add_photo_pick(&sam(), &id, &pick, &choose).unwrap();
    assert!(retry.repeated && retry.entry.is_none());
    assert_eq!(retry.id, choice);
    assert!(db.photo_collection(&id).unwrap().unwrap().picks.is_empty());
    db.remove_photo_collection(&sam(), &id, &none()).unwrap();
    let ack = db
        .change_photo_collection(&sam(), &id, &empty, &change)
        .unwrap();
    assert!(ack.repeated && ack.entry.is_none());
    assert!(db.photo_collection(&id).unwrap().is_none());
}

#[test]
fn an_album_review_keeps_the_selected_identity_and_ignores_independent_likes() {
    let mut w = riveras();
    let first = collection(&mut w, "Our trip", "collection");
    let other = collection(&mut w, "Our trip", "collection");
    let db = w.store(SAM);
    let seen = db.photo_collection(&first).unwrap().unwrap().collection;
    let next = db.photo_collection(&other).unwrap().unwrap().collection;
    assert_ne!(seen.destination, next.destination);
    let choose = NewPhotoPick {
        destination: Some(seen.destination),
        ..elsewhere("boat")
    };
    assert_eq!(
        refusal(db.add_photo_pick(&sam(), &other, &choose, &none())),
        Refusal::RecordChanged
    );
    let review = crate::PhotoReview {
        id: first.clone(),
        before: NewPhotoCollection {
            title: seen.title,
            kind: Some(seen.kind),
            year: seen.year,
            ..Default::default()
        },
        revision: seen.revision,
    };
    let mut name = PhotoCollectionChange {
        title: Field::Set("Trip to the lake".into()),
        review: Some(review.clone()),
        ..Default::default()
    };
    assert_eq!(
        refusal(db.change_photo_collection(&sam(), &other, &name, &none())),
        Refusal::RecordChanged
    );
    let pick = db.add_photo_pick(&sam(), &first, &choose, &none()).unwrap();
    db.toggle_photo_vote(&sam(), &pick.id, Some(true), &none())
        .unwrap();
    let edited = db
        .change_photo_collection(&sam(), &first, &name, &none())
        .unwrap();
    assert!(edited.entry.is_some());
    let matched = db
        .change_photo_collection(&sam(), &first, &name, &none())
        .unwrap();
    assert!(matched.entry.is_none());
    name.title = Field::Set("Our boat".into());
    assert_eq!(
        refusal(db.change_photo_collection(&sam(), &first, &name, &none())),
        Refusal::RecordChanged
    );
    let now = db.photo_collection(&first).unwrap().unwrap().collection;
    assert_eq!(now.title, "Trip to the lake");
    assert_eq!(now.vote_count, 1);
    assert_eq!(
        db.photo_collection(&other).unwrap().unwrap().collection,
        next
    );
    name.review = Some(crate::PhotoReview {
        revision: String::new(),
        ..review
    });
    name.title = Field::Keep;
    name.note = Field::Set("At the lake".into());
    assert_eq!(
        refusal(db.change_photo_collection(&sam(), &first, &name, &none())),
        Refusal::RecordChanged
    );
}
