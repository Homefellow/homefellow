//! The home and to-dos through real devices and the real mailbox, for the cases two people can collide on: both
//! add the same other name, one marks an entity gone while the other adds a note, both tick a to-do, one changes
//! a to-do's timing while the other ticks it. Each store ends equal to its rebuild and to the other.

use homefellow_core::home::{AnimalFields, KindFields, NewEntity, PersonFields};
use homefellow_core::todos::{NewTodo, Timing};
use homefellow_core::{Field, SaveOptions, StoredEvents};
use homefellow_protocol::{FullDate, Length, RowId};
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn day(s: &str) -> FullDate {
    FullDate::parse(s).unwrap()
}

/// Each device's store equals a rebuild of its own record, and the two agree.
fn agree_and_rebuild(sim: &Sim, sam: &mut SimDevice, jo: &mut SimDevice) {
    agree(&mut [&mut *sam, &mut *jo]);
    for d in [sam, jo] {
        let path = sim
            .dir()
            .join(format!("rebuild-{}-{}.sqlite", d.name, RowId::random()));
        let rebuilt = d.dev().store().rebuild(&path).unwrap().snapshot().unwrap();
        assert!(
            rebuilt == d.snapshot(),
            "{} differs from its rebuild",
            d.name
        );
    }
}

fn offline(sam: &mut SimDevice, jo: &mut SimDevice, off: bool) {
    sam.wire.set_offline(off);
    jo.wire.set_offline(off);
}

fn setup() -> (Sim, SimDevice, SimDevice, RowId, RowId, RowId) {
    let mut sim = Sim::new(70, 3);
    let (mut devices, _) = family(&mut sim, &[("jo", true)]);
    let mut jo = devices.pop().unwrap();
    let mut sam = devices.pop().unwrap();
    let person = |name: &str| NewEntity {
        name: name.into(),
        picture: None,
        fields: KindFields::Person(PersonFields {
            role: Field::Set("adult".into()),
            ..Default::default()
        }),
    };
    let jo_e = sam
        .dev()
        .store_mut()
        .add_entity(&sam_p(), &person("Jo"), &none())
        .unwrap()
        .id;
    let biscuit = NewEntity {
        name: "Biscuit".into(),
        picture: None,
        fields: KindFields::Animal(AnimalFields {
            kind: Field::Set("dog".into()),
            ..Default::default()
        }),
    };
    let biscuit = sam
        .dev()
        .store_mut()
        .add_entity(&sam_p(), &biscuit, &none())
        .unwrap()
        .id;
    let groom = NewTodo {
        title: "Take Biscuit to the groomer".into(),
        about: vec![biscuit.clone()],
        timing: Timing::Repeats {
            every: Length::parse("P8W").unwrap(),
            first_due: None,
        },
        last_done: Some(day("2026-10-03")),
        ..Default::default()
    };
    let groom = sam
        .dev()
        .store_mut()
        .add_todo(&sam_p(), &groom, &none())
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    (sim, sam, jo, jo_e, biscuit, groom)
}

#[test]
fn both_add_the_same_other_name() {
    let (sim, mut sam, mut jo, jo_e, _, _) = setup();
    offline(&mut sam, &mut jo, true);
    let s = sam
        .dev()
        .store_mut()
        .add_other_name(&sam_p(), &jo_e, "Mom", &none())
        .unwrap();
    let j = jo
        .dev()
        .store_mut()
        .add_other_name(&jo_p(), &jo_e, "mom", &none())
        .unwrap();
    assert_eq!(
        s.id, j.id,
        "one row, made from the entity and the plain name"
    );
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert_eq!(sam.dev().store().other_names(&jo_e).unwrap().len(), 1);
    // Sam undoes his add: Jo's still stands.
    sam.dev()
        .store_mut()
        .undo(s.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert_eq!(jo.dev().store().other_names(&jo_e).unwrap().len(), 1);
    assert_eq!(jo.dev().store().find("mom", 1).unwrap()[0].id, jo_e);
}

#[test]
fn one_marks_gone_while_the_other_adds_a_note() {
    let (sim, mut sam, mut jo, _, biscuit, _) = setup();
    offline(&mut sam, &mut jo, true);
    sam.dev()
        .store_mut()
        .mark_gone(&sam_p(), &biscuit, None, Some("rehomed"), &none())
        .unwrap();
    jo.dev()
        .store_mut()
        .add_note(
            &jo_p(),
            &biscuit,
            day("2026-12-01"),
            "Vet said he's healthy",
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    for d in [&mut sam, &mut jo] {
        let store = d.dev().store();
        assert!(store.home_lists().unwrap().animals.is_empty());
        let page = store
            .entity_page(&biscuit, day("2026-12-02"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert_eq!(page.left.unwrap().why.as_deref(), Some("rehomed"));
        assert_eq!(
            page.notes.len(),
            1,
            "the note stays with the gone entity's page"
        );
    }
}

#[test]
fn both_tick_a_todo() {
    let (sim, mut sam, mut jo, _, _, groom) = setup();
    offline(&mut sam, &mut jo, true);
    let s = sam
        .dev()
        .store_mut()
        .tick(&sam_p(), &groom, day("2026-11-28"), None, &none())
        .unwrap();
    jo.dev()
        .store_mut()
        .tick(&jo_p(), &groom, day("2026-11-28"), None, &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let due = |d: &mut SimDevice| {
        let store = d.dev().store();
        store
            .due_on(day("2026-11-29"), &StoredEvents(store))
            .unwrap()
            .remove(&groom)
            .unwrap()
    };
    assert_eq!(due(&mut sam).due, Some(day("2027-01-23")));
    // October 3's, Sam's and Jo's.
    assert_eq!(
        sam.dev().store().todo_facts().unwrap()[&groom].ticks.len(),
        3
    );
    // Sam takes his back; Jo's still moves it on.
    sam.dev()
        .store_mut()
        .take_back_tick(&sam_p(), &s.id, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert_eq!(due(&mut jo).due, Some(day("2027-01-23")));
    assert_eq!(due(&mut jo).last_done, Some(day("2026-11-28")));
}

#[test]
fn one_changes_the_timing_while_the_other_ticks() {
    let (sim, mut sam, mut jo, _, _, groom) = setup();
    offline(&mut sam, &mut jo, true);
    sam.dev()
        .store_mut()
        .set_timing(
            &sam_p(),
            &groom,
            &Timing::Repeats {
                every: Length::parse("P6W").unwrap(),
                first_due: None,
            },
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .tick(&jo_p(), &groom, day("2026-11-20"), None, &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    // Both stand: six weeks from Jo's tick.
    for d in [&mut sam, &mut jo] {
        let store = d.dev().store();
        let g = store
            .due_on(day("2026-11-21"), &StoredEvents(store))
            .unwrap()
            .remove(&groom)
            .unwrap();
        assert_eq!(g.due, Some(day("2027-01-01")));
    }
}

#[test]
fn both_say_we_dont_have_a_vet_and_both_answer_the_same_question() {
    use homefellow_core::questions::GuidedAnswer;
    let (sim, mut sam, mut jo, _, _, _) = setup();
    offline(&mut sam, &mut jo, true);
    sam.dev()
        .store_mut()
        .answer_question(&sam_p(), "vet", &GuidedAnswer::None, &none())
        .unwrap();
    jo.dev()
        .store_mut()
        .answer_question(&jo_p(), "vet", &GuidedAnswer::None, &none())
        .unwrap();
    sam.dev()
        .store_mut()
        .answer_question(
            &sam_p(),
            "vehicles",
            &GuidedAnswer::Names {
                names: vec!["the Honda".into()],
            },
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .answer_question(
            &jo_p(),
            "vehicles",
            &GuidedAnswer::Names {
                names: vec!["The Honda".into()],
            },
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let store = jo.dev().store();
    assert_eq!(
        store.rows("guided_answer", false).unwrap().len(),
        1,
        "one row for the household"
    );
    assert_eq!(store.guided_answer("vet").unwrap().as_deref(), Some("none"));
    assert!(!store
        .guided_questions(20)
        .unwrap()
        .iter()
        .any(|q| q.id == "vet"));
}

#[test]
fn starting_a_household_sets_its_zone_so_notifications_work_at_once() {
    use homefellow_core::notify::NotifySettings;
    let mut sim = Sim::new(71, 3);
    let mut sam = sim.device("sam");
    sam.dev()
        .start_household_with(
            ADDRESS,
            "The Riveras",
            "Sam's iPhone",
            Some(sam_p()).into(),
            "America/Chicago",
            "sunday",
        )
        .unwrap();
    let h = sam.dev().store().household().unwrap().unwrap();
    assert_eq!(
        (h.time_zone.as_deref(), h.week_starts.as_deref()),
        (Some("America/Chicago"), Some("sunday"))
    );
    let settings = NotifySettings {
        person: Some(sam_p()),
        adult: true,
        hour: 8,
        minute: 0,
    };
    let store = sam.dev().store();
    let now = homefellow_protocol::WallDateTime::parse("2026-12-02T09:00").unwrap();
    assert!(store
        .notification_plan(&settings, now, &StoredEvents(store))
        .is_ok());
    // A zone that isn't one is refused before anything is started.
    let mut other = sim.device("other");
    assert!(other
        .dev()
        .start_household_with(ADDRESS, "X", "X", None.into(), "Not a zone!", "monday")
        .is_err());
    assert_eq!(other.status(), homefellow_core::Status::NotSetUp);
}

#[test]
fn maintenance_visits_offline_stay_separate_and_rebuild() {
    use homefellow_core::home::{ServiceDraft, VehicleFields};
    let (sim, mut sam, mut jo, _, _, _) = setup();
    let car = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "The Honda".into(),
                picture: None,
                fields: KindFields::Vehicle(VehicleFields {
                    kind: Field::Set("car".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let visit = |reading| ServiceDraft {
        work: vec!["oil_change".into()],
        odometer: Some(reading),
        unit: Some("km".into()),
        ..Default::default()
    };
    let a = sam
        .dev()
        .store_mut()
        .save_service(&sam_p(), &car, &visit(23000), &none())
        .unwrap();
    jo.dev()
        .store_mut()
        .save_service(&jo_p(), &car, &visit(33000), &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let records = |d: &mut SimDevice| {
        let store = d.dev().store();
        store
            .entity_page(&car, day("2026-10-01"), &StoredEvents(store))
            .unwrap()
            .unwrap()
            .service
            .unwrap()
            .records
    };
    assert_eq!(records(&mut sam).len(), 2);
    let original = records(&mut sam)
        .into_iter()
        .find(|r| r.id == a.id)
        .unwrap();
    let correction = ServiceDraft {
        id: Some(a.id.clone()),
        ..visit(23500)
    };
    let changed = jo
        .dev()
        .store_mut()
        .save_service_if(
            &jo_p(),
            &car,
            &correction,
            Some(&original.edit_revision),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let stale = ServiceDraft {
        id: Some(a.id.clone()),
        ..visit(24000)
    };
    assert!(sam
        .dev()
        .store_mut()
        .save_service_if(
            &sam_p(),
            &car,
            &stale,
            Some(&original.edit_revision),
            &none()
        )
        .is_err());
    assert!(sam
        .dev()
        .store_mut()
        .remove_service_if(&sam_p(), &a.id, &original.edit_revision, &none())
        .is_err());
    assert!(records(&mut sam)
        .iter()
        .any(|r| r.id == a.id && r.odometer == Some(23500)));
    jo.dev()
        .store_mut()
        .undo(changed.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert!(records(&mut sam).contains(&original));
    sam.dev()
        .store_mut()
        .undo(a.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert_eq!(records(&mut jo)[0].odometer, Some(33000));
    assert_eq!(records(&mut jo).len(), 1);
}

#[test]
fn undoing_a_vehicle_year_keeps_the_other_persons_visit_and_previous_reading() {
    use homefellow_core::home::{EntityChange, ServiceDraft, VehicleFields};
    use homefellow_protocol::{Date, Value};
    let (sim, mut sam, mut jo, ..) = setup();
    let car = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "The Honda".into(),
                picture: None,
                fields: KindFields::Vehicle(VehicleFields {
                    kind: Field::Set("car".into()),
                    make: Field::Set("Honda".into()),
                    model: Field::Set("Pilot".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    sam.dev()
        .store_mut()
        .save_service(
            &sam_p(),
            &car,
            &ServiceDraft {
                work: vec!["oil_change".into()],
                on: Some(Date::parse("2025-03").unwrap()),
                odometer: Some(42000),
                unit: Some("km".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let year = sam
        .dev()
        .store_mut()
        .change_entity(
            &sam_p(),
            &car,
            &EntityChange {
                fields: Some(KindFields::Vehicle(VehicleFields {
                    year: Field::Set(2020),
                    ..Default::default()
                })),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .save_service(
            &jo_p(),
            &car,
            &ServiceDraft {
                work: vec!["inspection".into()],
                on: Some(Date::parse("2025-10").unwrap()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    let check = |device: &mut SimDevice, year: Value| {
        let store = device.dev().store();
        let page = store
            .entity_page(&car, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        for (field, value) in [
            ("make", Value::text("Honda")),
            ("model", Value::text("Pilot")),
            ("year", year),
        ] {
            assert!(page
                .columns
                .iter()
                .any(|c| c.id == field && c.value == value));
        }
        let records = page.service.unwrap().records;
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].work, "inspection");
        assert_eq!(records[0].on.as_deref(), Some("2025-10"));
        assert!(records[0].odometer.is_none() && records[0].unit.is_none());
        assert_eq!(records[1].on.as_deref(), Some("2025-03"));
        assert_eq!(records[1].odometer, Some(42000));
        assert_eq!(records[1].unit.as_deref(), Some("km"));
        assert!(page.todos.is_empty());
    };
    check(&mut jo, Value::Number(2020));
    sam.dev()
        .store_mut()
        .undo(year.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    check(&mut sam, Value::Null);
    check(&mut jo, Value::Null);
}

#[test]
fn different_clinics_for_two_pets_converge_and_undo_reopens_only_one_choice() {
    use homefellow_core::questions::GuidedAnswer;
    let (sim, mut sam, mut jo, _, biscuit, _) = setup();
    let pepper = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Pepper".into(),
                picture: None,
                fields: KindFields::Animal(AnimalFields {
                    kind: Field::Set("cat".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let clinic = |pet, name: &str| GuidedAnswer::Provider {
        name: Some(name.into()),
        existing: None,
        for_whom: vec![pet],
    };
    let change = sam
        .dev()
        .store_mut()
        .answer_question(
            &sam_p(),
            "vet",
            &clinic(biscuit.clone(), "Paws & Claws"),
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .answer_question(&jo_p(), "vet", &clinic(pepper, "River Vet"), &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    let vet = |device: &mut SimDevice| {
        device
            .dev()
            .store()
            .guided_questions(20)
            .unwrap()
            .into_iter()
            .find(|q| q.id == "vet")
    };
    assert!(vet(&mut sam).is_none() && vet(&mut jo).is_none());
    sam.dev()
        .store_mut()
        .undo(change.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let remaining = vet(&mut jo).unwrap();
    assert_eq!(remaining.choices.len(), 1);
    assert_eq!(remaining.choices[0].id, biscuit);
    assert_eq!(vet(&mut sam).unwrap(), remaining);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

fn provider(name: &str, job: &str) -> NewEntity {
    NewEntity {
        name: name.into(),
        picture: None,
        fields: KindFields::Provider(homefellow_core::home::ProviderFields {
            does: Field::Set(job.into()),
            ..Default::default()
        }),
    }
}

#[test]
fn one_practice_keeps_its_other_patients_and_roles_through_unlink_and_undo() {
    use homefellow_core::home::{AddedWith, NewUse};

    let (sim, mut sam, mut jo, _, biscuit, _) = setup();
    let store = sam.dev().store_mut();
    let mut child = |name: &str| {
        let person = NewEntity {
            name: name.into(),
            picture: None,
            fields: KindFields::Person(PersonFields {
                role: Field::Set("child".into()),
                ..Default::default()
            }),
        };
        store.add_entity(&sam_p(), &person, &none()).unwrap().id
    };
    let eli = child("Eli");
    let nora = child("Nora");
    let patients = AddedWith {
        looks_after: [&eli, &nora]
            .into_iter()
            .map(|id| NewUse {
                entity: Some(id.clone()),
                job: "dentist".into(),
            })
            .collect(),
        ..Default::default()
    };
    let mut practice = provider("River Dental", "dentist");
    if let KindFields::Provider(fields) = &mut practice.fields {
        fields.phone = Field::Set("555-0113".into());
    }
    let dentist = store
        .add_entity_with(&sam_p(), &practice, &patients, &none())
        .unwrap()
        .id;
    let clinic = store
        .add_entity(&sam_p(), &provider("Paws & Claws", "vet"), &none())
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    jo.dev()
        .store_mut()
        .add_use(&jo_p(), Some(&biscuit), &clinic, "vet", &none())
        .unwrap();
    let store = sam.dev().store_mut();
    let pets = [Some(biscuit.clone())];
    let token = SaveOptions::token("link-biscuit");
    store
        .add_uses(&sam_p(), &clinic, &pets, "vet", &token)
        .unwrap();
    assert!(
        store
            .add_uses(&sam_p(), &clinic, &pets, "vet", &token)
            .unwrap()
            .repeated
    );
    assert!(store
        .add_uses(&sam_p(), &clinic, &pets, "vet", &none())
        .unwrap()
        .entry
        .is_none());
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);

    let store = jo.dev().store_mut();
    let page = |id| {
        store
            .entity_page(id, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap()
    };
    for child in [&eli, &nora] {
        let job = &page(child).providers[0];
        assert_eq!(job.other.as_ref(), Some(&dentist));
        assert_eq!(job.phone.as_deref(), Some("555-0113"));
    }
    let eli_link = page(&eli).providers[0].id.clone();
    let vet_link = page(&biscuit).providers[0].id.clone();
    // Jo can find Sam's link locally, even while both phones are offline.
    assert_eq!(
        store.find("Biscuit's veterinarian", 5).unwrap()[0].id,
        clinic
    );
    let removed = store.remove_use(&jo_p(), &eli_link, &none()).unwrap();
    let unlinked = store.remove_use(&jo_p(), &vet_link, &none()).unwrap();
    assert_eq!(
        store
            .entry(&unlinked.entry.unwrap())
            .unwrap()
            .unwrap()
            .changes
            .len(),
        2
    );
    sam.dev()
        .store_mut()
        .add_uses(&sam_p(), &clinic, &pets, "groomer", &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let check = |d: &mut SimDevice, restored: bool| {
        let store = d.dev().store();
        let page = |id| {
            store
                .entity_page(id, day("2026-12-16"), &StoredEvents(store))
                .unwrap()
                .unwrap()
        };
        assert_eq!(store.home_lists().unwrap().providers.len(), 2);
        assert_eq!(
            page(&dentist).looks_after.len(),
            if restored { 2 } else { 1 }
        );
        assert_eq!(page(&eli).providers.len(), usize::from(restored));
        assert_eq!(
            store
                .find("Eli's dentist", 5)
                .unwrap()
                .iter()
                .any(|hit| hit.id == dentist),
            restored
        );
        assert!(!store
            .find("Biscuit's vet", 5)
            .unwrap()
            .iter()
            .any(|hit| hit.id == clinic));
        assert_eq!(store.find("Biscuit's groomer", 5).unwrap()[0].id, clinic);
        assert_eq!(page(&nora).providers[0].other.as_ref(), Some(&dentist));
        let roles = page(&clinic).looks_after;
        assert_eq!(roles.len(), 1);
        assert_eq!(roles[0].job.as_deref(), Some("groomer"));
        assert_eq!(page(&biscuit).providers[0].id, roles[0].id);
    };
    check(&mut sam, false);
    jo.dev()
        .store_mut()
        .undo(removed.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    check(&mut sam, true);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    jo.dev()
        .store_mut()
        .undo(unlinked.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    for phone in [&mut sam, &mut jo] {
        let store = phone.dev().store();
        let page = store
            .entity_page(&biscuit, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert_eq!(page.providers.len(), 2);
        assert!(page.providers.iter().any(|job| job.id == vet_link));
    }
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn two_policies_at_one_company_keep_separate_details() {
    use homefellow_core::home::AddedWith;
    use homefellow_protocol::Value;
    let (sim, mut sam, mut jo, ..) = setup();
    let mut policy = |coverage: &str| {
        let mut with = AddedWith::default();
        with.details.insert("coverage_type".into(), coverage.into());
        sam.dev()
            .store_mut()
            .add_entity_with(
                &sam_p(),
                &provider("River Mutual", "insurer"),
                &with,
                &none(),
            )
            .unwrap()
            .id
    };
    let health = policy("health_insurance");
    let dental = policy("dental_insurance");
    assert_ne!(health, dental);
    settle(&mut [&mut sam, &mut jo]);
    jo.dev()
        .store_mut()
        .set_detail(
            &jo_p(),
            &dental,
            "plan_name",
            &Value::text("River Dental"),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    for device in [&mut sam, &mut jo] {
        let store = device.dev().store();
        let hits = store.find("medical insurance", 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, health);
        assert_eq!(store.find("dental insurance", 5).unwrap()[0].id, dental);
        assert!(store
            .find("Dental", 5)
            .unwrap()
            .iter()
            .all(|hit| hit.matched != "River Dental"));
    }
    let store = sam.dev().store();
    for (id, focus, has_plan) in [
        (health, "health_insurance", false),
        (dental, "dental_insurance", true),
    ] {
        let page = store
            .entity_page(&id, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert!(page
            .typed
            .iter()
            .any(|d| d.id == "coverage_type" && d.value.as_text() == Some(focus)));
        assert_eq!(
            page.typed
                .iter()
                .any(|d| d.id == "plan_name" && d.value.as_text() == Some("River Dental")),
            has_plan
        );
    }
}

#[test]
fn policy_number_correction_stays_off_search_and_undo_keeps_later_renewal_and_link() {
    use homefellow_core::home::{AddedWith, EntityChange, NewUse, ProviderFields};
    use homefellow_protocol::Value;

    let (sim, mut sam, mut jo, jo_id, ..) = setup();
    let policy = sam
        .dev()
        .store_mut()
        .add_entity_with(
            &sam_p(),
            &provider("Harbor Mutual", "insurer"),
            &AddedWith {
                details: [("coverage_type".into(), "health_insurance".into())].into(),
                looks_after: vec![NewUse {
                    entity: Some(jo_id.clone()),
                    job: "insurer".into(),
                }],
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let number = |d: &mut SimDevice, value: &str| {
        d.dev()
            .store_mut()
            .change_entity(
                &sam_p(),
                &policy,
                &EntityChange {
                    fields: Some(KindFields::Provider(ProviderFields {
                        account: Field::Set(value.into()),
                        ..Default::default()
                    })),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap()
            .entry
            .unwrap()
    };
    number(&mut sam, "RIV-4471");
    settle(&mut [&mut sam, &mut jo]);
    let check = |d: &mut SimDevice, value: &str, renewed: bool| {
        let store = d.dev().store();
        for query in ["RIV-4471", "4471", "RIV-9971", "9971"] {
            assert!(store.find(query, 5).unwrap().is_empty());
        }
        let hit = &store.find("Harbor Mutual", 5).unwrap()[0];
        assert_eq!(hit.id, policy);
        assert!(!hit.matched.contains("RIV"));
        let page = store
            .entity_page(&hit.id, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert!(page
            .columns
            .iter()
            .any(|c| c.id == "account" && c.value.as_text() == Some(value)));
        assert!(page
            .typed
            .iter()
            .any(|c| c.id == "coverage_type" && c.value.as_text() == Some("health_insurance")));
        assert_eq!(page.looks_after[0].other.as_ref(), Some(&jo_id));
        if renewed {
            assert!(page
                .typed
                .iter()
                .any(|c| c.id == "policy_renews" && c.value.as_text() == Some("2027-04")));
        }
    };
    check(&mut jo, "RIV-4471", false);
    let correction = number(&mut sam, "RIV-9971");
    settle(&mut [&mut sam, &mut jo]);
    check(&mut jo, "RIV-9971", false);
    jo.dev()
        .store_mut()
        .set_detail(
            &jo_p(),
            &policy,
            "policy_renews",
            &Value::text("2027-04"),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    sam.dev().store_mut().undo(correction, sam_p()).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    for device in [&mut sam, &mut jo] {
        check(device, "RIV-4471", true);
    }
}

#[test]
fn insurance_type_and_later_plan_name_survive_separate_offline_edits() {
    use homefellow_core::home::ProviderFields;
    use homefellow_protocol::Value;
    let (sim, mut sam, mut jo, ..) = setup();
    let insurer = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "River Insurance".into(),
                picture: None,
                fields: KindFields::Provider(ProviderFields {
                    does: Field::Set("insurer".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let edit = sam
        .dev()
        .store_mut()
        .set_detail(
            &sam_p(),
            &insurer,
            "coverage_type",
            &Value::text("health_insurance"),
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .set_detail(
            &jo_p(),
            &insurer,
            "plan_name",
            &Value::text("Example plan"),
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let check = |d: &mut SimDevice, choice: Option<&str>| {
        let store = d.dev().store();
        let lists = store.home_lists().unwrap();
        let row = lists.providers.iter().find(|p| p.id == insurer).unwrap();
        assert_eq!(row.provider_focus.as_ref().map(|f| f.id.as_str()), choice);
        let page = store
            .entity_page(&insurer, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert!(page
            .typed
            .iter()
            .any(|d| d.id == "plan_name" && d.value.as_text() == Some("Example plan")));
        assert!(page.looks_after.is_empty());
    };
    check(&mut jo, Some("health_insurance"));
    sam.dev()
        .store_mut()
        .undo(edit.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    check(&mut jo, None);
}

#[test]
fn unlisted_equipment_keeps_its_name_room_service_and_custom_details() {
    use homefellow_core::home::{ApplianceFields, EntityChange};

    let (sim, mut sam, mut jo, ..) = setup();
    let store = sam.dev().store_mut();
    let mut equipment = |name: &str, location| {
        store
            .add_entity(
                &sam_p(),
                &NewEntity {
                    name: name.into(),
                    picture: None,
                    fields: KindFields::Appliance(ApplianceFields {
                        kind: Field::Set("other".into()),
                        location,
                        ..Default::default()
                    }),
                },
                &none(),
            )
            .unwrap()
            .id
    };
    let maker = equipment("Coffee maker", Field::Set("Kitchen".into()));
    let pump = equipment("Sump pump", Field::Keep);
    let plumber = store
        .add_entity(&sam_p(), &provider("River Plumbing", "plumber"), &none())
        .unwrap()
        .id;
    store
        .add_use(&sam_p(), Some(&pump), &plumber, "plumber", &none())
        .unwrap();
    store
        .set_free_detail(&sam_p(), &pump, "Outlet", "Left", &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let store = jo.dev().store_mut();
    assert_eq!(store.find("coffee maker", 5).unwrap()[0].id, maker);
    assert_eq!(store.find("sump pump", 5).unwrap()[0].id, pump);
    let move_to = |location| EntityChange {
        fields: Some(KindFields::Appliance(ApplianceFields {
            location,
            ..Default::default()
        })),
        ..Default::default()
    };
    store
        .change_entity(
            &jo_p(),
            &pump,
            &move_to(Field::Set("Basement".into())),
            &none(),
        )
        .unwrap();
    let moved = store
        .change_entity(&jo_p(), &maker, &move_to(Field::Clear), &none())
        .unwrap();
    sam.dev()
        .store_mut()
        .set_free_detail(&sam_p(), &pump, "Outlet", "Right", &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    let check = |device: &mut SimDevice, room| {
        let store = device.dev().store();
        let lists = store.home_lists().unwrap();
        let guide =
            serde_json::to_value(homefellow_core::home::AreaInventory::from(&lists).guide())
                .unwrap();
        let appears = |area: &str| {
            guide["areas"][area]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|id| **id == maker.to_text())
                .count()
        };
        assert_eq!(appears("kitchen"), usize::from(room == Some("Kitchen")));
        assert_eq!(appears("systems"), 1);
        assert_eq!(guide["bookmark_areas"][maker.to_text()], "systems");
        assert_eq!(
            lists
                .appliances
                .iter()
                .find(|a| a.id == maker)
                .unwrap()
                .location
                .as_deref(),
            room
        );
        let page = store
            .entity_page(&pump, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert_eq!(page.providers[0].other.as_ref(), Some(&plumber));
        assert_eq!(page.free[0].value.as_text(), Some("Right"));
        assert!(page
            .columns
            .iter()
            .any(|d| d.id == "location" && d.value.as_text() == Some("Basement")));
        assert!(page.todos.is_empty());
        assert_eq!(store.find("sump pump", 5).unwrap()[0].id, pump);
    };
    check(&mut sam, None);
    jo.dev()
        .store_mut()
        .undo(moved.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    check(&mut sam, Some("Kitchen"));
    check(&mut jo, Some("Kitchen"));
    sam.dev()
        .store_mut()
        .change_entity(
            &sam_p(),
            &maker,
            &move_to(Field::Set("Garage".into())),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    check(&mut sam, Some("Garage"));
    check(&mut jo, Some("Garage"));
}

#[test]
fn appliance_installation_correction_and_undo_sync_as_one_change() {
    use homefellow_core::home::{ApplianceFields, EntityChange};
    use homefellow_protocol::{Date, Value};
    let (sim, mut sam, mut jo, ..) = setup();
    let store = sam.dev().store_mut();
    let oven = store
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Oven".into(),
                picture: None,
                fields: KindFields::Appliance(ApplianceFields {
                    kind: Field::Set("oven".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    store
        .set_detail(
            &sam_p(),
            &oven,
            "installed_between",
            &Value::text("2021/"),
            &none(),
        )
        .unwrap();
    // Reproduce the old wire value without admitting new aliases through the editor.
    store
        .save(
            homefellow_core::Who::person(sam_p()),
            homefellow_protocol::Kind::Edit,
            vec![homefellow_core::Write::set(
                "entity",
                oven.clone(),
                [("details/free:install_year", Value::text("2022"))],
            )],
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let edit = jo
        .dev()
        .store_mut()
        .change_entity(
            &jo_p(),
            &oven,
            &EntityChange {
                fields: Some(KindFields::Appliance(ApplianceFields {
                    installed: Field::Set(Date::parse("2022-04").unwrap()),
                    ..Default::default()
                })),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    sam.dev()
        .store_mut()
        .set_free_detail(&sam_p(), &oven, "breaker_number", "7", &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    let check = |device: &mut SimDevice, expected: &str, legacy: bool| {
        let store = device.dev().store();
        let page = store
            .entity_page(&oven, day("2026-12-17"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert!(page
            .columns
            .iter()
            .any(|d| d.id == "installed" && d.value.as_text() == Some(expected)));
        assert!(page.typed.iter().all(|d| d.id != "installed_between"));
        assert_eq!(page.free.len(), 1);
        assert_eq!(page.free[0].label, "Breaker number");
        let row = store.row("entity", &oven).unwrap().unwrap();
        assert_eq!(row.detail("installed_between").is_some(), legacy);
        assert_eq!(row.detail("free:install_year").is_some(), legacy);
    };
    check(&mut sam, "2022-04", false);
    check(&mut jo, "2022-04", false);
    jo.dev()
        .store_mut()
        .undo(edit.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    check(&mut sam, "2022", true);
    check(&mut jo, "2022", true);
}

#[test]
fn correcting_a_filter_location_keeps_the_unit_and_later_work_on_both_devices() {
    use homefellow_core::home::{ApplianceFields, ServiceDraft};
    use homefellow_protocol::Value;
    let (sim, mut sam, mut jo, ..) = setup();
    let id = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "The furnace".into(),
                picture: None,
                fields: KindFields::Appliance(ApplianceFields {
                    kind: Field::Set("furnace".into()),
                    location: Field::Set("Basement".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    for (key, value) in [
        ("filter_size", "16 × 25 × 1"),
        ("filter_location", "Hall closet"),
    ] {
        sam.dev()
            .store_mut()
            .set_detail(&sam_p(), &id, key, &Value::text(value), &none())
            .unwrap();
    }
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let edit = sam
        .dev()
        .store_mut()
        .set_detail(
            &sam_p(),
            &id,
            "filter_location",
            &Value::text("Return grille"),
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .save_service(
            &jo_p(),
            &id,
            &ServiceDraft {
                work: vec!["repair".into()],
                note: Some("Replaced the fan".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    let check = |device: &mut SimDevice, location: &str, stale: &str| {
        let store = device.dev().store();
        let page = store
            .entity_page(&id, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        for (key, value) in [
            ("location", "Basement"),
            ("filter_location", location),
            ("filter_size", "16 × 25 × 1"),
        ] {
            assert!(page
                .columns
                .iter()
                .chain(&page.typed)
                .any(|d| d.id == key && d.value.as_text() == Some(value)));
        }
        assert_eq!(store.find(location, 5).unwrap()[0].id, id);
        assert!(store.find(stale, 5).unwrap().iter().all(|hit| hit.id != id));
        let history = page.service.unwrap();
        assert_eq!(history.records.len(), 1);
        assert_eq!(history.records[0].work, "repair");
        assert!(history.records[0].on.is_none());
        assert!(page.todos.is_empty());
    };
    check(&mut jo, "Return grille", "Hall closet");
    sam.dev()
        .store_mut()
        .undo(edit.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    check(&mut sam, "Hall closet", "Return grille");
    check(&mut jo, "Hall closet", "Return grille");
}

#[test]
fn fridge_filter_answer_and_part_number_can_arrive_in_either_order() {
    use homefellow_core::home::ApplianceFields;
    use homefellow_protocol::Value;
    let (sim, mut sam, mut jo, ..) = setup();
    let id = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "The fridge".into(),
                picture: None,
                fields: KindFields::Appliance(ApplianceFields {
                    kind: Field::Set("fridge".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let answer = sam
        .dev()
        .store_mut()
        .set_detail(
            &sam_p(),
            &id,
            "has_water_filter",
            &Value::Bool(false),
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .set_detail(
            &jo_p(),
            &id,
            "water_filter_model",
            &Value::text("RV-104"),
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let check = |d: &mut SimDevice, answered: bool| {
        let store = d.dev().store();
        let page = store
            .entity_page(&id, day("2026-12-16"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert!(page
            .typed
            .iter()
            .any(|d| d.id == "water_filter_model" && d.value.as_text() == Some("RV-104")));
        assert_eq!(
            page.typed
                .iter()
                .any(|d| d.id == "has_water_filter" && d.value == Value::Bool(false)),
            answered
        );
        assert!(page.todos.is_empty());
    };
    check(&mut jo, true);
    sam.dev()
        .store_mut()
        .undo(answer.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    check(&mut jo, false);
}

#[test]
fn offline_service_and_a_later_tick_converge_and_undo_independently() {
    use homefellow_core::home::ServiceDraft;
    let (sim, mut sam, mut jo, _, biscuit, groom) = setup();
    let page = |d: &mut SimDevice| {
        let store = d.dev().store();
        store
            .entity_page(&biscuit, day("2026-12-02"), &StoredEvents(store))
            .unwrap()
            .unwrap()
    };
    offline(&mut sam, &mut jo, true);
    let visit = ServiceDraft {
        work: vec!["grooming".into()],
        on: Some(day("2026-11-27").into()),
        complete: page(&mut sam).service.unwrap().reminders,
        ..Default::default()
    };
    assert_eq!(visit.complete[0].id, groom);
    let saved = sam
        .dev()
        .store_mut()
        .save_service(&sam_p(), &biscuit, &visit, &none())
        .unwrap();
    assert_eq!(page(&mut sam).todos[0].last_done, Some(day("2026-11-27")));
    jo.dev()
        .store_mut()
        .tick(&jo_p(), &groom, day("2026-12-01"), None, &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert_eq!(page(&mut jo).service.unwrap().records.len(), 1);
    assert_eq!(page(&mut sam).todos[0].due, Some(day("2027-01-26")));
    sam.dev()
        .store_mut()
        .undo(saved.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert!(page(&mut jo).service.unwrap().records.is_empty());
    assert_eq!(page(&mut jo).todos[0].last_done, Some(day("2026-12-01")));
    assert_eq!(
        sam.dev().store().todo_facts().unwrap()[&groom].ticks.len(),
        2
    );
}

#[test]
fn restocking_and_an_offline_food_change_undo_independently() {
    use homefellow_core::family_lists::groceries_id;
    use homefellow_protocol::Value;
    let (sim, mut sam, mut jo, _, biscuit, _) = setup();
    sam.dev()
        .store_mut()
        .set_household_app(&sam_p(), "lists", true, &none())
        .unwrap();
    sam.dev()
        .store_mut()
        .set_detail(
            &sam_p(),
            &biscuit,
            "food",
            &Value::text("Biscuit bites"),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let added = sam
        .dev()
        .store_mut()
        .restock_supply(
            &sam_p(),
            &biscuit,
            "food",
            "Biscuit bites",
            &groceries_id(),
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .set_detail(
            &jo_p(),
            &biscuit,
            "food",
            &Value::text("River kibble"),
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let items = |d: &mut SimDevice| {
        d.dev()
            .store()
            .list(&groceries_id())
            .unwrap()
            .unwrap()
            .to_get
    };
    assert_eq!(items(&mut jo)[0].text, "Biscuit bites");
    assert!(sam
        .dev()
        .store_mut()
        .restock_supply(
            &sam_p(),
            &biscuit,
            "food",
            "Biscuit bites",
            &groceries_id(),
            &none()
        )
        .is_err());
    sam.dev()
        .store_mut()
        .undo(added.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert!(items(&mut jo).is_empty());
    let store = sam.dev().store();
    let page = store
        .entity_page(&biscuit, day("2026-12-02"), &StoredEvents(store))
        .unwrap()
        .unwrap();
    assert_eq!(page.supplies[0].item.as_deref(), Some("River kibble"));
}

#[test]
fn a_renamed_detail_and_a_specific_service_visit_sync_and_undo_separately() {
    use homefellow_core::home::{ApplianceFields, ServiceDraft};
    use homefellow_protocol::Date;
    let (sim, mut sam, mut jo, ..) = setup();
    let store = sam.dev().store_mut();
    let id = store
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Dishwasher".into(),
                picture: None,
                fields: KindFields::Appliance(ApplianceFields {
                    kind: Field::Set("dishwasher".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    store
        .set_free_detail(&sam_p(), &id, "Latch", "Left", &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    let edit = sam
        .dev()
        .store_mut()
        .edit_free_detail(
            &sam_p(),
            &id,
            Some("Latch"),
            "Filter latch",
            "Right",
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .save_service(
            &jo_p(),
            &id,
            &ServiceDraft {
                work: vec!["dishwasher_filter".into()],
                on: Some(Date::parse("2025-01").unwrap()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    let check = |device: &mut SimDevice, key: &str| {
        let store = device.dev().store();
        let page = store
            .entity_page(&id, day("2026-12-17"), &StoredEvents(store))
            .unwrap()
            .unwrap();
        assert_eq!(page.free.len(), 1);
        assert_eq!(page.free[0].name, key);
        assert_eq!(page.service.unwrap().records[0].work, "dishwasher_filter");
    };
    check(&mut jo, "Filter latch");
    sam.dev()
        .store_mut()
        .undo(edit.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    check(&mut sam, "Latch");
    check(&mut jo, "Latch");
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn household_interval_and_qualified_ask_lookup_survive_sync_and_undo() {
    use homefellow_core::home::VehicleFields;
    use homefellow_protocol::Value;

    let (sim, mut sam, mut jo, ..) = setup();
    let store = sam.dev().store_mut();
    let mut cars = Vec::new();
    for (name, year, interval) in [("Bluebird", 2022, "P6M"), ("Silver", 2018, "P1Y")] {
        let id = store
            .add_entity(
                &sam_p(),
                &NewEntity {
                    name: name.into(),
                    picture: None,
                    fields: KindFields::Vehicle(VehicleFields {
                        kind: Field::Set("car".into()),
                        make: Field::Set("Honda".into()),
                        model: Field::Set("Pilot".into()),
                        year: Field::Set(year),
                        ..Default::default()
                    }),
                },
                &none(),
            )
            .unwrap()
            .id;
        store
            .set_detail(
                &sam_p(),
                &id,
                "oil_change_every",
                &Value::text(interval),
                &none(),
            )
            .unwrap();
        cars.push(id);
    }
    settle(&mut [&mut sam, &mut jo]);
    let check = |d: &mut SimDevice, interval: &str| {
        let store = d.dev().store();
        let page = |name: &str| {
            store
                .lookup(
                    "entity_page",
                    &serde_json::json!({"name":name}),
                    day("2026-12-17"),
                    &StoredEvents(store),
                )
                .unwrap()
                .result
        };
        assert_eq!(
            page("2022 Honda Pilot")["details"]["Oil change every"],
            interval
        );
        assert_eq!(
            page("2018 Pilot")["details"]["Oil change every"],
            "Every year"
        );
        assert_eq!(page("Pilot")["choices"].as_array().unwrap().len(), 2);
    };
    check(&mut jo, "Every 6 months");
    let change = jo
        .dev()
        .store_mut()
        .set_detail(
            &jo_p(),
            &cars[0],
            "oil_change_every",
            &Value::text("P90D"),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    check(&mut sam, "Every 90 days");
    jo.dev()
        .store_mut()
        .undo(change.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    check(&mut sam, "Every 6 months");
    check(&mut jo, "Every 6 months");
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn household_edit_rejects_a_stale_form_and_undo_preserves_the_other_device() {
    use homefellow_core::home::{EntityChange, PageEdit};
    let (sim, mut sam, mut jo, _, id, _) = setup();
    let date = day("2026-12-17");
    let page = |d: &mut SimDevice| d.dev().entity_page(&id, date).unwrap().unwrap();
    let mut edit = PageEdit {
        revision: page(&mut sam).edit_revision,
        change: EntityChange {
            name: Field::Set("Scout".into()),
            ..Default::default()
        },
        details: [("microchip".to_owned(), serde_json::json!("0023"))].into(),
        add_names: vec!["Pup".into()],
        ..Default::default()
    };
    jo.dev()
        .store_mut()
        .set_detail(
            &jo_p(),
            &id,
            "microchip",
            &homefellow_protocol::Value::text("0012"),
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let before = page(&mut jo);
    assert!(sam
        .dev()
        .store_mut()
        .edit_entity(&sam_p(), &id, &edit, &none())
        .is_err());
    assert_eq!(page(&mut sam), before);
    edit.revision = before.edit_revision.clone();
    let saved = sam
        .dev()
        .store_mut()
        .edit_entity(&sam_p(), &id, &edit, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo).name, "Scout");
    assert_eq!(page(&mut jo).other_names[0].name, "Pup");
    assert_eq!(page(&mut jo), page(&mut sam));
    sam.dev()
        .store_mut()
        .undo(saved.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(page(&mut jo), before);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn private_note_and_its_content_travel_and_undo_together() {
    use homefellow_core::home::NoteChange;
    let (sim, mut sam, mut jo, _, id, _) = setup();
    let date = day("2026-12-17");
    let saved = sam
        .dev()
        .store_mut()
        .add_note_with_privacy(&sam_p(), &id, date, "First", true, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let read = |d: &mut SimDevice| {
        d.dev()
            .store()
            .notes(&id)
            .unwrap()
            .into_iter()
            .find(|n| n.id == saved.id)
            .unwrap()
    };
    let original = read(&mut jo);
    assert!(original.private);
    let edit = NoteChange {
        revision: Some(&original.edit_revision),
        private: Some(false),
        text: Some("Second"),
        on: None,
    };
    let changed = jo
        .dev()
        .store_mut()
        .edit_note(&jo_p(), &saved.id, edit, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert!(!read(&mut sam).private);
    assert_eq!(read(&mut sam).text, "Second");
    assert!(sam
        .dev()
        .store_mut()
        .remove_note_if(&sam_p(), &saved.id, &original.edit_revision, &none())
        .is_err());
    jo.dev()
        .store_mut()
        .undo(changed.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(read(&mut sam), original);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn guided_provider_and_address_arrive_and_undo_together() {
    use homefellow_core::questions::GuidedAnswer;
    let (sim, mut sam, mut jo, ..) = setup();
    let answer = GuidedAnswer::Provider {
        existing: None,
        name: Some("Fernhill".into()),
        for_whom: vec![],
    };
    let done = sam
        .dev()
        .store_mut()
        .answer_question_at(&sam_p(), "internet", &answer, Some("Main Street"), &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let row = jo.dev().store().row("provider", &done.id).unwrap().unwrap();
    assert_eq!(row.get("address").as_text(), Some("Main Street"));
    sam.dev()
        .store_mut()
        .undo(done.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert!(jo.dev().store().find("Fernhill", 5).unwrap().is_empty());
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn correcting_two_offline_completions_survives_rebuild_and_one_undo() {
    use homefellow_core::{CoreError, Refusal, TodoChange};
    let (sim, mut sam, mut jo, jo_e, _, _) = setup();
    let task = sam
        .dev()
        .store_mut()
        .add_todo(
            &sam_p(),
            &NewTodo {
                title: "Return the books".into(),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);
    offline(&mut sam, &mut jo, true);
    sam.dev()
        .store_mut()
        .tick(&sam_p(), &task, day("2026-12-02"), None, &none())
        .unwrap();
    let mut change = TodoChange {
        revision: Some(sam.dev().store().todo_revision(&task).unwrap()),
        done_by: Field::Set(jo_e.clone()),
        ..Default::default()
    };
    jo.dev()
        .store_mut()
        .tick(&jo_p(), &task, day("2026-12-03"), None, &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    let original = jo.dev().store().todo_ticks(&task).unwrap();
    assert_eq!(original.len(), 2);
    assert!(matches!(
        sam.dev()
            .store_mut()
            .change_todo(&sam_p(), &task, &change, &none()),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    change.revision = Some(sam.dev().store().todo_revision(&task).unwrap());
    for credit in [Field::Set(jo_e.clone()), Field::Clear] {
        change.done_by = credit;
        let saved = sam
            .dev()
            .store_mut()
            .change_todo(&sam_p(), &task, &change, &none())
            .unwrap();
        settle(&mut [&mut sam, &mut jo]);
        agree_and_rebuild(&sim, &mut sam, &mut jo);
        let ticks = jo.dev().store().todo_ticks(&task).unwrap();
        if matches!(change.done_by, Field::Clear) {
            assert!(ticks.is_empty());
        } else {
            assert_eq!(ticks.len(), 1);
            assert_eq!(ticks[0].on, day("2026-12-03"));
            assert_eq!(ticks[0].by.as_ref(), Some(&jo_e));
        }
        sam.dev()
            .store_mut()
            .undo(saved.entry.unwrap(), sam_p())
            .unwrap();
        settle(&mut [&mut sam, &mut jo]);
        agree_and_rebuild(&sim, &mut sam, &mut jo);
        assert_eq!(jo.dev().store().todo_ticks(&task).unwrap(), original);
    }
}

#[test]
fn a_scheduled_reminder_sees_the_offline_tick_and_cannot_skip_the_new_round() {
    use homefellow_core::notify::{NotifySettings, Reminder, ReminderAction};
    use homefellow_core::{CoreError, Refusal};
    let (sim, mut sam, mut jo, _, _, task) = setup();
    sam.dev()
        .store_mut()
        .set_household(
            &sam_p(),
            &homefellow_core::home::HouseholdChange {
                time_zone: Field::Set("America/Chicago".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let plan = |s: &mut SimDevice| {
        let p = s
            .dev()
            .notification_plan(
                &NotifySettings {
                    person: Some(sam_p()),
                    adult: true,
                    hour: 8,
                    minute: 0,
                },
                homefellow_protocol::WallDateTime::parse("2026-11-20T07:00").unwrap(),
            )
            .unwrap();
        let n = p.schedule.into_iter().find(|n| n.todo == task).unwrap();
        Reminder {
            revision: n.revision.unwrap(),
            due: n.due,
            time_zone: n.time_zone,
        }
    };
    let old = plan(&mut sam);
    offline(&mut sam, &mut jo, true);
    let saved = jo
        .dev()
        .store_mut()
        .answer_reminder(
            &jo_p(),
            &task,
            day("2026-11-27"),
            &old,
            ReminderAction::Done,
            &none(),
        )
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    assert!(matches!(
        sam.dev().store_mut().answer_reminder(
            &sam_p(),
            &task,
            day("2026-11-28"),
            &old,
            ReminderAction::Skip,
            &none()
        ),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    jo.dev()
        .store_mut()
        .undo(saved.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let current = plan(&mut sam);
    assert_eq!(
        current, old,
        "the original round is due again on both devices"
    );
    sam.dev()
        .store_mut()
        .answer_reminder(
            &sam_p(),
            &task,
            day("2026-11-28"),
            &current,
            ReminderAction::Skip,
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn a_second_device_can_answer_while_the_vet_card_is_open() {
    use homefellow_core::questions::GuidedAnswer;
    use homefellow_core::{CoreError, Refusal};
    let (sim, mut sam, mut jo, _, biscuit, _) = setup();
    let card = sam
        .dev()
        .store()
        .guided_questions(20)
        .unwrap()
        .into_iter()
        .find(|q| q.id == "vet")
        .unwrap();
    assert!(card.choices.is_empty());
    assert_eq!(card.subjects[0].id, biscuit);
    let answer = |name: &str| GuidedAnswer::Provider {
        existing: None,
        name: Some(name.into()),
        for_whom: vec![],
    };
    let saved = jo
        .dev()
        .store_mut()
        .answer_reviewed_question(
            &jo_p(),
            "vet",
            &answer("River Vet"),
            None,
            Some(&card.revision),
            &SaveOptions::token("jo-vet"),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let stale = sam.dev().store_mut().answer_reviewed_question(
        &sam_p(),
        "vet",
        &answer("Paws and Claws"),
        Some("River Road"),
        Some(&card.revision),
        &SaveOptions::token("sam-vet"),
    );
    assert!(matches!(
        stale,
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    assert!(sam
        .dev()
        .store()
        .find("Paws and Claws", 1)
        .unwrap()
        .is_empty());
    let undo = saved.entry.unwrap();
    jo.dev().store_mut().undo(undo, jo_p()).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    let repeated = jo
        .dev()
        .store_mut()
        .answer_reviewed_question(
            &jo_p(),
            "vet",
            &answer("River Vet"),
            None,
            Some(&card.revision),
            &SaveOptions::token("jo-vet"),
        )
        .unwrap();
    assert!(repeated.repeated);
    assert_eq!(repeated.entry, Some(undo));
    assert_eq!(repeated.id, saved.id);
    assert!(jo
        .dev()
        .store()
        .guided_questions(20)
        .unwrap()
        .contains(&card));
    agree_and_rebuild(&sim, &mut sam, &mut jo);
}

#[test]
fn a_reviewed_appliance_schedule_syncs_and_rebuilds_with_its_undo() {
    use homefellow_core::home::{
        AddedWith, ApplianceChoices, ApplianceFields, ApplianceReview, CareHistory,
    };
    let (sim, mut sam, mut jo, _, _, _) = setup();
    offline(&mut sam, &mut jo, true);
    let entity = NewEntity {
        name: "The furnace".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    };
    let choices = ApplianceChoices {
        today: day("2028-01-31"),
        last: Some(CareHistory::OneToThree),
        filter_months: None,
        monthly_tests: false,
    };
    let mut with = AddedWith::default();
    let plan = sam
        .dev()
        .store()
        .plan_appliance(&entity, &with, &choices)
        .unwrap();
    with.todos.push(NewTodo {
        title: "Change the furnace’s filter".into(),
        timing: Timing::Repeats {
            every: plan.tasks[0].every,
            first_due: Some(plan.tasks[0].first_due),
        },
        ..Default::default()
    });
    with.appliance = Some(ApplianceReview {
        choices,
        revision: plan.revision,
    });
    let result = sam
        .dev()
        .store_mut()
        .add_entity_with(&sam_p(), &entity, &with, &none())
        .unwrap();
    offline(&mut sam, &mut jo, false);
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    let store = jo.dev().store();
    let page = store
        .entity_page(&result.id, day("2028-02-28"), &StoredEvents(store))
        .unwrap()
        .unwrap();
    assert_eq!(page.todos.len(), 1);
    assert_eq!(page.todos[0].due, Some(day("2028-02-29")));
    assert_eq!(page.todos[0].last_done, None);
    sam.dev()
        .store_mut()
        .undo(result.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    agree_and_rebuild(&sim, &mut sam, &mut jo);
    assert!(jo.dev().store().home_lists().unwrap().appliances.is_empty());
}
