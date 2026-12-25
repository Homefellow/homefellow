//! Deleting something added by mistake: it goes from every list, page, search and lookup, with what links to it,
//! in one entry that one Undo takes back; two phones agree; a person with a phone, or the one deleting, can't be
//! deleted this way.

use homefellow_protocol::{Kind, RowId, Value};

use super::harness::{jo, sam, t, World};
use super::home::{day, dog, none, page_of, person, provider};
use crate::deleting::ADDED_BY_MISTAKE;
use crate::edits::Refusal;
use crate::todos::NewTodo;
use crate::{CoreError, StoredEvents, Write};

fn there(w: &World, d: usize, id: &RowId) -> bool {
    w.devices[d].store.row("entity", id).unwrap().is_some()
}

fn ask(w: &World, d: usize, name: &str) -> String {
    let st = &w.devices[d].store;
    st.lookup(
        "entity_page",
        &serde_json::json!({ "name": name }),
        day("2026-12-01"),
        &StoredEvents(st),
    )
    .unwrap()
    .to_text()
}

#[test]
fn a_thing_added_by_mistake_goes_with_what_links_to_it_and_undo_brings_it_all_back() {
    let mut w = World::new(&[sam()]);
    let biscuit = dog(&mut w, 0, "Biscuit");
    let paws = provider(&mut w, 0, "Zelda's Pet Spa", "groomer");
    w.store(0)
        .add_use(&sam(), Some(&biscuit), &paws, "groomer", &none())
        .unwrap();
    w.store(0)
        .add_other_name(&sam(), &paws, "the spa", &none())
        .unwrap();
    w.store(0)
        .add_note(&sam(), &paws, day("2026-11-03"), "Opens at nine", &none())
        .unwrap();
    // A to-do about it alone, and one about it and Biscuit.
    let own = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Call the spa".into(),
                about: vec![paws.clone()],
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let shared = w
        .store(0)
        .add_todo(
            &sam(),
            &NewTodo {
                title: "Book Biscuit's grooming".into(),
                about: vec![paws.clone(), biscuit.clone()],
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    assert!(ask(&w, 0, "Zelda's Pet Spa").contains("Zelda"));

    let done = w.store(0).delete_entity(&sam(), &paws, &none()).unwrap();
    assert!(!there(&w, 0, &paws));
    let lists = w.store(0).home_lists().unwrap();
    assert!(
        lists.providers.is_empty() && lists.gone.is_empty(),
        "not even under No longer here"
    );
    assert!(
        w.store(0).find("Zelda", 10).unwrap().is_empty()
            && w.store(0).find("the spa", 10).unwrap().is_empty()
    );
    assert!(w.devices[0]
        .store
        .entity_page(&paws, day("2026-12-01"), &StoredEvents(&w.devices[0].store))
        .unwrap()
        .is_none());
    assert!(
        ask(&w, 0, "Zelda's Pet Spa").contains("nothing in the home is called"),
        "Ask's lookups don't see it"
    );
    assert!(!ask(&w, 0, "Biscuit").contains("Zelda"));
    assert!(
        page_of(&w, &biscuit, day("2026-12-01"))
            .providers
            .is_empty(),
        "Biscuit's page lets go of it"
    );
    assert!(
        crate::home::is_gone(&w.row(0, "todo", &own).unwrap()),
        "its own to-do goes"
    );
    assert!(
        !crate::home::is_gone(&w.row(0, "todo", &shared).unwrap()),
        "a to-do about something else too stays"
    );
    let about: Vec<_> = crate::due::todos_about(
        &w.devices[0].store,
        &biscuit,
        day("2026-12-01"),
        &StoredEvents(&w.devices[0].store),
    )
    .unwrap()
    .into_iter()
    .map(|t| t.title)
    .collect();
    assert_eq!(about, ["Book Biscuit's grooming"]);
    // One entry: the log keeps it, and one Undo brings it all back.
    let e = w.store(0).entry(&done.entry.unwrap()).unwrap().unwrap();
    assert!(e
        .changes
        .iter()
        .any(|c| c.value.to_json_text().unwrap().contains(ADDED_BY_MISTAKE)));
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    assert!(there(&w, 0, &paws));
    assert_eq!(page_of(&w, &biscuit, day("2026-12-01")).providers.len(), 1);
    assert_eq!(page_of(&w, &paws, day("2026-12-01")).notes.len(), 1);
    assert_eq!(w.store(0).find("the spa", 10).unwrap().len(), 1);
    assert!(!crate::home::is_gone(&w.row(0, "todo", &own).unwrap()));
}

#[test]
fn two_phones_agree_on_a_delete_and_its_undo_even_with_an_edit_between() {
    let mut w = World::new(&[sam(), jo()]);
    let furnace = super::home::add(
        &mut w,
        0,
        "The furnace",
        crate::home::KindFields::Appliance(crate::home::ApplianceFields {
            kind: crate::edits::Field::Set("furnace".into()),
            ..Default::default()
        }),
    );
    let service = w
        .store(0)
        .save_service(
            &sam(),
            &furnace,
            &crate::home::ServiceDraft {
                work: vec!["filter".into()],
                on: Some(homefellow_protocol::Date::parse("2025-08").unwrap()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.sync();
    assert!(there(&w, 1, &furnace));
    let done = w.store(0).delete_entity(&sam(), &furnace, &none()).unwrap();
    // Jo, not yet told, changes its location.
    w.save(
        1,
        Kind::Edit,
        vec![Write::set(
            "appliance",
            furnace.clone(),
            [("location", t("basement"))],
        )],
    );
    w.sync();
    assert!(
        !there(&w, 0, &furnace) && !there(&w, 1, &furnace),
        "deleted on both, Jo's edit or not"
    );
    assert!(crate::home::is_gone(
        &w.row(1, "service", &service).unwrap()
    ));
    w.assert_converged();
    w.store(0).undo(done.entry.unwrap(), sam()).unwrap();
    w.sync();
    assert!(there(&w, 0, &furnace) && there(&w, 1, &furnace));
    assert_eq!(
        page_of(&w, &furnace, day("2026-12-01"))
            .service
            .unwrap()
            .records[0]
            .id,
        service
    );
    assert_eq!(
        w.row(1, "appliance", &furnace).unwrap().get("location"),
        &Value::text("basement"),
        "Jo's edit is there after the Undo"
    );
    w.assert_converged();
}

#[test]
fn a_person_with_a_phone_or_the_one_deleting_isnt_deleted_this_way() {
    let mut w = World::new(&[sam()]);
    let gran = person(&mut w, 0, "Gran");
    let me = w.store(0).device_id().unwrap();
    let ana = person(&mut w, 0, "Ana");
    assert!(
        matches!(
            w.store(0).delete_entity(&ana, &ana, &none()),
            Err(CoreError::Refused(Refusal::PersonCantBeDeleted))
        ),
        "not the one deleting"
    );
    // Gran, added by mistake with no phone, can be.
    let jo_id = person(&mut w, 0, "Jo");
    w.save(
        0,
        Kind::Add,
        vec![Write::add_with_id(
            "device",
            RowId::parse(&me.to_text()).unwrap(),
            [("name", t("Sam's iPhone")), ("person", Value::from(&jo_id))],
        )],
    );
    assert!(
        matches!(
            w.store(0).delete_entity(&sam(), &jo_id, &none()),
            Err(CoreError::Refused(Refusal::PersonCantBeDeleted))
        ),
        "a phone is theirs"
    );
    for (by, target) in [(&ana, &ana), (&sam(), &jo_id)] {
        assert!(matches!(
            w.store(0)
                .mark_gone(by, target, None, Some(ADDED_BY_MISTAKE), &none()),
            Err(CoreError::Refused(Refusal::OutOfRange { field: "why" }))
        ));
        assert!(there(&w, 0, target));
    }
    // A child's phone can't delete anything.
    let set_adult = |w: &mut World, adult: i64| {
        let n = w
            .store(0)
            .conn
            .execute(
                r#"UPDATE "device" SET "adult" = ?1 WHERE "id" = ?2"#,
                rusqlite::params![adult, me.to_text()],
            )
            .unwrap();
        assert_eq!(n, 1);
    };
    let pet = dog(&mut w, 0, "Biscuit");
    set_adult(&mut w, 0);
    assert!(matches!(
        w.store(0)
            .mark_gone(&sam(), &pet, None, Some(ADDED_BY_MISTAKE), &none()),
        Err(CoreError::Refused(Refusal::OutOfRange { field: "why" }))
    ));
    assert!(there(&w, 0, &pet));
    assert!(matches!(
        w.store(0).delete_entity(&sam(), &gran, &none()),
        Err(CoreError::Refused(Refusal::ChildsDevice))
    ));
    set_adult(&mut w, 1);
    assert!(w.store(0).delete_entity(&sam(), &gran, &none()).is_ok());
    assert!(
        matches!(
            w.store(0).delete_entity(&sam(), &gran, &none()),
            Err(CoreError::Refused(Refusal::NotThere { .. }))
        ),
        "once gone, it isn't there"
    );
}

#[test]
fn departure_reserves_only_the_exact_deletion_reason_after_trimming() {
    let mut w = World::new(&[sam()]);
    let id = dog(&mut w, 0, "Biscuit");
    w.store(0)
        .add_note(&sam(), &id, day("2026-11-03"), "Groomed", &none())
        .unwrap();
    let before = w.store(0).snapshot().unwrap();
    let entries = w.store(0).unsent().unwrap().len();
    for why in [ADDED_BY_MISTAKE, "  added_by_mistake\t"] {
        assert!(matches!(
            w.store(0).mark_gone(&sam(), &id, None, Some(why), &none()),
            Err(CoreError::Refused(Refusal::OutOfRange { field: "why" }))
        ));
    }
    assert_eq!(w.store(0).unsent().unwrap().len(), entries);
    assert_eq!(w.store(0).snapshot().unwrap(), before);
    assert_eq!(page_of(&w, &id, day("2026-11-04")).notes.len(), 1);
    for why in ["  ", " ADDED_BY_MISTAKE ", "added by mistake", " moved "] {
        w.store(0)
            .mark_gone(&sam(), &id, None, Some(why), &none())
            .unwrap();
        let left = page_of(&w, &id, day("2026-11-04")).left.unwrap();
        assert_eq!(left.why.as_deref().unwrap_or_default(), why.trim());
    }
}

#[test]
fn departure_recovers_an_old_receipt_even_after_the_row_was_deleted() {
    use homefellow_protocol::{EntityLeft, GroupKind};
    for reverse in [false, true] {
        let mut w = World::new(&[sam(), jo()]);
        let id = dog(&mut w, 0, "Biscuit");
        let opts = crate::SaveOptions::token("old-departure");
        // A previous client committed the reserved reason before recording its reply.
        let left = EntityLeft {
            gone: Some(true),
            gone_why: Some(ADDED_BY_MISTAKE.into()),
            ..Default::default()
        };
        let saved = w
            .store(0)
            .typed_save(
                &sam(),
                Kind::Edit,
                vec![Write::set(
                    "entity",
                    id.clone(),
                    [(GroupKind::EntityLeft.column(), left.to_value())],
                )],
                &opts,
            )
            .unwrap();
        let replay = w
            .store(0)
            .mark_gone(&sam(), &id, None, Some(ADDED_BY_MISTAKE), &opts)
            .unwrap();
        assert!(replay.repeated);
        assert_eq!(replay.entry.unwrap(), saved.entry.unwrap().id);
        w.send(0);
        if reverse {
            w.mailbox.reverse();
        }
        w.collect(1);
        w.assert_converged();
        assert!(!there(&w, 1, &id));
    }
}

#[test]
fn unlink_removes_known_copies_and_retries_leave_an_unseen_addition_alone() {
    let mut w = World::new(&[sam(), jo(), sam()]);
    let dog = dog(&mut w, 0, "Biscuit");
    let vet = provider(&mut w, 0, "Paws & Claws", "vet");
    w.sync();
    let mut links = Vec::new();
    for (d, by) in [sam(), jo(), sam()].iter().enumerate() {
        links.push(
            w.store(d)
                .add_use(by, Some(&dog), &vet, "vet", &none())
                .unwrap()
                .id,
        );
    }
    w.send(0);
    w.send(1);
    w.collect(0);
    let before = page_of(&w, &dog, day("2026-12-01")).providers;
    assert_eq!(before.len(), 1);
    let selected = &before[0].id;
    let token = crate::SaveOptions::token("remove-vet");
    let receipt = w.store(0).remove_use(&sam(), selected, &token).unwrap();
    assert_eq!(&receipt.id, selected);
    for id in &links[..2] {
        assert!(crate::home::is_gone(&w.row(0, "uses", id).unwrap()));
    }
    w.sync();
    w.restart(0, 1);
    let again = w.store(0).remove_use(&sam(), selected, &token).unwrap();
    assert!(again.repeated);
    assert_eq!(again.entry, receipt.entry);
    let fresh = crate::SaveOptions::token("already-gone");
    assert!(w
        .store(0)
        .remove_use(&sam(), selected, &fresh)
        .unwrap()
        .entry
        .is_none());
    let after = page_of(&w, &dog, day("2026-12-01")).providers;
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].id, links[2]);
    w.store(0).undo(receipt.entry.unwrap(), sam()).unwrap();
    let noop = w.store(0).remove_use(&sam(), selected, &fresh).unwrap();
    assert!(noop.repeated && noop.entry.is_none());
    w.sync();
    w.assert_converged();
    for id in &links {
        assert!(!crate::home::is_gone(&w.row(1, "uses", id).unwrap()));
    }
    // An older writer removes just its own copy. Its receipt must stay a no-op.
    w.save(1, Kind::Edit, vec![Write::gone("uses", links[1].clone())]);
    w.sync();
    assert!(w
        .store(0)
        .remove_use(&sam(), &links[1], &none())
        .unwrap()
        .entry
        .is_none());
    assert_eq!(page_of(&w, &dog, day("2026-12-01")).providers.len(), 1);
}

#[test]
fn unlink_matches_sparse_household_jobs_without_touching_a_named_job() {
    let mut w = World::new(&[sam()]);
    let vet = provider(&mut w, 0, "Paws & Claws", "vet");
    let ids = [RowId::random(), RowId::random()];
    for id in &ids {
        w.save(
            0,
            Kind::Add,
            vec![Write::add_with_id(
                "uses",
                id.clone(),
                [("provider", Value::from(&vet))],
            )],
        );
    }
    w.store(0)
        .add_use(&sam(), None, &vet, "vet", &none())
        .unwrap();
    assert!(w
        .store(0)
        .remove_use(&sam(), &ids[0], &none())
        .unwrap()
        .entry
        .is_some());
    assert!(w
        .store(0)
        .remove_use(&sam(), &ids[1], &none())
        .unwrap()
        .entry
        .is_none());
    let jobs = w.store(0).provider_subjects(&vet).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].job.as_deref(), Some("vet"));
    assert!(matches!(
        w.store(0).remove_use(&sam(), &RowId::random(), &none()),
        Err(CoreError::Refused(Refusal::NotThere { table: "uses", .. }))
    ));
}
