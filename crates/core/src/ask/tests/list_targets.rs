//! Reading and acting on a list must agree even when two lists have the same name.
use super::*;
use crate::family_lists::groceries_id;

#[test]
fn list_targets_respect_visibility_and_do_not_choose_between_namesakes() {
    let d = dir();
    let mut r = riveras(&d.path().join("house.sqlite"));
    let who = Who::person(r.store.find("Sam", 1).unwrap()[0].id.clone());
    let opts = SaveOptions::default();
    let custom = r.store.add_list(&who, "Groceries", None, &opts).unwrap().id;
    r.store
        .add_list_items(&who, &custom, &["Milk".into()], &opts)
        .unwrap();
    let q = json!({"list":"groceries"});
    let read = r
        .store
        .lookup("lists", &q, r.today, &crate::StoredEvents(&r.store))
        .unwrap();
    assert!(read.result["note"].as_str().unwrap().contains("Lists"));
    assert!(!read.to_text().contains("Milk"));
    for op in [
        "add_items",
        "tick",
        "untick",
        "remove_items",
        "clear_ticked",
    ] {
        let args = json!({"op":op,"list":"Groceries","items":"Milk"});
        let error = proposals::propose(&r.store, "list_write", &args, r.today, "one".into())
            .unwrap()
            .unwrap_err();
        assert!(error.contains("Lists"), "{error}");
    }
    let default = draft(&r, "list_write", json!({"op":"add_items","items":"Bread"}));
    assert_eq!(default.payload["list_id"], groceries_id().to_text());
    assert!(default.needs_target_check(&r.store).unwrap());
    r.store
        .edit_list(&who, &custom, None, None, Some(true), &opts)
        .unwrap();
    let public = r
        .store
        .lookup_without_private("lists", &q, r.today, &crate::StoredEvents(&r.store))
        .unwrap();
    assert_eq!(public.result["items"], json!([]));
    assert!(!public.to_text().contains("Milk"));
}

#[test]
fn list_targets_hold_ambiguous_reads_and_writes_for_the_rest_of_the_turn() {
    for initial in ["lists", "list_write"] {
        let d = dir();
        let mut r = riveras(&d.path().join("house.sqlite"));
        let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
        let who = Who::person(sam.clone());
        let opts = SaveOptions::default();
        let custom = r.store.add_list(&who, "Groceries", None, &opts).unwrap().id;
        let packing = r.store.add_list(&who, "Packing", None, &opts).unwrap().id;
        AskChangesPolicy {
            mode: AskChangesMode::AutoAdd,
            ..Default::default()
        }
        .save(&mut r.store)
        .unwrap();
        let first = if initial == "lists" {
            json!({"list":"Groceries"})
        } else {
            json!({"list":"Groceries","op":"add_items","items":"Milk"})
        };
        let s = script(vec![
            Reply::Calls(vec![
                (initial, first),
                ("list_write", json!({"op":"add_items","items":"Bread"})),
                (
                    "list_write",
                    json!({"op":"add_items","list":"Packing","items":"Hat"}),
                ),
            ]),
            Reply::Text("Which groceries list?"),
        ]);
        let mut asker = Asker::new();
        asker.set_fixture_actor(Some(sam));
        let chat = asker
            .ask(&mut r.store, None, "Add bread and pack a hat")
            .unwrap();
        let line = drive(&asker, &mut r, &chat, &s).unwrap();
        assert_eq!(line.proposals.len(), 1);
        assert_eq!(line.proposals[0].payload["list_id"], packing.to_text());
        for id in [groceries_id(), custom] {
            assert!(r.store.list(&id).unwrap().unwrap().to_get.is_empty());
        }
    }
}

#[test]
fn list_targets_check_namesakes_privacy_and_legacy_cards_after_replay() {
    for change in ["duplicate", "privacy", "legacy"] {
        let d = dir();
        let mut r = riveras(&d.path().join("house.sqlite"));
        let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
        let who = Who::person(sam.clone());
        let opts = SaveOptions::default();
        let id = r.store.add_list(&who, "Packing", None, &opts).unwrap().id;
        let args = json!({"op":"add_items","list":"Packing","items":"Hat"});
        let mut card = draft(&r, "list_write", args);
        let mut pending = card.clone();
        let token = SaveOptions::token("packing-add");
        let receipt =
            proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &token)
                .unwrap();
        match change {
            "duplicate" => {
                r.store.add_list(&who, "Packing", None, &opts).unwrap();
            }
            "privacy" => {
                r.store
                    .edit_list(&who, &id, None, None, Some(true), &opts)
                    .unwrap();
            }
            _ => {
                pending
                    .payload
                    .as_object_mut()
                    .unwrap()
                    .remove("list_private");
            }
        }
        let replay =
            proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &token)
                .unwrap();
        assert_eq!(receipt.entry, replay.entry);
        assert!(replay.repeated);
        assert!(matches!(
            proposals::commit_proposal(&mut r.store, &sam, &mut pending, None, r.today, &opts),
            Err(crate::CoreError::Refused(crate::Refusal::RecordChanged))
        ));
    }
}

#[test]
fn a_new_name_collision_requires_review_even_for_default_groceries() {
    let d = dir();
    let mut r = riveras(&d.path().join("house.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let who = Who::person(sam.clone());
    let opts = SaveOptions::default();
    let args = json!({"op":"add_items","items":"Bread"});
    let mut before = draft(&r, "list_write", args.clone());
    let other = r.store.add_list(&who, "Groceries", None, &opts).unwrap().id;
    assert!(matches!(
        proposals::commit_proposal(&mut r.store, &sam, &mut before, None, r.today, &opts),
        Err(crate::CoreError::Refused(crate::Refusal::RecordChanged))
    ));
    let mut reviewed = draft(&r, "list_write", args);
    assert!(reviewed.needs_target_check(&r.store).unwrap());
    assert!(reviewed.details[0].value.contains("built-in"));
    proposals::commit_proposal(&mut r.store, &sam, &mut reviewed, None, r.today, &opts).unwrap();
    assert_eq!(
        r.store.list(&groceries_id()).unwrap().unwrap().to_get.len(),
        1
    );
    assert!(r.store.list(&other).unwrap().unwrap().to_get.is_empty());
}
