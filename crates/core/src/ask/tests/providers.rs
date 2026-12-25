use super::*;
use crate::{CoreError, Refusal};

#[test]
fn departure_rejects_the_reserved_reason_in_arguments_and_pending_cards() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let mut args = json!({"op":"mark_gone","name":"Biscuit"});
    for key in ["reason", "why", "text"] {
        args[key] = json!(" added_by_mistake ");
        assert!(
            proposals::propose(&r.store, "home_write", &args, r.today, "p".into())
                .unwrap()
                .is_err()
        );
        args[key] = Json::Null;
    }
    let mut card = draft(&r, "home_write", args);
    card.payload["why"] = json!("added_by_mistake");
    assert!(matches!(
        proposals::commit_proposal(
            &mut r.store,
            &sam,
            &mut card,
            None,
            r.today,
            &SaveOptions::default()
        ),
        Err(CoreError::Refused(Refusal::OutOfRange { field: "why" }))
    ));
    assert!(r.store.row("entity", &r.biscuit).unwrap().is_some());
    assert_eq!(r.store.notes(&r.biscuit).unwrap().len(), 1);
}

fn clarify(r: &Riveras, args: Json) {
    let result = proposals::propose(&r.store, "home_write", &args, r.today, "p".into()).unwrap();
    assert!(result.is_err(), "{args}: {result:?}");
}

fn approve(
    r: &mut Riveras,
    card: &mut ActionProposal,
    opts: &SaveOptions,
) -> crate::Result<crate::Done> {
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    proposals::commit_proposal(&mut r.store, &sam, card, None, r.today, opts)
}

fn stale(r: &mut Riveras, mut card: ActionProposal) {
    let before = r.store.snapshot().unwrap();
    assert!(matches!(
        approve(r, &mut card, &SaveOptions::default()),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    assert_eq!(card.status, ProposalStatus::Pending);
    assert_eq!(r.store.snapshot().unwrap(), before);
}

#[test]
fn provider_roles_need_evidence_and_legacy_classifications_need_fresh_review() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let add = |role: &str| json!({"op":"add_entity","entity_type":"provider","name":"River Clinic","role":role});
    for role in ["pet sitter", "student", "carpet cleaning", ""] {
        clarify(&r, add(role));
        clarify(
            &r,
            json!({"op":"update_entity","name":"Paws & Claws","does":role,"phone":"555-0111"}),
        );
        clarify(
            &r,
            json!({"op":"link_provider","name":"Eli","provider":"Paws & Claws","role":role}),
        );
    }
    clarify(
        &r,
        json!({"op":"add_entity","entity_type":"provider","name":"River Clinic","fields_json":{"does":"pet sitter"}}),
    );
    clarify(
        &r,
        json!({"op":"update_entity","name":"Paws & Claws","role":"pet sitter","fields_json":{"does":"vet"}}),
    );
    let unknown = draft(
        &r,
        "home_write",
        json!({"op":"add_entity","entity_type":"provider","name":"River Clinic"}),
    );
    assert!(unknown.payload["fields"].get("does").is_none());
    for (alias, canonical) in [
        ("PET CLINIC", "vet"),
        ("veterinarian", "vet"),
        ("pet groomer", "groomer"),
        ("Other", "other"),
        ("lawn care", "landscaping"),
        ("sitter", "childcare"),
        ("HVAC", "heating_and_cooling"),
    ] {
        let card = draft(&r, "home_write", add(alias));
        assert_eq!(card.payload["fields"]["does"], canonical);
    }
    let mut card = draft(&r, "home_write", add("pet groomer"));
    let mut old = card.clone();
    old.payload.as_object_mut().unwrap().remove("checked_role");
    stale(&mut r, old);
    let opts = SaveOptions::token("groomer");
    let added = approve(&mut r, &mut card, &opts).unwrap();
    assert_eq!(
        approve(&mut r, &mut card, &opts).unwrap().entry,
        added.entry
    );
    let mut edit = draft(
        &r,
        "home_write",
        json!({"op":"update_entity","name":"River Clinic","fields_json":{"does":"pet clinic"}}),
    );
    let mut old = edit.clone();
    old.payload.as_object_mut().unwrap().remove("checked_role");
    stale(&mut r, old);
    approve(&mut r, &mut edit, &SaveOptions::default()).unwrap();
    assert_eq!(
        r.store
            .row("provider", &added.id)
            .unwrap()
            .unwrap()
            .get("does")
            .as_text(),
        Some("vet")
    );
}

#[test]
fn auto_add_cannot_classify_a_pet_sitter_as_a_vet() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    AskChangesPolicy {
        mode: AskChangesMode::AutoAdd,
        ..Default::default()
    }
    .save(&mut r.store)
    .unwrap();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(r.store.find("Sam", 1).unwrap()[0].id.clone()));
    let before = r.store.snapshot().unwrap();
    let s = script(vec![
        Reply::Calls(vec![(
            "home_write",
            json!({"op":"add_entity","entity_type":"provider","name":"Happy Tails","role":"pet sitter"}),
        )]),
        Reply::Text("Which role should I use?"),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Add Happy Tails as a pet sitter")
        .unwrap();
    assert!(drive(&asker, &mut r, &chat, &s)
        .unwrap()
        .proposals
        .is_empty());
    assert_eq!(r.store.snapshot().unwrap(), before);
}

#[test]
fn unlink_selects_one_live_job_and_refuses_a_changed_row() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let args =
        json!({"op":"unlink_provider","name":"Biscuit","provider":"Paws & Claws","role":"groomer"});
    clarify(
        &r,
        json!({"op":"unlink_provider","name":"Biscuit","provider":"Paws & Claws"}),
    );
    clarify(
        &r,
        json!({"op":"unlink_provider","name":"Biscuit","provider":"Paws & Claws","role":"doctor"}),
    );
    let mut card = draft(&r, "home_write", args.clone());
    let mut bad = card.clone();
    bad.payload["subject_id"] = json!("bad-id");
    stale(&mut r, bad);
    let opts = SaveOptions::token("unlink-groomer");
    let done = approve(&mut r, &mut card, &opts).unwrap();
    assert_eq!(approve(&mut r, &mut card, &opts).unwrap().entry, done.entry);
    stale(&mut r, card);
    let jobs = r.store.provider_subjects(&r.paws).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].job.as_deref(), Some("vet"));
    let implicit = draft(
        &r,
        "home_write",
        json!({"op":"unlink_provider","name":"Biscuit","provider":"Paws & Claws"}),
    );
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    r.store.undo(done.entry.unwrap(), sam.clone()).unwrap();
    stale(&mut r, implicit);
    let card = draft(&r, "home_write", args);
    r.store
        .save(
            Who::person(sam),
            homefellow_protocol::Kind::Edit,
            vec![crate::Write::set(
                "uses",
                done.id,
                [("for", homefellow_protocol::Value::text("doctor"))],
            )],
        )
        .unwrap();
    stale(&mut r, card);
}

#[test]
fn provider_scope_requires_an_explicit_subject_even_for_a_household_job() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    for op in ["link_provider", "unlink_provider"] {
        for args in [
            json!({"op":op,"name":"Riverbend Fiber"}),
            json!({"op":op,"name":"Paws & Claws","provider":"Paws & Claws"}),
            json!({"op":op,"name":"Riverbend Fiber","provider":"Riverbend Fiber"}),
            json!({"op":op,"name":"Riverbend Fiber","text":true}),
            json!({"op":op,"name":"home","entity":"Biscuit","provider":"Riverbend Fiber"}),
            json!({"op":op,"name":"home","text":"Riverbend Fiber","provider":[]}),
        ] {
            clarify(&r, args);
        }
    }
    let house = json!({"op":"unlink_provider","name":"home","provider":"Riverbend Fiber"});
    let mut card = draft(&r, "home_write", house);
    assert_eq!(card.payload["role"], "internet");
    let mut legacy = card.clone();
    legacy
        .payload
        .as_object_mut()
        .unwrap()
        .remove("subject_query");
    stale(&mut r, legacy);
    approve(&mut r, &mut card, &SaveOptions::default()).unwrap();
    let mut link = draft(
        &r,
        "home_write",
        json!({"op":"link_provider","name":"Riverbend Fiber","text":"household"}),
    );
    assert!(link.payload["subject_id"].is_null());
    approve(&mut r, &mut link, &SaveOptions::default()).unwrap();
    let mut normal = draft(
        &r,
        "home_write",
        json!({"op":"link_provider","provider":"Eli","name":"Paws & Claws","role":"doctor"}),
    );
    let eli = r.store.find("Eli", 1).unwrap()[0].id.clone();
    assert_eq!(normal.payload["subject_id"], eli.to_text());
    let mut malformed = normal.clone();
    malformed.payload["subject_id"] = Json::Null;
    stale(&mut r, malformed);
    let opts = SaveOptions::token("link-eli");
    let done = approve(&mut r, &mut normal, &opts).unwrap();
    household_fixture(
        &mut r,
        "Eli",
        json!({"type":"person","role":"child"}),
        json!({}),
    );
    assert_eq!(
        approve(&mut r, &mut normal, &opts).unwrap().entry,
        done.entry
    );
    stale(&mut r, normal);
    clarify(
        &r,
        json!({"op":"link_provider","provider":"Paws & Claws","name":"Eli"}),
    );
}

#[test]
fn provider_scope_rechecks_a_pending_provider_and_refuses_namesakes() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let mut addition = draft(
        &r,
        "home_write",
        json!({"op":"add_entity","entity_type":"provider","name":"River Clinic","role":"veterinarian"}),
    );
    let link = |r: &Riveras, pending: &ActionProposal| {
        proposals::propose_with_pending(
            &r.store,
            "home_write",
            &json!({"op":"link_provider","name":"Biscuit","provider":"River Clinic"}),
            r.today,
            "link".into(),
            std::slice::from_ref(pending),
        )
        .unwrap()
    };
    let mut card = link(&r, &addition).unwrap();
    stale(&mut r, card.clone());
    let provider = approve(&mut r, &mut addition, &SaveOptions::default())
        .unwrap()
        .id;
    approve(&mut r, &mut card, &SaveOptions::default()).unwrap();
    assert!(r
        .store
        .find_use(Some(&r.biscuit), &provider, "vet")
        .unwrap()
        .is_some());
    let unlink = draft(
        &r,
        "home_write",
        json!({"op":"unlink_provider","name":"Biscuit","provider":"River Clinic"}),
    );
    household_fixture(
        &mut r,
        "River Clinic",
        json!({"type":"provider","does":"vet"}),
        json!({}),
    );
    stale(&mut r, unlink);
    assert!(link(&r, &addition).is_err());
    clarify(
        &r,
        json!({"op":"link_provider","provider":"River Clinic","name":"home"}),
    );
}

#[test]
fn provider_unlink_approval_rolls_back_with_the_card_and_duplicate_link_replays_as_a_noop() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let mut duplicate = draft(
        &r,
        "home_write",
        json!({"op":"link_provider","name":"Biscuit","provider":"Paws & Claws","role":"vet"}),
    );
    let token = SaveOptions::token("already-linked");
    let noop = approve(&mut r, &mut duplicate, &token).unwrap();
    assert!(noop.entry.is_none());

    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s = script(vec![
        Reply::Calls(vec![(
            "home_write",
            json!({"op":"unlink_provider","name":"Biscuit","provider":"Paws & Claws","role":"vet"}),
        )]),
        Reply::Text("Ready to unlink the vet."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Unlink Paws & Claws as Biscuit's vet")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    let id = &line.proposals[0].id;
    let today = r.today;
    let confirm = |store: &mut Store| {
        store.confirm_ask_proposal(
            &sam,
            &chat,
            &line.id,
            id,
            None,
            today,
            &SaveOptions::token("vet-unlink"),
        )
    };
    r.store.conn.execute_batch("CREATE TEMP TRIGGER stop_card BEFORE UPDATE OF looked_up ON chat_message BEGIN SELECT RAISE(ABORT, 'interrupted'); END;").unwrap();
    assert!(confirm(&mut r.store).is_err());
    assert_eq!(r.store.provider_subjects(&r.paws).unwrap().len(), 2);
    assert_eq!(
        r.store.chat_lines(&chat).unwrap().last().unwrap().proposals[0].status,
        ProposalStatus::Pending
    );
    r.store
        .conn
        .execute_batch("DROP TRIGGER stop_card")
        .unwrap();
    let (_, removed) = confirm(&mut r.store).unwrap();
    assert_eq!(removed.id, noop.id);
    let replay = approve(&mut r, &mut duplicate, &token).unwrap();
    assert!(replay.entry.is_none() && replay.repeated);
    assert_eq!(replay.id, noop.id);
    let jobs = r.store.provider_subjects(&r.paws).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].job.as_deref(), Some("groomer"));
    r.store
        .undo_ask_proposal(&sam, &chat, &line.id, id, &SaveOptions::default())
        .unwrap();
    assert_eq!(r.store.provider_subjects(&r.paws).unwrap().len(), 2);
}
