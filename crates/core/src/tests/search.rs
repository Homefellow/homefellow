//! Search: a table of queries and the entity each must find first.

use homefellow_protocol::{RowId, Value};

use super::harness::{sam, World};
use super::home::{add, dog, none, person, provider};
use crate::edits::Field;
use crate::home::{AnimalFields, ApplianceFields, KindFields, VehicleFields};

#[test]
fn exact_provider_results_exclude_unrelated_calls_and_follow_current_links() {
    let mut w = World::new(&[sam()]);
    let child = person(&mut w, 0, "Nora");
    let first = provider(&mut w, 0, "Oak Dental", "dentist");
    let second = provider(&mut w, 0, "Oak Dental", "dentist");
    let plumber = provider(&mut w, 0, "Oak Plumbing", "plumber");
    let store = w.store(0);
    let hits = store.find("Oak Dental", 20).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|f| f.id == first || f.id == second));
    assert!(store
        .find("Oak", 20)
        .unwrap()
        .iter()
        .any(|f| f.id == plumber));
    let link = store
        .add_use(&sam(), Some(&child), &first, "dentist", &none())
        .unwrap();
    let name = "Oak Dental (Nora)";
    assert_eq!(store.household_match(name).unwrap().unwrap().id, first);
    store
        .add_use(&sam(), Some(&child), &second, "dentist", &none())
        .unwrap();
    assert!(store.household_match(name).unwrap().is_none());
    assert!(store.household_edit_target(name).unwrap().is_none());
    store.remove_use(&sam(), &link.id, &none()).unwrap();
    assert_eq!(store.household_match(name).unwrap().unwrap().id, second);
    store.hide_private.set(true);
    assert!(store.household_match(name).unwrap().is_none());
    assert!(store.household_edit_target(name).unwrap().is_none());
    store.hide_private.set(false);

    // A literal record name colliding with the whole qualified label
    // must still result in clarification, even with one live link.
    provider(&mut w, 0, "Oak Dental (Nora)", "dentist");
    let store = w.store(0);
    assert!(store.household_match(name).unwrap().is_none());
    assert!(store.household_edit_target(name).unwrap().is_none());
}

#[test]
fn each_query_finds_its_entity_first() {
    let mut w = World::new(&[sam()]);
    let sam_p = person(&mut w, 0, "Sam");
    let jo_p = person(&mut w, 0, "Jo");
    let eli = person(&mut w, 0, "Eli");
    let jose = person(&mut w, 0, "José");
    let biscuit = dog(&mut w, 0, "Biscuit");
    let whiskers = add(
        &mut w,
        0,
        "Whiskers",
        KindFields::Animal(AnimalFields {
            kind: Field::Set("cat".into()),
            ..Default::default()
        }),
    );
    let honda = add(
        &mut w,
        0,
        "the Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    let bike = add(
        &mut w,
        0,
        "Eli's bike",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("bicycle".into()),
            ..Default::default()
        }),
    );
    let ac = add(
        &mut w,
        0,
        "the AC",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("air_conditioner".into()),
            ..Default::default()
        }),
    );
    let paws = provider(&mut w, 0, "Paws & Claws", "vet");
    let lee = provider(&mut w, 0, "Dr. Lee", "dentist");
    let kidsdoc = provider(&mut w, 0, "Northside Pediatrics", "doctor");
    let groomer = provider(&mut w, 0, "Suds", "other");
    let school = provider(&mut w, 0, "Maple Elementary School", "school");
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &groomer, "groomer", &none())
        .unwrap();
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    w.store(0)
        .add_use(&sam(), Some(&whiskers), &paws, "vet", &none())
        .unwrap();
    w.store(0)
        .add_other_name(&sam(), &jo_p, "Mom", &none())
        .unwrap();
    w.store(0)
        .add_other_name(&sam(), &biscuit, "Biscy", &none())
        .unwrap();
    let sienna = add(
        &mut w,
        0,
        "the Sienna",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            ..Default::default()
        }),
    );
    w.store(0)
        .mark_gone(&sam(), &sienna, None, Some("sold"), &none())
        .unwrap();
    let old_vet = provider(&mut w, 0, "Old Vet Clinic", "vet");
    w.store(0)
        .mark_gone(&sam(), &old_vet, None, None, &none())
        .unwrap();

    let table: &[(&str, &RowId)] = &[
        ("Dr Lee", &lee),
        ("dr. lee", &lee),
        ("DR LEE", &lee),
        ("Lee", &lee),
        ("the dentist", &lee),
        ("Jose", &jose),
        ("josé", &jose),
        ("mom", &jo_p),
        ("Mom!", &jo_p),
        ("the dog", &biscuit),
        ("Biscut", &biscuit),
        ("bisc", &biscuit),
        ("biscy", &biscuit),
        ("Biscuit the beagle", &biscuit),
        ("the cat", &whiskers),
        ("the car", &honda),
        ("Honda", &honda),
        ("the bike", &bike),
        ("bicycle", &bike),
        ("air conditioner", &ac),
        ("the vet", &paws),
        ("paws and claws", &paws),
        ("Paws & Claws", &paws),
        ("the groomer", &groomer),
        ("Biscuit's groomer", &groomer),
        ("biscuits vet", &paws),
        ("the pediatrician", &kidsdoc),
        ("the doctor", &kidsdoc),
        ("Maple school", &school),
        ("the school", &school),
        ("Sam", &sam_p),
        ("eli", &eli),
        ("the pet", &biscuit),
        ("Sienna", &sienna),
    ];
    let mut failures = Vec::new();
    for (query, want) in table {
        let found = w.store(0).find(query, 5).unwrap();
        if found.first().map(|f| &f.id) != Some(*want) {
            failures.push(format!(
                "{query:?} found {:?}",
                found.iter().map(|f| (&f.name, f.score)).collect::<Vec<_>>()
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    // Gone entities come last, after any that aren't.
    let vets = w.store(0).find("vet", 10).unwrap();
    assert_eq!(vets.last().map(|f| &f.id), Some(&old_vet));
    assert!(vets.last().unwrap().gone);
    // An empty query, or one of only filler, finds nothing; a limit is a limit.
    assert!(w.store(0).find("", 5).unwrap().is_empty());
    assert!(w.store(0).find("the", 5).unwrap().is_empty());
    assert!(w.store(0).find("the zebra", 5).unwrap().is_empty());
    assert_eq!(
        w.store(0).find("e", 1000).unwrap().len().min(1),
        w.store(0).find("e", 1).unwrap().len()
    );
    assert!(w.store(0).find(&"x".repeat(100_000), 5).unwrap().is_empty());
}

#[test]
fn search_stays_fast_with_a_large_household() {
    let mut w = World::new(&[sam()]);
    for i in 0..150 {
        let company = provider(&mut w, 0, &format!("Company {i}"), "insurer");
        let car = pilot(&mut w, &format!("Car {i}"));
        w.store(0)
            .add_use(&sam(), Some(&car), &company, "insurer", &none())
            .unwrap();
        let unit = unit(&mut w, &format!("Room {i}"));
        w.store(0)
            .set_detail(
                &sam(),
                &unit,
                "filter_size",
                &Value::text("16 × 25 × 1"),
                &none(),
            )
            .unwrap();
    }
    let mut writes = Vec::new();
    for i in 450..1500 {
        writes.push(crate::Write::add(
            "entity",
            [
                ("type", Value::text("person")),
                ("name", Value::text(&format!("Person {i}"))),
            ],
        ));
    }
    w.save(0, homefellow_protocol::Kind::Add, writes);
    for query in ["Person 1499", "Honda insurance", "filter size"] {
        let start = std::time::Instant::now();
        let found = w.store(0).find(query, 5).unwrap();
        let elapsed = start.elapsed();
        eprintln!("1500 entities, {query}: {elapsed:?}");
        match query {
            "Person 1499" => assert_eq!(found[0].name, "Person 1499"),
            "Honda insurance" => {
                assert_eq!(found.len(), 5);
                assert!(found.iter().all(|f| f.name.starts_with("Company ")));
            }
            _ => {
                assert_eq!(found.len(), 5);
                assert!(found.iter().all(|f| f.name == "Furnace"));
            }
        }
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "took {elapsed:?}"
        );
    }
}

#[test]
fn equipment_search_uses_only_current_public_descriptors() {
    let mut w = World::new(&[sam()]);
    let car = add(
        &mut w,
        0,
        "The Honda",
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            make: Field::Set("Honda".into()),
            model: Field::Set("Pilot".into()),
            vin: Field::Set("1HGCM82633A004352".into()),
            ..Default::default()
        }),
    );
    let fridge = add(
        &mut w,
        0,
        "The spare",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("fridge".into()),
            make: Field::Set("LG".into()),
            location: Field::Set("Basement".into()),
            serial: Field::Set("SerialSecret".into()),
            ..Default::default()
        }),
    );
    let furnace = add(
        &mut w,
        0,
        "The downstairs unit",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    );
    let oven = add(
        &mut w,
        0,
        "Kitchen range",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("oven".into()),
            ..Default::default()
        }),
    );
    let store = w.store(0);
    store
        .set_detail(
            &sam(),
            &fridge,
            "water_filter_model",
            &homefellow_protocol::Value::text("RV-104"),
            &none(),
        )
        .unwrap();
    store
        .set_detail(
            &sam(),
            &furnace,
            "filter_size",
            &homefellow_protocol::Value::text("16 × 25 × 1"),
            &none(),
        )
        .unwrap();
    for (query, expected) in [
        ("air filter", &furnace),
        ("16x25x1", &furnace),
        ("16 X 25 X 1", &furnace),
        ("HVAC", &furnace),
        ("Pilot", &car),
        ("Honda Pilot", &car),
        ("LG", &fridge),
        ("refrigerator", &fridge),
        ("basement", &fridge),
        ("water filter", &fridge),
        ("RV-104", &fridge),
        ("stove", &oven),
    ] {
        assert_eq!(&store.find(query, 5).unwrap()[0].id, expected, "{query}");
    }
    for query in [
        "1HGCM82633A004352",
        "SerialSecret",
        "RV-105",
        "16x16x1",
        "16x25x2",
        "16x25x16",
    ] {
        assert!(store.find(query, 5).unwrap().is_empty(), "{query}");
    }
}

#[test]
fn filter_search_distinguishes_two_units_and_ignores_retired_codes() {
    use homefellow_protocol::Value;
    let mut w = World::new(&[sam()]);
    let mut units = vec![];
    for (room, location) in [("Basement", "Hall closet"), ("Attic", "Stairs")] {
        let id = add(
            &mut w,
            0,
            "Furnace",
            KindFields::Appliance(ApplianceFields {
                kind: Field::Set("furnace".into()),
                location: Field::Set(room.into()),
                ..Default::default()
            }),
        );
        for (key, value) in [("filter_size", "16x20x1"), ("filter_location", location)] {
            w.store(0)
                .set_detail(&sam(), &id, key, &Value::text(value), &none())
                .unwrap();
        }
        units.push(id);
    }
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
    let store = w.store(0);
    assert_eq!(store.find("16x20x1", 5).unwrap().len(), 2);
    for (query, index) in [
        ("basement filter", 0),
        ("attic furnace", 1),
        ("stairs", 1),
        ("hall closet filter", 0),
    ] {
        let found = store.find(query, 5).unwrap();
        // A partial name can still match the other furnace, below the exact room.
        assert_eq!(found[0].id, units[index], "{query}");
        assert!(found
            .iter()
            .skip(1)
            .all(|other| other.score < found[0].score));
    }
    for (id, key, value) in [
        (&fridge, "water_filter_model", "RV-104"),
        (&fridge, "water_filter_location", "Top shelf"),
        (&car, "cabin_filter_model", "AA-02"),
        (&car, "engine_filter_model", "EF-19"),
    ] {
        store
            .set_detail(&sam(), id, key, &Value::text(value), &none())
            .unwrap();
        assert_eq!(&store.find(value, 5).unwrap()[0].id, id);
    }
    store
        .set_detail(
            &sam(),
            &fridge,
            "has_water_filter",
            &Value::Bool(false),
            &none(),
        )
        .unwrap();
    store
        .set_detail(
            &sam(),
            &car,
            "powertrain",
            &Value::text("electric"),
            &none(),
        )
        .unwrap();
    for query in ["RV-104", "Top shelf", "EF-19"] {
        assert!(store.find(query, 5).unwrap().is_empty(), "{query}");
    }
    assert_eq!(store.find("AA-02", 5).unwrap()[0].id, car);
}

fn pilot(w: &mut World, name: &str) -> RowId {
    add(
        w,
        0,
        name,
        KindFields::Vehicle(VehicleFields {
            kind: Field::Set("car".into()),
            make: Field::Set("Honda".into()),
            model: Field::Set("Pilot".into()),
            ..Default::default()
        }),
    )
}

fn unit(w: &mut World, room: &str) -> RowId {
    add(
        w,
        0,
        "Furnace",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            location: Field::Set(room.into()),
            ..Default::default()
        }),
    )
}

#[test]
fn household_vocabulary_only_describes_known_records() {
    let mut w = World::new(&[sam()]);
    let furnace = unit(&mut w, "Basement");
    let other = unit(&mut w, "Attic");
    let health = provider(&mut w, 0, "Aetna", "insurer");
    let blank = provider(&mut w, 0, "River Mutual", "insurer");
    let washer = add(
        &mut w,
        0,
        "Laundry",
        KindFields::Appliance(ApplianceFields {
            kind: Field::Set("washer".into()),
            ..Default::default()
        }),
    );
    let car = pilot(&mut w, "Bluebird");
    let store = w.store(0);
    for (id, field, value) in [
        (&furnace, "filter_size", "16 × 25 × 1"),
        (&health, "coverage_type", "health_insurance"),
        (&health, "plan_name", "HiddenPlan"),
        (&car, "cabin_filter_model", "AA-102"),
        (&car, "engine_filter_model", "EF-019"),
    ] {
        store
            .set_detail(&sam(), id, field, &Value::text(value), &none())
            .unwrap();
    }
    for (q, want) in [
        ("HVAC filter", &furnace),
        ("filter size", &furnace),
        ("basement filters", &furnace),
        ("16x25x1", &furnace),
        ("medical insurance", &health),
        ("health insurance", &health),
        ("washing machine", &washer),
        ("washers", &washer),
        ("cabin filters", &car),
        ("engine filter", &car),
        ("cabin air filter", &car),
        ("AA-102", &car),
    ] {
        let hits = store.find(q, 10).unwrap();
        assert_eq!(hits.first().map(|f| &f.id), Some(want), "{q}: {hits:?}");
        assert!(!hits.iter().any(|f| f.id == blank || f.id == other));
        if q.starts_with("cabin") {
            assert!(hits[0].matched.contains("AA-102"));
        }
        if q.starts_with("engine") {
            assert!(hits[0].matched.contains("EF-019"));
        }
    }
    for q in ["washing machine", "medical insurance", "HVAC filter"] {
        assert!(store.find_for_resolution(q, 10).unwrap().is_empty(), "{q}");
    }
    for q in ["filter", "filters"] {
        let hits = store.find(q, 10).unwrap();
        assert!(hits.iter().any(|f| f.id == furnace));
        assert!(hits.iter().any(|f| f.id == car));
        assert!(!hits.iter().any(|f| f.id == other));
    }
    for q in [
        "HiddenPlan",
        "16x25x2",
        "AA-103",
        "EF-09",
        "dental insurance",
    ] {
        assert!(store.find(q, 10).unwrap().is_empty(), "{q}");
    }
    store
        .set_detail(
            &sam(),
            &furnace,
            "filter_size",
            &Value::text("20 × 20 × 4"),
            &none(),
        )
        .unwrap();
    assert!(store.find("16x25x1", 5).unwrap().is_empty());
    assert_eq!(store.find("20x20x4", 5).unwrap()[0].id, furnace);
}

#[test]
fn related_search_follows_only_live_links_for_the_requested_job() {
    let mut w = World::new(&[sam()]);
    let first = pilot(&mut w, "Bluebird");
    let second = pilot(&mut w, "The Pilot");
    let river = provider(&mut w, 0, "River Mutual", "insurer");
    let lake = provider(&mut w, 0, "Lake Mutual", "insurer");
    let mechanic = provider(&mut w, 0, "Riverside", "mechanic");
    let biscuit = dog(&mut w, 0, "Biscuit");
    let pepper = dog(&mut w, 0, "Pepper");
    let paws = provider(&mut w, 0, "Paws & Claws", "vet");
    let hill = provider(&mut w, 0, "Hillside", "vet");
    let store = w.store(0);
    store
        .add_other_name(&sam(), &first, "The family car", &none())
        .unwrap();
    for (subject, provider, job) in [
        (&first, &river, "insurer"),
        (&first, &mechanic, "mechanic"),
        (&biscuit, &paws, "vet"),
        (&pepper, &hill, "vet"),
    ] {
        store
            .add_use(&sam(), Some(subject), provider, job, &none())
            .unwrap();
    }
    store
        .set_detail(
            &sam(),
            &river,
            "coverage_type",
            &Value::text("car_insurance"),
            &none(),
        )
        .unwrap();
    for (query, expected) in [
        ("Honda insurance", &river),
        ("Pilot insurance", &river),
        ("Honda Pilot insurance", &river),
        ("car insurance", &river),
        ("auto insurance", &river),
        ("family car insurance", &river),
        ("Bluebird insurance", &river),
        ("Honda mechanic", &mechanic),
        ("Biscuit's veterinarian", &paws),
        ("Biscuit's vet", &paws),
    ] {
        let hits = store.find(query, 10).unwrap();
        assert_eq!(
            hits.first().map(|f| &f.id),
            Some(expected),
            "{query}: {hits:?}"
        );
        assert!(!hits.iter().any(|f| f.id == hill));
    }
    assert!(store
        .find_for_resolution("Honda insurance", 10)
        .unwrap()
        .is_empty());
    assert_eq!(
        store.find_for_resolution("Bluebird insurance", 10).unwrap()[0].id,
        river
    );
    // One character apart. A fuzzy match on Pepper's nickname must not send Biscuit to Hillside.
    store
        .add_other_name(&sam(), &pepper, "Biscuits", &none())
        .unwrap();
    let exact = store.find("Biscuit's vet", 10).unwrap();
    assert_eq!(exact[0].id, paws);
    assert!(!exact.iter().any(|f| f.id == hill));
    let resolved = store.find_for_resolution("Biscuit's vet", 10).unwrap();
    assert_eq!(resolved[0].id, paws);
    assert!(!resolved.iter().any(|f| f.id == hill));
    let vets = store.find("veterinarian", 10).unwrap();
    assert_eq!(vets.len(), 2);
    let added = store
        .add_use(&sam(), Some(&second), &lake, "insurer", &none())
        .unwrap();
    let choices = store.find("Honda insurance", 10).unwrap();
    assert_eq!(choices[0].id, lake);
    assert_eq!(choices[1].id, river);
    assert!(choices[1].matched.contains("Bluebird"));
    assert_eq!(store.find("Honda insurance", 1).unwrap(), choices[..1]);
    store.remove_use(&sam(), &added.id, &none()).unwrap();
    assert_eq!(store.find("Honda insurance", 10).unwrap().len(), 1);
    store
        .mark_gone(&sam(), &first, None, Some("sold"), &none())
        .unwrap();
    assert!(store.find("Honda insurance", 10).unwrap().is_empty());
}
