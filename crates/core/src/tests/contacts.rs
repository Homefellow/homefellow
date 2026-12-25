//! The family address book: adding, changing and removing households, their tags and year-by-year cards, the
//! refusals a child's phone and a family screen meet, and CSV preview, import and export: rows matched the same
//! on every phone, a second import of the same file recording nothing, and a large file split into entries that
//! each fit a bundle.

use homefellow_protocol::{
    Bundle, DeviceSigningKey, FullDate, HouseholdId, HouseholdKey, Kind, RowId, Value,
    MAX_BUNDLE_BYTES,
};

use super::harness::{sam, World};
use crate::contacts::{import_id, tag_id};
use crate::contacts_csv::{RowStatus, ENTRY_BUDGET, IMPORT_ACTOR};
use crate::edits::Refusal;
use crate::family_screen::DeviceSettingsChange;
use crate::limits::Role;
use crate::{
    CardYearChange, ContactChange, ContactsFilter, CoreError, CsvExport, CsvImport, ExportFormat,
    Field, NewContact, SaveOptions, Who, Write,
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
fn rose() -> RowId {
    RowId::from_bytes([0x80; 16])
}

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn token(t: &str) -> SaveOptions {
    SaveOptions::token(t)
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

/// The Riveras: phones for Sam and Jo, Nora's iPad (a child's) and the kitchen screen (shared), all in step, and
/// Grandma Rose in Home.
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
    writes.extend(person(rose(), "Grandma Rose", "other"));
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

fn millers() -> NewContact {
    NewContact {
        label: "The Miller Family".into(),
        greeting: Some("Alex & Priya".into()),
        members: Some("Alex, Priya, Leo, Maya".into()),
        street1: Some("12 Oak St".into()),
        city: Some("Springfield".into()),
        region: Some("IL".into()),
        postal_code: Some("62704".into()),
        tags: vec!["Holiday Cards".into(), "family".into()],
        ..Default::default()
    }
}

fn entries(w: &mut World, d: usize) -> i64 {
    w.store(d)
        .conn
        .query_row(r#"SELECT COUNT(*) FROM "log""#, [], |r| r.get(0))
        .unwrap()
}

fn labels(w: &mut World, d: usize, filter: &ContactsFilter) -> Vec<String> {
    w.store(d)
        .contacts_list(filter)
        .unwrap()
        .into_iter()
        .map(|c| c.label)
        .collect()
}

fn import(csv: &str) -> CsvImport {
    CsvImport {
        csv: csv.into(),
        ..Default::default()
    }
}

const RIVERAS_CSV: &str = "Family,Greeting,Street,Apt,City,State,Zip,Tags\r\n\
The Miller Family,Alex & Priya,12 Oak St,,Springfield,IL,62704,family; school\r\n\
Aunt Sarah,Sarah,\"400 Lake Shore Dr, Unit 9\",,Chicago,IL,60611-2030,family\r\n\
The Okafors,,77 Elm Ave,Apt 2B,Evanston,IL,60201,neighbors\r\n";

#[test]
fn households_their_tags_and_cards_are_changed_on_two_phones_and_converge() {
    let mut w = riveras();
    let mut new = millers();
    new.person = Some(rose());
    let added = w
        .store(SAM)
        .add_contact(&sam(), &new, &token("add-millers"))
        .unwrap();
    let id = added.id.clone();
    assert!(added.entry.is_some());
    // The same command again saves nothing more and names the same row.
    let again = w
        .store(SAM)
        .add_contact(&sam(), &new, &token("add-millers"))
        .unwrap();
    assert!(again.repeated);
    assert_eq!(again.id, id);
    let c = w.store(SAM).contact_get(&id).unwrap().unwrap();
    assert_eq!(c.label, "The Miller Family");
    assert_eq!(c.person, Some(rose()));
    assert_eq!(c.tags, ["family", "holiday_cards"]);
    assert!(c.missing_address.is_empty());
    w.sync();

    // Jo adds a tag and Sam another, at once: both stand.
    w.store(JO)
        .set_contact_tags(
            &jo(),
            &id,
            &["family".into(), "holiday_cards".into(), "neighbors".into()],
            &none(),
        )
        .unwrap();
    w.store(SAM)
        .set_contact_tags(
            &sam(),
            &id,
            &["family".into(), "holiday_cards".into(), "school".into()],
            &none(),
        )
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(
        w.store(JO).contact_get(&id).unwrap().unwrap().tags,
        ["family", "holiday_cards", "neighbors", "school"]
    );
    // Taking one off takes off only that one.
    w.store(SAM)
        .set_contact_tags(
            &sam(),
            &id,
            &["family".into(), "neighbors".into(), "school".into()],
            &none(),
        )
        .unwrap();
    let same = w
        .store(SAM)
        .set_contact_tags(
            &sam(),
            &id,
            &["Neighbors".into(), "family".into(), "school".into()],
            &none(),
        )
        .unwrap();
    assert!(same.entry.is_none(), "the same tags change nothing");

    // A change, and one that empties a column; the label can't be emptied.
    w.store(JO)
        .change_contact(
            &jo(),
            &id,
            &ContactChange {
                street2: Field::Set("Apt 1".into()),
                greeting: Field::Clear,
                verified_on: Field::Set(FullDate::parse("2026-11-20").unwrap()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    assert_eq!(
        refusal(w.store(JO).change_contact(
            &jo(),
            &id,
            &ContactChange {
                label: Field::Clear,
                ..Default::default()
            },
            &none()
        )),
        Refusal::Blank { field: "label" }
    );
    assert!(matches!(
        refusal(w.store(JO).change_contact(
            &jo(),
            &id,
            &ContactChange {
                person: Field::Set(RowId::random()),
                ..Default::default()
            },
            &none()
        )),
        Refusal::NotThere {
            table: "entity",
            ..
        }
    ));

    // A year's card, made once on each phone, is one row.
    let yes = CardYearChange {
        include: Field::Set(true),
        ..Default::default()
    };
    w.store(SAM)
        .set_card_year(&sam(), &id, "2026", &yes, &none())
        .unwrap();
    w.store(JO)
        .set_card_year(
            &jo(),
            &id,
            "2026",
            &CardYearChange {
                sent_on: Field::Set(FullDate::parse("2026-12-05").unwrap()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.store(JO)
        .set_card_year(&jo(), &id, "2025", &yes, &none())
        .unwrap();
    assert_eq!(
        refusal(w.store(JO).set_card_year(&jo(), &id, "26", &yes, &none())),
        Refusal::OutOfRange { field: "year" }
    );
    assert_eq!(
        refusal(w.store(JO).set_card_year(&jo(), &id, "3000", &yes, &none())),
        Refusal::OutOfRange { field: "year" }
    );
    w.sync();
    w.assert_converged();
    let c = w.store(SAM).contact_get(&id).unwrap().unwrap();
    assert_eq!(c.street2.as_deref(), Some("Apt 1"));
    assert_eq!(c.greeting, None);
    assert_eq!(c.verified_on.as_deref(), Some("2026-11-20"));
    assert_eq!(
        c.card_years
            .iter()
            .map(|y| y.year.as_str())
            .collect::<Vec<_>>(),
        ["2026", "2025"]
    );
    assert!(c.card_years[0].include);
    assert_eq!(c.card_years[0].sent_on.as_deref(), Some("2026-12-05"));

    // Another household, missing its address; filters.
    let sarah = w
        .store(SAM)
        .add_contact(
            &sam(),
            &NewContact {
                label: "Aunt Sarah".into(),
                city: Some("Chicago".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let all = ContactsFilter::default();
    assert_eq!(
        labels(&mut w, SAM, &all),
        ["Aunt Sarah", "The Miller Family"]
    );
    let f = |query: Option<&str>, tag: Option<&str>, year: Option<&str>, missing: bool| {
        ContactsFilter {
            query: query.map(Into::into),
            tag: tag.map(Into::into),
            year: year.map(Into::into),
            missing_address_only: missing,
            include_card_year: None,
        }
    };
    assert_eq!(
        labels(&mut w, SAM, &f(Some("ALEX"), None, None, false)),
        ["The Miller Family"]
    );
    assert_eq!(
        labels(&mut w, SAM, &f(Some("chicago"), None, None, false)),
        ["Aunt Sarah"]
    );
    assert_eq!(
        labels(&mut w, SAM, &f(None, Some("Neighbors"), None, false)),
        ["The Miller Family"]
    );
    assert_eq!(
        labels(&mut w, SAM, &f(None, None, Some("2026"), false)),
        ["The Miller Family"]
    );
    assert!(labels(&mut w, SAM, &f(None, None, Some("2024"), false)).is_empty());
    assert_eq!(
        labels(&mut w, SAM, &f(None, None, None, true)),
        ["Aunt Sarah"]
    );
    let shown = w
        .store(SAM)
        .contacts_list(&ContactsFilter {
            include_card_year: Some("2026".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(shown.len(), 2);
    assert!(shown[0].card_year.is_none());
    assert_eq!(shown[1].card_year.as_ref().unwrap().year, "2026");
    assert_eq!(
        refusal(
            w.store(SAM)
                .contacts_list(&f(None, None, Some("year"), false))
        ),
        Refusal::OutOfRange { field: "year" }
    );

    // Removing hides it everywhere.
    w.sync();
    w.store(JO).remove_contact(&jo(), &sarah, &none()).unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(labels(&mut w, SAM, &all), ["The Miller Family"]);
    assert!(w.store(SAM).contact_get(&sarah).unwrap().is_none());
    assert!(matches!(
        refusal(
            w.store(SAM)
                .change_contact(&sam(), &sarah, &ContactChange::default(), &none())
        ),
        Refusal::NotThere { .. }
    ));
    // Who set it: the person, from their own phone.
    let set = w
        .store(SAM)
        .who_set("contacts_household", &id, "street2")
        .unwrap()
        .unwrap();
    assert_eq!(set.by.map(|b| b.entity), Some(jo()));
}

#[test]
fn a_childs_phone_reads_the_address_book_and_a_family_screen_neither_reads_nor_changes_it() {
    let mut w = riveras();
    let id = w
        .store(SAM)
        .add_contact(&sam(), &millers(), &none())
        .unwrap()
        .id;
    w.sync();

    // Nora's iPad reads it, exports it, and changes nothing, through the typed functions or the door itself.
    assert_eq!(
        labels(&mut w, NORA_IPAD, &ContactsFilter::default()),
        ["The Miller Family"]
    );
    assert!(w.store(NORA_IPAD).contact_get(&id).unwrap().is_some());
    assert_eq!(
        w.store(NORA_IPAD)
            .contacts_export_csv(&CsvExport::default())
            .unwrap()
            .rows,
        1
    );
    let child = nora();
    assert_eq!(
        refusal(w.store(NORA_IPAD).add_contact(&child, &millers(), &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(w.store(NORA_IPAD).change_contact(
            &child,
            &id,
            &ContactChange {
                city: Field::Set("Peoria".into()),
                ..Default::default()
            },
            &none()
        )),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(w.store(NORA_IPAD).remove_contact(&child, &id, &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(
            w.store(NORA_IPAD)
                .set_contact_tags(&child, &id, &["fun".into()], &none())
        ),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(w.store(NORA_IPAD).set_card_year(
            &child,
            &id,
            "2026",
            &CardYearChange::default(),
            &none()
        )),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(
            w.store(NORA_IPAD)
                .contacts_preview_csv(&import(RIVERAS_CSV))
        ),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(
            w.store(NORA_IPAD)
                .contacts_import_csv(&child, &import(RIVERAS_CSV), &none())
        ),
        Refusal::ChildsDevice
    );
    for write in [
        Write::add(
            "contacts_household",
            [("label", Value::text("The Nora Fan Club"))],
        ),
        Write::set(
            "contacts_household",
            id.clone(),
            [("city", Value::text("Peoria"))],
        ),
        Write::add(
            "contacts_tag",
            [("household", Value::from(&id)), ("tag", Value::text("fun"))],
        ),
        Write::add(
            "contacts_card_year",
            [
                ("household", Value::from(&id)),
                ("year", Value::text("2026")),
            ],
        ),
    ] {
        assert_eq!(
            refusal(
                w.store(NORA_IPAD)
                    .save(Who::person(child.clone()), Kind::Edit, vec![write])
            ),
            Refusal::ChildsDevice
        );
    }

    // The kitchen screen neither reads it nor changes it.
    let screen = Who::actor("screen");
    assert_eq!(
        refusal(w.store(SCREEN).contacts_list(&ContactsFilter::default())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(w.store(SCREEN).contact_get(&id)),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(w.store(SCREEN).contacts_preview_csv(&import(RIVERAS_CSV))),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(w.store(SCREEN).contacts_export_csv(&CsvExport::default())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(w.store(SCREEN).add_contact(&sam(), &millers(), &none())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(
            w.store(SCREEN)
                .contacts_import_csv(&sam(), &import(RIVERAS_CSV), &none())
        ),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(w.store(SCREEN).save(
            screen,
            Kind::Edit,
            vec![Write::set(
                "contacts_household",
                id.clone(),
                [("city", Value::text("Peoria"))]
            )]
        )),
        Refusal::NotOnAScreen
    );
    w.sync();
    w.assert_converged();
}

#[test]
fn a_preview_says_what_an_import_does_and_importing_again_records_nothing() {
    let mut w = riveras();
    let long = "x".repeat(crate::edits::MAX_SHORT_TEXT + 1);
    let csv = format!(
        "{RIVERAS_CSV},,,,,,,\r\n,Nobody,1 Main St,,Peoria,IL,61602,\r\n{long},,,,,,,\r\n\
         the miller family,,,,,,62704,\r\n"
    );
    let before = entries(&mut w, SAM);
    let preview = w.store(SAM).contacts_preview_csv(&import(&csv)).unwrap();
    assert_eq!(entries(&mut w, SAM), before, "a preview records nothing");
    assert!(preview.has_label);
    let fields: Vec<_> = preview.columns.iter().map(|c| c.field).collect();
    assert_eq!(
        fields,
        [
            Some("label"),
            Some("greeting"),
            Some("street1"),
            Some("street2"),
            Some("city"),
            Some("region"),
            Some("postal_code"),
            Some("tags"),
        ]
    );
    let statuses: Vec<_> = preview.rows.iter().map(|r| (r.row, r.status)).collect();
    assert_eq!(
        statuses,
        [
            (2, RowStatus::New),
            (3, RowStatus::New),
            (4, RowStatus::New),
            (6, RowStatus::Invalid),
            (7, RowStatus::Invalid),
            (8, RowStatus::Invalid),
        ]
    );
    assert_eq!(preview.rows[3].problems, ["no_label"]);
    assert_eq!(preview.rows[4].problems, ["too_long:label"]);
    assert_eq!(preview.rows[5].problems, ["duplicate_of_row:2"]);
    assert_eq!(
        preview.rows[1].fields["street1"],
        "400 Lake Shore Dr, Unit 9"
    );
    assert_eq!(preview.rows[0].tags, ["family", "school"]);
    assert_eq!(
        preview.rows[0].id,
        Some(import_id("The Miller Family", "62704"))
    );
    assert_eq!(preview.counts.new, 3);
    assert_eq!(preview.counts.invalid, 3);

    let done = w
        .store(SAM)
        .contacts_import_csv(&sam(), &import(&csv), &token("import-1"))
        .unwrap();
    assert_eq!((done.added, done.invalid, done.updated), (3, 3, 0));
    assert_eq!(done.entries.len(), 1);
    let entry = w.store(SAM).entry(&done.entries[0]).unwrap().unwrap();
    assert_eq!(entry.by, Some(sam()));
    assert_eq!(entry.actor.as_deref(), Some(IMPORT_ACTOR));
    assert_eq!(entry.kind, Kind::Add);
    // The same command again is answered from its token.
    let repeated = w
        .store(SAM)
        .contacts_import_csv(&sam(), &import(&csv), &token("import-1"))
        .unwrap();
    assert!(repeated.repeated);
    assert_eq!(repeated.entries, done.entries);

    // The same file again, with a new command: everything unchanged, nothing recorded.
    let before = entries(&mut w, SAM);
    let preview = w.store(SAM).contacts_preview_csv(&import(&csv)).unwrap();
    assert_eq!(preview.counts.unchanged, 3);
    assert_eq!(preview.counts.new, 0);
    let again = w
        .store(SAM)
        .contacts_import_csv(&sam(), &import(&csv), &token("import-2"))
        .unwrap();
    assert!(again.entries.is_empty());
    assert_eq!(again.unchanged, 3);
    assert_eq!(entries(&mut w, SAM), before);

    // A changed cell, an empty one (never empties what's stored), a tag and a year for everyone.
    let changed = RIVERAS_CSV
        .replace("Springfield,IL,62704", "Springfield,,62704")
        .replace("Chicago", "Chicago Heights");
    let mut with = import(&changed);
    with.default_tag = Some("Holiday Cards".into());
    with.year = Some("2026".into());
    let preview = w.store(SAM).contacts_preview_csv(&with).unwrap();
    assert!(preview.rows.iter().all(|r| r.status == RowStatus::Update));
    assert_eq!(preview.rows[0].changes, ["tags", "card_year"]);
    assert_eq!(preview.rows[1].changes, ["city", "tags", "card_year"]);
    w.store(SAM)
        .contacts_import_csv(&sam(), &with, &none())
        .unwrap();
    let millers = import_id("The Miller Family", "62704");
    let c = w.store(SAM).contact_get(&millers).unwrap().unwrap();
    assert_eq!(c.region.as_deref(), Some("IL"));
    assert_eq!(c.tags, ["family", "holiday_cards", "school"]);
    assert!(c.card_years[0].include);
    assert_eq!(
        labels(
            &mut w,
            SAM,
            &ContactsFilter {
                year: Some("2026".into()),
                ..Default::default()
            }
        ),
        ["Aunt Sarah", "The Miller Family", "The Okafors"]
    );
    let before = entries(&mut w, SAM);
    assert!(w
        .store(SAM)
        .contacts_import_csv(&sam(), &with, &none())
        .unwrap()
        .entries
        .is_empty());
    assert_eq!(entries(&mut w, SAM), before);

    // Removed on Jo's phone: shown as previously removed, left alone, and brought back only when asked.
    w.sync();
    w.store(JO)
        .remove_contact(&jo(), &millers, &none())
        .unwrap();
    w.sync();
    let preview = w.store(SAM).contacts_preview_csv(&with).unwrap();
    assert_eq!(preview.rows[0].status, RowStatus::PreviouslyRemoved);
    assert_eq!(preview.counts.previously_removed, 1);
    let skipped = w
        .store(SAM)
        .contacts_import_csv(&sam(), &with, &none())
        .unwrap();
    assert_eq!(skipped.previously_removed, 1);
    assert!(skipped.entries.is_empty());
    assert!(w.store(SAM).contact_get(&millers).unwrap().is_none());
    let mut restore = with.clone();
    restore.restore_removed = true;
    let preview = w.store(SAM).contacts_preview_csv(&restore).unwrap();
    assert_eq!(preview.rows[0].status, RowStatus::Update);
    assert_eq!(preview.rows[0].changes, ["restored"]);
    let back = w
        .store(SAM)
        .contacts_import_csv(&sam(), &restore, &none())
        .unwrap();
    assert_eq!(back.restored, 1);
    let c = w.store(SAM).contact_get(&millers).unwrap().unwrap();
    assert_eq!(
        c.tags,
        ["family", "holiday_cards", "school"],
        "its tags came back with it"
    );
    w.sync();
    w.assert_converged();
}

#[test]
fn an_import_matches_a_household_added_by_hand_and_two_phones_importing_make_the_same_rows() {
    let mut w = riveras();
    // Added by hand, with a random id: matched by its label's plain form and postal code, not doubled.
    let by_hand = w
        .store(SAM)
        .add_contact(
            &sam(),
            &NewContact {
                label: "the okafors".into(),
                postal_code: Some("60201".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.sync();
    // Sam's and Jo's phones import the same file, apart.
    let a = w
        .store(SAM)
        .contacts_import_csv(&sam(), &import(RIVERAS_CSV), &none())
        .unwrap();
    let b = w
        .store(JO)
        .contacts_import_csv(&jo(), &import(RIVERAS_CSV), &none())
        .unwrap();
    assert_eq!((a.added, a.updated), (2, 1));
    assert_eq!((b.added, b.updated), (2, 1));
    w.sync();
    w.assert_converged();
    let list = w
        .store(JO)
        .contacts_list(&ContactsFilter::default())
        .unwrap();
    assert_eq!(list.len(), 3, "nothing doubled: {list:?}");
    let okafors = list.iter().find(|c| c.id == by_hand).unwrap();
    assert_eq!(okafors.label, "The Okafors");
    assert_eq!(okafors.street2.as_deref(), Some("Apt 2B"));
    assert_eq!(okafors.tags, ["neighbors"]);
    let sarah = import_id("Aunt Sarah", "60611-2030");
    assert!(list.iter().any(|c| c.id == sarah));
    // One tag row each, the same on both phones.
    assert!(w
        .row(JO, "contacts_tag", &tag_id(&sarah, "family"))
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
        && e.to_canonical_json()
            .is_ok_and(|j| j.len() < MAX_BUNDLE_BYTES)
}

/// A file of `n` households, each with a long note, every one on the 2026 list.
pub fn big_csv(n: usize) -> String {
    let mut csv = String::from("Name,Address 1,Address 2,City,State,Zip,Notes,Tags\n");
    for i in 0..n {
        csv.push_str(&format!(
            "The Family {i:04},{i} Maple Rd,,Riverton,IL,{:05},\"{}\",friends\n",
            60000 + i,
            format!("Met at the lake, year {i}. ").repeat(16)
        ));
    }
    csv
}

#[test]
fn a_large_import_is_split_into_entries_that_each_fit_a_bundle() {
    let mut w = riveras();
    let csv = big_csv(400);
    assert!(csv.len() > 150 * 1024);
    let mut big = import(&csv);
    big.year = Some("2026".into());
    let done = w
        .store(SAM)
        .contacts_import_csv(&sam(), &big, &none())
        .unwrap();
    assert_eq!(done.added, 400);
    assert!(
        done.entries.len() >= 3,
        "split into entries: {}",
        done.entries.len()
    );
    for id in &done.entries {
        let e = w.devices[SAM].store.entry(id).unwrap().unwrap();
        let size = e.to_canonical_json().unwrap().len();
        assert!(size < ENTRY_BUDGET * 2, "an entry of {size} bytes");
        assert!(fits_a_bundle(&e));
    }
    w.sync();
    w.assert_converged();
    assert_eq!(
        w.store(JO)
            .contacts_list(&ContactsFilter::default())
            .unwrap()
            .len(),
        400
    );
    let before = entries(&mut w, JO);
    assert!(w
        .store(JO)
        .contacts_import_csv(&jo(), &big, &none())
        .unwrap()
        .entries
        .is_empty());
    assert_eq!(entries(&mut w, JO), before);
}

#[test]
fn exports_take_each_printers_shape_filter_and_read_back() {
    let mut w = riveras();
    let mut with = import(RIVERAS_CSV);
    with.default_tag = Some("holiday_cards".into());
    w.store(SAM)
        .contacts_import_csv(&sam(), &with, &none())
        .unwrap();
    // One more, missing its address and with text a spreadsheet would run.
    w.store(SAM)
        .add_contact(
            &sam(),
            &NewContact {
                label: "=Uncle Ray".into(),
                phone: Some("+1 555 0100".into()),
                notes: Some("Moved, \"new\" address\nto come".into()),
                tags: vec!["family".into()],
                ..Default::default()
            },
            &none(),
        )
        .unwrap();

    let generic = w
        .store(SAM)
        .contacts_export_csv(&CsvExport::default())
        .unwrap();
    assert_eq!(generic.rows, 4);
    assert_eq!(generic.missing_address, 1);
    let mut lines = generic.csv.split("\r\n");
    assert_eq!(
        lines.next().unwrap(),
        "Label,Greeting,Members,Street 1,Street 2,City,Region,Postal Code,Country,Phone,Email,Notes,Tags,Verified On"
    );
    assert!(generic.csv.contains(
        "'=Uncle Ray,,,,,,,,,'+1 555 0100,,\"Moved, \"\"new\"\" address\nto come\",family,"
    ));

    // The generic file read into another household's address book (a fresh world) is the same address book.
    let mut other = World::new(&[sam()]);
    other
        .store(0)
        .contacts_import_csv(&sam(), &import(&generic.csv), &none())
        .unwrap();
    let strip = |c: crate::Contact| {
        (
            c.label,
            c.greeting,
            c.street1,
            c.street2,
            c.city,
            c.region,
            c.postal_code,
            c.phone,
            c.notes,
            c.tags,
        )
    };
    let ours: Vec<_> = w
        .store(SAM)
        .contacts_list(&ContactsFilter::default())
        .unwrap()
        .into_iter()
        .map(strip)
        .collect();
    let theirs: Vec<_> = other
        .store(0)
        .contacts_list(&ContactsFilter::default())
        .unwrap()
        .into_iter()
        .map(strip)
        .collect();
    assert_eq!(ours, theirs);

    let shutterfly = w
        .store(SAM)
        .contacts_export_csv(&CsvExport {
            format: ExportFormat::Shutterfly,
            tag: Some("holiday_cards".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(shutterfly.rows, 3);
    assert_eq!(
        shutterfly.csv,
        "Name,Address Line 1,Address Line 2,City,State,Zip Code,Country\r\n\
         Aunt Sarah,\"400 Lake Shore Dr, Unit 9\",,Chicago,IL,60611-2030,\r\n\
         The Miller Family,12 Oak St,,Springfield,IL,62704,\r\n\
         The Okafors,77 Elm Ave,Apt 2B,Evanston,IL,60201,\r\n"
    );
    let minted = w
        .store(SAM)
        .contacts_export_csv(&CsvExport {
            format: ExportFormat::Minted,
            only_complete: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!((minted.rows, minted.left_out), (3, 1));
    assert!(minted.csv.starts_with(
        "Name on Envelope,Street Address 1,Street Address 2,City,State/Province,Zip/Postal Code,Country,Email\r\n"
    ));
    let avery = w
        .store(SAM)
        .contacts_export_csv(&CsvExport {
            format: ExportFormat::Avery,
            tag: Some("family".into()),
            only_complete: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!((avery.rows, avery.left_out), (2, 1));
    assert!(avery
        .csv
        .starts_with("Envelope Name,Address 1,Address 2,City,State,Postal Code,Country\r\n"));
}

#[test]
fn a_file_without_a_label_column_or_with_a_bad_option_is_refused() {
    let mut w = riveras();
    let no_label = import("Street,City\n1 Main St,Peoria\n");
    let preview = w.store(SAM).contacts_preview_csv(&no_label).unwrap();
    assert!(!preview.has_label);
    assert!(preview.rows.iter().all(|r| r.problems == ["no_label"]));
    assert_eq!(
        refusal(w.store(SAM).contacts_import_csv(&sam(), &no_label, &none())),
        Refusal::Blank { field: "label" }
    );
    // First and last names make a label when there's no label column.
    let names = import("First Name,Last Name,Zip\nAlex,Miller,62704\n");
    let preview = w.store(SAM).contacts_preview_csv(&names).unwrap();
    assert_eq!(preview.rows[0].label.as_deref(), Some("Alex Miller"));
    assert_eq!(
        refusal(w.store(SAM).contacts_preview_csv(&import(""))),
        Refusal::Blank { field: "csv" }
    );
    let mut bad_year = import(RIVERAS_CSV);
    bad_year.year = Some("1776".into());
    assert_eq!(
        refusal(w.store(SAM).contacts_preview_csv(&bad_year)),
        Refusal::OutOfRange { field: "year" }
    );
    let mut bad_tag = import(RIVERAS_CSV);
    bad_tag.default_tag = Some(" , ".into());
    assert_eq!(
        refusal(w.store(SAM).contacts_preview_csv(&bad_tag)),
        Refusal::Blank { field: "tag" }
    );
    let huge = import(&"x".repeat(crate::contacts_csv::MAX_CSV_BYTES + 1));
    assert!(matches!(
        refusal(w.store(SAM).contacts_preview_csv(&huge)),
        Refusal::TooLong { field: "csv", .. }
    ));
    // A mapping names a column the common names miss, and leaves another out.
    let odd = CsvImport {
        csv: "Who,Mail To,Zip\nThe Okafors,77 Elm Ave,60201\n".into(),
        mapping: Some(
            [
                ("label".to_owned(), Some("Who".to_owned())),
                ("street1".to_owned(), Some("Mail To".to_owned())),
                ("postal_code".to_owned(), None),
            ]
            .into_iter()
            .collect(),
        ),
        ..Default::default()
    };
    let preview = w.store(SAM).contacts_preview_csv(&odd).unwrap();
    assert_eq!(
        preview.rows[0].fields.get("street1").map(String::as_str),
        Some("77 Elm Ave")
    );
    assert!(!preview.rows[0].fields.contains_key("postal_code"));
    assert_eq!(preview.rows[0].missing_address, ["city", "postal_code"]);
}

#[test]
fn a_household_added_again_by_hand_after_its_import_was_removed_is_matched_not_doubled() {
    let mut w = riveras();
    // The address book starts off; a household in it turns it on until a grown-up says otherwise.
    assert_eq!(
        w.store(SAM).household_apps().unwrap().get("contacts"),
        Some(&false)
    );
    w.store(SAM)
        .contacts_import_csv(&sam(), &import(RIVERAS_CSV), &none())
        .unwrap();
    assert_eq!(
        w.store(SAM).household_apps().unwrap().get("contacts"),
        Some(&true)
    );
    w.store(SAM)
        .set_household_app(&sam(), "contacts", false, &none())
        .unwrap();
    assert_eq!(
        w.store(SAM).household_apps().unwrap().get("contacts"),
        Some(&false)
    );

    let millers = import_id("The Miller Family", "62704");
    w.store(SAM)
        .remove_contact(&sam(), &millers, &none())
        .unwrap();
    let again = w
        .store(SAM)
        .add_contact(
            &sam(),
            &NewContact {
                label: "the Miller family".into(),
                postal_code: Some("62704".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let mut restore = import(RIVERAS_CSV);
    restore.restore_removed = true;
    let preview = w.store(SAM).contacts_preview_csv(&restore).unwrap();
    assert_eq!(preview.rows[0].id, Some(again.clone()));
    assert_eq!(preview.rows[0].status, RowStatus::Update);
    w.store(SAM)
        .contacts_import_csv(&sam(), &restore, &none())
        .unwrap();
    assert!(
        w.store(SAM).contact_get(&millers).unwrap().is_none(),
        "the removed row stays removed"
    );
    let list = w
        .store(SAM)
        .contacts_list(&ContactsFilter::default())
        .unwrap();
    assert_eq!(
        list.iter()
            .filter(|c| c.postal_code.as_deref() == Some("62704"))
            .count(),
        1
    );
    assert_eq!(
        w.store(SAM)
            .contact_get(&again)
            .unwrap()
            .unwrap()
            .street1
            .as_deref(),
        Some("12 Oak St")
    );
    // Blank filters are no filter.
    let blank = ContactsFilter {
        query: Some(" ".into()),
        tag: Some(String::new()),
        year: Some(String::new()),
        ..Default::default()
    };
    assert_eq!(w.store(SAM).contacts_list(&blank).unwrap().len(), 3);
}

#[test]
fn the_search_looks_in_tags_but_not_notes_or_the_country() {
    let mut w = riveras();
    let mut new = millers();
    new.country = Some("Canada".into());
    new.notes = Some("Met at swim lessons".into());
    w.store(SAM).add_contact(&sam(), &new, &none()).unwrap();
    let q = |w: &mut World, query: &str| {
        labels(
            w,
            SAM,
            &ContactsFilter {
                query: Some(query.into()),
                ..Default::default()
            },
        )
    };
    for found in ["holiday", "Holiday Cards", "holiday_cards", "FAMILY"] {
        assert_eq!(q(&mut w, found), ["The Miller Family"], "{found}");
    }
    for missed in ["canada", "swim", "christmas"] {
        assert!(q(&mut w, missed).is_empty(), "{missed}");
    }
}

#[test]
fn the_address_editor_checks_only_the_columns_it_changes_and_keeps_the_first_author() {
    use crate::contacts::ContactReview;
    let mut w = riveras();
    let before = millers();
    let id = w
        .store(SAM)
        .add_contact(&sam(), &before, &none())
        .unwrap()
        .id;
    let review = ContactReview {
        id: id.clone(),
        before,
        tags: vec!["Book Club".into()],
    };
    w.sync();
    let date = FullDate::parse("2026-11-20").unwrap();
    let edited = w
        .store(JO)
        .change_contact(
            &jo(),
            &id,
            &ContactChange {
                person: Field::Set(rose()),
                verified_on: Field::Set(date),
                city: Field::Set("Chicago".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    let count = entries(&mut w, SAM);
    for change in [
        ContactChange {
            person: Field::Clear,
            ..Default::default()
        },
        ContactChange {
            verified_on: Field::Clear,
            ..Default::default()
        },
        ContactChange {
            city: Field::Set("Evanston".into()),
            ..Default::default()
        },
    ] {
        let change = ContactChange {
            review: Some(review.clone()),
            greeting: Field::Clear,
            ..change
        };
        assert_eq!(
            refusal(w.store(SAM).change_contact(&sam(), &id, &change, &none())),
            Refusal::RecordChanged
        );
    }
    let mut change = ContactChange {
        city: Field::Set(" Chicago ".into()),
        verified_on: Field::Set(date),
        person: Field::Set(rose()),
        greeting: Field::Clear,
        review: Some(ContactReview {
            id: RowId::random(),
            ..review.clone()
        }),
        ..Default::default()
    };
    assert_eq!(
        refusal(w.store(SAM).change_contact(&sam(), &id, &change, &none())),
        Refusal::RecordChanged
    );
    assert_eq!(entries(&mut w, SAM), count);
    let card = w.store(SAM).contact_get(&id).unwrap().unwrap();
    assert_eq!(card.greeting.as_deref(), Some("Alex & Priya"));
    assert_eq!(card.tags, ["family", "holiday_cards"]);
    change.review = Some(review);
    let saved = w
        .store(SAM)
        .change_contact(&sam(), &id, &change, &none())
        .unwrap();
    assert_eq!(entries(&mut w, SAM), count + 1);
    w.sync();
    w.assert_converged();
    for column in ["person", "verified_on", "city"] {
        let who = w
            .store(SAM)
            .who_set("contacts_household", &id, column)
            .unwrap()
            .unwrap();
        assert_eq!(who.by.unwrap().entity, jo());
        assert_eq!(Some(who.entry), edited.entry);
    }
    assert_eq!(
        w.store(SAM)
            .who_set("contacts_household", &id, "greeting")
            .unwrap()
            .unwrap()
            .entry,
        saved.entry.unwrap()
    );
    let after = w.store(JO).contact_get(&id).unwrap().unwrap();
    assert!(after.greeting.is_none());
    assert_eq!(after.tags, ["book_club"]);
}

#[test]
fn the_tag_limit_applies_after_merging_and_a_no_op_has_a_receipt() {
    use crate::contacts::{ContactReview, MAX_TAGS};
    let mut w = riveras();
    let before = NewContact {
        label: "The Okafors".into(),
        ..Default::default()
    };
    let id = w
        .store(SAM)
        .add_contact(&sam(), &before, &none())
        .unwrap()
        .id;
    let mut change = ContactChange {
        street1: Field::Set("12 Oak St".into()),
        review: Some(ContactReview {
            id: id.clone(),
            before,
            tags: vec!["school".into()],
        }),
        ..Default::default()
    };
    let tags: Vec<_> = (0..MAX_TAGS).map(|i| format!("book_{i}")).collect();
    w.store(SAM)
        .set_contact_tags(&sam(), &id, &tags, &none())
        .unwrap();
    let count = entries(&mut w, SAM);
    assert!(matches!(
        refusal(w.store(SAM).change_contact(&sam(), &id, &change, &none())),
        Refusal::TooMany { what: "tags", .. }
    ));
    assert_eq!(entries(&mut w, SAM), count);
    assert!(w
        .store(SAM)
        .contact_get(&id)
        .unwrap()
        .unwrap()
        .street1
        .is_none());
    change.street1 = Field::Keep;
    change.review.as_mut().unwrap().tags = vec!["book 0".into()];
    let receipt = token("already-added");
    assert!(w
        .store(SAM)
        .change_contact(&sam(), &id, &change, &receipt)
        .unwrap()
        .entry
        .is_none());
    assert_eq!(entries(&mut w, SAM), count);
    w.store(SAM)
        .set_contact_tags(&sam(), &id, &[], &none())
        .unwrap();
    assert!(
        w.store(SAM)
            .change_contact(&sam(), &id, &change, &receipt)
            .unwrap()
            .repeated
    );
    assert!(w
        .store(SAM)
        .contact_get(&id)
        .unwrap()
        .unwrap()
        .tags
        .is_empty());
}

#[test]
fn a_csv_row_does_not_pick_between_two_households_with_the_same_name_and_zip() {
    let mut w = riveras();
    let ids: Vec<_> = ["1 Oak Street", "2 Oak Street"]
        .into_iter()
        .map(|street| {
            let new = NewContact {
                street1: Some(street.into()),
                ..millers()
            };
            w.store(SAM).add_contact(&sam(), &new, &none()).unwrap().id
        })
        .collect();
    let csv = import("Name,Street,ZIP\nThe Miller Family,9 Pine Ave,62704\n");
    let preview = w.store(SAM).contacts_preview_csv(&csv).unwrap();
    assert_eq!(preview.rows[0].status, RowStatus::Invalid);
    assert_eq!(preview.rows[0].problems, ["ambiguous_household"]);
    assert!(preview.rows[0].id.is_none());
    let saved = w
        .store(SAM)
        .contacts_import_csv(&sam(), &csv, &none())
        .unwrap();
    assert!(saved.entries.is_empty());
    assert_eq!(saved.invalid, 1);
    for (id, expected) in ids.iter().zip(["1 Oak Street", "2 Oak Street"]) {
        let c = w.store(SAM).contact_get(id).unwrap().unwrap();
        assert_eq!(c.street1.as_deref(), Some(expected));
    }
}

#[test]
fn importing_requires_the_same_options_rows_and_file_as_the_review() {
    let mut w = riveras();
    let mut source = import(RIVERAS_CSV);
    let first = w.store(SAM).contacts_preview_csv(&source).unwrap();
    source.revision = Some(first.revision);
    for changed in [
        CsvImport {
            default_tag: Some("family".into()),
            ..source.clone()
        },
        CsvImport {
            restore_removed: true,
            ..source.clone()
        },
        CsvImport {
            year: Some("2026".into()),
            ..source.clone()
        },
        CsvImport {
            mapping: Some([("street1".into(), None)].into_iter().collect()),
            ..source.clone()
        },
        CsvImport {
            csv: RIVERAS_CSV.replace("12 Oak St", "15 Oak St"),
            ..source.clone()
        },
    ] {
        assert_eq!(
            refusal(w.store(SAM).contacts_import_csv(&sam(), &changed, &none())),
            Refusal::RecordChanged
        );
        assert!(w
            .store(SAM)
            .contacts_list(&ContactsFilter::default())
            .unwrap()
            .is_empty());
    }
    let saved = w
        .store(SAM)
        .contacts_import_csv(&sam(), &source, &none())
        .unwrap();
    assert_eq!(saved.added, 3);
}

#[test]
fn an_empty_card_update_can_be_acknowledged_after_the_address_is_removed() {
    let mut w = riveras();
    let db = w.store(SAM);
    let id = db.add_contact(&sam(), &millers(), &none()).unwrap().id;
    let form = CardYearChange {
        include: Field::Set(true),
        ..Default::default()
    };
    db.set_card_year(&sam(), &id, "2026", &form, &none())
        .unwrap();

    let empty = CardYearChange::default();
    let options = token("keep-the-card");
    let first = db
        .set_card_year(&sam(), &id, "2026", &empty, &options)
        .unwrap();
    assert!(first.entry.is_none() && !first.repeated);
    db.remove_contact(&sam(), &id, &none()).unwrap();
    let again = db
        .set_card_year(&sam(), &id, "2026", &empty, &options)
        .unwrap();
    assert!(again.entry.is_none() && again.repeated);
    assert_eq!(again.id, id);
    assert!(db.contact_get(&id).unwrap().is_none());
}

#[test]
fn merge_moves_only_live_contact_links_and_undo_restores_them() {
    let mut w = riveras();
    let into = super::home::person(&mut w, SAM, "Jo Rivera");
    let draft = NewContact {
        label: "Riveras".into(),
        person: Some(jo()),
        tags: vec!["family".into()],
        ..Default::default()
    };
    let add = |w: &mut World, label: &str, person| {
        let contact = NewContact {
            label: label.into(),
            person,
            ..draft.clone()
        };
        w.store(JO)
            .add_contact(&jo(), &contact, &none())
            .unwrap()
            .id
    };
    let id = add(&mut w, "Riveras", Some(jo()));
    let second = add(&mut w, "Jo", Some(jo()));
    let gone = add(&mut w, "Old address", Some(jo()));
    let unlinked = add(&mut w, "No link", None);
    w.store(JO).remove_contact(&jo(), &gone, &none()).unwrap();
    let card = CardYearChange {
        include: Field::Set(true),
        ..Default::default()
    };
    w.store(JO)
        .set_card_year(&jo(), &id, "2026", &card, &none())
        .unwrap();
    w.sync();
    let before = w.store(SAM).contact_get(&id).unwrap().unwrap();
    let opts = token("merge-jo");
    for (d, denied) in [
        (NORA_IPAD, Refusal::ChildsDevice),
        (SCREEN, Refusal::NotOnAScreen),
    ] {
        let count = entries(&mut w, d);
        assert_eq!(
            refusal(w.store(d).merge_people(&nora(), &jo(), &into, &opts)),
            denied
        );
        assert_eq!(entries(&mut w, d), count);
    }
    let count = entries(&mut w, SAM);
    let merged = w
        .store(SAM)
        .merge_people(&sam(), &jo(), &into, &opts)
        .unwrap();
    let retry = w
        .store(SAM)
        .merge_people(&sam(), &jo(), &into, &opts)
        .unwrap();
    assert!(retry.repeated);
    assert_eq!(retry.entry, merged.entry);
    assert_eq!(retry.id, into);
    assert_eq!(entries(&mut w, SAM), count + 1);
    w.sync();
    w.assert_converged();
    let entry = merged.entry.unwrap();
    assert_eq!(w.store(SAM).entry(&entry).unwrap().unwrap().needs, 1);
    let device = RowId::from_bytes(*w.store(JO).device_id().unwrap().as_bytes());
    for d in [SAM, JO] {
        let mut expected = before.clone();
        expected.person = Some(into.clone());
        assert_eq!(w.store(d).contact_get(&id).unwrap().unwrap(), expected);
        assert_eq!(
            w.store(d).contact_get(&second).unwrap().unwrap().person,
            Some(into.clone())
        );
        assert_eq!(
            w.store(d).contact_get(&unlinked).unwrap().unwrap().person,
            None
        );
        assert_eq!(
            w.row(d, "contacts_household", &gone).unwrap().get("person"),
            &Value::from(&jo())
        );
        assert_eq!(
            w.row(d, "device", &device).unwrap().get("person"),
            &Value::from(&jo())
        );
        let line =
            homefellow_protocol::Line::plain("contacts_household", id.clone(), "person").unwrap();
        let history = w.store(d).history(&line).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].by, Some(jo()));
        assert_eq!(history[1].entry, entry);
        assert_eq!(history[1].by, Some(sam()));
    }

    let stale = ContactChange {
        person: Field::Set(rose()),
        review: Some(crate::contacts::ContactReview {
            id: id.clone(),
            tags: draft.tags.clone(),
            before: draft,
        }),
        ..Default::default()
    };
    let count = entries(&mut w, JO);
    assert_eq!(
        refusal(w.store(JO).change_contact(&jo(), &id, &stale, &none())),
        Refusal::RecordChanged
    );
    assert_eq!(entries(&mut w, JO), count);
    w.store(SAM).undo(entry, sam()).unwrap();
    w.sync();
    w.assert_converged();
    for d in [SAM, JO] {
        assert_eq!(w.store(d).contact_get(&id).unwrap().unwrap(), before);
        assert_eq!(
            w.store(d).contact_get(&second).unwrap().unwrap().person,
            Some(jo())
        );
    }
}

#[test]
fn a_legacy_merge_with_no_destination_preserves_the_contact_link() {
    // The V1 edit made by an older phone for two identically named people
    // without other references contains just the departure.
    let mut w = riveras();
    let from = super::home::person(&mut w, SAM, "Jo");
    let contact = NewContact {
        label: "Riveras".into(),
        person: Some(from.clone()),
        ..Default::default()
    };
    let id = w
        .store(SAM)
        .add_contact(&sam(), &contact, &none())
        .unwrap()
        .id;
    w.store(SAM)
        .mark_gone(&sam(), &from, None, Some(crate::merge::MERGED_WHY), &none())
        .unwrap();
    w.sync();
    w.restart(JO, 1);
    w.assert_converged();
    assert_eq!(
        w.store(JO).contact_get(&id).unwrap().unwrap().person,
        Some(from)
    );
}
