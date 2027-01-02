//! Two people add groceries offline. Keep the setup fixed and shrink just the
//! order of deliveries, restarts and actions that follows a lost reply.

use crate::common::{family, jo_p, sam_p, settle};
use homefellow_core::{family_lists::groceries_id, SaveOptions, Stop, Who};
use homefellow_protocol::mailbox::{Request, SendBundle};
use homefellow_sim::{Sim, SimDevice};
use proptest::prelude::*;
use proptest::test_runner::{basic_result_cache, Config, RngSeed, TestError, TestRunner};
use std::cell::OnceCell;

// Sam uses lower case, Jo upper. Retry Add, restart, sync, Undo own, Undo other's.
const ACTIONS: &str = "aArRsSuUxX";

fn play(trace: &str) -> Result<(), &'static str> {
    let mut sim = Sim::new(1543, 1);
    let (mut phones, _) = family(&mut sim, &[("jo", true)]);
    let people = [sam_p(), jo_p()];
    let foods = ["Pears", "Milk"];
    let list = groceries_id();
    let add = |phone: &mut SimDevice, i: usize| {
        phone.dev().store_mut().add_list_items(
            &Who::person(people[i].clone()),
            &list,
            &[foods[i].into()],
            &SaveOptions::token(foods[i]),
        )
    };
    // Neither phone has seen the other's change. Both create Groceries.
    let mut original = Vec::new();
    for (i, phone) in phones.iter_mut().enumerate() {
        phone.wire.set_offline(true);
        let saved = add(phone, i).map_err(|_| "offline add refused")?;
        let entry = saved.entry.ok_or("offline add recorded no entry")?;
        original.push((saved.id, entry));
        phone.wire.set_offline(false);
    }
    phones[0].wire.lose_answers(&[SendBundle::PATH]);
    let lost = phones[0].dev().sync().map_err(|_| "lost reply failed")?;
    if lost.stopped != Some(Stop::Offline) {
        return Err("the sender did not notice the lost reply");
    }
    phones[0].wire.lose_answers(&[]);

    // Only an Undo by the original author can remove one of these two adds,
    // even when the Undo reaches a device before the entry it names.
    let mut present = [true; 2];
    for action in trace.chars() {
        let i = usize::from(action.is_ascii_uppercase());
        let phone = &mut phones[i];
        match action.to_ascii_lowercase() {
            'a' => {
                let retry = add(phone, i).map_err(|_| "retry refused")?;
                let (id, entry) = &original[i];
                if !retry.repeated || &retry.id != id || retry.entry != Some(*entry) {
                    return Err("retry did not return the original receipt");
                }
            }
            'r' => phone.restart(),
            's' => {
                let report = phone.dev().sync().map_err(|_| "sync failed")?;
                if report.stopped.is_some() {
                    return Err("sync stopped on a restored connection");
                }
            }
            'u' | 'x' => {
                let own = action.eq_ignore_ascii_case(&'u');
                let (_, target) = &original[if own { i } else { 1 - i }];
                phone
                    .dev()
                    .store_mut()
                    .undo(*target, people[i].clone())
                    .map_err(|_| "Undo refused")?;
                if own {
                    present[i] = false;
                }
            }
            _ => unreachable!(),
        }
    }

    let [sam, jo] = &mut phones[..] else {
        unreachable!()
    };
    settle(&mut [sam, jo]);
    for phone in [sam, jo] {
        let view = phone
            .dev()
            .store()
            .list(&list)
            .map_err(|_| "list read failed")?
            .ok_or("Groceries disappeared")?;
        let expected = present.iter().filter(|&&p| p).count();
        if !view.ticked.is_empty() || view.to_get.len() != expected {
            return Err("wrong item count after retry or Undo");
        }
        for (i, food) in foods.iter().enumerate() {
            let item = view.to_get.iter().find(|item| item.text == *food);
            if item.is_some() != present[i] {
                return Err("wrong item remained after Undo");
            }
            if let Some(item) = item {
                if item.added.as_ref().and_then(|a| a.person.as_ref()) != Some(&people[i]) {
                    return Err("wrong person credited");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn grocery_retries() {
    let cases = std::env::var_os("HF_GROCERY_CASES");
    if let Some(trace) = std::env::var_os("HF_GROCERY_TRACE") {
        assert!(
            cases.is_none(),
            "choose either HF_GROCERY_CASES or HF_GROCERY_TRACE"
        );
        let trace = trace.into_string().expect("HF_GROCERY_TRACE must be text");
        assert!(trace.chars().all(|c| ACTIONS.contains(c)), "unknown action");
        play(&trace).unwrap();
        return;
    }
    let cases = cases.map_or(8, |v| {
        v.to_str()
            .and_then(|s| s.parse().ok())
            .filter(|&n| n > 0)
            .expect("HF_GROCERY_CASES must be a positive integer")
    });
    let config = Config {
        cases,
        rng_seed: RngSeed::Fixed(1543),
        // Repeated short traces should not consume our case budget.
        result_cache: basic_result_cache,
        failure_persistence: None,
        ..Config::default()
    };
    let action = prop::sample::select(ACTIONS.chars().collect::<Vec<_>>()).no_shrink();
    let traces = prop::collection::vec(action, 0..=16)
        .prop_map(|actions| actions.into_iter().collect::<String>());
    // Proptest drops actions but cannot switch authors, rewrite an action, or
    // replace the original failure with a different rule that also fails.
    let first = OnceCell::new();
    let result = TestRunner::new(config).run(&traces, |trace| {
        if let Err(rule) = play(&trace) {
            if first.get_or_init(|| (rule, trace)).0 == rule {
                return Err(TestCaseError::fail(rule));
            }
        }
        Ok(())
    });
    match result {
        Ok(()) => (),
        Err(TestError::Fail(reason, trace)) => {
            let initial = first.get().map_or(&trace, |(_, original)| original);
            panic!(
                "{reason}, initial trace '{initial}'\nHF_GROCERY_TRACE='{trace}' cargo test --locked \
                 -p homefellow-sim --test all properties::grocery_retries -- --exact"
            );
        }
        Err(err) => panic!("{err}"),
    }
}
