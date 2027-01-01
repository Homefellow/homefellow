//! Run the same actions and independent expectations as the native CLI rehearsal.
#[allow(dead_code)]
#[path = "all/common.rs"]
mod common;

use homefellow_core::{
    family_lists::groceries_id, Done, HouseholdSetup, Person, SaveOptions, Stop, Who,
};
use homefellow_protocol::mailbox::{Request, SendBundle};
use homefellow_protocol::RowId;
use homefellow_sim::{Sim, SimDevice, ADDRESS};
use serde_json::{json, Value};
use std::collections::HashMap;

fn scenario() -> Vec<Value> {
    serde_json::from_str(include_str!(
        "../../../tools/verification/scenarios/groceries.json"
    ))
    .unwrap()
}

// A successful retry and a different person's Undo leave no visible trace.
// Require separate observations around these actions even if the JSON is edited.
fn covers_retries_and_undo(steps: &[Value]) -> bool {
    let mut checkpoints = steps.iter();
    [
        json!(["retry_add", "Sam"]),
        json!(["undo", "Jo", "Sam"]),
        json!(["undo", "Sam", "Sam"]),
        json!(["retry_add", "Sam"]),
    ]
    .into_iter()
    .all(|action| checkpoints.any(|step| step["actions"].as_array().unwrap().contains(&action)))
}

fn observe(phone: &mut SimDevice, authors: &HashMap<RowId, &str>) -> Value {
    let store = phone.dev().store();
    let view = store.list(&groceries_id()).unwrap().unwrap();
    assert!(view.groceries && view.made && view.ticked.is_empty());
    let mut rows = Vec::new();
    for row in view.to_get {
        let added = row.added.unwrap();
        assert!(!row.ticked && added.screen.is_none());
        rows.push((row.text, authors[&added.person.unwrap()]));
    }
    rows.sort();
    json!({"unsent": store.unsent_count().unwrap(), "to_get": rows})
}

fn add(phone: &mut SimDevice, actor: &str, text: &str) -> Done {
    let by = phone.dev().author().unwrap();
    phone
        .dev()
        .store_mut()
        .add_list_items(
            &Who::person(by),
            &groceries_id(),
            &[text.into()],
            &SaveOptions::token(&format!("groceries-{actor}")),
        )
        .unwrap()
}

fn replay(steps: &[Value]) {
    assert!(
        covers_retries_and_undo(steps),
        "missing or reordered retry and Undo checkpoints"
    );
    assert_eq!(steps.len(), 7);
    assert_eq!(
        steps[1]["actions"],
        json!([["lose_reply_and_reopen", "Sam"]])
    );
    assert_eq!(steps.last().unwrap()["checkpoint"], "retry after Undo");
    let mut sim = Sim::new(1543, 1);
    let mut sam = sim.device("Sam");
    let mut jo = sim.device("Jo");
    sam.dev()
        .start_with_setup(
            ADDRESS,
            "The Riveras",
            "Sam phone",
            Person::New {
                id: common::sam_p(),
                name: "Sam".into(),
            },
            HouseholdSetup {
                time_zone: "America/Chicago",
                week_starts: "sunday",
                has_children: Some(false),
            },
        )
        .unwrap();
    let invite = sam.dev().invite(true).unwrap().to_text();
    jo.dev()
        .join(
            &invite,
            "Jo phone",
            Person::New {
                id: common::jo_p(),
                name: "Jo".into(),
            },
        )
        .unwrap();
    common::settle(&mut [&mut sam, &mut jo]);
    let authors = HashMap::from([(common::sam_p(), "Sam"), (common::jo_p(), "Jo")]);
    let mut adds = HashMap::new();

    for step in steps {
        let checkpoint = step["checkpoint"].as_str().unwrap();
        let actions = step["actions"].as_array().unwrap();
        assert!(!actions.is_empty());
        for action in actions {
            let args: Vec<_> = action
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            let actor = args[1];
            let phone = match actor {
                "Sam" => &mut sam,
                "Jo" => &mut jo,
                _ => panic!("unknown device at {checkpoint}"),
            };
            match args.as_slice() {
                ["offline", _] => phone.wire.set_offline(true),
                ["try_offline_sync", _] => {
                    assert_eq!(phone.dev().sync().unwrap().stopped, Some(Stop::Offline));
                }
                ["add", _, text] => {
                    let saved = add(phone, actor, text);
                    assert!(!saved.repeated && saved.entry.is_some());
                    assert!(adds.insert(actor, (*text, saved)).is_none());
                }
                ["retry_add", _] => {
                    let (text, saved) = &adds[actor];
                    let again = add(phone, actor, text);
                    assert!(again.repeated && again.id == saved.id && again.entry == saved.entry);
                }
                ["undo", _, target] => {
                    let entry = adds[target].1.entry.unwrap();
                    let by = phone.dev().author().unwrap();
                    let undo = phone.dev().store_mut().undo(entry, by).unwrap();
                    assert_eq!(undo.undoes, Some(entry));
                }
                ["lose_reply_and_reopen", _] => {
                    phone.wire.set_offline(false);
                    phone.wire.lose_answers(&[SendBundle::PATH]);
                    assert_eq!(phone.dev().sync().unwrap().stopped, Some(Stop::Offline));
                    phone.wire.lose_answers(&[]);
                    phone.restart();
                }
                ["sync", _] => {
                    phone.wire.set_offline(false);
                    assert_eq!(phone.dev().sync().unwrap().stopped, None);
                }
                _ => panic!("unknown grocery action at {checkpoint}"),
            }
        }
        let actual = json!({
            "Sam": observe(&mut sam, &authors),
            "Jo": observe(&mut jo, &authors),
        });
        assert_eq!(actual, step["expect"], "grocery mismatch at {checkpoint}");
    }
    assert!(common::same(&mut [&mut sam, &mut jo]));
}

#[test]
fn shared_scenario() {
    replay(&scenario());
}

#[test]
fn missing_actions_are_rejected() {
    for omissions in [&[3][..], &[6], &[3, 6]] {
        let mut steps = scenario();
        for &index in omissions {
            let actions = steps[index]["actions"].as_array_mut().unwrap();
            actions.retain(|a| a[0] != "retry_add");
        }
        assert!(!covers_retries_and_undo(&steps), "{omissions:?}");
    }
    let mut steps = scenario();
    steps.remove(4);
    assert!(!covers_retries_and_undo(&steps));
}

#[test]
#[should_panic(expected = "grocery mismatch at reopened without a reply")]
fn premature_acknowledgement_is_rejected() {
    let mut steps = scenario();
    steps[1]["expect"]["Sam"]["unsent"] = json!(0);
    replay(&steps);
}

#[test]
#[should_panic(expected = "grocery mismatch at retry after Undo")]
fn wrong_author_is_rejected() {
    let mut steps = scenario();
    steps.last_mut().unwrap()["expect"]["Jo"]["to_get"][0][1] = json!("Sam");
    replay(&steps);
}
