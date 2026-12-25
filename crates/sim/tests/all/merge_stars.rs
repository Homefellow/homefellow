//! ADR 010 through the real encrypted mailbox and backup paths.
use crate::common::{agree, family, sam_p, settle, t, ADDRESS};
use homefellow_core::chores::{NewChore, NewReward, EVERY_DAY};
use homefellow_core::{CopyState, SaveOptions, Store, Who, Write};
use homefellow_protocol::mailbox::{QueueSettings, DAY_MS};
use homefellow_protocol::{FullDate, Kind, RowId, MERGE_EARNINGS_RULES};
use homefellow_sim::Sim;

#[test]
fn a_held_merge_and_an_encrypted_backup_keep_the_exact_earning() {
    let mut sim = Sim::new(1010, 5);
    sim.initial_rules = 1;
    sim.queue.set_settings(Some(QueueSettings::default()));
    let (mut devices, words) = family(&mut sim, &[("jo", true)]);
    let mut jo = devices.pop().unwrap();
    let mut sam = devices.pop().unwrap();
    let from = RowId::random();
    let into = RowId::random();
    let who = Who::person(sam_p());
    let story: serde_json::Value =
        serde_json::from_str(include_str!("../../../../tools/harness/stars.json")).unwrap();
    let day = FullDate::parse(story["date"].as_str().unwrap()).unwrap();
    let amount = story["earned"].as_i64().unwrap();
    let balance = story["after_merge"].as_i64().unwrap();
    let family_total = story["family_after_merge"].as_i64().unwrap();
    assert_eq!((amount, balance, family_total), (3, 0, 3));
    let opts = SaveOptions::default();
    let s = sam.dev().store_mut();
    for child in [&from, &into] {
        s.save(
            who.clone(),
            Kind::Add,
            vec![
                Write::add_with_id(
                    "entity",
                    child.clone(),
                    [
                        ("type", t("person")),
                        ("name", t(story["child"].as_str().unwrap())),
                    ],
                ),
                Write::set("person", child.clone(), [("role", t("child"))]),
            ],
        )
        .unwrap();
    }
    let job = s
        .add_chore(
            &who,
            &NewChore {
                title: story["chore"].as_str().unwrap().into(),
                icon: None,
                days: EVERY_DAY,
                stars: amount,
                for_whom: vec![from.clone()],
            },
            &opts,
        )
        .unwrap()
        .id;
    let earned = s
        .tick_chore(&who, &job, &from, day, &opts)
        .unwrap()
        .entry
        .unwrap();
    let goal = s
        .add_reward(
            &who,
            &NewReward {
                title: story["reward"].as_str().unwrap().into(),
                icon: None,
                stars: amount,
                child: Some(from.clone()),
            },
            &opts,
        )
        .unwrap()
        .id;
    s.give_reward(&who, &goal, day, &opts).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    sam.upgrade(MERGE_EARNINGS_RULES);
    let delivery = SaveOptions::token("merge-nora");
    let edit = sam
        .dev()
        .store_mut()
        .merge_people(&sam_p(), &from, &into, &delivery)
        .unwrap()
        .entry
        .unwrap();
    sam.restart();
    let receipt = sam
        .dev()
        .store_mut()
        .merge_people(&sam_p(), &from, &into, &delivery)
        .unwrap();
    assert!(receipt.repeated);
    assert_eq!(receipt.entry, Some(edit));
    let saved = sam.dev().store().entry(&edit).unwrap().unwrap();
    assert_eq!(saved.needs, MERGE_EARNINGS_RULES);
    let check = |s: &Store, id: &RowId, tick, family| {
        let chart = s.chores_on(day).unwrap();
        let child = chart.children.iter().find(|c| c.child == *id).unwrap();
        assert_eq!(child.stars, balance);
        let reward = child.goal.as_ref().unwrap();
        assert_eq!(reward.reward, goal);
        assert_eq!(reward.have, balance);
        assert_eq!(child.chores[0].done.as_ref().unwrap().entry, tick);
        assert_eq!(s.stars().unwrap().1, family);
    };
    settle(&mut [&mut sam, &mut jo]);
    jo.restart();
    let old = jo.dev().store();
    assert_eq!(old.held_count().unwrap(), 1);
    assert!(old.entry(&edit).unwrap().is_none());
    check(old, &from, earned, family_total);
    jo.upgrade(MERGE_EARNINGS_RULES);
    let upgraded = jo.dev().store();
    assert_eq!(upgraded.held_count().unwrap(), 0);
    assert_eq!(upgraded.entry(&edit).unwrap().as_ref(), Some(&saved));
    check(upgraded, &into, edit, family_total);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);

    // Remove acknowledged history from the test mailbox. Only the encrypted
    // backup can now supply this edit to the replacement phone.
    let backup = sim.dir().join("chores.hfbackup");
    jo.dev().write_backup(&backup).unwrap();
    sim.queue.prune();
    sim.advance(4 * DAY_MS);
    sim.queue.prune();
    let mut replacement = sim.device("replacement");
    replacement
        .dev()
        .recover(ADDRESS, &words, "Sam's new phone", Some(sam_p()).into())
        .unwrap();
    assert!(replacement.dev().store().entry(&earned).unwrap().is_none());
    let loaded = replacement
        .dev()
        .load_backup(&backup, Some(&words))
        .unwrap();
    assert_eq!(loaded.state, CopyState::Filled);
    assert_eq!(replacement.dev().store().held_count().unwrap(), 1);
    check(replacement.dev().store(), &from, earned, family_total);
    replacement.upgrade(MERGE_EARNINGS_RULES);
    let again = replacement
        .dev()
        .load_backup(&backup, Some(&words))
        .unwrap();
    assert_eq!(again.added, 0);
    replacement.restart();
    let recovered = replacement.dev().store();
    assert_eq!(recovered.entry(&edit).unwrap().as_ref(), Some(&saved));
    check(recovered, &into, edit, family_total);
    let rebuilt = recovered.rebuild(sim.dir().join("rebuilt.sqlite")).unwrap();
    check(&rebuilt, &into, edit, family_total);
    replacement.dev().store_mut().undo(earned, sam_p()).unwrap();
    settle(&mut [&mut sam, &mut jo, &mut replacement]);
    agree(&mut [&mut sam, &mut jo, &mut replacement]);
    for d in [&mut sam, &mut jo, &mut replacement] {
        check(d.dev().store(), &into, edit, 0);
    }
}

#[test]
fn reserved_simulator_edits_stay_held_across_upgrade_and_backup() {
    use crate::common::{add_todo, jo_p, title};

    let mut sim = Sim::new(1011, 5);
    sim.initial_rules = 1;
    let (mut devices, words) = family(&mut sim, &[("jo", true), ("eli", true)]);
    let [sam, jo, eli] = &mut devices[..] else {
        unreachable!()
    };
    let todo = add_todo(sam, "Dishes");
    settle(&mut [sam, jo, eli]);
    // An older simulator could use any version through 1000.
    jo.upgrade(1000);
    eli.upgrade(MERGE_EARNINGS_RULES);
    eli.wire.set_offline(true);
    for version in [2, 1000] {
        jo.dev()
            .store_mut()
            .save_needing(
                Who::person(jo_p()),
                Kind::Edit,
                vec![Write::set(
                    "todo",
                    todo.clone(),
                    [("title", t(&version.to_string()))],
                )],
                version,
            )
            .unwrap();
    }
    settle(&mut [sam, jo]);
    assert_eq!(sam.dev().store().held_count().unwrap(), 2);
    sam.upgrade(MERGE_EARNINGS_RULES);
    let backup = sim.dir().join("reserved.hfbackup");
    jo.dev().write_backup(&backup).unwrap();
    eli.dev().load_backup(&backup, Some(&words)).unwrap();
    for d in [sam, eli] {
        d.restart();
        assert_eq!(d.dev().store().held_count().unwrap(), 2);
        assert_eq!(title(d, &todo).as_deref(), Some("Dishes"));
        assert!(matches!(
            d.dev().store_mut().save_needing(
                Who::person(sam_p()),
                Kind::Edit,
                vec![Write::set("todo", todo.clone(), [("title", t("Wrong"))])],
                2,
            ),
            Err(homefellow_core::CoreError::NeedsUnknownRules { .. })
        ));
    }
}
