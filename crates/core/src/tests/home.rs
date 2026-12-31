//! The home's typed functions: what each saves (only what changed), its refusals, undo, and a repeated token
//! saving once.

use homefellow_protocol::{Date, FullDate, RowId, Value};

use super::harness::{jo, sam, World};
use crate::edits::{Field, Refusal};
use crate::home::{
    details_for, AnimalFields, ApplianceFields, EntityChange, EntityType, HouseholdChange,
    KindFields, NewEntity, PersonFields, ProviderFields, VehicleFields,
};
use crate::{CoreError, Done, SaveOptions, StoredEvents};

pub(super) fn day(s: &str) -> FullDate {
    FullDate::parse(s).unwrap()
}

pub(super) fn none() -> SaveOptions {
    SaveOptions::default()
}

pub(super) fn add(w: &mut World, d: usize, name: &str, fields: KindFields) -> RowId {
    let by = w.devices[d].person.clone();
    w.store(d)
        .add_entity(
            &by,
            &NewEntity {
                name: name.into(),
                picture: None,
                fields,
            },
            &none(),
        )
        .unwrap()
        .id
}

pub(super) fn dog(w: &mut World, d: usize, name: &str) -> RowId {
    add(
        w,
        d,
        name,
        KindFields::Animal(AnimalFields {
            kind: Field::Set("dog".into()),
            ..Default::default()
        }),
    )
}

pub(super) fn person(w: &mut World, d: usize, name: &str) -> RowId {
    add(
        w,
        d,
        name,
        KindFields::Person(PersonFields {
            role: Field::Set("adult".into()),
            ..Default::default()
        }),
    )
}

pub(super) fn provider(w: &mut World, d: usize, name: &str, does: &str) -> RowId {
    add(
        w,
        d,
        name,
        KindFields::Provider(ProviderFields {
            does: Field::Set(does.into()),
            ..Default::default()
        }),
    )
}

pub(super) fn page_of(w: &World, id: &RowId, today: FullDate) -> crate::EntityPage {
    let store = &w.devices[0].store;
    store
        .entity_page(id, today, &StoredEvents(store))
        .unwrap()
        .unwrap()
}

fn change_fields(w: &mut World, id: &RowId, fields: KindFields) -> Done {
    let change = EntityChange {
        fields: Some(fields),
        ..Default::default()
    };
    w.store(0)
        .change_entity(&sam(), id, &change, &none())
        .unwrap()
}

fn refused(r: crate::Result<Done>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// How many lines the entry a function recorded set.
fn lines(w: &mut World, done: &Done) -> usize {
    let e = done.entry.expect("something changed");
    w.store(0).entry(&e).unwrap().unwrap().changes.len()
}

#[test]
fn adding_an_entity_is_one_entry_with_its_columns_and_undo_takes_it_away() {
    let mut w = World::new(&[sam()]);
    let new = NewEntity {
        name: "  the Honda ".into(),
        picture: None,
        fields: KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            make: Field::Set("Honda".into()),
            model: Field::Set("CR-V".into()),
            year: Field::Set(2019),
            plate: Field::Set("  ".into()),
            ..Default::default()
        }),
    };
    let done = w.store(0).add_entity(&sam(), &new, &none()).unwrap();
    // type, name, left; kind, make, model, year. The blank plate isn't written.
    assert_eq!(lines(&mut w, &done), 7);
    let honda = w.row(0, "entity", &done.id).unwrap();
    assert_eq!(honda.get("name"), &Value::text("the Honda"));
    assert_eq!(
        w.row(0, "vehicle", &done.id).unwrap().get("year"),
        &Value::Number(2019)
    );
    assert_eq!(w.store(0).home_lists().unwrap().vehicles.len(), 1);
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    assert!(w.row(0, "entity", &done.id).is_none());
    assert!(w.store(0).home_lists().unwrap().vehicles.is_empty());
}

#[test]
fn a_repeated_token_saves_once_and_hands_back_the_first_id() {
    let mut w = World::new(&[sam()]);
    let new = NewEntity {
        name: "Biscuit".into(),
        picture: None,
        fields: KindFields::empty(EntityType::Animal),
    };
    let first = w
        .store(0)
        .add_entity(&sam(), &new, &SaveOptions::token("cmd-1"))
        .unwrap();
    let again = w
        .store(0)
        .add_entity(&sam(), &new, &SaveOptions::token("cmd-1"))
        .unwrap();
    assert!(again.repeated);
    assert_eq!(
        (again.id.clone(), again.entry),
        (first.id.clone(), first.entry)
    );
    assert_eq!(w.store(0).home_lists().unwrap().animals.len(), 1);
    // The same for a change, a removal and a household change.
    let change = EntityChange {
        name: Field::Set("Biscuit B.".into()),
        ..Default::default()
    };
    let c1 = w
        .store(0)
        .change_entity(&sam(), &first.id, &change, &SaveOptions::token("cmd-2"))
        .unwrap();
    let c2 = w
        .store(0)
        .change_entity(&sam(), &first.id, &change, &SaveOptions::token("cmd-2"))
        .unwrap();
    assert_eq!(c1.entry, c2.entry);
    assert!(c2.repeated);
    let n1 = w
        .store(0)
        .add_other_name(&sam(), &first.id, "the dog", &SaveOptions::token("cmd-3"))
        .unwrap();
    let n2 = w
        .store(0)
        .add_other_name(&sam(), &first.id, "the dog", &SaveOptions::token("cmd-3"))
        .unwrap();
    assert_eq!((n1.entry, n1.id.clone()), (n2.entry, n2.id));
    let count = w.store(0).clock_state().unwrap().1;
    w.store(0)
        .add_other_name(&sam(), &first.id, "the dog", &SaveOptions::token("cmd-3"))
        .unwrap();
    assert_eq!(w.store(0).clock_state().unwrap().1, count);
}

#[test]
fn a_change_saves_only_what_differs() {
    let mut w = World::new(&[sam()]);
    let jo_p = person(&mut w, 0, "Jo");
    let change = EntityChange {
        name: Field::Set("Jo".into()),
        fields: Some(KindFields::Person(PersonFields {
            birthday: Field::Set(Date::parse("--03-03").unwrap()),
            role: Field::Set("adult".into()),
            phone: Field::Set("555-0101".into()),
            ..Default::default()
        })),
        ..Default::default()
    };
    let done = w
        .store(0)
        .change_entity(&sam(), &jo_p, &change, &none())
        .unwrap();
    // The name and role are as they were: only birthday and phone are recorded.
    assert_eq!(lines(&mut w, &done), 2);
    let again = w
        .store(0)
        .change_entity(&sam(), &jo_p, &change, &none())
        .unwrap();
    assert_eq!(again.entry, None);
    // Emptying a line is a change to null.
    let clear = EntityChange {
        fields: Some(KindFields::Person(PersonFields {
            phone: Field::Clear,
            ..Default::default()
        })),
        ..Default::default()
    };
    let done = w
        .store(0)
        .change_entity(&sam(), &jo_p, &clear, &none())
        .unwrap();
    assert_eq!(lines(&mut w, &done), 1);
    assert_eq!(
        w.row(0, "person", &jo_p).unwrap().get("phone"),
        &Value::Null
    );
    // Undo puts the phone back.
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    assert_eq!(
        w.row(0, "person", &jo_p).unwrap().get("phone"),
        &Value::text("555-0101")
    );
}

#[test]
fn entity_refusals_are_typed() {
    let mut w = World::new(&[sam()]);
    let jo_p = person(&mut w, 0, "Jo");
    let blank = NewEntity {
        name: " ".into(),
        picture: None,
        fields: KindFields::empty(EntityType::Person),
    };
    assert_eq!(
        refused(w.store(0).add_entity(&sam(), &blank, &none())),
        Refusal::Blank { field: "name" }
    );
    let other = EntityChange {
        fields: Some(KindFields::empty(EntityType::Animal)),
        ..Default::default()
    };
    assert_eq!(
        refused(w.store(0).change_entity(&sam(), &jo_p, &other, &none())),
        Refusal::FieldsForAnotherType {
            wanted: "person",
            given: "animal"
        }
    );
    let unname = EntityChange {
        name: Field::Clear,
        ..Default::default()
    };
    assert_eq!(
        refused(w.store(0).change_entity(&sam(), &jo_p, &unname, &none())),
        Refusal::Blank { field: "name" }
    );
    let nobody = RowId::random();
    assert!(matches!(
        refused(w.store(0).change_entity(&sam(), &nobody, &unname, &none())),
        Refusal::NotThere {
            table: "entity",
            ..
        }
    ));
    // The door's own checks: a word not on the list, a date of the wrong form.
    let bad_role = NewEntity {
        name: "Nora".into(),
        picture: None,
        fields: KindFields::Person(PersonFields {
            role: Field::Set("boss".into()),
            ..Default::default()
        }),
    };
    assert!(matches!(
        w.store(0).add_entity(&sam(), &bad_role, &none()),
        Err(CoreError::UnknownWord { .. })
    ));
    let bad_date = NewEntity {
        name: "Nora".into(),
        picture: None,
        fields: KindFields::Person(PersonFields {
            birthday: Field::Set(Date::parse("2018-05").unwrap()),
            ..Default::default()
        }),
    };
    assert!(matches!(
        w.store(0).add_entity(&sam(), &bad_date, &none()),
        Err(CoreError::WrongType { .. })
    ));
    let long = NewEntity {
        name: "x".repeat(2000),
        picture: None,
        fields: KindFields::empty(EntityType::Person),
    };
    assert!(matches!(
        refused(w.store(0).add_entity(&sam(), &long, &none())),
        Refusal::TooLong { .. }
    ));
    // Nothing refused left an entry behind.
    assert_eq!(w.store(0).clock_state().unwrap().1, 1);
}

#[test]
fn a_shared_reminder_stays_active_for_the_provider_without_reviving_the_old_item() {
    let mut w = World::new(&[sam()]);
    let pump = add(
        &mut w,
        0,
        "Sump pump",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("other".into()),
            ..Default::default()
        }),
    );
    let service = provider(&mut w, 0, "River Plumbing", "plumber");
    let reminder = w
        .store(0)
        .add_todo(
            &sam(),
            &crate::NewTodo {
                title: "Call about the pump".into(),
                about: vec![pump.clone(), service.clone()],
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let today = day("2026-12-01");
    assert_eq!(page_of(&w, &pump, today).todos[0].id, reminder);
    let removed = w
        .store(0)
        .mark_gone(&sam(), &pump, None, None, &none())
        .unwrap();
    assert_eq!(page_of(&w, &service, today).todos[0].id, reminder);
    // The association stays intact for Bring back. Clients suppress Coming up on former items.
    let old = page_of(&w, &pump, today);
    assert!(old.left.is_some());
    assert_eq!(old.todos[0].id, reminder);
    assert!(old
        .service
        .iter()
        .all(|history| history.reminders.is_empty()));
    assert!(w.store(0).home_lists().unwrap().appliances.is_empty());
    w.store(0).undo(removed.entry.unwrap(), sam()).unwrap();
    assert_eq!(page_of(&w, &pump, today).todos[0].id, reminder);
    w.store(0)
        .mark_gone(&sam(), &pump, None, None, &none())
        .unwrap();
    w.store(0).bring_back(&sam(), &pump, &none()).unwrap();
    assert_eq!(page_of(&w, &pump, today).todos[0].id, reminder);
    assert_eq!(page_of(&w, &service, today).todos.len(), 1);
}

#[test]
fn an_entity_marked_gone_leaves_the_lists_and_its_page_says_when_and_why() {
    let mut w = World::new(&[sam()]);
    let sienna = add(
        &mut w,
        0,
        "the Sienna",
        KindFields::empty(EntityType::Vehicle),
    );
    let done = w
        .store(0)
        .mark_gone(
            &sam(),
            &sienna,
            Some(Date::parse("2027-01-10").unwrap()),
            Some("sold"),
            &none(),
        )
        .unwrap();
    assert_eq!(lines(&mut w, &done), 1);
    assert!(w.store(0).home_lists().unwrap().vehicles.is_empty());
    let page = page_of(&w, &sienna, day("2027-01-11"));
    let left = page.left.unwrap();
    assert_eq!(
        (left.on.as_deref(), left.why.as_deref()),
        (Some("2027-01-10"), Some("sold"))
    );
    // Saying it again saves nothing; bringing it back clears when and why.
    assert_eq!(
        w.store(0)
            .mark_gone(
                &sam(),
                &sienna,
                Some(Date::parse("2027-01-10").unwrap()),
                Some("sold"),
                &none()
            )
            .unwrap()
            .entry,
        None
    );
    w.store(0).bring_back(&sam(), &sienna, &none()).unwrap();
    assert_eq!(w.store(0).home_lists().unwrap().vehicles.len(), 1);
    // Undoing the bring-back makes it gone again.
    let gone_again = w
        .store(0)
        .mark_gone(&sam(), &sienna, None, None, &none())
        .unwrap();
    w.store(0).undo(gone_again.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(0).home_lists().unwrap().vehicles.len(), 1);
}

#[test]
fn an_installation_lookup_prefers_the_saved_date_and_preserves_uncertain_details() {
    let mut w = World::new(&[sam()]);
    let today = day("2026-12-17");
    let id = add(
        &mut w,
        0,
        "Oven",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("oven".into()),
            ..Default::default()
        }),
    );
    let store = w.store(0);
    let lookup = |s: &crate::Store, tool| {
        s.lookup(
            tool,
            &serde_json::json!({"name":"Oven","field":"Installed"}),
            today,
            &StoredEvents(s),
        )
        .unwrap()
        .result
    };
    store
        .set_detail(
            &sam(),
            &id,
            "installed_between",
            &Value::text("2021/"),
            &none(),
        )
        .unwrap();
    // Older clients wrote arbitrary keys. Today's custom editor rejects aliases.
    assert!(store
        .set_free_detail(&sam(), &id, "install_year", "2022", &none())
        .is_err());
    let legacy = |store: &mut crate::Store, key: &str, value: &str| {
        store
            .save(
                crate::Who::person(sam()),
                homefellow_protocol::Kind::Edit,
                vec![crate::Write::set(
                    "entity",
                    id.clone(),
                    [(key, Value::text(value))],
                )],
            )
            .unwrap();
    };
    legacy(store, "details/free:install_year", "2022");
    assert_eq!(lookup(store, "entity_page")["details"]["Installed"], "2022");
    assert_eq!(lookup(store, "history")["changes"][0]["value"], "2022");
    // Another date in a custom field is ambiguous. Neither value may be discarded.
    legacy(store, "details/free:installation_date", "2023-02");
    legacy(store, "details/free:year_installed", "Ask Jo");
    let fields = &lookup(store, "entity_page")["details"];
    assert_eq!(fields["Installed"], "2021 or later (estimate)");
    assert_eq!(fields["Install year"], "2022");
    assert_eq!(fields["Installation date"], "2023-02");
    assert_eq!(fields["Year installed"], "Ask Jo");
    let change = EntityChange {
        fields: Some(KindFields::Appliance(ApplianceFields {
            installed: Field::Set(Date::year(2024).unwrap()),
            ..Default::default()
        })),
        ..Default::default()
    };
    store.change_entity(&sam(), &id, &change, &none()).unwrap();
    // A range arriving from an older device must never mask the actual date in Ask.
    store
        .set_detail(
            &sam(),
            &id,
            "installed_between",
            &Value::text("/2016"),
            &none(),
        )
        .unwrap();
    assert_eq!(lookup(store, "entity_page")["details"]["Installed"], "2024");
    assert_eq!(lookup(store, "history")["changes"][0]["value"], "2024");
    assert_eq!(page_of(&w, &id, today).free.len(), 3);
}

#[test]
fn details_typed_by_kind_and_free_form_each_one_line() {
    let mut w = World::new(&[sam()]);
    let furnace = add(
        &mut w,
        0,
        "the furnace",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    );
    let d = w
        .store(0)
        .set_detail(
            &sam(),
            &furnace,
            "filter_size",
            &Value::text("16x25x1"),
            &none(),
        )
        .unwrap();
    assert_eq!(lines(&mut w, &d), 1);
    assert_eq!(
        w.store(0)
            .set_detail(
                &sam(),
                &furnace,
                "filter_size",
                &Value::text("16x25x1"),
                &none()
            )
            .unwrap()
            .entry,
        None
    );
    w.store(0)
        .set_detail(&sam(), &furnace, "fuel", &Value::text("gas"), &none())
        .unwrap();
    w.store(0)
        .set_free_detail(
            &sam(),
            &furnace,
            "Rattles when it starts",
            "since October",
            &none(),
        )
        .unwrap();
    // Refusals: an entry not for a furnace, one not on the list, a word not in its list, a blank free name.
    assert!(matches!(
        w.store(0)
            .set_detail(&sam(), &furnace, "microchip", &Value::text("1"), &none()),
        Err(CoreError::DetailsWrongKind { .. })
    ));
    assert!(matches!(
        w.store(0)
            .set_detail(&sam(), &furnace, "colour", &Value::text("1"), &none()),
        Err(CoreError::UnknownDetailsEntry { .. })
    ));
    assert!(matches!(
        w.store(0)
            .set_detail(&sam(), &furnace, "free:x", &Value::text("1"), &none()),
        Err(CoreError::UnknownDetailsEntry { .. })
    ));
    assert!(matches!(
        w.store(0)
            .set_detail(&sam(), &furnace, "fuel", &Value::text("wood"), &none()),
        Err(CoreError::UnknownWord { .. })
    ));
    assert_eq!(
        refused(
            w.store(0)
                .set_free_detail(&sam(), &furnace, "  ", "x", &none())
        ),
        Refusal::Blank { field: "name" }
    );

    let page = page_of(&w, &furnace, day("2026-12-01"));
    let typed: Vec<_> = page
        .typed
        .iter()
        .map(|s| (s.label.as_str(), s.value.clone(), s.value_label.clone()))
        .collect();
    assert_eq!(
        typed,
        vec![
            ("Filter size", Value::text("16x25x1"), None),
            ("Fuel", Value::text("gas"), Some("Gas".into()))
        ]
    );
    assert_eq!(page.free.len(), 1);
    assert_eq!(page.free[0].name, "Rattles when it starts");
    // The age, circuit and filter location have not been entered.
    assert_eq!(
        page.typed_unfilled
            .iter()
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>(),
        ["installed_between", "circuit", "filter_location"]
    );

    // Changed to a dishwasher, the filter size is kept and not shown; back to a furnace, it reappears.
    let to = |k: &str| EntityChange {
        fields: Some(KindFields::Appliance(ApplianceFields {
            kind: Field::Set(k.into()),
            ..Default::default()
        })),
        ..Default::default()
    };
    w.store(0)
        .change_entity(&sam(), &furnace, &to("dishwasher"), &none())
        .unwrap();
    let page = page_of(&w, &furnace, day("2026-12-01"));
    assert!(page.typed.is_empty());
    w.store(0)
        .change_entity(&sam(), &furnace, &to("furnace"), &none())
        .unwrap();
    let page = page_of(&w, &furnace, day("2026-12-01"));
    assert_eq!(page.typed.len(), 2);

    // Removing is one line set to null, typed or free.
    let r = w
        .store(0)
        .remove_detail(&sam(), &furnace, "free:Rattles when it starts", &none())
        .unwrap();
    assert_eq!(lines(&mut w, &r), 1);
    w.store(0)
        .remove_detail(&sam(), &furnace, "fuel", &none())
        .unwrap();
    let page = page_of(&w, &furnace, day("2026-12-01"));
    assert!(page.free.is_empty());
    assert_eq!(
        page.typed_unfilled
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec!["fuel", "installed_between", "circuit", "filter_location"]
    );
    // What a form offers for a kind.
    let offered: Vec<String> = details_for(EntityType::Appliance, Some("furnace"))
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(
        offered,
        vec![
            "filter_size",
            "fuel",
            "installed_between",
            "circuit",
            "filter_location"
        ]
    );
    assert_eq!(details_for(EntityType::Animal, Some("dog")).len(), 5);
    assert_eq!(details_for(EntityType::Animal, Some("cat")).len(), 4);
}

#[test]
fn other_names_are_one_row_per_plain_name_and_removable() {
    let mut w = World::new(&[sam()]);
    let jo_p = person(&mut w, 0, "Jo");
    let mom = w
        .store(0)
        .add_other_name(&sam(), &jo_p, "Mom", &none())
        .unwrap();
    assert!(mom.entry.is_some());
    // "mom " is the same plain name: nothing more.
    let again = w
        .store(0)
        .add_other_name(&sam(), &jo_p, "mom ", &none())
        .unwrap();
    assert_eq!((again.id.clone(), again.entry), (mom.id.clone(), None));
    assert_eq!(w.store(0).other_names(&jo_p).unwrap().len(), 1);
    w.store(0)
        .remove_other_name(&sam(), &mom.id, &none())
        .unwrap();
    assert!(w.store(0).other_names(&jo_p).unwrap().is_empty());
    assert_eq!(
        w.store(0)
            .remove_other_name(&sam(), &mom.id, &none())
            .unwrap()
            .entry,
        None
    );
    // Added again after removal, it's the same row back.
    let back = w
        .store(0)
        .add_other_name(&sam(), &jo_p, "Mom", &none())
        .unwrap();
    assert_eq!(back.id, mom.id);
    assert_eq!(w.store(0).other_names(&jo_p).unwrap()[0].name, "Mom");
    assert_eq!(
        refused(w.store(0).add_other_name(&sam(), &jo_p, "", &none())),
        Refusal::Blank { field: "name" }
    );
}

#[test]
fn linked_phone_stays_off_shared_pages_and_the_directory() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let clinic = add(
        &mut w,
        0,
        "Paws & Claws",
        KindFields::Provider(ProviderFields {
            phone: Field::Set("555-0123".into()),
            ..Default::default()
        }),
    );
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &clinic, "vet", &none())
        .unwrap();
    assert!(w.store(0).home_lists().unwrap().providers[0].jobs[0]
        .phone
        .is_none());
    w.store(0)
        .local_set(crate::limits::SHARED_SETTING, "1")
        .unwrap();
    let store = &w.devices[0].store;
    assert!(matches!(
        store.entity_page(&biscuit, day("2026-12-01"), &StoredEvents(store)),
        Err(CoreError::Refused(Refusal::NotOnAScreen))
    ));
}

#[test]
fn who_looks_after_what_shows_on_both_pages() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let paws = add(
        &mut w,
        0,
        "Paws & Claws",
        KindFields::Provider(ProviderFields {
            does: Field::Set("vet".into()),
            phone: Field::Set("555-0123".into()),
            ..Default::default()
        }),
    );
    let net = provider(&mut w, 0, "Fibre Co", "internet");
    let vet = w
        .store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "groomer", &none())
        .unwrap();
    // The same job again saves nothing.
    let again = w
        .store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    assert_eq!((again.id.clone(), again.entry), (vet.id.clone(), None));
    w.store(0)
        .add_use(&sam(), None, &net, "internet", &none())
        .unwrap();
    assert_eq!(
        refused(
            w.store(0)
                .add_use(&sam(), Some(&paws), &biscuit, "vet", &none())
        ),
        Refusal::NotA {
            id: biscuit.to_text(),
            wanted: "provider"
        }
    );
    assert!(matches!(
        w.store(0)
            .add_use(&sam(), Some(&biscuit), &paws, "zookeeper", &none()),
        Err(CoreError::UnknownWord { .. })
    ));

    let today = day("2026-12-01");
    let page = page_of(&w, &biscuit, today);
    let jobs: Vec<_> = page
        .providers
        .iter()
        .map(|j| (j.other_name.as_str(), j.job.as_deref()))
        .collect();
    assert_eq!(
        jobs,
        vec![
            ("Paws & Claws", Some("groomer")),
            ("Paws & Claws", Some("vet"))
        ]
    );
    assert!(page
        .providers
        .iter()
        .all(|j| j.phone.as_deref() == Some("555-0123")));
    let paws_page = page_of(&w, &paws, today);
    assert!(paws_page.looks_after.iter().all(|j| j.phone.is_none()));
    assert_eq!(paws_page.looks_after.len(), 2);
    assert!(paws_page
        .looks_after
        .iter()
        .all(|j| j.other.as_ref() == Some(&biscuit)));
    let net_page = page_of(&w, &net, today);
    assert_eq!(net_page.looks_after[0].other_name, "the household");

    w.store(0).remove_use(&sam(), &vet.id, &none()).unwrap();
    let page = page_of(&w, &biscuit, today);
    assert_eq!(page.providers.len(), 1);
    // A provider marked gone leaves the page's list.
    w.store(0)
        .mark_gone(&sam(), &paws, None, None, &none())
        .unwrap();
    let page = page_of(&w, &biscuit, today);
    assert!(page.providers.is_empty());
}

#[test]
fn notes_are_dated_latest_first_and_changeable() {
    let mut w = World::new(&[sam()]);
    let furnace = add(
        &mut w,
        0,
        "the furnace",
        KindFields::empty(EntityType::Appliance),
    );
    let n1 = w
        .store(0)
        .add_note(
            &sam(),
            &furnace,
            day("2026-11-03"),
            "Serviced, $180",
            &none(),
        )
        .unwrap();
    let n2 = w
        .store(0)
        .add_note(
            &jo(),
            &furnace,
            day("2026-12-01"),
            "Rattling again",
            &none(),
        )
        .unwrap();
    let notes = w.store(0).notes(&furnace).unwrap();
    assert_eq!(
        notes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(),
        vec!["Rattling again", "Serviced, $180"]
    );
    assert_eq!(notes[0].by, Some(jo()));
    let c = w
        .store(0)
        .change_note(&sam(), &n1.id, None, Some("Serviced, $185"), &none())
        .unwrap();
    assert_eq!(lines(&mut w, &c), 1);
    assert_eq!(
        w.store(0)
            .change_note(&sam(), &n1.id, Some(day("2026-11-03")), None, &none())
            .unwrap()
            .entry,
        None
    );
    w.store(0).remove_note(&jo(), &n2.id, &none()).unwrap();
    assert_eq!(w.store(0).notes(&furnace).unwrap().len(), 1);
    assert!(matches!(
        refused(
            w.store(0)
                .add_note(&sam(), &furnace, day("2026-11-03"), " ", &none())
        ),
        Refusal::Blank { .. }
    ));
    assert!(matches!(
        refused(
            w.store(0)
                .change_note(&sam(), &RowId::random(), None, Some("x"), &none())
        ),
        Refusal::NotThere { .. }
    ));
}

#[test]
fn the_household_row_is_added_once_then_changed() {
    let mut w = World::new(&[sam()]);
    assert!(w.store(0).household().unwrap().is_none());
    // A household not recorded yet needs its name.
    let no_name = HouseholdChange {
        address: Field::Set("1 Elm St".into()),
        ..Default::default()
    };
    assert!(matches!(
        w.store(0).set_household(&sam(), &no_name, &none()),
        Err(CoreError::AddWithoutAnchor { .. })
    ));
    let start = HouseholdChange {
        name: Field::Set("The Riveras".into()),
        time_zone: Field::Set("America/Chicago".into()),
        ..Default::default()
    };
    w.store(0).set_household(&sam(), &start, &none()).unwrap();
    let h = w.store(0).household().unwrap().unwrap();
    assert_eq!(
        (h.name.as_deref(), h.animals_list.as_str()),
        (Some("The Riveras"), "unknown")
    );
    let none_pets = HouseholdChange {
        animals_list: Field::Set("none".into()),
        ..Default::default()
    };
    let d = w
        .store(0)
        .set_household(&sam(), &none_pets, &none())
        .unwrap();
    assert_eq!(lines(&mut w, &d), 1);
    assert_eq!(
        w.store(0).household().unwrap().unwrap().animals_list,
        "none"
    );
    assert_eq!(
        w.store(0)
            .set_household(&sam(), &none_pets, &none())
            .unwrap()
            .entry,
        None
    );
    let bad = HouseholdChange {
        time_zone: Field::Set("Chicago time!".into()),
        ..Default::default()
    };
    assert_eq!(
        refused(w.store(0).set_household(&sam(), &bad, &none())),
        Refusal::BadTimeZone
    );
    let bad = HouseholdChange {
        animals_list: Field::Set("lots".into()),
        ..Default::default()
    };
    assert!(matches!(
        w.store(0).set_household(&sam(), &bad, &none()),
        Err(CoreError::UnknownWord { .. })
    ));
    let cal = HouseholdChange {
        new_events_calendar: Field::Set(RowId::random()),
        ..Default::default()
    };
    assert!(matches!(
        refused(w.store(0).set_household(&sam(), &cal, &none())),
        Refusal::NotThere {
            table: "calendar",
            ..
        }
    ));
    // Nothing to change is no entry.
    assert_eq!(
        w.store(0)
            .set_household(&sam(), &HouseholdChange::default(), &none())
            .unwrap()
            .entry,
        None
    );
}

#[test]
fn household_weather_location_coarsens_coordinates_and_validates_bounds() {
    let mut w = World::new(&[sam(), jo()]);
    // High-precision coordinates are rounded to 0.01° (~1.1 km) at the core door so exact addresses never leak.
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                name: Field::Set("The Riveras".into()),
                weather_place: Field::Set("Chicago, IL".into()),
                weather_lat: Field::Set("41.8781136".into()),
                weather_lon: Field::Set("-87.6297982".into()),
                weather_unit: Field::Set("f".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    let h = w.store(1).household().unwrap().unwrap();
    assert_eq!(h.weather_place.as_deref(), Some("Chicago, IL"));
    assert_eq!(h.weather_lat.as_deref(), Some("41.88"));
    assert_eq!(h.weather_lon.as_deref(), Some("-87.63"));
    assert_eq!(h.weather_unit.as_deref(), Some("f"));

    // Out-of-range or non-numeric coordinates are refused cleanly.
    for bad in [
        HouseholdChange {
            weather_lat: Field::Set("95.0".into()),
            ..Default::default()
        },
        HouseholdChange {
            weather_lon: Field::Set("-200.0".into()),
            ..Default::default()
        },
        HouseholdChange {
            weather_lat: Field::Set("not-a-number".into()),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            refused(w.store(0).set_household(&sam(), &bad, &none())),
            Refusal::OutOfRange { .. }
        ));
    }

    // Invalid unit is refused by schema OneOf.
    assert!(matches!(
        w.store(0).set_household(
            &sam(),
            &HouseholdChange {
                weather_unit: Field::Set("k".into()),
                ..Default::default()
            },
            &none()
        ),
        Err(CoreError::UnknownWord { .. })
    ));

    // Clearing weather location turns weather off cleanly across devices.
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                weather_place: Field::Clear,
                weather_lat: Field::Clear,
                weather_lon: Field::Clear,
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    let cleared = w.store(1).household().unwrap().unwrap();
    assert_eq!(cleared.weather_place, None);
    assert_eq!(cleared.weather_lat, None);
    assert_eq!(cleared.weather_lon, None);
    w.assert_converged();
}

#[test]
fn home_lists_are_by_type_and_name_with_kind_labels() {
    let mut w = World::new(&[sam()]);
    dog(&mut w, 0, "biscuit");
    add(
        &mut w,
        0,
        "Alfie",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("cat".into()),
            ..Default::default()
        }),
    );
    add(
        &mut w,
        0,
        "the AC",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("air_conditioner".into()),
            ..Default::default()
        }),
    );
    let lists = w.store(0).home_lists().unwrap();
    assert_eq!(
        lists
            .animals
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Alfie", "biscuit"]
    );
    assert_eq!(
        lists.appliances[0].kind_label.as_deref(),
        Some("Air conditioner")
    );
    assert!(lists.people.is_empty());
    assert_eq!(lists.people_list, "unknown");
}

#[test]
fn household_apps_default_off_auto_enable_for_legacy_data_and_sync() {
    let mut w = World::new(&[sam(), jo()]);
    w.store(0)
        .set_household(
            &sam(),
            &HouseholdChange {
                name: Field::Set("The Riveras".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();

    // Brand-new household starts with optional apps off.
    let hh = w.store(0).household().unwrap().unwrap();
    assert_eq!(hh.apps.get("lists"), Some(&false));
    assert_eq!(hh.apps.get("chores"), Some(&false));

    // Legacy household that already has a list item auto-defaults lists to true before any explicit toggle.
    let groceries = crate::family_lists::groceries_id();
    w.store(0)
        .add_list_items(
            &crate::Who::person(sam()),
            &groceries,
            &["Milk".to_owned()],
            &none(),
        )
        .unwrap();
    assert_eq!(
        w.store(0).household_apps().unwrap().get("lists"),
        Some(&true)
    );
    assert_eq!(
        w.store(0).household_apps().unwrap().get("chores"),
        Some(&false)
    );

    // Explicit toggle off hides Lists without deleting its items; explicit toggle on enables Chores.
    w.store(0)
        .set_household_app(&sam(), "lists", false, &none())
        .unwrap();
    w.store(1)
        .set_household_app(&jo(), "chores", true, &none())
        .unwrap();
    w.sync();
    w.assert_converged();

    let synced = w.store(1).household().unwrap().unwrap();
    assert_eq!(synced.apps.get("lists"), Some(&false));
    assert_eq!(synced.apps.get("chores"), Some(&true));
    assert!(w.store(1).app_switched_off("lists").unwrap());
    assert!(w.store(1).app_switched_off("not_an_app").unwrap());
    assert!(!w.store(1).app_switched_off("chores").unwrap());
    assert!(!w.store(1).app_switched_off("photos").unwrap());
    // Existing list items are preserved when turned off.
    assert_eq!(
        w.store(1).list(&groceries).unwrap().unwrap().to_get.len(),
        1
    );

    // A second device can turn the existing setting back on, without recreating the list.
    w.store(1)
        .set_household_app(&jo(), "lists", true, &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(
        w.store(0).household_apps().unwrap().get("lists"),
        Some(&true)
    );
    assert_eq!(
        w.store(0).list(&groceries).unwrap().unwrap().to_get.len(),
        1
    );

    // Unknown app name is refused by schema OneOf.
    assert!(matches!(
        w.store(0)
            .set_household_app(&sam(), "unknown_app", true, &none()),
        Err(CoreError::UnknownWord { .. })
    ));
}

#[test]
fn maintenance_records_keep_partial_dates_and_distinct_visits() {
    use crate::home::ServiceDraft;
    let mut w = World::new(&[sam()]);
    let make = || {
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        })
    };
    let car = add(&mut w, 0, "The Honda", make());
    let other = add(&mut w, 0, "The Pilot", make());
    let draft = ServiceDraft {
        work: vec!["oil_change".into(), "tire_rotation".into()],
        on: Some(Date::parse("2024-05").unwrap()),
        odometer: Some(43750),
        unit: Some("mi".into()),
        ..Default::default()
    };
    let token = SaveOptions::token("visit");
    let first = w
        .store(0)
        .save_service(&sam(), &car, &draft, &token)
        .unwrap();
    let again = w
        .store(0)
        .save_service(&sam(), &car, &draft, &token)
        .unwrap();
    assert!(again.repeated);
    assert_eq!(first.id, again.id);
    let proof = w
        .store(0)
        .saved_visit(&sam(), &car, "visit")
        .unwrap()
        .unwrap();
    assert_eq!(proof.entry, first.entry);
    assert_eq!(proof.id, first.id);
    assert!(w.store(0).saved_visit(&sam(), &other, "visit").is_err());
    assert!(w
        .store(0)
        .saved_visit(&RowId::random(), &car, "visit")
        .is_err());
    assert!(w
        .store(0)
        .saved_visit(&sam(), &car, "uncommitted")
        .unwrap()
        .is_none());
    let history = |w: &World| page_of(w, &car, day("2026-11-01")).service.unwrap().records;
    let records = history(&w);
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|r| r.on.as_deref() == Some("2024-05")
        && r.odometer == Some(43750)
        && r.note.is_none()));
    let older = ServiceDraft {
        work: vec!["oil_change".into()],
        on: Some(Date::parse("2023").unwrap()),
        ..Default::default()
    };
    let old = w
        .store(0)
        .save_service(&sam(), &car, &older, &none())
        .unwrap();
    assert_eq!(history(&w)[2].on.as_deref(), Some("2023"));
    let correction = ServiceDraft {
        id: Some(old.id.clone()),
        note: Some("  River Auto ".into()),
        work: vec!["brakes".into()],
        ..Default::default()
    };
    assert!(w
        .store(0)
        .save_service(&sam(), &other, &correction, &none())
        .is_err());
    let edit = w
        .store(0)
        .save_service(&sam(), &car, &correction, &SaveOptions::token("edit"))
        .unwrap();
    assert_eq!(
        w.store(0)
            .saved_service_edit(&sam(), &old.id, "edit")
            .unwrap(),
        edit.entry
    );
    assert!(w
        .store(0)
        .saved_service_edit(&jo(), &old.id, "edit")
        .is_err());
    assert!(w
        .store(0)
        .saved_service_edit(&sam(), &first.id, "edit")
        .is_err());
    assert!(w
        .store(0)
        .saved_service_edit(&sam(), &first.id, "visit")
        .is_err());
    assert_eq!(history(&w)[2].note.as_deref(), Some("River Auto"));
    assert!(history(&w)[2].on.is_none());
    let gone = w.store(0).remove_service(&sam(), &old.id, &none()).unwrap();
    assert!(w
        .store(0)
        .save_service(&sam(), &car, &correction, &none())
        .is_err());
    w.store(0).undo(first.entry.unwrap(), sam()).unwrap();
    assert!(history(&w).is_empty());
    w.store(0).undo(gone.entry.unwrap(), sam()).unwrap();
    assert_eq!(history(&w).len(), 1);
    assert!(page_of(&w, &car, day("2026-11-01")).todos.is_empty());
}

#[test]
fn maintenance_picker_rejects_inapplicable_or_incomplete_writes() {
    use crate::home::ServiceDraft;
    let mut w = World::new(&[sam()]);
    let fridge = add(
        &mut w,
        0,
        "Fridge",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("fridge".into()),
            ..Default::default()
        }),
    );
    let car = add(
        &mut w,
        0,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    let change = ServiceDraft {
        work: vec!["water_filter".into()],
        on: Some(Date::parse("2023-08-08").unwrap()),
        ..Default::default()
    };
    assert!(w
        .store(0)
        .save_service(&sam(), &car, &change, &none())
        .is_err());
    w.store(0)
        .save_service(&sam(), &fridge, &change, &none())
        .unwrap();
    let invalid = ServiceDraft {
        odometer: Some(10),
        unit: Some("km".into()),
        ..change
    };
    assert!(w
        .store(0)
        .save_service(&sam(), &fridge, &invalid, &none())
        .is_err());
    for work in [
        vec![],
        vec!["other"],
        vec!["brakes", "brakes"],
        vec!["brakes", "vent"],
    ] {
        let bad = ServiceDraft {
            work: work.into_iter().map(String::from).collect(),
            odometer: Some(10),
            unit: Some("km".into()),
            ..Default::default()
        };
        assert!(w
            .store(0)
            .save_service(&sam(), &car, &bad, &none())
            .is_err());
    }
    let mut bad = ServiceDraft {
        work: vec!["brakes".into()],
        ..Default::default()
    };
    assert!(w
        .store(0)
        .save_service(&sam(), &car, &bad, &none())
        .is_err());
    bad.odometer = Some(0);
    assert!(w
        .store(0)
        .save_service(&sam(), &car, &bad, &none())
        .is_err());
    bad.unit = Some("km".into());
    w.store(0)
        .save_service(&sam(), &car, &bad, &none())
        .unwrap();
    assert_eq!(
        page_of(&w, &car, day("2026-11-01"))
            .service
            .unwrap()
            .records
            .len(),
        1
    );
}

#[test]
fn maintenance_choices_and_details_follow_explicit_kinds() {
    let mut w = World::new(&[sam()]);
    let vet = provider(&mut w, 0, "River Vet", "vet");
    let insurer = provider(&mut w, 0, "Insurance company", "insurer");
    let cell = Value::text("555-0100");
    for (row, yes, no) in [
        (&vet, "after_hours_phone", "claims_phone"),
        (&insurer, "claims_phone", "after_hours_phone"),
    ] {
        w.store(0)
            .set_detail(&sam(), row, yes, &cell, &none())
            .unwrap();
        assert!(matches!(
            w.store(0).set_detail(&sam(), row, no, &cell, &none()),
            Err(CoreError::DetailsWrongKind { .. })
        ));
        let page = page_of(&w, row, day("2026-12-01"));
        assert_eq!(page.typed[0].id, yes);
        assert!(page.service.is_none());
        assert!(!page.typed_unfilled.iter().any(|d| d.id == no));
    }
    let car = add(
        &mut w,
        0,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    let page = page_of(&w, &car, day("2026-12-01"));
    assert!(page
        .service
        .unwrap()
        .options
        .iter()
        .any(|o| o.id == "oil_change"));
    let mut service = crate::home::ServiceDraft {
        work: vec!["oil_change".into()],
        on: Some(Date::parse("2024").unwrap()),
        ..Default::default()
    };
    let oil = w
        .store(0)
        .save_service(&sam(), &car, &service, &none())
        .unwrap();
    w.store(0)
        .set_detail(
            &sam(),
            &car,
            "powertrain",
            &Value::text("electric"),
            &none(),
        )
        .unwrap();
    let page = page_of(&w, &car, day("2026-12-01"));
    assert!(w
        .store(0)
        .save_service(&sam(), &car, &service, &none())
        .is_err());
    service.id = Some(oil.id);
    service.on = Some(Date::parse("2024-11").unwrap());
    w.store(0)
        .save_service(&sam(), &car, &service, &none())
        .unwrap();
    let options = page.service.unwrap().options;
    assert!(!options.iter().any(|o| o.id == "oil_change"));
    assert!(options.iter().any(|o| o.id == "tire_rotation"));
    assert!(!page.typed_unfilled.iter().any(|d| d.id == "oil_grade"));
    assert!(page.typed_unfilled.iter().any(|d| d.id == "tire_size"));
}

#[test]
fn maintenance_is_available_to_local_ask_only_and_excludes_free_text() {
    use crate::home::ServiceDraft;
    let mut w = World::new(&[sam()]);
    let id = add(
        &mut w,
        0,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    for when in ["2024-07", "2023", "2025-02-03", "unknown"] {
        let draft = ServiceDraft {
            work: vec!["oil_change".into()],
            on: (when != "unknown").then(|| Date::parse(when).unwrap()),
            note: Some("unshared visit details".into()),
            ..Default::default()
        };
        w.store(0)
            .save_service(&sam(), &id, &draft, &none())
            .unwrap();
    }
    let store = &w.devices[0].store;
    let events = StoredEvents(store);
    let args = serde_json::json!({"name":"Honda"});
    let local = store
        .lookup("entity_page", &args, day("2026-12-01"), &events)
        .unwrap()
        .result;
    assert_eq!(local["recent_maintenance"][0]["on"], "2025-02-03");
    assert_eq!(local["recent_maintenance"][0]["also_undated"], true);
    assert_eq!(local["recent_maintenance"].as_array().unwrap().len(), 1);
    assert!(!local.to_string().contains("unshared visit details"));
    let external = store
        .lookup_without_private("entity_page", &args, day("2026-12-01"), &events)
        .unwrap()
        .result;
    assert!(external.get("recent_maintenance").is_none());
}

#[test]
fn pet_care_uses_the_pets_own_history_without_a_made_up_date() {
    use crate::home::ServiceDraft;
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let bubbles = add(
        &mut w,
        0,
        "Bubbles",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("fish".into()),
            ..Default::default()
        }),
    );
    let draft = ServiceDraft {
        work: vec!["vet_visit".into(), "grooming".into()],
        note: Some("Paws & Claws".into()),
        ..Default::default()
    };
    w.store(0)
        .save_service(&sam(), &biscuit, &draft, &none())
        .unwrap();
    assert!(w
        .store(0)
        .save_service(&sam(), &bubbles, &draft, &none())
        .is_err());
    let today = day("2026-12-01");
    let fish = page_of(&w, &bubbles, today).service.unwrap();
    assert!(fish.records.is_empty());
    assert!(!fish.options.iter().any(|item| item.id == "grooming"));
    let history = page_of(&w, &biscuit, today).service.unwrap();
    assert_eq!(history.records.len(), 2);
    assert!(history
        .records
        .iter()
        .all(|row| row.on.is_none() && row.odometer.is_none()));
    let store = &w.devices[0].store;
    let result = store
        .lookup(
            "entity_page",
            &serde_json::json!({"name":"Biscuit"}),
            today,
            &StoredEvents(store),
        )
        .unwrap()
        .result;
    assert_eq!(result["recent_care"].as_array().unwrap().len(), 2);
    assert!(!result.to_string().contains("Paws & Claws"));
}

#[test]
fn undated_maintenance_uses_distance_to_break_ties_without_changing_units() {
    use crate::home::ServiceDraft;
    let mut w = World::new(&[sam()]);
    let car = add(
        &mut w,
        0,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    for (n, u) in [(5_000, "mi"), (8_000, "km"), (2_000, "mi")] {
        w.store(0)
            .save_service(
                &sam(),
                &car,
                &ServiceDraft {
                    work: vec!["oil_change".into()],
                    odometer: Some(n),
                    unit: Some(u.into()),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
    }
    let history = page_of(&w, &car, day("2026-12-01")).service.unwrap();
    assert_eq!(
        history
            .records
            .iter()
            .map(|r| (r.odometer.unwrap(), r.unit.as_deref().unwrap()))
            .collect::<Vec<_>>(),
        [(5000, "mi"), (8000, "km"), (2000, "mi")]
    );
}

#[test]
fn solar_equipment_accepts_partial_records_and_keeps_details_on_the_right_unit() {
    let mut w = World::new(&[sam()]);
    let today = day("2026-12-01");
    for (kind, detail, value) in [
        ("solar_panels", "panel_count", Value::Number(24)),
        ("inverter", "inverter_type", Value::text("microinverter")),
        ("home_battery", "storage_capacity", Value::text("13.5")),
    ] {
        let id = add(
            &mut w,
            0,
            kind,
            KindFields::Appliance(ApplianceFields {
                kind: Field::Set(kind.into()),
                ..Default::default()
            }),
        );
        let page = page_of(&w, &id, today);
        assert!(page.typed.is_empty() && page.todos.is_empty());
        assert!(page.typed_unfilled.iter().any(|field| field.id == detail));
        assert!(!page
            .typed_unfilled
            .iter()
            .any(|field| field.id == "filter_size"));
        assert!(page
            .service
            .unwrap()
            .options
            .iter()
            .any(|o| o.id == "inspection"));
        assert!(w
            .store(0)
            .set_detail(&sam(), &id, "panel_count", &Value::Number(0), &none())
            .is_err());
        w.store(0)
            .set_detail(&sam(), &id, detail, &value, &none())
            .unwrap();
        assert_eq!(page_of(&w, &id, today).typed[0].value, value);
    }
}

#[test]
fn upgrading_recovers_history_from_the_log_and_shared_screens_cannot_write_it() {
    use crate::home::ServiceDraft;
    let mut w = World::new(&[sam()]);
    let id = dog(&mut w, 0, "Biscuit");
    let visit = ServiceDraft {
        work: vec!["vet_visit".into()],
        on: Some(Date::parse("2023-05").unwrap()),
        ..Default::default()
    };
    let saved = w
        .store(0)
        .save_service(&sam(), &id, &visit, &none())
        .unwrap();
    let path = w.devices[0].path.clone();
    let opts = w.options(&w.devices[0].offset, 1);
    drop(w.devices.pop().unwrap());
    // An older device could have received all changes without knowing the new table.
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("DROP TABLE service; PRAGMA user_version = 3;")
            .unwrap();
    }
    let mut upgraded = crate::Store::open(&path, opts).unwrap();
    let page = upgraded
        .entity_page(&id, day("2026-12-01"), &StoredEvents(&upgraded))
        .unwrap()
        .unwrap();
    assert_eq!(page.name, "Biscuit");
    let records = page.service.unwrap().records;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].id, saved.id);
    assert_eq!(records[0].on.as_deref(), Some("2023-05"));
    upgraded
        .local_set(crate::limits::SHARED_SETTING, "1")
        .unwrap();
    assert_eq!(
        refused(upgraded.save_service(&sam(), &id, &visit, &none())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refused(upgraded.remove_service(&sam(), &saved.id, &none())),
        Refusal::NotOnAScreen
    );
}

#[test]
fn a_provider_can_start_with_just_a_name_and_add_a_profile_later() {
    let mut w = World::new(&[sam()]);
    let insurer = provider(&mut w, 0, "River Mutual", "insurer");
    let doc = provider(&mut w, 0, "River Pediatrics", "doctor");
    let dentist = provider(&mut w, 0, "River Dental", "dentist");
    let today = day("2026-12-16");
    let blank = page_of(&w, &insurer, today);
    assert!(blank.looks_after.is_empty() && blank.typed.is_empty());
    assert!(w
        .store(0)
        .home_lists()
        .unwrap()
        .providers
        .iter()
        .all(|p| p.provider_focus.is_none()));
    for (row, field, choice, label) in [
        (
            &insurer,
            "coverage_type",
            "health_insurance",
            "Health insurance",
        ),
        (&doc, "medical_specialty", "pediatrician", "Pediatrician"),
        (&dentist, "dental_specialty", "orthodontist", "Orthodontist"),
    ] {
        w.store(0)
            .set_detail(&sam(), row, field, &Value::text(choice), &none())
            .unwrap();
        let lists = w.store(0).home_lists().unwrap();
        let focus = lists
            .providers
            .iter()
            .find(|p| &p.id == row)
            .unwrap()
            .provider_focus
            .as_ref()
            .unwrap();
        assert_eq!(focus.label, label);
        assert_eq!(focus.id, choice);
        assert_eq!(w.store(0).find(label, 5).unwrap()[0].id, *row);
    }
    let health = page_of(&w, &insurer, today);
    assert!(health.looks_after.is_empty() && health.todos.is_empty());
    assert!(!health
        .typed_unfilled
        .iter()
        .any(|d| d.id == "roadside_phone"));

    // Undo the first policy number without undoing the choice of coverage.
    let number = change_fields(
        &mut w,
        &insurer,
        KindFields::Provider(ProviderFields {
            account: Field::Set("RIV-9971".into()),
            ..Default::default()
        }),
    );
    assert!(page_of(&w, &insurer, today)
        .columns
        .iter()
        .any(|c| c.id == "account" && c.value == Value::text("RIV-9971")));
    w.store(0).undo(number.entry.unwrap(), sam()).unwrap();
    let restored = page_of(&w, &insurer, today);
    assert_eq!(restored.columns, health.columns);
    assert_eq!(restored.typed, health.typed);

    assert!(w
        .store(0)
        .set_detail(
            &sam(),
            &insurer,
            "dental_specialty",
            &Value::text("orthodontist"),
            &none()
        )
        .is_err());
    w.store(0)
        .set_detail(
            &sam(),
            &insurer,
            "policy_renews",
            &Value::text("2028-10"),
            &none(),
        )
        .unwrap();
    let changed = w
        .store(0)
        .set_detail(
            &sam(),
            &insurer,
            "coverage_type",
            &Value::text("car_insurance"),
            &none(),
        )
        .unwrap();
    assert!(page_of(&w, &insurer, today)
        .typed_unfilled
        .iter()
        .any(|d| d.id == "roadside_phone"));
    assert_eq!(w.store(0).find("auto insurance", 5).unwrap()[0].id, insurer);
    assert!(w.store(0).find("health insurance", 5).unwrap().is_empty());
    w.store(0).undo(changed.entry.unwrap(), sam()).unwrap();
    assert_eq!(
        w.store(0).find("health insurance", 5).unwrap()[0].id,
        insurer
    );
    w.store(0)
        .local_set(crate::limits::SHARED_SETTING, "1")
        .unwrap();
    assert!(w
        .store(0)
        .home_lists()
        .unwrap()
        .providers
        .iter()
        .all(|p| p.provider_focus.is_none()));
}

#[test]
fn fridge_filter_can_be_unknown_absent_or_present_without_a_schedule() {
    let mut w = World::new(&[sam()]);
    let id = add(
        &mut w,
        0,
        "The fridge",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("fridge".into()),
            make: Field::Set("LG".into()),
            ..Default::default()
        }),
    );
    let today = day("2026-12-01");
    let blank = page_of(&w, &id, today);
    assert!(blank.typed.is_empty());
    assert!(blank
        .typed_unfilled
        .iter()
        .any(|d| d.id == "has_water_filter"));
    let model = change_fields(
        &mut w,
        &id,
        KindFields::Appliance(ApplianceFields {
            model: Field::Set("001-A".into()),
            ..Default::default()
        }),
    );
    assert!(page_of(&w, &id, today)
        .columns
        .iter()
        .any(|c| c.id == "model" && c.value == Value::text("001-A")));
    w.store(0).undo(model.entry.unwrap(), sam()).unwrap();
    assert_eq!(page_of(&w, &id, today).columns, blank.columns);
    let appliances = w.store(0).home_lists().unwrap().appliances;
    assert_eq!(appliances[0].make.as_deref(), Some("LG"));

    for present in [false, true] {
        w.store(0)
            .set_detail(
                &sam(),
                &id,
                "has_water_filter",
                &Value::Bool(present),
                &none(),
            )
            .unwrap();
        let page = page_of(&w, &id, today);
        assert!(page
            .typed
            .iter()
            .any(|d| d.id == "has_water_filter" && d.value == Value::Bool(present)));
        for key in ["water_filter_location", "water_filter_model"] {
            assert_eq!(page.typed_unfilled.iter().any(|d| d.id == key), present);
        }
        assert!(page.todos.is_empty());
    }
    w.store(0)
        .set_detail(&sam(), &id, "has_water_filter", &Value::Null, &none())
        .unwrap();
    assert!(page_of(&w, &id, today).typed.is_empty());
}

#[test]
fn service_choices_follow_known_parts_and_keep_old_jobs_editable() {
    let mut w = World::new(&[sam()]);
    let today = day("2026-12-01");
    for (kind, key, absent, job) in [
        (
            "fridge",
            "has_water_filter",
            Value::Bool(false),
            "water_filter",
        ),
        (
            "smoke_alarm",
            "battery_type",
            Value::text("sealed"),
            "battery",
        ),
    ] {
        let id = add(
            &mut w,
            0,
            kind,
            KindFields::Appliance(ApplianceFields {
                kind: Field::Set(kind.into()),
                ..Default::default()
            }),
        );
        let mut change = crate::home::ServiceDraft {
            work: vec![job.into()],
            note: Some("Replaced".into()),
            ..Default::default()
        };
        w.store(0)
            .save_service(&sam(), &id, &change, &none())
            .unwrap();
        w.store(0)
            .set_detail(&sam(), &id, key, &absent, &none())
            .unwrap();
        let history = page_of(&w, &id, today).service.unwrap();
        assert!(!history.options.iter().any(|o| o.id == job));
        assert!(w
            .store(0)
            .save_service(&sam(), &id, &change, &none())
            .is_err());
        change.id = Some(history.records[0].id.clone());
        change.note = Some("Before the replacement".into());
        w.store(0)
            .save_service(&sam(), &id, &change, &none())
            .unwrap();
        w.store(0)
            .set_detail(&sam(), &id, key, &Value::Null, &none())
            .unwrap();
        assert!(page_of(&w, &id, today)
            .service
            .unwrap()
            .options
            .iter()
            .any(|o| o.id == job));
    }
}

#[test]
fn maintenance_can_finish_only_selected_repeats_in_one_undoable_visit() {
    use crate::{home::ServiceDraft, NewTodo, Timing};
    use homefellow_protocol::Length;

    let mut w = World::new(&[sam()]);
    let furnace = add(
        &mut w,
        0,
        "Upstairs furnace",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    );
    let other = dog(&mut w, 0, "Biscuit");
    let mut make = |name: &str, id: &RowId, every: Option<&str>| {
        let timing = every.map_or(Timing::None, |gap| Timing::Repeats {
            every: Length::parse(gap).unwrap(),
            first_due: Some(day("2026-11-10")),
        });
        w.store(0)
            .add_todo(
                &sam(),
                &NewTodo {
                    title: name.into(),
                    about: vec![id.clone()],
                    timing,
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let filter = make("Change filter", &furnace, Some("P3M"));
    let clean = make("Clean", &furnace, Some("P2W"));
    let service = make("Service", &furnace, Some("P1Y"));
    make("Order a spare filter", &furnace, None);
    make("Change filter", &other, Some("P3M"));
    let today = day("2026-12-02");
    let history = |w: &World| page_of(w, &furnace, today).service.unwrap();
    let menu = history(&w).reminders;
    assert_eq!(menu.len(), 3);
    let mut visit = ServiceDraft {
        work: vec!["filter".into(), "cleaning".into()],
        on: Some(Date::full(day("2026-11-30"))),
        ..Default::default()
    };
    let only_history = w
        .store(0)
        .save_service(&sam(), &furnace, &visit, &none())
        .unwrap();
    assert_eq!(history(&w).reminders, menu);
    w.store(0).undo(only_history.entry.unwrap(), sam()).unwrap();
    visit.complete = menu.iter().filter(|t| t.id != service).cloned().collect();
    let token = SaveOptions::token("visit-with-ticks");
    let saved = w
        .store(0)
        .save_service(&sam(), &furnace, &visit, &token)
        .unwrap();
    let again = w
        .store(0)
        .save_service(&sam(), &furnace, &visit, &token)
        .unwrap();
    assert!(again.repeated);
    assert_eq!((saved.id, saved.entry), (again.id, again.entry));
    assert_eq!(history(&w).records.len(), 2);
    let due = |w: &World, id: &RowId| {
        page_of(w, &furnace, today)
            .todos
            .into_iter()
            .find(|t| &t.id == id)
            .unwrap()
            .due
            .unwrap()
    };
    assert_eq!(due(&w, &filter), day("2027-02-28"));
    assert_eq!(due(&w, &clean), day("2026-12-14"));
    assert_eq!(due(&w, &service), day("2026-11-10"));
    assert!(w
        .store(0)
        .save_service(&sam(), &furnace, &visit, &none())
        .is_err());
    w.store(0).undo(saved.entry.unwrap(), sam()).unwrap();
    assert_eq!(history(&w).reminders, menu);
    assert!(history(&w).records.is_empty());
}

#[test]
fn maintenance_rechecks_the_task_date_skip_and_appointment_before_any_write() {
    use crate::{home::ServiceDraft, NewTodo, Timing};
    use homefellow_protocol::Length;
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let another = dog(&mut w, 0, "Pepper");
    let groom = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Grooming".into(),
                about: vec![biscuit.clone()],
                timing: Timing::Repeats {
                    every: Length::parse("P8W").unwrap(),
                    first_due: Some(day("2026-10-03")),
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let history = |w: &World| page_of(w, &biscuit, day("2026-12-02")).service.unwrap();
    let mut visit = ServiceDraft {
        work: vec!["grooming".into()],
        on: Some(Date::full(day("2026-11-01"))),
        complete: history(&w).reminders,
        ..Default::default()
    };
    let reject = |w: &mut World, id: &RowId, draft: &ServiceDraft| {
        assert!(matches!(
            w.store(0).save_service(&sam(), id, draft, &none()),
            Err(CoreError::Refused(Refusal::OutOfRange { .. }))
        ));
        assert!(history(w).records.is_empty());
    };
    reject(&mut w, &another, &visit);
    reject(
        &mut w,
        &biscuit,
        &ServiceDraft {
            on: Some(Date::parse("2026-11").unwrap()),
            ..visit.clone()
        },
    );
    reject(
        &mut w,
        &biscuit,
        &ServiceDraft {
            complete: [visit.complete.clone(), visit.complete.clone()].concat(),
            ..visit.clone()
        },
    );
    let mut changed = visit.clone();
    changed.complete[0].title = "Different task".into();
    reject(&mut w, &biscuit, &changed);
    w.store(0)
        .skip(&sam(), &groom, day("2026-11-01"), &none())
        .unwrap();
    reject(&mut w, &biscuit, &visit);
    visit.complete = history(&w).reminders;
    assert_eq!(visit.complete[0].earliest, Some(day("2026-11-02")));
    reject(&mut w, &biscuit, &visit);
    let appointment = super::todos::event(
        &mut w,
        0,
        "Grooming",
        "2026-11-30T12:00",
        "2026-11-30T13:00",
    );
    w.store(0)
        .tie_appointment(&sam(), &groom, Some(&appointment), &none())
        .unwrap();
    visit.on = Some(Date::full(day("2026-11-25")));
    reject(&mut w, &biscuit, &visit);
    visit.complete = history(&w).reminders;
    assert_eq!(visit.complete[0].earliest, Some(day("2026-11-30")));
    reject(&mut w, &biscuit, &visit);
    visit.on = Some(Date::full(day("2026-11-30")));
    let saved = w
        .store(0)
        .save_service(&sam(), &biscuit, &visit, &none())
        .unwrap();
    assert_eq!(history(&w).reminders[0].due, Some(day("2027-01-25")));
    assert_eq!(
        w.store(0).todo_facts().unwrap()[&groom].timing.appointment,
        Some(appointment)
    );
    visit.id = Some(saved.id);
    visit.on = Some(Date::full(day("2026-12-01")));
    visit.complete = history(&w).reminders;
    assert!(w
        .store(0)
        .save_service(&sam(), &biscuit, &visit, &none())
        .is_err());
    assert_eq!(history(&w).records.len(), 1);
}

#[test]
fn restock_uses_only_the_current_supply_and_the_chosen_list() {
    use crate::family_lists::groceries_id;
    use crate::Who;
    let mut w = World::new(&[sam()]);
    let unit = add(
        &mut w,
        0,
        "The furnace",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    );
    let page = |w: &World| page_of(w, &unit, day("2026-12-01"));
    let blank = page(&w);
    let supply = &blank.supplies[0];
    assert_eq!(supply.detail, "filter_size");
    assert_eq!(supply.location_detail, Some("filter_location"));
    assert_eq!(supply.work, Some("filter"));
    assert_eq!(supply.item, None);

    // The location can be filled in and undone before anyone knows the size.
    let place = Value::text("Return grille");
    let location = w
        .store(0)
        .set_detail(&sam(), &unit, "filter_location", &place, &none())
        .unwrap();
    let located = page(&w);
    assert!(located
        .typed
        .iter()
        .any(|d| d.id == "filter_location" && d.value == place));
    assert_eq!(located.supplies[0].item, None);
    w.store(0).undo(location.entry.unwrap(), sam()).unwrap();
    let restored = page(&w);
    for key in ["filter_location", "filter_size"] {
        assert!(restored.typed_unfilled.iter().any(|d| d.id == key));
    }
    assert_eq!(restored.supplies, blank.supplies);

    let store = w.store(0);
    for (key, value) in [
        ("filter_size", "16 × 25 × 1"),
        ("filter_location", "Hall closet"),
    ] {
        store
            .set_detail(&sam(), &unit, key, &Value::text(value), &none())
            .unwrap();
    }
    let selected = page(&w).supplies[0].item.clone().unwrap();
    assert_eq!(selected, "Air filter 16 × 25 × 1");
    let store = w.store(0);
    assert!(store
        .restock_supply(
            &sam(),
            &unit,
            "filter_size",
            &selected,
            &groceries_id(),
            &none()
        )
        .is_err());
    let list = store
        .add_list(&Who::person(sam()), "Hardware", None, &none())
        .unwrap()
        .id;
    assert!(store
        .restock_supply(
            &sam(),
            &unit,
            "filter_location",
            "Hall closet",
            &list,
            &none()
        )
        .is_err());
    let token = SaveOptions::token("new-filter");
    let saved = store
        .restock_supply(&sam(), &unit, "filter_size", &selected, &list, &token)
        .unwrap();
    assert!(store
        .restock_supply(&sam(), &unit, "filter_size", &selected, &list, &none())
        .unwrap()
        .entry
        .is_none());
    assert!(store
        .list(&groceries_id())
        .unwrap()
        .unwrap()
        .to_get
        .is_empty());
    let items = store.list(&list).unwrap().unwrap().to_get;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text, selected);
    // Buying a spare filter does not mean the old one has been replaced.
    assert!(page(&w).service.unwrap().records.is_empty());
    let store = w.store(0);
    store
        .set_detail(
            &sam(),
            &unit,
            "filter_size",
            &Value::text("12x12x1"),
            &none(),
        )
        .unwrap();
    assert!(
        store
            .restock_supply(&sam(), &unit, "filter_size", &selected, &list, &token)
            .unwrap()
            .repeated
    );
    assert!(store
        .restock_supply(&sam(), &unit, "filter_size", &selected, &list, &none())
        .is_err());
    store.undo(saved.entry.unwrap(), sam()).unwrap();
    assert!(store.list(&list).unwrap().unwrap().to_get.is_empty());
    assert_eq!(
        page(&w).supplies[0].item.as_deref(),
        Some("Air filter 12x12x1")
    );
    w.store(0)
        .mark_gone(&sam(), &unit, None, Some("replaced"), &none())
        .unwrap();
    assert!(page(&w).supplies.is_empty());
    assert!(w
        .store(0)
        .restock_supply(
            &sam(),
            &unit,
            "filter_size",
            "Air filter 12x12x1",
            &list,
            &none()
        )
        .is_err());
}

#[test]
fn supply_choices_follow_the_kind_and_preserve_hidden_facts() {
    let mut w = World::new(&[sam()]);
    let fridge = add(
        &mut w,
        0,
        "Kitchen fridge",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("fridge".into()),
            ..Default::default()
        }),
    );
    let alarm = add(
        &mut w,
        0,
        "Smoke alarms",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("smoke_alarm".into()),
            ..Default::default()
        }),
    );
    let car = add(
        &mut w,
        0,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    let pet = dog(&mut w, 0, "Biscuit");
    let items = |w: &World, id: &RowId| {
        page_of(w, id, day("2026-12-01"))
            .supplies
            .into_iter()
            .map(|s| s.item.unwrap_or_default())
            .collect::<Vec<_>>()
    };
    assert!(items(&w, &fridge).is_empty());
    w.store(0)
        .set_detail(
            &sam(),
            &fridge,
            "has_water_filter",
            &Value::Bool(true),
            &none(),
        )
        .unwrap();
    assert_eq!(items(&w, &fridge), [""]);
    for (id, key, value) in [
        (&fridge, "water_filter_model", "RV-104"),
        (&alarm, "battery_type", "9V"),
        (&car, "engine_filter_model", "EF-001"),
        (&car, "cabin_filter_model", "CF-42"),
        (&pet, "food", "Biscuit bites"),
    ] {
        w.store(0)
            .set_detail(&sam(), id, key, &Value::text(value), &none())
            .unwrap();
    }
    assert_eq!(items(&w, &fridge), ["Water filter RV-104"]);
    assert_eq!(items(&w, &alarm), ["Smoke alarm battery 9V"]);
    assert_eq!(
        items(&w, &car),
        ["Cabin air filter CF-42", "Engine air filter EF-001"]
    );
    assert_eq!(items(&w, &pet), ["Biscuit bites"]);
    w.store(0)
        .set_detail(
            &sam(),
            &fridge,
            "has_water_filter",
            &Value::Bool(false),
            &none(),
        )
        .unwrap();
    w.store(0)
        .set_detail(
            &sam(),
            &alarm,
            "battery_type",
            &Value::text("sealed"),
            &none(),
        )
        .unwrap();
    w.store(0)
        .set_detail(
            &sam(),
            &car,
            "powertrain",
            &Value::text("electric"),
            &none(),
        )
        .unwrap();
    assert!(items(&w, &fridge).is_empty());
    assert!(items(&w, &alarm).is_empty());
    assert_eq!(items(&w, &car), ["Cabin air filter CF-42"]);
    assert!(page_of(&w, &fridge, day("2026-12-01"))
        .typed
        .iter()
        .any(|d| d.id == "water_filter_model"));
}

#[test]
fn specific_work_stays_on_the_right_appliance_and_survives_corrections() {
    use crate::home::ServiceDraft;
    let mut w = World::new(&[sam()]);
    let today = day("2026-12-17");
    for (kind, work) in [
        ("dishwasher", "dishwasher_filter"),
        ("washer", "pump_filter"),
        ("dryer", "vent"),
        ("water_heater", "flush"),
        ("fridge", "water_filter"),
        ("oven", "oven_calibration"),
        ("furnace", "heating_check"),
        ("air_conditioner", "condensate_drain"),
        ("smoke_alarm", "alarm_test"),
        ("solar_panels", "panel_cleaning"),
        ("inverter", "output_check"),
        ("home_battery", "backup_test"),
    ] {
        let id = add(
            &mut w,
            0,
            kind,
            KindFields::Appliance(ApplianceFields {
                kind: Field::Set(kind.into()),
                ..Default::default()
            }),
        );
        let visit = |work: &str, on: &str| ServiceDraft {
            work: vec![work.into()],
            on: Some(Date::parse(on).unwrap()),
            ..Default::default()
        };
        let saved = w
            .store(0)
            .save_service(&sam(), &id, &visit(work, "2025-01"), &none())
            .unwrap();
        let other = if kind == "dishwasher" {
            "pump_filter"
        } else {
            "dishwasher_filter"
        };
        assert!(w
            .store(0)
            .save_service(&sam(), &id, &visit(other, "2025-02"), &none())
            .is_err());
        let history = |w: &World| page_of(w, &id, today).service.unwrap();
        assert!(history(&w).options.iter().any(|c| c.id == work));
        assert!(page_of(&w, &id, today).todos.is_empty());
        if kind == "dishwasher" {
            w.store(0)
                .save_service(&sam(), &id, &visit("cleaning", "2025-02"), &none())
                .unwrap();
            let store = w.store(0);
            let result = store
                .lookup(
                    "entity_page",
                    &serde_json::json!({"name":kind}),
                    today,
                    &StoredEvents(store),
                )
                .unwrap()
                .result;
            let work = &result["recent_maintenance"];
            assert_eq!(work[0]["work"], "Cleaning");
            assert_eq!(work[1]["work"], "Dishwasher filter cleaning");
            assert_eq!(work[1]["on"], "2025-01");
        }
        let (field, value, replacement) = match kind {
            "dryer" => ("dryer_venting", "ventless", "condenser_cleaning"),
            "water_heater" => ("water_heater_type", "tankless", "descaling"),
            _ => continue,
        };
        let change = w
            .store(0)
            .set_detail(&sam(), &id, field, &Value::text(value), &none())
            .unwrap();
        assert!(history(&w).options.iter().any(|c| c.id == replacement));
        let expected_label = if kind == "dryer" {
            "Vent cleaning"
        } else {
            "Tank flush"
        };
        assert_eq!(history(&w).records[0].work_label, expected_label);
        assert!(!history(&w).options.iter().any(|c| c.id == work));
        assert!(w
            .store(0)
            .save_service(&sam(), &id, &visit(work, "2025-02"), &none())
            .is_err());
        let mut corrected = visit(work, "2025");
        corrected.id = Some(saved.id);
        w.store(0)
            .save_service(&sam(), &id, &corrected, &none())
            .unwrap();
        assert_eq!(history(&w).records[0].on.as_deref(), Some("2025"));
        w.store(0).undo(change.entry.unwrap(), sam()).unwrap();
        assert!(history(&w).options.iter().any(|c| c.id == work));
    }
}

#[test]
fn a_custom_detail_cannot_shadow_a_protected_field_even_from_an_older_client() {
    use crate::save::{Who, Write};
    use homefellow_protocol::Kind;
    let mut w = World::new(&[sam()]);
    let id = provider(&mut w, 0, "Rivera Cover", "insurer");
    let today = day("2026-12-17");
    let store = w.store(0);
    for key in [
        "Account, policy or member number",
        "Policy number",
        "member_id",
        "accountNumber",
        "Member #",
        "Phone number",
    ] {
        assert!(
            store
                .set_free_detail(&sam(), &id, key, "Rivera-test", &none())
                .is_err(),
            "{key}"
        );
    }
    // Simulate a pre-fix peer with an existing named detail.
    store
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set(
                "entity",
                id.clone(),
                [
                    ("details/free:policy_number", Value::text("Rivera-test")),
                    ("details/free:Office entrance", Value::text("East")),
                ],
            )],
        )
        .unwrap();
    let page = store
        .entity_page(&id, today, &StoredEvents(store))
        .unwrap()
        .unwrap();
    assert!(page
        .free
        .iter()
        .any(|d| d.name == "policy_number" && d.requires_unlock));
    for tool in ["entity_page", "history"] {
        let args = serde_json::json!({"name":"Rivera Cover","field":"Policy number"});
        let local = store
            .lookup(tool, &args, today, &StoredEvents(store))
            .unwrap()
            .to_text();
        let external = store
            .lookup_without_private(tool, &args, today, &StoredEvents(store))
            .unwrap()
            .to_text();
        assert!(!local.contains("Rivera-test") && !external.contains("Rivera-test"));
        if tool == "entity_page" {
            assert!(local.contains("East"));
        }
    }
    assert!(store
        .edit_free_detail(
            &sam(),
            &id,
            Some("policy_number"),
            "Other number",
            "Rivera-test",
            &none()
        )
        .is_err());
    store
        .remove_detail(&sam(), &id, "free:policy_number", &none())
        .unwrap();
}

#[test]
fn an_older_brand_is_available_until_the_current_field_is_set() {
    use crate::save::{Who, Write};
    use homefellow_protocol::Kind;
    let mut w = World::new(&[sam()]);
    let id = add(
        &mut w,
        0,
        "Kitchen oven",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("oven".into()),
            ..Default::default()
        }),
    );
    let today = day("2026-12-17");
    let store = w.store(0);
    store
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set(
                "entity",
                id.clone(),
                [("details/free:Brand", Value::text("Old brand"))],
            )],
        )
        .unwrap();
    let lookup = |store: &crate::Store| {
        store
            .lookup(
                "entity_page",
                &serde_json::json!({"name":"Kitchen oven"}),
                today,
                &StoredEvents(store),
            )
            .unwrap()
            .to_text()
    };
    assert!(lookup(store).contains("Old brand"));
    let change = store
        .change_entity(
            &sam(),
            &id,
            &EntityChange {
                fields: Some(KindFields::Appliance(ApplianceFields {
                    make: Field::Set("New brand".into()),
                    ..Default::default()
                })),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let answer = lookup(store);
    assert!(answer.contains("New brand") && !answer.contains("Old brand"));
    let page = store
        .entity_page(&id, today, &StoredEvents(store))
        .unwrap()
        .unwrap();
    assert_eq!(page.free[0].label, "Earlier detail · Brand");
    store.undo(change.entry.unwrap(), sam()).unwrap();
    assert!(lookup(store).contains("Old brand"));
}

#[test]
fn renames_are_validated_before_a_single_retryable_undoable_write() {
    let mut w = World::new(&[sam()]);
    let id = provider(&mut w, 0, "Juniper Paws", "vet");
    let store = w.store(0);
    store
        .set_free_detail(&sam(), &id, "Entrance", "East", &none())
        .unwrap();
    store
        .set_free_detail(&sam(), &id, "Parking", "South", &none())
        .unwrap();
    for name in ["Parking", "phone", "member_id", "clinic name", "  "] {
        assert!(store
            .edit_free_detail(&sam(), &id, Some("Entrance"), name, "West", &none())
            .is_err());
    }
    let rename = |store: &mut crate::Store| {
        store
            .edit_free_detail(
                &sam(),
                &id,
                Some("Entrance"),
                "Door",
                "West",
                &SaveOptions::token("rename"),
            )
            .unwrap()
    };
    let first = rename(store);
    assert!(rename(store).repeated);
    let row = store.row("entity", &id).unwrap().unwrap();
    assert!(row.detail("free:Entrance").is_none());
    assert_eq!(row.detail("free:Door"), Some(&Value::text("West")));
    store.undo(first.entry.unwrap(), sam()).unwrap();
    let row = store.row("entity", &id).unwrap().unwrap();
    assert_eq!(row.detail("free:Entrance"), Some(&Value::text("East")));
    assert_eq!(row.detail("free:Parking"), Some(&Value::text("South")));
    assert!(row.detail("free:Door").is_none());
}

#[test]
fn an_explicit_choice_of_the_automatic_colour_changes_the_reviewed_page() {
    use crate::home::{check_revision, PageEdit};
    use crate::save::{Who, Write};

    let mut w = World::new(&[sam()]);
    let id = dog(&mut w, 0, "Biscuit");
    let store = w.store(0);
    let automatic = store.colours().unwrap()[&id].clone();
    assert!(!automatic.picked);
    let original = store.edit_revision(&id).unwrap();
    check_revision(&store.conn, &id, &original).unwrap();
    let choice = PageEdit {
        revision: original.clone(),
        colour: Field::Set(automatic.colour.into()),
        ..Default::default()
    };
    let receipt = store.edit_entity(&sam(), &id, &choice, &none()).unwrap();
    let current = store.colours().unwrap()[&id].clone();
    assert_eq!(current.colour, automatic.colour);
    assert!(current.picked);

    // The visible ring did not change between checking the portrait and
    // committing its file. The second check must still reject the save.
    let snapshot = store.snapshot().unwrap();
    let options = SaveOptions {
        token: Some("late".into()),
        local: Some(("test.upload".into(), "1".into())),
    };
    let late = store.save_add_if(
        Who::person(sam()),
        vec![Write::set(
            "entity",
            id.clone(),
            [("picture", Value::text("animal-01"))],
        )],
        &options,
        |conn| check_revision(conn, &id, &original),
    );
    assert!(matches!(
        late,
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    assert_eq!(store.snapshot().unwrap(), snapshot);
    assert!(store.repeated(&options).unwrap().is_none());
    store.undo(receipt.entry.unwrap(), sam()).unwrap();
    assert_eq!(store.colours().unwrap()[&id], automatic);
}

#[test]
fn form_edit_is_atomic_on_invalid_answers_interruption_retry_and_undo() {
    use crate::home::PageEdit;
    use crate::store::{FailAt, FailPoint};
    let mut w = World::new(&[sam()]);
    let id = dog(&mut w, 0, "Biscuit");
    let first = w
        .store(0)
        .add_other_name(&sam(), &id, "Pup", &none())
        .unwrap();
    let before = page_of(&w, &id, day("2026-12-17"));
    let mut edit = PageEdit {
        revision: before.edit_revision.clone(),
        change: EntityChange {
            name: Field::Set("Biscuit Jr".into()),
            fields: Some(KindFields::Animal(AnimalFields {
                breed: Field::Set("Beagle".into()),
                ..Default::default()
            })),
            ..Default::default()
        },
        colour: Field::Set("violet".into()),
        details: [("microchip".to_owned(), serde_json::json!(true))].into(),
        add_names: vec!["Scout".into()],
        remove_names: vec![first.id],
        ..Default::default()
    };
    let store = w.store(0);
    let original = store.snapshot().unwrap();
    let pending = store.unsent().unwrap().len();
    let unchanged = PageEdit {
        revision: before.edit_revision.clone(),
        ..Default::default()
    };
    assert!(store
        .edit_entity(&sam(), &id, &unchanged, &none())
        .unwrap()
        .entry
        .is_none());
    let opts = SaveOptions::token("edit-once");
    assert!(store.edit_entity(&sam(), &id, &edit, &opts).is_err());
    assert!(original == store.snapshot().unwrap());
    edit.details
        .insert("microchip".into(), serde_json::json!("00123"));
    for at in [FailAt::AfterRecord, FailAt::BeforeCommit] {
        store.fail = Some(FailPoint::Save(at));
        assert!(matches!(
            store.edit_entity(&sam(), &id, &edit, &opts),
            Err(CoreError::Injected)
        ));
        store.fail = None;
        assert!(original == store.snapshot().unwrap());
        assert_eq!(pending, store.unsent().unwrap().len());
    }
    let saved = store.edit_entity(&sam(), &id, &edit, &opts).unwrap();
    let replay = store.edit_entity(&sam(), &id, &edit, &opts).unwrap();
    assert!(replay.repeated);
    assert_eq!(saved.entry, replay.entry);
    assert_eq!(pending + 1, store.unsent().unwrap().len());
    assert_eq!(store.other_names(&id).unwrap()[0].name, "Scout");
    assert_eq!(
        store.entity_name(&id).unwrap().as_deref(),
        Some("Biscuit Jr")
    );
    assert_eq!(
        store
            .row("entity", &id)
            .unwrap()
            .unwrap()
            .detail("microchip"),
        Some(&Value::text("00123"))
    );
    assert_eq!(store.colours().unwrap()[&id].colour, "violet");
    assert_eq!(
        refused(store.edit_entity(&sam(), &id, &edit, &none())),
        Refusal::RecordChanged
    );
    store.undo(saved.entry.unwrap(), sam()).unwrap();
    assert_eq!(page_of(&w, &id, day("2026-12-17")), before);
}

#[test]
fn form_edit_cannot_target_a_different_page_or_remove_its_name() {
    use crate::home::PageEdit;
    let mut w = World::new(&[sam()]);
    let id = dog(&mut w, 0, "Biscuit");
    let other = dog(&mut w, 0, "Pepper");
    let row = w
        .store(0)
        .add_other_name(&sam(), &other, "Pup", &none())
        .unwrap();
    let store = w.store(0);
    let mut edit = PageEdit {
        revision: store.edit_revision(&id).unwrap(),
        change: EntityChange {
            name: Field::Set("Scout".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        refused(store.edit_entity(&sam(), &other, &edit, &none())),
        Refusal::RecordChanged
    );
    edit.remove_names.push(row.id);
    assert_eq!(
        refused(store.edit_entity(&sam(), &id, &edit, &none())),
        Refusal::RecordChanged
    );
    assert_eq!(store.other_names(&other).unwrap().len(), 1);
    assert_eq!(store.entity_name(&id).unwrap().as_deref(), Some("Biscuit"));
}

#[test]
fn a_page_reader_cannot_pair_old_values_with_a_newer_revision() {
    let mut w = World::new(&[sam()]);
    let id = dog(&mut w, 0, "Biscuit");
    let reader =
        crate::Store::open(&w.devices[0].path, w.options(&w.devices[0].offset, 1)).unwrap();
    let today = day("2026-12-17");
    let page = || {
        reader
            .entity_page(&id, today, &StoredEvents(&reader))
            .unwrap()
            .unwrap()
    };
    let before = page();
    {
        let _snapshot = reader.household_snapshot().unwrap();
        assert_eq!(
            reader
                .row("entity", &id)
                .unwrap()
                .unwrap()
                .get("name")
                .as_text(),
            Some("Biscuit")
        );
        w.store(0)
            .change_entity(
                &sam(),
                &id,
                &EntityChange {
                    name: Field::Set("Scout".into()),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
        assert_eq!(reader.edit_revision(&id).unwrap(), before.edit_revision);
        assert_eq!(page(), before);
    }
    assert_eq!(page().name, "Scout");
    assert_ne!(page().edit_revision, before.edit_revision);
}

#[test]
fn first_household_apps_depend_only_on_the_starting_roster() {
    use crate::apps::starting_apps;
    assert_eq!(starting_apps(false), ["lists"]);
    assert_eq!(starting_apps(true), ["lists", "chores"]);
    for app in &starting_apps(true) {
        assert!(crate::schema::HOUSEHOLD_APPS.contains(app));
    }
}

#[test]
fn a_delivery_needs_the_admitted_copy_even_outside_a_write() {
    let mut world = World::new(&[sam(), jo()]);
    let first = world.store(0).device_access().unwrap();
    let other = world.store(1).device_access().unwrap();
    crate::with_device_access(world.store(0), first.clone(), |store| {
        assert_eq!(store.admitted_access().unwrap(), &first);
        crate::with_device_access(store, other, |store| {
            assert!(matches!(
                store.admitted_access(),
                Err(crate::CoreError::Refused(Refusal::RecordChanged))
            ));
        });
        assert_eq!(store.admitted_access().unwrap(), &first);
    });
    assert!(world.store(0).admitted_access().is_err());
}
