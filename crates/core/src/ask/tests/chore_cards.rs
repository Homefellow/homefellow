//! A reviewed chore belongs to one child. A reward resets only the count shown.
use super::*;
use crate::chores::{ChoreChange, NewChore, NewReward};

fn board(r: &mut Riveras) -> (RowId, RowId, RowId, RowId) {
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let nora = r.store.find("Nora", 1).unwrap()[0].id.clone();
    let eli = r.store.find("Eli", 1).unwrap()[0].id.clone();
    let chore = r
        .store
        .add_chore(
            &Who::person(sam.clone()),
            &NewChore {
                title: "Feed Biscuit".into(),
                icon: None,
                days: 127,
                stars: 2,
                for_whom: vec![nora.clone(), eli.clone()],
            },
            &SaveOptions::default(),
        )
        .unwrap()
        .id;
    (sam, nora, eli, chore)
}

fn needs_clarification(r: &Riveras, args: Json) {
    let result = proposals::propose(&r.store, "todo_write", &args, r.today, "one".into()).unwrap();
    assert!(result.is_err(), "{args}: {result:?}");
}

#[test]
fn same_chore_on_two_rows_needs_a_child_and_keeps_the_reviewed_stars() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let (sam, nora, eli, chore) = board(&mut r);
    let o = SaveOptions::default();
    let mut args = json!({"op":"complete","kind":"chore","title":"Feed Biscuit"});
    needs_clarification(&r, args.clone());
    needs_clarification(&r, json!({"op":"complete","title":"Feed Biscuit"}));
    args["who"] = json!("Jo");
    needs_clarification(&r, args.clone());
    args["who"] = json!("Nora");
    let mut first = draft(&r, "todo_write", args.clone());
    let who = Who::person(sam.clone());
    r.store
        .change_chore(
            &who,
            &chore,
            &ChoreChange {
                stars: Some(3),
                ..Default::default()
            },
            &o,
        )
        .unwrap();
    assert!(proposals::commit_proposal(&mut r.store, &sam, &mut first, None, r.today, &o).is_err());
    assert_eq!(r.store.stars().unwrap().1, 0);
    let mut fresh = draft(&r, "todo_write", args);
    let retry = SaveOptions::token("nora-feeds-biscuit");
    let tick =
        proposals::commit_proposal(&mut r.store, &sam, &mut fresh, None, r.today, &retry).unwrap();
    assert_eq!(
        tick.entry,
        proposals::commit_proposal(&mut r.store, &sam, &mut fresh, None, r.today, &retry)
            .unwrap()
            .entry
    );
    let (own, family) = r.store.stars().unwrap();
    assert_eq!((own[&nora], family), (3, 3));
    assert!(!own.contains_key(&eli));
    r.store.undo(tick.entry.unwrap(), sam).unwrap();
    assert_eq!(r.store.stars().unwrap().1, 0);
}

#[test]
fn child_and_family_saving_for_the_same_reward_only_reset_the_reviewed_count() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let (sam, nora, eli, chore) = board(&mut r);
    let o = SaveOptions::default();
    let who = Who::person(sam.clone());
    for child in [Some(nora.clone()), None] {
        r.store
            .add_reward(
                &who,
                &NewReward {
                    title: "Movie night".into(),
                    icon: None,
                    stars: 2,
                    child,
                },
                &o,
            )
            .unwrap();
    }
    r.store
        .tick_chore(&who, &chore, &nora, r.today, &o)
        .unwrap();
    let mut args = json!({"op":"give_reward","title":"Movie night"});
    needs_clarification(&r, args.clone());
    args["who"] = json!("Eli");
    needs_clarification(&r, args.clone());
    needs_clarification(
        &r,
        json!({"op":"give_reward","title":"Picnic","who":"Family"}),
    );
    args["who"] = json!("Family");
    let mut family = draft(&r, "todo_write", args.clone());
    args["who"] = json!("Nora");
    let mut child = draft(&r, "todo_write", args);
    r.store.tick_chore(&who, &chore, &eli, r.today, &o).unwrap();
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut family, None, r.today, &o).is_err()
    );
    let retry = SaveOptions::token("movie-night");
    let given =
        proposals::commit_proposal(&mut r.store, &sam, &mut child, None, r.today, &retry).unwrap();
    assert_eq!(
        given.entry,
        proposals::commit_proposal(&mut r.store, &sam, &mut child, None, r.today, &retry)
            .unwrap()
            .entry
    );
    let (own, shared) = r.store.stars().unwrap();
    assert_eq!((own[&nora], own[&eli], shared), (0, 2, 4));
    r.store.undo(given.entry.unwrap(), sam).unwrap();
    assert_eq!(r.store.stars().unwrap().0[&nora], 2);
}

#[test]
fn replacing_a_goal_is_never_an_auto_add_and_a_stale_card_cannot_replace_a_new_goal() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let (sam, _, _, _) = board(&mut r);
    let o = SaveOptions::default();
    let args = json!({"op":"add_reward","who":"Eli","title":"Picnic","stars":3});
    let mut initial = draft(&r, "todo_write", args.clone());
    assert!(initial.is_additive);
    let mut other = draft(
        &r,
        "todo_write",
        json!({"op":"add_reward","who":"Eli","title":"Movie night","stars":2}),
    );
    proposals::commit_proposal(&mut r.store, &sam, &mut other, None, r.today, &o).unwrap();
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut initial, None, r.today, &o).is_err()
    );
    let mut replacement = draft(&r, "todo_write", args);
    assert!(!replacement.is_additive);
    assert!(replacement
        .details
        .iter()
        .any(|field| field.value == "Movie night"));
    proposals::commit_proposal(&mut r.store, &sam, &mut replacement, None, r.today, &o).unwrap();
    let day = r.store.chores_on(r.today).unwrap();
    assert_eq!(
        day.children
            .iter()
            .find(|c| c.name == "Eli")
            .unwrap()
            .goal
            .as_ref()
            .unwrap()
            .title,
        "Picnic"
    );
}

#[test]
fn a_chore_request_cannot_fall_through_to_a_regular_task_or_a_subset_of_children() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let (sam, _, _, _) = board(&mut r);
    r.store
        .add_todo(
            &sam,
            &NewTodo {
                title: "Clean the porch".into(),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    for op in ["complete", "skip", "remove", "update"] {
        needs_clarification(
            &r,
            json!({"op":op,"kind":"chore","title":"Clean the porch"}),
        );
    }
    for who in ["Eli, Lee", "Biscuit", "Jo", "Nora, Jo"] {
        needs_clarification(&r, json!({"op":"add_chore","title":"Sort books","who":who}));
    }
}

#[test]
fn an_invalid_recipient_or_star_value_needs_a_corrected_tool_call() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    board(&mut r);
    for args in [
        json!({"op":"add_reward","title":"Picnic","who":["Nora","Eli"]}),
        json!({"op":"add_reward","title":"Picnic","who":"Nora","child":"Eli"}),
        json!({"op":"add_reward","title":"Picnic","who":"Eli","stars":0}),
        json!({"op":"add_chore","title":"Laundry","who":"Eli","stars":4}),
        json!({"op":"add_chore","title":"Laundry","who":["Eli",null]}),
    ] {
        needs_clarification(&r, args);
    }
}

fn feed_task(r: &mut Riveras, sam: &RowId) {
    r.store
        .add_todo(
            sam,
            &NewTodo {
                title: "Feed Biscuit".into(),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
}

#[test]
fn completing_a_shared_title_needs_a_kind_even_with_a_person() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let (sam, nora, _, _) = board(&mut r);
    let mut args = json!({"op":"complete","title":"Feed Biscuit","who":"Nora"});
    let mut before = draft(&r, "todo_write", args.clone());
    feed_task(&mut r, &sam);
    let o = SaveOptions::default();
    needs_clarification(&r, args.clone());
    assert!(matches!(
        proposals::commit_proposal(&mut r.store, &sam, &mut before, None, r.today, &o),
        Err(crate::CoreError::Refused(
            crate::edits::Refusal::RecordChanged
        ))
    ));
    args["kind"] = json!("todo");
    let mut task = draft(&r, "todo_write", args.clone());
    args["kind"] = json!("chore");
    let mut chore = draft(&r, "todo_write", args);
    assert_eq!(chore.payload["stars"], 2);
    assert_eq!(chore.payload["child_id"], nora.to_text());
    proposals::commit_proposal(&mut r.store, &sam, &mut task, None, r.today, &o).unwrap();
    assert_eq!(r.store.stars().unwrap().1, 0);
    proposals::commit_proposal(&mut r.store, &sam, &mut chore, None, r.today, &o).unwrap();
    assert_eq!(r.store.stars().unwrap().1, 2);
}

#[test]
fn implicit_task_rechecks_eligible_chart_rows_and_keeps_the_reviewed_day() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    feed_task(&mut r, &sam);
    let args = json!({"op":"complete","title":"Biscuit Feed","done_by":"Nora"});
    let mut task = draft(&r, "todo_write", args.clone());
    let (_, nora, _, chore) = board(&mut r);
    let o = SaveOptions::default();
    assert!(matches!(
        proposals::commit_proposal(&mut r.store, &sam, &mut task, None, r.today, &o),
        Err(crate::CoreError::Refused(
            crate::edits::Refusal::RecordChanged
        ))
    ));
    r.store
        .set_household_app(&sam, "chores", false, &o)
        .unwrap();
    assert_eq!(
        draft(&r, "todo_write", args.clone()).payload["kind"],
        "todo"
    );
    r.store.set_household_app(&sam, "chores", true, &o).unwrap();
    r.store
        .tick_chore(&Who::person(sam.clone()), &chore, &nora, r.today, &o)
        .unwrap();
    let mut clean = draft(&r, "todo_write", args);
    assert_eq!(clean.payload["kind"], "todo");
    let retry = SaveOptions::token("reviewed-task");
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut clean, None, r.today, &retry).unwrap();
    assert_eq!(
        saved.entry,
        proposals::commit_proposal(&mut r.store, &sam, &mut clean, None, r.today, &retry)
            .unwrap()
            .entry
    );
}

#[test]
fn completion_schema_and_person_are_unambiguous() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let (sam, _, _, _) = board(&mut r);
    feed_task(&mut r, &sam);
    for extra in [
        json!({"kind":"taskish"}),
        json!({"kind":42}),
        json!({"kind":"todo","repeats":"chore"}),
        json!({"kind":"todo","done_by":"Biscuit"}),
        json!({"kind":"todo","who":"Nora","done_by":"Eli"}),
        json!({"kind":"chore","done_by":"Biscuit"}),
        json!({"kind":"todo","who":"Nobody"}),
    ] {
        let mut args = json!({"op":"complete","title":"Feed Biscuit"});
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        needs_clarification(&r, args);
    }
    let tools = super::super::tools::device_functions();
    let todo = tools
        .iter()
        .find(|t| t["function"]["name"] == "todo_write")
        .unwrap();
    assert_eq!(
        todo["function"]["parameters"]["properties"]["kind"]["type"],
        "string"
    );
}
