//! Adding a thing in one sheet: the entity with its details, the jobs a provider does and the to-dos about it,
//! all in one entry that one Undo takes back; a provider already here taking on several at once; the new kinds
//! of help; and a word from a newer device shown as "Other" and kept.

use std::collections::BTreeMap;

use homefellow_protocol::{EntryId, FullDate, Kind, Length, RowId, Value};

use super::harness::{deliver, jo, sam, World};
use super::home::{day, dog, none, page_of, provider};
use super::raw::{ch, incoming, raw};
use crate::edits::{Field, Refusal};
use crate::home::{AddedWith, ApplianceFields, KindFields, NewEntity, NewUse, ProviderFields};
use crate::todos::{NewTodo, Timing};
use crate::{CoreError, StoredEvents};

fn paws() -> NewEntity {
    NewEntity {
        name: "Paws & Claws".into(),
        picture: None,
        fields: KindFields::Provider(ProviderFields {
            does: Field::Set("vet".into()),
            phone: Field::Set("(555) 010-4417".into()),
            ..Default::default()
        }),
    }
}

fn uses_of(w: &World, provider: &RowId) -> Vec<(Option<String>, String)> {
    let page = page_of(w, provider, day("2026-12-01"));
    let mut v: Vec<_> = page
        .looks_after
        .iter()
        .map(|j| {
            (
                j.other.as_ref().map(RowId::to_text),
                j.job.clone().unwrap_or_default(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn a_provider_and_who_it_looks_after_are_one_entry_and_one_undo() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let with = AddedWith {
        looks_after: vec![
            NewUse {
                entity: Some(biscuit.clone()),
                job: "vet".into(),
            },
            NewUse {
                entity: Some(biscuit.clone()),
                job: "vet".into(),
            },
        ],
        ..Default::default()
    };
    let done = w
        .store(0)
        .add_entity_with(&sam(), &paws(), &with, &none())
        .unwrap();
    // The same job twice is one row.
    assert_eq!(
        uses_of(&w, &done.id),
        vec![(Some(biscuit.to_text()), "vet".to_owned())]
    );
    let biscuit_page = page_of(&w, &biscuit, day("2026-12-01"));
    assert_eq!(biscuit_page.providers[0].other_name, "Paws & Claws");
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    assert!(w.row(0, "entity", &done.id).is_none());
    assert!(page_of(&w, &biscuit, day("2026-12-01"))
        .providers
        .is_empty());
}

#[test]
fn the_household_as_a_whole_and_the_new_kinds_of_help() {
    let mut w = World::new(&[sam()]);
    for does in ["plumber", "electrician", "handyman", "heating_and_cooling"] {
        let new = NewEntity {
            name: format!("A {does}"),
            picture: None,
            fields: KindFields::Provider(ProviderFields {
                does: Field::Set(does.into()),
                ..Default::default()
            }),
        };
        let with = AddedWith {
            looks_after: vec![NewUse {
                entity: None,
                job: does.into(),
            }],
            ..Default::default()
        };
        let done = w
            .store(0)
            .add_entity_with(&sam(), &new, &with, &none())
            .unwrap();
        assert_eq!(uses_of(&w, &done.id), vec![(None, does.to_owned())]);
    }
    let labels: Vec<_> = w
        .store(0)
        .home_lists()
        .unwrap()
        .providers
        .iter()
        .map(|p| p.kind_label.clone().unwrap())
        .collect();
    assert_eq!(
        labels,
        ["Electrician", "Handyman", "Heating and cooling", "Plumber"]
    );
}

#[test]
fn only_a_provider_looks_after_and_what_it_looks_after_must_be_here() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let furnace = NewEntity {
        name: "The furnace".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    };
    let with = AddedWith {
        looks_after: vec![NewUse {
            entity: Some(biscuit.clone()),
            job: "vet".into(),
        }],
        ..Default::default()
    };
    assert!(matches!(
        w.store(0).add_entity_with(&sam(), &furnace, &with, &none()),
        Err(CoreError::Refused(Refusal::NotA { .. }))
    ));
    let nobody = AddedWith {
        looks_after: vec![NewUse {
            entity: Some(RowId::random()),
            job: "vet".into(),
        }],
        ..Default::default()
    };
    assert!(matches!(
        w.store(0)
            .add_entity_with(&sam(), &paws(), &nobody, &none()),
        Err(CoreError::Refused(Refusal::NotThere { .. }))
    ));
    let bad_job = AddedWith {
        looks_after: vec![NewUse {
            entity: None,
            job: "zookeeper".into(),
        }],
        ..Default::default()
    };
    assert!(matches!(
        w.store(0)
            .add_entity_with(&sam(), &paws(), &bad_job, &none()),
        Err(CoreError::UnknownWord { .. })
    ));
    // Nothing was added by any of the refusals.
    assert!(
        w.store(0).home_lists().unwrap().providers.is_empty()
            && w.store(0).home_lists().unwrap().appliances.is_empty()
    );
}

#[test]
fn a_provider_already_here_takes_on_several_in_one_entry() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let pepper = dog(&mut w, 0, "Pepper");
    let paws = provider(&mut w, 0, "Paws & Claws", "vet");
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "vet", &none())
        .unwrap();
    let done = w
        .store(0)
        .add_uses(
            &sam(),
            &paws,
            &[
                Some(biscuit.clone()),
                Some(pepper.clone()),
                Some(pepper.clone()),
            ],
            "vet",
            &none(),
        )
        .unwrap();
    assert_eq!(uses_of(&w, &paws).len(), 2);
    // Only Pepper's was new, so Undo leaves Biscuit's.
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    assert_eq!(
        uses_of(&w, &paws),
        vec![(Some(biscuit.to_text()), "vet".to_owned())]
    );
    // All already there: nothing saved.
    let again = w
        .store(0)
        .add_uses(&sam(), &paws, &[Some(biscuit.clone())], "vet", &none())
        .unwrap();
    assert!(again.entry.is_none());
    assert!(matches!(
        w.store(0)
            .add_uses(&sam(), &biscuit, &[None], "vet", &none()),
        Err(CoreError::Refused(Refusal::NotA { .. }))
    ));
}

#[test]
fn details_and_to_dos_come_with_the_thing_and_go_with_its_undo() {
    let mut w = World::new(&[sam()]);
    let furnace = NewEntity {
        name: "The furnace".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            make: Field::Set("Carrier".into()),
            ..Default::default()
        }),
    };
    let filter = NewTodo {
        title: "Change the furnace filter".into(),
        timing: Timing::Repeats {
            every: Length::parse("P3M").unwrap(),
            first_due: None,
        },
        last_done: Some(FullDate::parse("2026-10-01").unwrap()),
        ..Default::default()
    };
    let with = AddedWith {
        details: BTreeMap::from([("filter_size".to_owned(), serde_json::json!("16 × 25 × 1"))]),
        todos: vec![filter],
        ..Default::default()
    };
    let done = w
        .store(0)
        .add_entity_with(&sam(), &furnace, &with, &none())
        .unwrap();
    let today = day("2026-12-01");
    let page = page_of(&w, &done.id, today);
    assert_eq!(
        page.typed
            .iter()
            .find(|d| d.id == "filter_size")
            .map(|d| d.value.clone()),
        Some(Value::text("16 × 25 × 1"))
    );
    let store = &w.devices[0].store;
    let todos = crate::due::todos_about(store, &done.id, today, &StoredEvents(store)).unwrap();
    assert_eq!(todos.len(), 1);
    assert_eq!(
        todos[0].last_done,
        Some(FullDate::parse("2026-10-01").unwrap())
    );
    assert_eq!(todos[0].due, Some(FullDate::parse("2027-01-01").unwrap()));
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    let store = &w.devices[0].store;
    assert!(
        crate::due::todos_about(store, &done.id, today, &StoredEvents(store))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_detail_that_isnt_the_kinds_or_isnt_known_is_refused() {
    let mut w = World::new(&[sam()]);
    let with = AddedWith {
        details: BTreeMap::from([("filter_size".to_owned(), serde_json::json!("16 × 25 × 1"))]),
        ..Default::default()
    };
    assert!(matches!(
        w.store(0).add_entity_with(&sam(), &paws(), &with, &none()),
        Err(CoreError::DetailsWrongKind { .. })
    ));
    let unknown = AddedWith {
        details: BTreeMap::from([("shoe_size".to_owned(), serde_json::json!("3"))]),
        ..Default::default()
    };
    assert!(matches!(
        w.store(0)
            .add_entity_with(&sam(), &paws(), &unknown, &none()),
        Err(CoreError::UnknownDetailsEntry { .. })
    ));
    let too_many = AddedWith {
        todos: vec![
            NewTodo {
                title: "x".into(),
                ..Default::default()
            };
            9
        ],
        ..Default::default()
    };
    assert!(matches!(
        w.store(0)
            .add_entity_with(&sam(), &paws(), &too_many, &none()),
        Err(CoreError::Refused(Refusal::TooMany { .. }))
    ));
    assert!(w.store(0).home_lists().unwrap().providers.is_empty());
}

#[test]
fn a_word_from_a_newer_device_shows_as_other_and_is_kept() {
    let mut w = World::new(&[sam(), jo()]);
    w.sync();
    let id = RowId::random();
    let biscuit = dog(&mut w, 0, "Biscuit");
    w.sync();
    // Jo's phone, a version ahead, knows a line of work this one doesn't.
    let jo_store = &w.devices[1].store;
    let (hlc, count) = jo_store.clock_state().unwrap();
    let time = (w.now().as_millis() as u64).max(hlc.time()) + 60_000;
    let e = raw(
        EntryId::random(),
        Kind::Add,
        Some(jo()),
        jo_store.device_id().unwrap(),
        count + 1,
        time,
        0,
        None,
        1,
        vec![
            ch("entity", &id, "type", Value::text("provider")),
            ch("entity", &id, "name", Value::text("Zoe's Zoo Care")),
            ch(
                "entity",
                &id,
                "left",
                homefellow_protocol::EntityLeft {
                    gone: Some(false),
                    ..Default::default()
                }
                .to_value(),
            ),
            ch("provider", &id, "does", Value::text("zookeeper")),
        ],
    );
    let use_id = RowId::random();
    let e2 = raw(
        EntryId::random(),
        Kind::Add,
        Some(jo()),
        jo_store.device_id().unwrap(),
        count + 2,
        time + 1,
        0,
        None,
        1,
        vec![
            ch("uses", &use_id, "provider", Value::from(&id)),
            ch("uses", &use_id, "entity", Value::from(&biscuit)),
            ch("uses", &use_id, "for", Value::text("zookeeper")),
            ch("uses", &use_id, "gone", Value::Bool(false)),
        ],
    );
    let stamp = w.now().as_millis() + 120_000;
    deliver(
        w.store(0),
        &[incoming(&e, 10_000, stamp), incoming(&e2, 10_001, stamp)],
    );
    let lists = w.store(0).home_lists().unwrap();
    let zoe = lists.providers.iter().find(|p| p.id == id).unwrap();
    assert_eq!(
        (zoe.kind.as_deref(), zoe.kind_label.as_deref()),
        (Some("zookeeper"), Some("Other"))
    );
    let page = page_of(&w, &id, day("2026-12-01"));
    let does = page.columns.iter().find(|c| c.id == "does").unwrap();
    assert_eq!(
        (does.value.clone(), does.value_label.as_deref()),
        (Value::text("zookeeper"), Some("Other"))
    );
    assert_eq!(page.looks_after[0].job_label.as_deref(), Some("Other"));
    assert_eq!(
        page_of(&w, &biscuit, day("2026-12-01")).providers[0]
            .job
            .as_deref(),
        Some("zookeeper")
    );
}

#[test]
fn the_smoke_alarms_are_one_entry_with_a_count_and_an_age_said_roughly() {
    let mut w = World::new(&[sam()]);
    let alarms = NewEntity {
        name: "The smoke alarms".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("smoke_alarm".into()),
            ..Default::default()
        }),
    };
    let with = AddedWith {
        details: BTreeMap::from([
            ("alarm_count".to_owned(), serde_json::json!(6)),
            ("battery_type".to_owned(), serde_json::json!("9-volt")),
            (
                "installed_between".to_owned(),
                serde_json::json!("2016/2021"),
            ),
        ]),
        todos: vec![NewTodo {
            title: "Change the smoke alarm batteries".into(),
            timing: Timing::Repeats {
                every: Length::parse("P1Y").unwrap(),
                first_due: Some(FullDate::parse("2026-12-08").unwrap()),
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let done = w
        .store(0)
        .add_entity_with(&sam(), &alarms, &with, &none())
        .unwrap();
    let page = page_of(&w, &done.id, day("2026-12-01"));
    let typed = |id: &str| {
        page.typed
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.value.clone())
    };
    assert_eq!(typed("alarm_count"), Some(Value::Number(6)));
    assert_eq!(typed("installed_between"), Some(Value::text("2016/2021")));
    assert_eq!(page.todos.len(), 1);
    // A count for a furnace isn't its kind's.
    let furnace = NewEntity {
        name: "The furnace".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    };
    let count = AddedWith {
        details: BTreeMap::from([("alarm_count".to_owned(), serde_json::json!(2))]),
        ..Default::default()
    };
    assert!(w
        .store(0)
        .add_entity_with(&sam(), &furnace, &count, &none())
        .is_err());
    let words = AddedWith {
        details: BTreeMap::from([("alarm_count".to_owned(), serde_json::json!("six"))]),
        ..Default::default()
    };
    assert!(w
        .store(0)
        .add_entity_with(&sam(), &alarms, &words, &none())
        .is_err());
}

fn car(reg: Option<&str>) -> NewEntity {
    NewEntity {
        name: "The Pilot".into(),
        picture: Some("body-suv".into()),
        fields: KindFields::Vehicle(crate::home::VehicleFields {
            kind: Field::Set("car".into()),
            plate: Field::Set("7KLM204".into()),
            registration_expires: reg
                .map(|r| Field::Set(homefellow_protocol::Date::parse(r).unwrap()))
                .unwrap_or_default(),
            ..Default::default()
        }),
    }
}

fn renewal(w: &World, car: &RowId) -> Option<(String, Option<FullDate>)> {
    let store = &w.devices[0].store;
    crate::due::todos_about(store, car, day("2026-11-25"), &StoredEvents(store))
        .unwrap()
        .into_iter()
        .next()
        .map(|t| (t.title, t.due))
}

#[test]
fn a_car_its_registration_and_its_renewal_are_one_entry_and_one_undo() {
    let mut w = World::new(&[sam()]);
    let done = w
        .store(0)
        .add_entity(&sam(), &car(Some("2027-03")), &none())
        .unwrap();
    assert_eq!(
        renewal(&w, &done.id),
        Some((
            "Renew the Pilot's registration".to_owned(),
            Some(day("2027-03-17"))
        ))
    );
    assert_eq!(
        w.row(0, "vehicle", &done.id).unwrap().get("plate"),
        &Value::text("7KLM204")
    );
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    assert!(w.row(0, "entity", &done.id).is_none());
    assert_eq!(renewal(&w, &done.id), None);
    assert!(w
        .row(0, "todo", &crate::registration::registration_todo(&done.id))
        .is_none());
}

#[test]
fn the_renewal_follows_the_registration_in_the_same_entry() {
    use crate::home::{EntityChange, VehicleFields};
    let mut w = World::new(&[sam()]);
    let id = w
        .store(0)
        .add_entity(&sam(), &car(None), &none())
        .unwrap()
        .id;
    assert_eq!(renewal(&w, &id), None, "no registration, no to-do");
    let set = |reg: Field<homefellow_protocol::Date>| EntityChange {
        fields: Some(KindFields::Vehicle(VehicleFields {
            registration_expires: reg,
            ..Default::default()
        })),
        ..Default::default()
    };
    let month = |s: &str| Field::Set(homefellow_protocol::Date::parse(s).unwrap());
    // Said later, in Edit: the to-do comes with it.
    let first = w
        .store(0)
        .change_entity(&sam(), &id, &set(month("2027-03")), &none())
        .unwrap();
    assert_eq!(renewal(&w, &id).unwrap().1, Some(day("2027-03-17")));
    // Moved: the same to-do, moved, in the one entry.
    let moved = w
        .store(0)
        .change_entity(&sam(), &id, &set(month("2027-06")), &none())
        .unwrap();
    assert_eq!(renewal(&w, &id).unwrap().1, Some(day("2027-06-16")));
    let e = w.store(0).entry(&moved.entry.unwrap()).unwrap().unwrap();
    assert!(
        e.changes.iter().any(|c| c.line.table() == "todo")
            && e.changes.iter().any(|c| c.line.table() == "vehicle")
    );
    // A day said exactly: two weeks before it.
    w.store(0)
        .change_entity(&sam(), &id, &set(month("2027-06-30")), &none())
        .unwrap();
    assert_eq!(renewal(&w, &id).unwrap().1, Some(day("2027-06-16")));
    // Emptied: the to-do goes.
    w.store(0)
        .change_entity(&sam(), &id, &set(Field::Clear), &none())
        .unwrap();
    assert_eq!(renewal(&w, &id), None);
    // Said again: it comes back, the same row.
    w.store(0)
        .change_entity(&sam(), &id, &set(month("2028-01")), &none())
        .unwrap();
    assert_eq!(renewal(&w, &id).unwrap().1, Some(day("2028-01-17")));
    let _ = first;
}

#[test]
fn a_rough_age_and_a_count_are_refused_outside_what_is_asked() {
    let mut w = World::new(&[sam()]);
    let alarms = NewEntity {
        name: "The smoke alarms".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("smoke_alarm".into()),
            ..Default::default()
        }),
    };
    let id = w.store(0).add_entity(&sam(), &alarms, &none()).unwrap().id;
    for bad in [
        serde_json::json!(0),
        serde_json::json!(-3),
        serde_json::json!(100),
    ] {
        let with = AddedWith {
            details: BTreeMap::from([("alarm_count".to_owned(), bad.clone())]),
            ..Default::default()
        };
        assert!(
            matches!(w.store(0).add_entity_with(&sam(), &alarms, &with, &none()), Err(CoreError::DetailOutOfRange { ref key }) if key == "alarm_count"),
            "{bad}"
        );
    }
    for bad in [
        "a long time ago",
        "2016",
        "2016/2022",
        "1800/",
        "/20166",
        "2016/2021/",
        "",
    ] {
        let r = w
            .store(0)
            .set_detail(&sam(), &id, "installed_between", &Value::text(bad), &none());
        // Blank text empties the detail, which is allowed.
        if bad.is_empty() {
            assert!(r.is_ok());
            continue;
        }
        assert!(
            matches!(r, Err(CoreError::DetailOutOfRange { .. })),
            "{bad}: {r:?}"
        );
    }
    for good in ["2021/", "2016/2021", "/2016"] {
        assert!(
            w.store(0)
                .set_detail(
                    &sam(),
                    &id,
                    "installed_between",
                    &Value::text(good),
                    &none()
                )
                .is_ok(),
            "{good}"
        );
    }
    assert!(w
        .store(0)
        .set_detail(&sam(), &id, "alarm_count", &Value::Number(99), &none())
        .is_ok());
    // A detail of the wrong kind is refused as that, not as anything else.
    let furnace = NewEntity {
        name: "The furnace".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    };
    let count = AddedWith {
        details: BTreeMap::from([("alarm_count".to_owned(), serde_json::json!(2))]),
        ..Default::default()
    };
    assert!(matches!(
        w.store(0)
            .add_entity_with(&sam(), &furnace, &count, &none()),
        Err(CoreError::DetailsWrongKind { .. })
    ));
}

#[test]
fn an_id_made_on_the_phone_is_kept_unless_taken_and_free_details_come_with_it() {
    let mut w = World::new(&[sam()]);
    let id = RowId::random();
    let with = AddedWith {
        id: Some(id.clone()),
        details: BTreeMap::from([("free:Fuel".to_owned(), serde_json::json!("Wood pellets"))]),
        ..Default::default()
    };
    let heater = NewEntity {
        name: "The water heater".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("water_heater".into()),
            ..Default::default()
        }),
    };
    let done = w
        .store(0)
        .add_entity_with(&sam(), &heater, &with, &none())
        .unwrap();
    assert_eq!(done.id, id);
    assert_eq!(page_of(&w, &id, day("2026-12-01")).free[0].name, "Fuel");
    let again = w
        .store(0)
        .add_entity_with(&sam(), &heater, &with, &none())
        .unwrap();
    assert_ne!(again.id, id, "an id already taken is passed over");
    let number = AddedWith {
        details: BTreeMap::from([("free:Fuel".to_owned(), serde_json::json!(3))]),
        ..Default::default()
    };
    assert!(matches!(
        w.store(0)
            .add_entity_with(&sam(), &heater, &number, &none()),
        Err(CoreError::WrongType { .. })
    ));
}

#[test]
fn appliance_review_rechecks_date_parts_and_steps_then_saves_once_with_undo() {
    use crate::home::{ApplianceChoices, ApplianceReview, CareHistory};
    use crate::save::SaveOptions;
    let mut w = World::new(&[sam(), jo()]);
    let furnace = NewEntity {
        name: "The furnace".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    };
    let mut with = AddedWith {
        id: Some(RowId::random()),
        details: BTreeMap::from([("filter_size".into(), serde_json::json!("16 × 25 × 1"))]),
        ..Default::default()
    };
    let choices = ApplianceChoices {
        today: day("2028-01-31"),
        last: Some(CareHistory::OneToThree),
        filter_months: None,
        monthly_tests: false,
    };
    for months in [0, 13, u32::MAX] {
        let mut bad = choices.clone();
        bad.filter_months = Some(months);
        assert!(matches!(
            w.store(0).plan_appliance(&furnace, &with, &bad),
            Err(CoreError::DetailOutOfRange { .. })
        ));
    }
    let plan = w
        .store(0)
        .plan_appliance(&furnace, &with, &choices)
        .unwrap();
    assert_eq!(plan.tasks.len(), 1);
    let timing = Timing::Repeats {
        every: Length::parse("P3M").unwrap(),
        first_due: Some(day("2028-02-29")),
    };
    with.appliance = Some(ApplianceReview {
        choices,
        revision: plan.revision,
    });
    with.todos.push(NewTodo {
        title: "Change the furnace’s filter".into(),
        timing,
        note: Some("Filter: 16 × 25 × 1".into()),
        ..Default::default()
    });
    let opts = SaveOptions::token("furnace-confirmation");
    for change in 0..7 {
        let mut stale = with.clone();
        let review = stale.appliance.as_mut().unwrap();
        match change {
            0 => review.choices.today = day("2028-02-01"),
            1 => review.choices.last = Some(CareHistory::Unknown),
            2 => stale.todos[0].timing = Timing::None,
            3 => stale.todos.clear(),
            4 => stale.todos.push(stale.todos[0].clone()),
            5 => *stale.details.get_mut("filter_size").unwrap() = serde_json::json!("20 × 20 × 1"),
            _ => stale.todos[0].last_done = Some(day("2028-01-15")),
        }
        assert!(
            matches!(
                w.store(0).add_entity_with(&sam(), &furnace, &stale, &opts),
                Err(CoreError::Refused(Refusal::RecordChanged))
            ),
            "case {change}"
        );
        assert!(w.store(0).home_lists().unwrap().appliances.is_empty());
    }
    let result = w
        .store(0)
        .add_entity_with(&sam(), &furnace, &with, &opts)
        .unwrap();
    let replay = w
        .store(0)
        .add_entity_with(&sam(), &furnace, &with, &opts)
        .unwrap();
    assert_eq!(result.entry, replay.entry);
    assert_eq!(result.id, replay.id);
    assert_eq!(
        w.store(0).saved_by("furnace-confirmation", &sam()).unwrap(),
        Some(true)
    );
    w.sync();
    // A different writer cannot confirm an already used editor id as a second row.
    assert!(matches!(
        w.store(1).add_entity_with(&jo(), &furnace, &with, &none()),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    let on = day("2028-02-28");
    for i in [0, 1] {
        let s = w.store(i);
        assert_eq!(s.home_lists().unwrap().appliances.len(), 1);
        let todos = crate::due::todos_about(s, &result.id, on, &StoredEvents(s)).unwrap();
        assert_eq!(todos.len(), 1);
        assert_eq!(todos[0].due, Some(day("2028-02-29")));
        assert_eq!(todos[0].last_done, None);
    }
    w.store(0).undo(result.entry.unwrap(), sam()).unwrap();
    w.sync();
    for i in [0, 1] {
        let s = w.store(i);
        assert!(s.home_lists().unwrap().appliances.is_empty());
        assert!(crate::due::todos_about(s, &result.id, on, &StoredEvents(s))
            .unwrap()
            .is_empty());
    }
}

#[test]
fn appliance_estimates_cover_every_interval_from_a_leap_year_month_end() {
    use crate::home::{appliance_plan, ApplianceChoices, CareHistory};
    let entity = NewEntity {
        name: "The furnace".into(),
        picture: None,
        fields: KindFields::Appliance(ApplianceFields {
            kind: Field::Set("furnace".into()),
            ..Default::default()
        }),
    };
    let expected = [
        "2028-02-29",
        "2028-03-31",
        "2028-04-30",
        "2028-05-31",
        "2028-06-30",
        "2028-07-31",
        "2028-08-31",
        "2028-09-30",
        "2028-10-31",
        "2028-11-30",
        "2028-12-31",
        "2029-01-31",
    ];
    for (last, elapsed) in [
        (CareHistory::ThisMonth, 0),
        (CareHistory::OneToThree, 2),
        (CareHistory::ThreeToSix, 4),
    ] {
        for n in 1u32..=12 {
            let choices = ApplianceChoices {
                today: day("2028-01-31"),
                last: Some(last),
                filter_months: Some(n),
                monthly_tests: false,
            };
            let plan = appliance_plan(&entity, &BTreeMap::new(), &choices).unwrap();
            let due = if n <= elapsed {
                "2028-02-07"
            } else {
                expected[(n - elapsed - 1) as usize]
            };
            assert_eq!(plan.tasks.len(), 1);
            assert_eq!(plan.tasks[0].first_due, day(due));
            assert_eq!(
                plan.tasks[0].every,
                Length::parse(&format!("P{n}M")).unwrap()
            );
        }
    }
}
