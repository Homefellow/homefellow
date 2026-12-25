//! Shared lists, chores with stars, family screens, private things and person colours: devices converging,
//! replay, the refusals a child's device and a screen meet, and what a screen is never shown.

mod merge_stars;

use homefellow_protocol::{FullDate, Kind, RowId, Value};

use super::harness::{sam, World};
use crate::chores::{NewChore, NewReward, EVERY_DAY};
use crate::edits::Refusal;
use crate::family_lists::groceries_id;
use crate::family_screen::DeviceSettingsChange;
use crate::limits::Role;
use crate::{CoreError, SaveOptions, Who, Write};

const SAM: usize = 0;
const NORA_IPAD: usize = 1;
const SCREEN: usize = 2;
const JO: usize = 3;

fn nora() -> RowId {
    RowId::from_bytes([0x40; 16])
}
fn eli() -> RowId {
    RowId::from_bytes([0xe1; 16])
}
fn jo() -> RowId {
    RowId::from_bytes([0x70; 16])
}

fn day() -> FullDate {
    // A Wednesday.
    FullDate::parse("2026-12-02").unwrap()
}

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn refusal<T: std::fmt::Debug>(r: crate::Result<T>) -> Refusal {
    match r {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Each device records its own row, as joining does: Sam's and Jo's phones are grown-ups', Nora's iPad a
/// child's, and the kitchen iPad the household's, with no person.
fn own_row(w: &mut World, d: usize, adult: bool, person: Option<RowId>) {
    let me = RowId::from_bytes(*w.store(d).device_id().unwrap().as_bytes());
    let mut values = vec![
        ("name", Value::text(&format!("device {d}"))),
        ("adult", Value::Bool(adult)),
    ];
    if let Some(p) = &person {
        values.push(("person", Value::text(&p.to_text())));
    }
    let who = person.map_or(Who::actor("homefellow"), Who::person);
    w.store(d)
        .save_membership(
            who,
            Kind::Join,
            vec![Write::add_with_id("device", me, values)],
        )
        .unwrap();
}

/// The Riveras with a phone each for Sam and Jo, Nora's iPad and the kitchen screen, all in step.
fn riveras() -> World {
    let mut w = World::new(&[sam(), nora(), sam(), jo()]);
    let person = |id: RowId, name: &str, role: &str, born: Option<&str>| {
        let mut p = vec![("role", Value::text(role))];
        if let Some(b) = born {
            p.push(("birthday", Value::text(b)));
        }
        vec![
            Write::add_with_id(
                "entity",
                id.clone(),
                [("type", Value::text("person")), ("name", Value::text(name))],
            ),
            Write::set("person", id, p),
        ]
    };
    let mut writes = person(sam(), "Sam", "adult", None);
    writes.extend(person(jo(), "Jo", "adult", None));
    writes.extend(person(nora(), "Nora", "child", Some("2017-04-02")));
    writes.extend(person(eli(), "Eli", "child", Some("2020-06-11")));
    w.save(SAM, Kind::Add, writes);
    own_row(&mut w, SAM, true, Some(sam()));
    own_row(&mut w, JO, true, Some(jo()));
    own_row(&mut w, NORA_IPAD, false, Some(nora()));
    // The kitchen iPad joined as the household's (its own flag, as joining keeps it), and Sam's phone, which scanned
    // it, says so for everyone.
    own_row(&mut w, SCREEN, false, None);
    w.store(SCREEN)
        .local_set(crate::limits::SHARED_SETTING, "1")
        .unwrap();
    let kitchen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    w.store(SAM)
        .set_device_settings(
            &Who::person(sam()),
            &kitchen,
            &DeviceSettingsChange {
                shared: Some(true),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    w
}

fn phone(w: &World, d: usize) -> Who {
    Who::person(w.devices[d].person.clone())
}

fn screen_who(by: Option<RowId>) -> Who {
    Who {
        by,
        actor: Some("screen".into()),
    }
}

fn chore(w: &mut World, title: &str, stars: i64, kids: Vec<RowId>) -> RowId {
    let who = phone(w, SAM);
    w.store(SAM)
        .add_chore(
            &who,
            &NewChore {
                title: title.into(),
                icon: Some("bowl".into()),
                days: EVERY_DAY,
                stars,
                for_whom: kids,
            },
            &none(),
        )
        .unwrap()
        .id
}

#[test]
fn a_device_is_a_persons_or_the_households_and_its_layout_is_its_own() {
    let mut w = riveras();
    assert_eq!(w.store(SAM).role().unwrap(), Role::GrownUp);
    assert_eq!(w.store(NORA_IPAD).role().unwrap(), Role::Child);
    assert_eq!(w.store(SCREEN).role().unwrap(), Role::Shared);
    // Every device sees it as the household's, in the family-screen layout by default.
    let kitchen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    let s = w.store(JO).device_settings(&kitchen).unwrap();
    assert_eq!(
        (
            s.shared,
            s.family_screen,
            s.rests_after,
            s.night_from,
            s.night_to,
            s.chores,
            s.code_set
        ),
        (true, true, 5, 21 * 60, 6 * 60 + 30, true, false)
    );
    // Nora's iPad is hers; she turns its family-screen layout on, and it's still a child's.
    let ipad = RowId::from_bytes(*w.store(NORA_IPAD).device_id().unwrap().as_bytes());
    w.store(NORA_IPAD)
        .set_device_settings(
            &Who::person(nora()),
            &ipad,
            &DeviceSettingsChange {
                family_screen: Some(true),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    assert_eq!(w.store(NORA_IPAD).role().unwrap(), Role::Child);
    assert_eq!(
        refusal(w.store(NORA_IPAD).set_device_settings(
            &Who::person(nora()),
            &kitchen,
            &DeviceSettingsChange {
                family_screen: Some(false),
                ..Default::default()
            },
            &none()
        )),
        Refusal::ChildsDevice
    );
    // A grown-up turns the kitchen iPad into a person's later: it's no longer shared, and asks whose it is.
    w.sync();
    w.store(SAM)
        .set_device_settings(
            &Who::person(sam()),
            &kitchen,
            &DeviceSettingsChange {
                shared: Some(false),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    assert_eq!(w.store(SCREEN).role().unwrap(), Role::Child);
    // Nobody makes their own device shared, or a grown-up's.
    let sam_phone = RowId::from_bytes(*w.store(SAM).device_id().unwrap().as_bytes());
    assert!(matches!(
        refusal(w.store(JO).set_device_settings(
            &Who::person(jo()),
            &sam_phone,
            &DeviceSettingsChange {
                shared: Some(true),
                ..Default::default()
            },
            &none()
        )),
        Refusal::NotA { .. }
    ));
    w.assert_converged();
}

#[test]
fn two_people_adding_the_same_thing_make_one_item_and_different_things_both_stay() {
    let mut w = riveras();
    let (sam_who, jo_who) = (phone(&w, SAM), phone(&w, JO));
    // Offline, both add milk; Sam adds bread and Jo eggs.
    w.store(SAM)
        .add_list_items(
            &sam_who,
            &groceries_id(),
            &["Milk".into(), "Bread".into()],
            &none(),
        )
        .unwrap();
    w.store(JO)
        .add_list_items(
            &jo_who,
            &groceries_id(),
            &["milk".into(), "Eggs".into()],
            &none(),
        )
        .unwrap();
    w.store(SCREEN)
        .add_list_items(
            &screen_who(None),
            &groceries_id(),
            &["Apples".into()],
            &none(),
        )
        .unwrap();
    w.sync();
    w.assert_converged();
    let list = w.store(SAM).list(&groceries_id()).unwrap().unwrap();
    let mut words: Vec<String> = list.to_get.iter().map(|i| i.text.to_lowercase()).collect();
    words.sort();
    assert_eq!(words, ["apples", "bread", "eggs", "milk"]);
    // The screen's own add says so, and belongs to no one.
    let apples = list.to_get.iter().find(|i| i.text == "Apples").unwrap();
    let added = apples.added.as_ref().unwrap();
    assert_eq!((added.person.clone(), added.screen.is_some()), (None, true));
    // Groceries comes first, made once.
    assert_eq!(w.store(JO).lists().unwrap()[0].id, groceries_id());
    assert_eq!(w.store(JO).rows("list", false).unwrap().len(), 1);
}

#[test]
fn ticked_items_fold_away_and_come_back_as_chips() {
    let mut w = riveras();
    let who = phone(&w, SAM);
    let s = w.store(SAM);
    let milk = s
        .add_list_items(&who, &groceries_id(), &["Milk".into()], &none())
        .unwrap()
        .id;
    s.add_list_items(&who, &groceries_id(), &["Bread".into()], &none())
        .unwrap();
    s.tick_list_item(&who, &milk, true, &none()).unwrap();
    let l = s.list(&groceries_id()).unwrap().unwrap();
    assert_eq!(
        (l.to_get.len(), l.ticked.len(), l.chips.clone()),
        (1, 1, vec!["Milk".to_owned()])
    );
    assert!(l.suggestions.is_empty());
    // Cleared, it's still a chip; tapped, it's back, as first written.
    s.clear_ticked(&who, &groceries_id(), &none()).unwrap();
    let cleared = s.list(&groceries_id()).unwrap().unwrap();
    assert_eq!(cleared.chips, ["Milk"]);
    assert_eq!(cleared.suggestions, ["Milk"]);
    s.add_list_items(&who, &groceries_id(), &["MILK".into()], &none())
        .unwrap();
    let l = s.list(&groceries_id()).unwrap().unwrap();
    assert!(l.chips.is_empty());
    assert!(l.suggestions.is_empty());
    assert!(l.to_get.iter().any(|i| i.text == "Milk"));
}

#[test]
fn add_again_keeps_six_in_history_order_and_matches_by_the_item_key() {
    let mut w = riveras();
    let who = phone(&w, SAM);
    let s = w.store(SAM);
    let list = groceries_id();
    for word in [
        "Tea", "Oil", "Rice", "Limes", "Fish", "Flour", "Eggs", "Bread", "MilK",
    ] {
        let item = s
            .add_list_items(&who, &list, &[word.into()], &none())
            .unwrap();
        s.tick_list_item(&who, &item.id, true, &none()).unwrap();
    }
    assert!(s.list(&list).unwrap().unwrap().suggestions.is_empty());
    s.clear_ticked(&who, &list, &none()).unwrap();
    let milk = s
        .add_list_items(&who, &list, &[" ＭİＬＫ ".into()], &none())
        .unwrap();
    let shown = s.list(&list).unwrap().unwrap();
    assert_eq!(shown.to_get[0].text, "MilK");
    assert_eq!(
        shown.suggestions,
        ["Bread", "Eggs", "Flour", "Fish", "Limes", "Rice"]
    );
    s.tick_list_item(&who, &milk.id, true, &none()).unwrap();
    let checked = s.list(&list).unwrap().unwrap();
    assert_eq!(checked.chips[0], "MilK");
    assert_eq!(checked.suggestions, shown.suggestions);
    s.clear_ticked(&who, &list, &none()).unwrap();
    assert_eq!(s.list(&list).unwrap().unwrap().suggestions[0], "MilK");
}

#[test]
fn two_children_ticking_at_once_and_the_same_tick_twice_count_once() {
    let mut w = riveras();
    let bed = chore(&mut w, "Make your bed", 1, vec![nora(), eli()]);
    let dish = chore(&mut w, "Empty the dishwasher", 2, vec![nora()]);
    w.sync();
    // Nora on her iPad and Eli on the screen tick at the same moment; Jo ticks Nora's dishwasher for her while
    // Nora ticks it too.
    w.store(NORA_IPAD)
        .tick_chore(&Who::person(nora()), &bed, &nora(), day(), &none())
        .unwrap();
    w.store(SCREEN)
        .tick_chore(&screen_who(Some(eli())), &bed, &eli(), day(), &none())
        .unwrap();
    let jo_who = phone(&w, JO);
    w.store(JO)
        .tick_chore(&jo_who, &dish, &nora(), day(), &none())
        .unwrap();
    w.store(NORA_IPAD)
        .tick_chore(&Who::person(nora()), &dish, &nora(), day(), &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    let chart = w.store(SAM).chores_on(day()).unwrap();
    let stars: Vec<(String, i64, usize)> = chart
        .children
        .iter()
        .map(|c| (c.name.clone(), c.stars, c.left))
        .collect();
    assert_eq!(stars, [("Nora".to_owned(), 3, 0), ("Eli".to_owned(), 1, 0)]);
    assert_eq!(
        chart.children[1].chores[0]
            .done
            .as_ref()
            .unwrap()
            .screen
            .as_deref(),
        Some("device 2")
    );
}

#[test]
fn a_grown_up_taking_a_star_back_while_a_child_ticks_settles_the_same_everywhere() {
    for later_is_the_child in [false, true] {
        let mut w = riveras();
        let bed = chore(&mut w, "Make your bed", 1, vec![nora()]);
        w.sync();
        w.store(NORA_IPAD)
            .tick_chore(&Who::person(nora()), &bed, &nora(), day(), &none())
            .unwrap();
        w.sync();
        let tick = crate::schema::made_from(
            "chores_done",
            &[&bed.to_text(), &nora().to_text(), &day().to_text()],
        );
        // Offline: Sam takes it back; Nora, not knowing, ticks again (her iPad still shows it ticked, so she
        // un-ticks with Undo and ticks: here, the add arriving after or before Sam's take-back).
        let who = phone(&w, SAM);
        if later_is_the_child {
            w.store(SAM).take_back_star(&who, &tick, &none()).unwrap();
            w.advance(1000);
            w.store(NORA_IPAD)
                .save(
                    Who::person(nora()),
                    Kind::Done,
                    vec![Write::add_with_id(
                        "chores_done",
                        tick.clone(),
                        [
                            ("chore", Value::from(&bed)),
                            ("child", Value::from(&nora())),
                            ("on", Value::text(&day().to_text())),
                            ("stars", Value::Number(1)),
                        ],
                    )],
                )
                .unwrap();
        } else {
            w.store(NORA_IPAD)
                .save(
                    Who::person(nora()),
                    Kind::Done,
                    vec![Write::add_with_id(
                        "chores_done",
                        tick.clone(),
                        [
                            ("chore", Value::from(&bed)),
                            ("child", Value::from(&nora())),
                            ("on", Value::text(&day().to_text())),
                            ("stars", Value::Number(1)),
                        ],
                    )],
                )
                .unwrap();
            w.advance(1000);
            w.store(SAM).take_back_star(&who, &tick, &none()).unwrap();
        }
        w.sync();
        w.assert_converged();
        let stars = w.store(JO).chores_on(day()).unwrap().children[0].stars;
        assert_eq!(
            stars,
            if later_is_the_child { 1 } else { 0 },
            "the later change wins"
        );
    }
}

#[test]
fn stars_count_for_the_child_and_the_family_and_reset_when_each_is_given() {
    let mut w = riveras();
    let who = phone(&w, SAM);
    let feed = chore(&mut w, "Feed Biscuit", 2, vec![nora(), eli()]);
    let movie = w
        .store(SAM)
        .add_reward(
            &who,
            &NewReward {
                title: "Movie night".into(),
                icon: Some("film".into()),
                stars: 4,
                child: Some(nora()),
            },
            &none(),
        )
        .unwrap()
        .id;
    let pancakes = w
        .store(SAM)
        .add_reward(
            &who,
            &NewReward {
                title: "Pancake Saturday".into(),
                icon: None,
                stars: 6,
                child: None,
            },
            &none(),
        )
        .unwrap()
        .id;
    for (k, d) in [
        (nora(), "2026-12-01"),
        (nora(), "2026-12-02"),
        (eli(), "2026-12-02"),
    ] {
        w.store(SAM)
            .tick_chore(&who, &feed, &k, FullDate::parse(d).unwrap(), &none())
            .unwrap();
    }
    let chart = w.store(SAM).chores_on(day()).unwrap();
    let nora_goal = chart.children[0].goal.clone().unwrap();
    assert_eq!((nora_goal.have, nora_goal.reached), (4, true));
    let family = chart.family.clone().unwrap();
    assert_eq!((family.have, family.reached), (6, true));
    // Nora's movie night is given: her own count starts again; the family's doesn't.
    w.store(SAM)
        .give_reward(&who, &movie, day(), &none())
        .unwrap();
    let chart = w.store(SAM).chores_on(day()).unwrap();
    assert_eq!(
        (
            chart.children[0].stars,
            chart.children[1].stars,
            chart.family.as_ref().unwrap().have
        ),
        (0, 2, 6)
    );
    // Pancakes are given: the family's starts again; Eli keeps his.
    w.store(SAM)
        .give_reward(&who, &pancakes, day(), &none())
        .unwrap();
    let chart = w.store(SAM).chores_on(day()).unwrap();
    assert_eq!(
        (
            chart.children[0].stars,
            chart.children[1].stars,
            chart.family.as_ref().unwrap().have
        ),
        (0, 2, 0)
    );
    // Two grown-ups marking the same reward given the same day make one row.
    w.sync();
    let jo_who = phone(&w, JO);
    w.store(JO)
        .give_reward(&jo_who, &movie, day(), &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(w.store(SAM).rows("chores_given", false).unwrap().len(), 2);
}

#[test]
fn a_childs_device_can_answer_household_questions_but_not_change_settings() {
    use crate::{Field, HouseholdChange};
    let mut w = riveras();
    let initial = HouseholdChange {
        name: Field::Set("The Riveras".into()),
        time_zone: Field::Set("America/Chicago".into()),
        week_starts: Field::Set("sunday".into()),
        ..Default::default()
    };
    w.store(SAM)
        .set_household(&sam(), &initial, &none())
        .unwrap();
    w.sync();
    let child = w.store(NORA_IPAD);
    let before = child.household().unwrap().unwrap();
    for change in [
        HouseholdChange {
            name: Field::Set("The Riveras at home".into()),
            ..Default::default()
        },
        HouseholdChange {
            address: Field::Clear,
            ..Default::default()
        },
        HouseholdChange {
            time_zone: Field::Set("America/Phoenix".into()),
            ..Default::default()
        },
        HouseholdChange {
            week_starts: Field::Set("monday".into()),
            ..Default::default()
        },
        HouseholdChange {
            weather_unit: Field::Set("c".into()),
            ..Default::default()
        },
        HouseholdChange {
            weather_place: Field::Clear,
            weather_lon: Field::Clear,
            weather_lat: Field::Clear,
            ..Default::default()
        },
    ] {
        let mixed = HouseholdChange {
            vehicles_list: Field::Set("complete".into()),
            ..change
        };
        assert_eq!(
            refusal(child.set_household(&nora(), &mixed, &none())),
            Refusal::ChildsDevice
        );
        assert_eq!(child.household().unwrap().unwrap(), before);
    }

    // The lower-level save door enforces this for every caller, including a grouped save.
    let edits = vec![Write::set(
        "household",
        RowId::HOUSEHOLD,
        [
            ("people_list", Value::text("complete")),
            ("weather_unit", Value::text("c")),
        ],
    )];
    assert_eq!(
        refusal(child.save(Who::person(nora()), Kind::Edit, edits)),
        Refusal::ChildsDevice
    );
    let answered = child
        .set_household(
            &nora(),
            &HouseholdChange {
                people_list: Field::Set("complete".into()),
                animals_list: Field::Set("none".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let after = child.household().unwrap().unwrap();
    assert_eq!(after.people_list, "complete");
    assert_eq!(after.animals_list, "none");
    assert_eq!(after.vehicles_list, "unknown");
    child.undo(answered.entry.unwrap(), nora()).unwrap();
    assert_eq!(child.household().unwrap().unwrap(), before);
    w.sync();
    w.assert_converged();
}

#[test]
fn a_childs_device_ticks_and_adds_but_sets_nothing() {
    let mut w = riveras();
    let feed = chore(&mut w, "Feed Biscuit", 1, vec![nora()]);
    let sam_who = phone(&w, SAM);
    let reward = w
        .store(SAM)
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Movie night".into(),
                icon: None,
                stars: 20,
                child: Some(nora()),
            },
            &none(),
        )
        .unwrap()
        .id;
    w.sync();
    let me = Who::person(nora());
    let k = w.store(NORA_IPAD);
    let item = k
        .add_list_items(&me, &groceries_id(), &["Bananas".into()], &none())
        .unwrap()
        .id;
    k.tick_list_item(&me, &item, true, &none()).unwrap();
    let tick = k
        .tick_chore(&me, &feed, &nora(), day(), &none())
        .unwrap()
        .id;
    let new = NewChore {
        title: "Tidy".into(),
        icon: None,
        days: EVERY_DAY,
        stars: 1,
        for_whom: vec![nora()],
    };
    assert_eq!(
        refusal(k.add_chore(&me, &new, &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(k.take_back_star(&me, &tick, &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(k.give_reward(&me, &reward, day(), &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(k.add_reward(
            &me,
            &NewReward {
                title: "Toy".into(),
                icon: None,
                stars: 5,
                child: Some(nora())
            },
            &none()
        )),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(k.remove_list_item(&me, &item, &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(k.add_list(&me, "Packing", None, &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(k.change_list(&me, &groceries_id(), Some("Shop"), None, &none())),
        Refusal::ChildsDevice
    );
    assert_eq!(
        refusal(k.edit_list_item(&me, &item, "Plantains", &none())),
        Refusal::ChildsDevice
    );
    // A chore that isn't hers can't be ticked as hers; undoing her own tick is hers to do.
    let undo = k
        .tick_chore(
            &me,
            &feed,
            &nora(),
            FullDate::parse("2026-12-03").unwrap(),
            &none(),
        )
        .unwrap()
        .entry
        .unwrap();
    k.undo(undo, nora()).unwrap();
    let piano = chore(&mut w, "Practise piano", 2, vec![eli()]);
    w.sync();
    assert!(matches!(
        refusal(
            w.store(NORA_IPAD)
                .tick_chore(&me, &piano, &nora(), day(), &none())
        ),
        Refusal::NotA { .. }
    ));
    assert_eq!(
        w.store(NORA_IPAD).chores_on(day()).unwrap().children[0].stars,
        1
    );
}

#[test]
fn a_screen_ticks_adds_and_says_who_did_it_and_refuses_the_rest() {
    let mut w = riveras();
    let feed = chore(&mut w, "Feed Biscuit", 1, vec![nora()]);
    let sam_who = phone(&w, SAM);
    let bins = w
        .store(SAM)
        .add_todo(
            &sam(),
            &crate::NewTodo {
                private: false,
                title: "Take the bins out".into(),
                who: None,
                note: None,
                about: vec![],
                timing: Default::default(),
                shows_before: None,
                last_done: None,
            },
            &none(),
        )
        .unwrap()
        .id;
    let reward = w
        .store(SAM)
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Movie night".into(),
                icon: None,
                stars: 1,
                child: Some(nora()),
            },
            &none(),
        )
        .unwrap()
        .id;
    let screen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    w.store(SAM)
        .set_device_settings(
            &sam_who,
            &screen,
            &DeviceSettingsChange {
                name: Some("The kitchen screen".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.store(SAM)
        .set_screen_code(&sam_who, &screen, Some("2468"), &none())
        .unwrap();
    w.sync();
    let s = w.store(SCREEN);
    let item = s
        .add_list_items(
            &screen_who(None),
            &groceries_id(),
            &["Apples".into()],
            &none(),
        )
        .unwrap()
        .id;
    s.tick_list_item(&screen_who(None), &item, true, &none())
        .unwrap();
    s.tick(&jo(), &bins, day(), Some(&jo()), &none()).unwrap();
    let ticked = s
        .tick_chore(&screen_who(Some(nora())), &feed, &nora(), day(), &none())
        .unwrap();
    let tick = ticked.id.clone();
    // Only a phone does these.
    assert_eq!(
        refusal(s.remove_list_item(&screen_who(None), &item, &none())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(s.change_list(
            &screen_who(None),
            &groceries_id(),
            Some("Shop"),
            None,
            &none()
        )),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(s.add_todo(
            &jo(),
            &crate::NewTodo {
                private: false,
                title: "Sneak".into(),
                who: None,
                note: None,
                about: vec![],
                timing: Default::default(),
                shows_before: None,
                last_done: None
            },
            &none()
        )),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(s.set_colour(&screen_who(None), &nora(), Some("red"), &none())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(s.set_device_settings(
            &screen_who(None),
            &RowId::random(),
            &DeviceSettingsChange {
                family_screen: Some(false),
                ..Default::default()
            },
            &none()
        )),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(s.take_back_star(&screen_who(None), &tick, &none())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(s.give_reward(&screen_who(None), &reward, day(), &none())),
        Refusal::NotOnAScreen
    );
    assert_eq!(
        refusal(s.undo(ticked.entry.unwrap(), nora())),
        Refusal::NotOnAScreen
    );
    // The screen's door refuses a raw write as its typed functions do.
    let raw = s.save(
        screen_who(None),
        Kind::Add,
        vec![Write::add("todo", [("title", Value::text("Raw"))])],
    );
    assert!(matches!(
        raw,
        Err(CoreError::Refused(Refusal::NotOnAScreen))
    ));
    // The home's pages, notes and search aren't read on a screen.
    assert_eq!(refusal(s.notes(&nora())), Refusal::NotOnAScreen);
    assert_eq!(refusal(s.find("Nora", 5)), Refusal::NotOnAScreen);
    // With the grown-ups' code: a wrong one, then the right one.
    assert_eq!(
        refusal(s.take_back_star_with_code("1111", &tick, &none())),
        Refusal::WrongCode
    );
    s.take_back_star_with_code("2468", &tick, &none()).unwrap();
    s.tick_chore(&screen_who(Some(nora())), &feed, &nora(), day(), &none())
        .unwrap();
    s.give_reward_with_code("2468", &reward, day(), &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(w.store(SAM).chores_on(day()).unwrap().children[0].stars, 0);
}

#[test]
fn too_many_wrong_codes_make_the_screen_wait() {
    let mut w = riveras();
    let screen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    let who = phone(&w, SAM);
    w.store(SAM)
        .set_screen_code(&who, &screen, Some("2468"), &none())
        .unwrap();
    w.sync();
    for _ in 0..4 {
        assert_eq!(
            refusal(w.store(SCREEN).check_screen_code("0000")),
            Refusal::WrongCode
        );
    }
    assert_eq!(
        refusal(w.store(SCREEN).check_screen_code("0000")),
        Refusal::CodeWait { seconds: 60 }
    );
    assert_eq!(
        refusal(w.store(SCREEN).check_screen_code("2468")),
        Refusal::CodeWait { seconds: 60 }
    );
    w.advance(61_000);
    w.store(SCREEN).check_screen_code("2468").unwrap();
    // Codes are four digits; the hash is never the code.
    assert_eq!(
        refusal(
            w.store(SAM)
                .set_screen_code(&who, &screen, Some("12345"), &none())
        ),
        Refusal::OutOfRange { field: "code" }
    );
    let kept = w
        .store(SAM)
        .row("device_settings", &screen)
        .unwrap()
        .unwrap();
    assert!(!kept.get("code").as_text().unwrap().contains("2468"));
}

#[test]
fn a_screen_takes_back_only_what_it_did_a_moment_ago() {
    let mut w = riveras();
    let feed = chore(&mut w, "Feed Biscuit", 1, vec![nora()]);
    w.sync();
    let s = w.store(SCREEN);
    let added = s
        .add_list_items(
            &screen_who(None),
            &groceries_id(),
            &["Apples".into()],
            &none(),
        )
        .unwrap();
    let ticked = s
        .tick_chore(&screen_who(Some(nora())), &feed, &nora(), day(), &none())
        .unwrap();
    s.undo_on_screen(&added.entry.unwrap(), &none()).unwrap();
    assert!(s.list(&groceries_id()).unwrap().unwrap().to_get.is_empty());
    w.advance(11_000);
    let s = w.store(SCREEN);
    assert_eq!(
        refusal(s.undo_on_screen(&ticked.entry.unwrap(), &none())),
        Refusal::TooLateToUndo
    );
    assert_eq!(s.chores_on(day()).unwrap().children[0].stars, 1);
}

#[test]
fn a_screen_is_never_shown_what_is_private_or_more_than_a_phone_shares() {
    let mut w = riveras();
    let jo_who = phone(&w, JO);
    let private = w
        .store(JO)
        .add_todo(
            &jo(),
            &crate::NewTodo {
                private: false,
                title: "Call Dr. Osei about the results".into(),
                who: Some(jo()),
                note: None,
                about: vec![],
                timing: crate::Timing::On { due: day() },
                shows_before: None,
                last_done: None,
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(JO)
        .set_private(&jo_who, "todo", &private, true, &none())
        .unwrap();
    w.store(JO)
        .add_todo(
            &jo(),
            &crate::NewTodo {
                private: false,
                title: "Sign Nora's form".into(),
                who: None,
                note: None,
                about: vec![],
                timing: crate::Timing::On { due: day() },
                shows_before: None,
                last_done: None,
            },
            &none(),
        )
        .unwrap();
    w.sync();
    let titles = |w: &mut World, d: usize| -> Vec<String> {
        let s = w.store(d);
        let events = crate::due::StoredEvents(s);
        s.today_for_household(day(), &events)
            .unwrap()
            .into_iter()
            .map(|t| t.title)
            .collect()
    };
    assert_eq!(titles(&mut w, JO).len(), 2);
    assert_eq!(titles(&mut w, SCREEN), ["Sign Nora's form"]);
    // A phone still sees it, and it's private to the screen only.
    assert_eq!(titles(&mut w, NORA_IPAD).len(), 2);
}

#[test]
fn everyone_has_a_colour_in_the_order_they_were_added_and_a_picked_one_is_kept() {
    let mut w = riveras();
    let c = w.store(JO).colours().unwrap();
    let got: Vec<&str> = [sam(), jo(), nora(), eli()]
        .iter()
        .map(|p| c[p].colour)
        .collect();
    // Added in one entry, they're in id order: Nora (0x40), Sam (0x5a), Jo (0x70), Eli (0xe1).
    assert_eq!(got, ["violet", "orange", "teal", "blue"]);
    let who = phone(&w, SAM);
    w.store(SAM)
        .set_colour(&who, &nora(), Some("violet"), &none())
        .unwrap();
    assert!(matches!(
        w.store(SAM)
            .set_colour(&who, &nora(), Some("ultraviolet"), &none()),
        Err(CoreError::UnknownWord { .. })
    ));
    w.sync();
    let c = w.store(NORA_IPAD).colours().unwrap();
    assert_eq!((c[&nora()].colour, c[&nora()].picked), ("violet", true));
    let mut all: Vec<&str> = c.values().map(|c| c.colour).collect();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 4, "no two share a colour");
    w.assert_converged();
}

#[test]
fn a_store_from_the_build_before_lists_opens_with_them_filled_from_its_record() {
    let dir = super::harness::test_dir();
    let path = dir.path().join("old.sqlite");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/before-lists.sqlite"
        ),
        &path,
    )
    .unwrap();
    let opened = crate::Store::open(&path, crate::StoreOptions::default()).unwrap();
    let list = opened
        .list(&RowId::from_bytes([0x61; 16]))
        .unwrap()
        .expect("the list, from the record");
    assert_eq!(list.name, "Groceries");
    assert_eq!(
        list.to_get
            .iter()
            .map(|i| i.text.as_str())
            .collect::<Vec<_>>(),
        ["Apples"]
    );
    assert_eq!(list.ticked.len(), 1);
    assert_eq!(opened.rows("chores_done", false).unwrap().len(), 1);
    let snap = opened.snapshot().unwrap();
    let rebuilt = opened
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap()
        .snapshot()
        .unwrap();
    assert!(
        snap == rebuilt,
        "differs from a rebuild of its own record in {:?}",
        snap.differences(&rebuilt)
    );
    drop(opened);
    let again = crate::Store::open(&path, crate::StoreOptions::default()).unwrap();
    assert!(again.snapshot().unwrap() == snap);
}

#[test]
fn replaying_a_busy_week_gives_the_same_state_in_any_order() {
    let mut w = riveras();
    let who = phone(&w, SAM);
    let feed = chore(&mut w, "Feed Biscuit", 1, vec![nora(), eli()]);
    w.store(SAM)
        .add_reward(
            &who,
            &NewReward {
                title: "Movie night".into(),
                icon: None,
                stars: 10,
                child: None,
            },
            &none(),
        )
        .unwrap();
    w.sync();
    for (i, d) in ["2026-11-30", "2026-12-01", "2026-12-02"]
        .iter()
        .enumerate()
    {
        let on = FullDate::parse(d).unwrap();
        w.store(NORA_IPAD)
            .tick_chore(&Who::person(nora()), &feed, &nora(), on, &none())
            .unwrap();
        w.store(SCREEN)
            .tick_chore(&screen_who(Some(eli())), &feed, &eli(), on, &none())
            .unwrap();
        w.store(SCREEN)
            .add_list_items(
                &screen_who(None),
                &groceries_id(),
                &[format!("Thing {i}")],
                &none(),
            )
            .unwrap();
        let jo_who = phone(&w, JO);
        w.store(JO)
            .add_list_items(
                &jo_who,
                &groceries_id(),
                &[format!("Thing {i}"), "Milk".into()],
                &none(),
            )
            .unwrap();
        w.advance(3_600_000);
    }
    for d in 0..4 {
        w.send(d);
    }
    // A fifth device takes everything in reverse.
    let late = w.add_device(sam(), 1);
    let mut all = w.mailbox.clone();
    all.reverse();
    super::harness::deliver(&mut w.devices[late].store, &all);
    for d in 0..4 {
        w.collect(d);
    }
    w.assert_converged();
    assert_eq!(
        w.store(late).chores_on(day()).unwrap().family.unwrap().have,
        6
    );
}

#[test]
fn a_shared_busy_calendar_is_its_sending_phones_persons_busy_time() {
    let mut w = riveras();
    let jo_phone = RowId::from_bytes(*w.store(JO).device_id().unwrap().as_bytes());
    let cal = RowId::random();
    let time = crate::group([
        ("starts", Value::text("2026-12-02T13:00")),
        ("ends", Value::text("2026-12-02T14:00")),
        ("all_day", Value::Bool(false)),
        ("time_zone", Value::text("America/Chicago")),
        ("repeats", Value::Null),
    ]);
    w.save(
        JO,
        Kind::Add,
        vec![
            Write::add_with_id(
                "calendar",
                cal.clone(),
                [
                    ("name", Value::text("Work")),
                    ("sent_by", Value::from(&jo_phone)),
                    ("shown_as", Value::text("busy_only")),
                ],
            ),
            Write::add(
                "event",
                [
                    ("title", Value::text("Board meeting")),
                    ("time", time),
                    ("calendar", Value::from(&cal)),
                ],
            ),
        ],
    );
    w.sync();
    let from = homefellow_protocol::Moment::parse("2026-12-02T00:00:00.000Z").unwrap();
    let to = homefellow_protocol::Moment::parse("2026-12-03T12:00:00.000Z").unwrap();
    let a = w
        .store(SAM)
        .agenda(from, to, &crate::AgendaOptions::default())
        .unwrap();
    let c = a.items[0].calendar.clone().unwrap();
    // Nobody said whose it is: shared. Its busy times are Jo's, whose phone sends it.
    assert!(c.busy_only && c.whose.is_none() && a.items[0].title.is_none());
    assert_eq!(
        c.busy_owner.as_ref().and_then(|w| w.name.as_deref()),
        Some("Jo")
    );
    // With nobody said on the event, the busy time is filed under the person it names: "Jo is busy" is Jo's.
    assert_eq!(
        (
            a.items[0]
                .for_whom
                .iter()
                .map(|w| w.name.as_deref())
                .collect::<Vec<_>>(),
            a.items[0].for_whom_from_calendar
        ),
        (vec![Some("Jo")], true)
    );
}

#[test]
fn a_store_from_the_build_where_a_screen_was_a_kind_opens_with_shared_devices_from_its_record() {
    let dir = super::harness::test_dir();
    let path = dir.path().join("old.sqlite");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/before-devices.sqlite"
        ),
        &path,
    )
    .unwrap();
    let opened = crate::Store::open(&path, crate::StoreOptions::default()).unwrap();
    let kitchen = opened
        .device_settings(&RowId::from_bytes([0x03; 16]))
        .unwrap();
    assert_eq!(
        (
            kitchen.shared,
            kitchen.name.as_str(),
            kitchen.family_screen,
            kitchen.code_set,
            kitchen.night_from
        ),
        (true, "The kitchen screen", true, true, 21 * 60)
    );
    assert_eq!(
        kitchen
            .calendars
            .iter()
            .map(|c| c.shown_as.as_str())
            .collect::<Vec<_>>(),
        ["busy_only"]
    );
    let ipad = opened
        .device_settings(&RowId::from_bytes([0x02; 16]))
        .unwrap();
    assert_eq!((ipad.shared, ipad.family_screen), (false, true));
    let snap = opened.snapshot().unwrap();
    let rebuilt = opened
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap()
        .snapshot()
        .unwrap();
    assert!(
        snap == rebuilt,
        "differs from a rebuild of its own record in {:?}",
        snap.differences(&rebuilt)
    );
    drop(opened);
    let again = crate::Store::open(&path, crate::StoreOptions::default()).unwrap();
    assert!(again.snapshot().unwrap() == snap);
}

#[test]
fn private_lists_and_family_screen_privacy_apply_on_shared_and_personal_family_screen() {
    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    let jo_who = phone(&w, JO);
    // Custom private list; Groceries cannot be marked private.
    let gifts = w
        .store(SAM)
        .add_list(&sam_who, "Birthday gifts", Some("gift"), &none())
        .unwrap()
        .id;
    let gift_item = w
        .store(SAM)
        .add_list_items(&sam_who, &gifts, &["LEGO set".into()], &none())
        .unwrap()
        .id;
    w.store(SAM)
        .add_list_items(&sam_who, &groceries_id(), &["Milk".into()], &none())
        .unwrap();
    assert!(matches!(
        refusal(
            w.store(SAM)
                .set_private(&sam_who, "list", &groceries_id(), true, &none())
        ),
        Refusal::NotA { .. }
    ));
    w.store(SAM)
        .set_private(&sam_who, "list", &gifts, true, &none())
        .unwrap();
    // Private to-do and private note.
    let priv_todo = w
        .store(SAM)
        .add_todo(
            &sam(),
            &crate::NewTodo {
                title: "Buy surprise cake".into(),
                who: Some(sam()),
                timing: crate::Timing::On { due: day() },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(SAM)
        .set_private(&sam_who, "todo", &priv_todo, true, &none())
        .unwrap();
    let pub_todo = w
        .store(SAM)
        .add_todo(
            &sam(),
            &crate::NewTodo {
                title: "Water plants".into(),
                timing: crate::Timing::On { due: day() },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    let priv_note = w
        .store(SAM)
        .add_note(&sam(), &sam(), day(), "Safe combo 9999", &none())
        .unwrap()
        .id;
    w.store(SAM)
        .set_private(&sam_who, "note", &priv_note, true, &none())
        .unwrap();
    w.store(SAM)
        .add_note(&sam(), &sam(), day(), "Public note", &none())
        .unwrap();
    // Calendar with an event and a family note on it.
    let cal_busy = RowId::random();
    let cal_off = RowId::random();
    let ev_busy = RowId::random();
    let ev_off = RowId::random();
    let time = crate::group([
        ("starts", Value::text("2026-12-02T13:00")),
        ("ends", Value::text("2026-12-02T14:00")),
        ("all_day", Value::Bool(false)),
        ("time_zone", Value::text("America/Chicago")),
        ("repeats", Value::Null),
    ]);
    let sam_dev = RowId::from_bytes(*w.store(SAM).device_id().unwrap().as_bytes());
    w.save(
        SAM,
        Kind::Add,
        vec![
            Write::add_with_id(
                "calendar",
                cal_busy.clone(),
                [
                    ("name", Value::text("Work")),
                    ("sent_by", Value::from(&sam_dev)),
                    ("shown_as", Value::text("everything")),
                ],
            ),
            Write::add_with_id(
                "calendar",
                cal_off.clone(),
                [
                    ("name", Value::text("Personal")),
                    ("sent_by", Value::from(&sam_dev)),
                    ("shown_as", Value::text("everything")),
                ],
            ),
            Write::add_with_id(
                "event",
                ev_busy.clone(),
                [
                    ("title", Value::text("Private review")),
                    ("place", Value::text("Room 4")),
                    ("note", Value::text("Secret family note")),
                    ("time", time.clone()),
                    ("calendar", Value::from(&cal_busy)),
                ],
            ),
            Write::add_with_id(
                "event",
                ev_off.clone(),
                [
                    ("title", Value::text("Hidden appt")),
                    ("time", time),
                    ("calendar", Value::from(&cal_off)),
                ],
            ),
        ],
    );
    let screen_dev = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    let jo_dev = RowId::from_bytes(*w.store(JO).device_id().unwrap().as_bytes());
    for dev in [&screen_dev, &jo_dev] {
        w.store(SAM)
            .set_screen_calendar(&sam_who, dev, &cal_busy, Some("busy_only"), &none())
            .unwrap();
        w.store(SAM)
            .set_screen_calendar(&sam_who, dev, &cal_off, Some("off"), &none())
            .unwrap();
    }
    w.sync();

    let from = homefellow_protocol::Moment::parse("2026-12-02T00:00:00.000Z").unwrap();
    let to = homefellow_protocol::Moment::parse("2026-12-03T12:00:00.000Z").unwrap();

    // Jo's phone with family_screen OFF sees everything, with `private: true` flagged.
    assert!(!w.store(JO).on_family_screen().unwrap());
    let jo_lists = w.store(JO).lists().unwrap();
    assert_eq!(jo_lists.len(), 2);
    assert!(jo_lists.iter().find(|l| l.id == gifts).unwrap().private);
    assert!(w.store(JO).list(&gifts).unwrap().unwrap().private);
    assert_eq!(w.store(JO).notes(&sam()).unwrap().len(), 2);
    assert_eq!(
        w.store(JO)
            .agenda(from, to, &crate::AgendaOptions::default())
            .unwrap()
            .items
            .len(),
        2
    );
    let jo_due = {
        let s = &w.devices[JO].store;
        s.due_on(day(), &crate::due::StoredEvents(s)).unwrap()
    };
    assert!(jo_due[&priv_todo].private && !jo_due[&pub_todo].private);

    // A whole turn may be further restricted without changing Jo or the screen.
    w.store(JO).with_private_hidden(|outer| {
        assert!(outer.list(&gifts).unwrap().is_none());
        let early: Result<(), &str> = outer.with_private_hidden(|inner| {
            assert!(inner.list(&gifts).unwrap().is_none());
            Err("end early")
        });
        assert_eq!(early, Err("end early"));
        assert!(outer.list(&gifts).unwrap().is_none());
    });
    assert!(w.store(JO).list(&gifts).unwrap().unwrap().private);
    w.store(SCREEN)
        .with_private_hidden(|store| assert!(store.hides_private().unwrap()));
    assert!(w.store(SCREEN).hides_private().unwrap());

    // Shared screen hides private lists, private to-dos, off calendars, and strips event.note on busy_only.
    assert!(w.store(SCREEN).on_family_screen().unwrap());
    assert_eq!(w.store(SCREEN).lists().unwrap().len(), 1);
    assert!(w.store(SCREEN).list(&gifts).unwrap().is_none());
    assert!(matches!(
        refusal(w.store(SCREEN).add_list_items(
            &screen_who(None),
            &gifts,
            &["Sneak".into()],
            &none()
        )),
        Refusal::NotThere { .. }
    ));
    assert!(matches!(
        refusal(
            w.store(SCREEN)
                .tick_list_item(&screen_who(None), &gift_item, true, &none())
        ),
        Refusal::NotThere { .. }
    ));
    let sc_agenda = w
        .store(SCREEN)
        .agenda(from, to, &crate::AgendaOptions::default())
        .unwrap();
    assert_eq!(sc_agenda.items.len(), 1);
    assert_eq!(
        (
            sc_agenda.items[0].title.as_deref(),
            sc_agenda.items[0].place.as_deref(),
            sc_agenda.items[0].note.as_deref()
        ),
        (None, None, None)
    );
    assert!(matches!(
        refusal(w.store(SCREEN).event_view(&ev_off, None)),
        Refusal::NotThere { .. }
    ));
    let ev_view = w.store(SCREEN).event_view(&ev_busy, None).unwrap();
    assert_eq!(
        (ev_view.item.title, ev_view.item.place, ev_view.item.note),
        (None, None, None)
    );
    // lookup and who_set are refused on Role::Shared.
    {
        let s = &w.devices[SCREEN].store;
        assert_eq!(
            refusal(s.lookup(
                "todos",
                &serde_json::json!({}),
                day(),
                &crate::due::StoredEvents(s)
            )),
            Refusal::NotOnAScreen
        );
        assert_eq!(
            refusal(s.who_set("todo", &pub_todo, "title")),
            Refusal::NotOnAScreen
        );
    }

    // Jo turns family_screen ON on her personal phone: private items & screen_calendar apply,
    // while Home/notes/entity_page/lookup remain accessible!
    w.store(JO)
        .set_device_settings(
            &jo_who,
            &jo_dev,
            &DeviceSettingsChange {
                family_screen: Some(true),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    assert!(w.store(JO).on_family_screen().unwrap());
    assert_eq!(w.store(JO).lists().unwrap().len(), 1);
    assert!(w.store(JO).list(&gifts).unwrap().is_none());
    // A form opened in the personal layout must not be able to save to a
    // now invisible list or tick a private item by its old identifier.
    assert!(matches!(
        refusal(
            w.store(JO)
                .add_list_items(&jo_who, &gifts, &["Wrap".into()], &none())
        ),
        Refusal::NotThere { .. }
    ));
    assert!(matches!(
        refusal(
            w.store(JO)
                .tick_list_item(&jo_who, &gift_item, true, &none())
        ),
        Refusal::NotThere { .. }
    ));
    assert!(matches!(
        refusal(
            w.store(JO)
                .tick(&jo(), &priv_todo, day(), Some(&sam()), &none())
        ),
        Refusal::NotThere { .. }
    ));
    let jo_notes = w.store(JO).notes(&sam()).unwrap();
    assert_eq!(jo_notes.len(), 1);
    assert_eq!(jo_notes[0].text, "Public note");
    {
        let s = &w.devices[JO].store;
        assert!(s
            .entity_page(&sam(), day(), &crate::due::StoredEvents(s))
            .unwrap()
            .is_some());
        assert!(s
            .lookup(
                "todos",
                &serde_json::json!({}),
                day(),
                &crate::due::StoredEvents(s)
            )
            .is_ok());
        let jo_due_fs = s.due_on(day(), &crate::due::StoredEvents(s)).unwrap();
        assert!(!jo_due_fs.contains_key(&priv_todo) && jo_due_fs.contains_key(&pub_todo));
    }
    let jo_agenda_fs = w
        .store(JO)
        .agenda(from, to, &crate::AgendaOptions::default())
        .unwrap();
    assert_eq!(jo_agenda_fs.items.len(), 1);
    assert_eq!(
        (
            jo_agenda_fs.items[0].title.as_deref(),
            jo_agenda_fs.items[0].note.as_deref()
        ),
        (None, None)
    );
    assert!(matches!(
        refusal(w.store(JO).event_view(&ev_off, None)),
        Refusal::NotThere { .. }
    ));
}

#[test]
fn shared_device_ticks_repeating_appointment_todo_and_validates_person_and_privacy() {
    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    let time = homefellow_protocol::EventTime {
        starts: Some(homefellow_protocol::EventStart::parse("2026-12-10T10:00").unwrap()),
        ends: Some(homefellow_protocol::EventStart::parse("2026-12-10T11:00").unwrap()),
        all_day: Some(false),
        time_zone: Some("America/Chicago".into()),
        repeats: None,
    };
    let appt = w
        .store(SAM)
        .add_event_with(
            sam_who.clone(),
            &crate::NewEvent {
                title: "Grooming".into(),
                time,
                place: None,
            },
            &crate::EventFamily::default(),
            &none(),
        )
        .unwrap()
        .event;
    let todo = w
        .store(SAM)
        .add_todo(
            &sam(),
            &crate::NewTodo {
                title: "Take Biscuit to groomer".into(),
                timing: crate::Timing::Repeats {
                    every: homefellow_protocol::Length::parse("P8W").unwrap(),
                    first_due: Some(homefellow_protocol::FullDate::parse("2026-12-20").unwrap()),
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(SAM)
        .tie_appointment(&sam(), &todo, Some(&appt), &none())
        .unwrap();
    let priv_todo = w
        .store(SAM)
        .add_todo(
            &sam(),
            &crate::NewTodo {
                title: "Secret task".into(),
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    w.store(SAM)
        .set_private(&sam_who, "todo", &priv_todo, true, &none())
        .unwrap();
    w.sync();

    // Ticking a repeating appointment to-do before the appointment on a shared device succeeds and unties it.
    let done = w
        .store(SCREEN)
        .tick(&jo(), &todo, day(), Some(&jo()), &none())
        .unwrap();
    assert!(done.entry.is_some());
    assert_eq!(
        w.store(SCREEN)
            .row("todo", &todo)
            .unwrap()
            .unwrap()
            .get("appointment"),
        &Value::Null
    );
    // A Family Screen can complete the task. It cannot link an
    // appointment even if it knows the exact event and current round.
    let revision = w.store(SCREEN).todo_revision(&todo).unwrap();
    assert_eq!(
        refusal(w.store(SCREEN).tie_appointment_at(
            &jo(),
            &todo,
            Some(&appt),
            Some(&revision),
            Some(homefellow_protocol::EventStart::parse("2026-12-10T10:00").unwrap()),
            &none(),
        )),
        Refusal::NotOnAScreen
    );
    assert_eq!(w.store(SCREEN).todo_revision(&todo).unwrap(), revision);
    // Invalid person id is refused on a shared device.
    let bogus = RowId::random();
    assert!(matches!(
        refusal(w.store(SCREEN).tick(
            &bogus,
            &todo,
            FullDate::parse("2026-12-03").unwrap(),
            Some(&bogus),
            &none()
        )),
        Refusal::NotThere { .. }
    ));
    // Ticking a private to-do on a shared device is refused.
    assert!(matches!(
        refusal(
            w.store(SCREEN)
                .tick(&jo(), &priv_todo, day(), Some(&jo()), &none())
        ),
        Refusal::NotThere { .. }
    ));
}

#[test]
fn child_device_updates_own_screen_calendar_and_cannot_mark_own_settings_gone() {
    let mut w = riveras();
    let cal = RowId::random();
    let sam_dev = RowId::from_bytes(*w.store(SAM).device_id().unwrap().as_bytes());
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add_with_id(
            "calendar",
            cal.clone(),
            [
                ("name", Value::text("Family")),
                ("sent_by", Value::from(&sam_dev)),
                ("shown_as", Value::text("everything")),
            ],
        )],
    );
    w.sync();
    let ipad = RowId::from_bytes(*w.store(NORA_IPAD).device_id().unwrap().as_bytes());
    let kitchen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    let nora_who = Who::person(nora());
    // Nora sets and clears her own device's screen_calendar.
    w.store(NORA_IPAD)
        .set_screen_calendar(&nora_who, &ipad, &cal, Some("busy_only"), &none())
        .unwrap();
    assert_eq!(
        w.store(NORA_IPAD).device_settings(&ipad).unwrap().calendars[0].shown_as,
        "busy_only"
    );
    w.store(NORA_IPAD)
        .set_screen_calendar(&nora_who, &ipad, &cal, None, &none())
        .unwrap();
    assert_eq!(
        w.store(NORA_IPAD).device_settings(&ipad).unwrap().calendars[0].shown_as,
        "everything"
    );
    // Nora cannot set another device's screen_calendar.
    assert_eq!(
        refusal(w.store(NORA_IPAD).set_screen_calendar(
            &nora_who,
            &kitchen,
            &cal,
            Some("off"),
            &none()
        )),
        Refusal::ChildsDevice
    );
    // Nora can create/update her own device_settings, but cannot mark her own device_settings row gone.
    w.store(NORA_IPAD)
        .set_device_settings(
            &nora_who,
            &ipad,
            &DeviceSettingsChange {
                family_screen: Some(true),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    assert_eq!(
        refusal(w.store(NORA_IPAD).save(
            nora_who,
            Kind::Edit,
            vec![Write::gone("device_settings", ipad)]
        )),
        Refusal::ChildsDevice
    );
}

#[test]
fn chore_star_reset_never_creates_negative_debt_across_midnight_same_day_or_take_back() {
    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    let jo_who = phone(&w, JO);
    // Scheduled Monday + Tuesday + Wednesday (1 + 2 + 4 = 7).
    let c = w
        .store(SAM)
        .add_chore(
            &sam_who,
            &NewChore {
                title: "Feed Biscuit".into(),
                icon: Some("bowl".into()),
                days: 7,
                stars: 3,
                // Duplicate child in for_whom is deduplicated cleanly.
                for_whom: vec![nora(), nora()],
            },
            &none(),
        )
        .unwrap()
        .id;
    assert_eq!(w.store(SAM).chores().unwrap()[0].for_whom, vec![nora()]);
    // Also verify change_chore deduplicates for_whom.
    w.store(SAM)
        .change_chore(
            &sam_who,
            &c,
            &crate::chores::ChoreChange {
                for_whom: Some(vec![nora(), nora()]),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    // Ticking on a Thursday (2026-12-03, bit 8) is refused because chore is Mon-Wed only.
    assert_eq!(
        refusal(w.store(SAM).tick_chore(
            &sam_who,
            &c,
            &nora(),
            FullDate::parse("2026-12-03").unwrap(),
            &none()
        )),
        Refusal::OutOfRange { field: "on" }
    );
    // Now make it every day and add a reward.
    w.store(SAM)
        .change_chore(
            &sam_who,
            &c,
            &crate::chores::ChoreChange {
                days: Some(EVERY_DAY),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let reward = w
        .store(SAM)
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Movie night".into(),
                icon: None,
                stars: 6,
                child: Some(nora()),
            },
            &none(),
        )
        .unwrap()
        .id;
    // Give reward with 0 stars: no-op, writes no 0-star chores_given row.
    assert!(w
        .store(SAM)
        .give_reward(&sam_who, &reward, day(), &none())
        .unwrap()
        .entry
        .is_none());
    assert!(w.store(SAM).rows("chores_given", false).unwrap().is_empty());

    // Earn 6 stars across two days (3 each).
    let d1 = FullDate::parse("2026-12-01").unwrap();
    let d2 = FullDate::parse("2026-12-02").unwrap();
    let t1 = w
        .store(SAM)
        .tick_chore(&sam_who, &c, &nora(), d1, &none())
        .unwrap()
        .id;
    w.store(SAM)
        .tick_chore(&sam_who, &c, &nora(), d2, &none())
        .unwrap();
    w.sync();
    assert_eq!(w.store(SAM).chores_on(d2).unwrap().children[0].stars, 6);

    // 1) Two offline grown-ups give the 6-star reward across midnight (Dec 2 and Dec 3).
    w.advance(1000);
    w.store(SAM)
        .give_reward(&sam_who, &reward, d2, &none())
        .unwrap();
    w.advance(1000);
    w.store(JO)
        .give_reward(
            &jo_who,
            &reward,
            FullDate::parse("2026-12-03").unwrap(),
            &none(),
        )
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(w.store(SAM).chores_on(d2).unwrap().children[0].stars, 0);

    // 2) Taking back one of the pre-reward stars leaves 0 (not negative debt).
    w.advance(1000);
    w.store(SAM).take_back_star(&sam_who, &t1, &none()).unwrap();
    w.sync();
    assert_eq!(w.store(SAM).chores_on(d2).unwrap().children[0].stars, 0);

    // Next star earned after the resets counts from 0 -> 3 (ZERO debt!).
    w.advance(1000);
    let d3 = FullDate::parse("2026-12-03").unwrap();
    w.store(SAM)
        .tick_chore(&sam_who, &c, &nora(), d3, &none())
        .unwrap();
    w.sync();
    assert_eq!(w.store(JO).chores_on(d3).unwrap().children[0].stars, 3);

    // 3) Same-day concurrent offline give_reward from both grown-ups -> 0, next tick counts cleanly from 0!
    w.advance(1000);
    w.store(SAM)
        .give_reward(&sam_who, &reward, d3, &none())
        .unwrap();
    w.advance(1000);
    w.store(JO)
        .give_reward(&jo_who, &reward, d3, &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    assert_eq!(w.store(SAM).chores_on(d3).unwrap().children[0].stars, 0);
    w.advance(1000);
    let d4 = FullDate::parse("2026-12-04").unwrap();
    w.store(SAM)
        .tick_chore(&sam_who, &c, &nora(), d4, &none())
        .unwrap();
    w.sync();
    assert_eq!(w.store(JO).chores_on(d4).unwrap().children[0].stars, 3);
}

#[test]
fn screen_code_no_code_lockout_and_synced_reset() {
    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    let screen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());
    // When no code is set, check_screen_code returns NoScreenCode without incrementing wrong count.
    for _ in 0..6 {
        assert_eq!(
            refusal(w.store(SCREEN).check_screen_code("1234")),
            Refusal::NoScreenCode
        );
    }
    assert_eq!(
        w.store(SCREEN).local_get("screen.code_wrong").unwrap(),
        None
    );
    assert_eq!(
        w.store(SCREEN).local_get("screen.code_wait_until").unwrap(),
        None
    );

    // Set code -> 4 wrong tries give WrongCode, 5th gives CodeWait immediately.
    w.store(SAM)
        .set_screen_code(&sam_who, &screen, Some("2468"), &none())
        .unwrap();
    w.sync();
    for _ in 0..4 {
        assert_eq!(
            refusal(w.store(SCREEN).check_screen_code("0000")),
            Refusal::WrongCode
        );
    }
    assert_eq!(
        refusal(w.store(SCREEN).check_screen_code("0000")),
        Refusal::CodeWait { seconds: 60 }
    );

    // A grown-up changes the code on their phone -> syncing resets the lockout on the screen immediately!
    w.advance(1000);
    w.store(SAM)
        .set_screen_code(&sam_who, &screen, Some("1357"), &none())
        .unwrap();
    w.sync();
    assert_eq!(
        w.store(SCREEN).local_get("screen.code_wrong").unwrap(),
        None
    );
    assert_eq!(
        w.store(SCREEN).local_get("screen.code_wait_until").unwrap(),
        None
    );
    w.store(SCREEN).check_screen_code("1357").unwrap();
}

#[test]
fn undo_on_screen_handles_backward_clock_partial_batch_and_chips_and_edit_list_item() {
    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    // Partial batch undo + backward NTP step tolerance.
    let batch = w
        .store(SCREEN)
        .add_list_items(
            &screen_who(None),
            &groceries_id(),
            &["milk".into(), "Bread".into()],
            &none(),
        )
        .unwrap();
    let milk_id = crate::schema::made_from("list_item", &[&groceries_id().to_text(), "milk"]);
    w.sync();
    // Sam removes milk before screen taps Undo on the batch.
    w.store(SAM)
        .remove_list_item(&sam_who, &milk_id, &none())
        .unwrap();
    w.sync();
    // Simulate small backward NTP clock step (-3s).
    w.advance(-3_000);
    w.store(SCREEN)
        .undo_on_screen(&batch.entry.unwrap(), &none())
        .unwrap();
    assert!(w
        .store(SCREEN)
        .list(&groceries_id())
        .unwrap()
        .unwrap()
        .to_get
        .is_empty());

    // Undoing a tick on a screen does not inflate "Often" chips.
    w.advance(5_000);
    let eggs = w
        .store(SAM)
        .add_list_items(&sam_who, &groceries_id(), &["Eggs".into()], &none())
        .unwrap()
        .id;
    w.sync();
    let ticked = w
        .store(SCREEN)
        .tick_list_item(&screen_who(None), &eggs, true, &none())
        .unwrap();
    w.store(SCREEN)
        .undo_on_screen(&ticked.entry.unwrap(), &none())
        .unwrap();
    w.sync();
    w.store(SAM)
        .remove_list_item(&sam_who, &eggs, &none())
        .unwrap();
    w.sync();
    assert!(
        w.store(SAM)
            .list(&groceries_id())
            .unwrap()
            .unwrap()
            .chips
            .is_empty(),
        "undone tick must not create a chip"
    );

    // edit_list_item: capitalization-only edit works and preserves ticked state!
    let item = w
        .store(SAM)
        .add_list_items(&sam_who, &groceries_id(), &["oat milk".into()], &none())
        .unwrap()
        .id;
    w.store(SAM)
        .tick_list_item(&sam_who, &item, true, &none())
        .unwrap();
    let edited = w
        .store(SAM)
        .edit_list_item(&sam_who, &item, "Oat Milk", &none())
        .unwrap();
    assert!(edited.entry.is_some());
    assert_eq!(edited.id, item);
    let view = w.store(SAM).list(&groceries_id()).unwrap().unwrap();
    assert_eq!(view.ticked.len(), 1);
    assert_eq!(view.ticked[0].text, "Oat Milk");
    assert!(view.ticked[0].ticked);
    // Renaming a ticked item to different words preserves ticked=true too.
    let renamed = w
        .store(SAM)
        .edit_list_item(&sam_who, &item, "Almond Milk", &none())
        .unwrap();
    assert_ne!(renamed.id, item);
    let view = w.store(SAM).list(&groceries_id()).unwrap().unwrap();
    assert_eq!(view.ticked.len(), 1);
    assert_eq!(view.ticked[0].text, "Almond Milk");
    assert!(view.ticked[0].ticked);
}

#[test]
fn colours_cycle_through_all_ten_when_all_ten_are_picked() {
    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    // Create 12 people total (4 already exist -> add 8 more) and pick all 10 colours on the first 10.
    let mut people = vec![sam(), jo(), nora(), eli()];
    for i in 0..8 {
        let id = w
            .store(SAM)
            .add_entity(
                &sam(),
                &crate::NewEntity {
                    name: format!("Guest {i}"),
                    picture: None,
                    fields: crate::KindFields::Person(crate::home::PersonFields::default()),
                },
                &none(),
            )
            .unwrap()
            .id;
        people.push(id);
    }
    for (p, &col) in people.iter().take(10).zip(crate::schema::COLOURS.iter()) {
        w.store(SAM)
            .set_colour(&sam_who, p, Some(col), &none())
            .unwrap();
    }
    let colours = w.store(SAM).colours().unwrap();
    // Entities 11 and 12 (indices 10 and 11) must cycle through COLOURS[0], COLOURS[1] instead of repeating "teal".
    assert_eq!(colours[&people[10]].colour, crate::schema::COLOURS[0]);
    assert_eq!(colours[&people[11]].colour, crate::schema::COLOURS[1]);
    assert_ne!(colours[&people[10]].colour, colours[&people[11]].colour);
}

#[test]
fn merge_people_and_delete_entity_handle_chores_rows_cleanly() {
    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    let nora_dup = w
        .store(SAM)
        .add_entity(
            &sam(),
            &crate::NewEntity {
                name: "Nora R".into(),
                picture: None,
                fields: crate::KindFields::Person(crate::home::PersonFields {
                    role: crate::Field::Set("child".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    let bed = chore(&mut w, "Make bed", 2, vec![nora(), nora_dup.clone()]);
    let dish = chore(&mut w, "Dishes", 1, vec![nora_dup.clone()]);
    w.store(SAM)
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Nora reward".into(),
                icon: None,
                stars: 10,
                child: Some(nora()),
            },
            &none(),
        )
        .unwrap();
    w.store(SAM)
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Dup reward".into(),
                icon: None,
                stars: 10,
                child: Some(nora_dup.clone()),
            },
            &none(),
        )
        .unwrap();
    w.store(SAM)
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Family reward".into(),
                icon: None,
                stars: 20,
                child: None,
            },
            &none(),
        )
        .unwrap();
    let d1 = FullDate::parse("2026-12-01").unwrap();
    let d2 = FullDate::parse("2026-12-02").unwrap();
    // Both Nora and Nora_dup ticked `bed` on d1 (duplicate!) and Nora_dup ticked `dish` on d2.
    w.store(SAM)
        .tick_chore(&sam_who, &bed, &nora(), d1, &none())
        .unwrap();
    w.store(SAM)
        .tick_chore(&sam_who, &bed, &nora_dup, d1, &none())
        .unwrap();
    w.store(SAM)
        .tick_chore(&sam_who, &dish, &nora_dup, d2, &none())
        .unwrap();

    // Merge nora_dup into nora: no constraint violations, dish & its tick move to nora, duplicate tick collapses cleanly.
    let merged = w
        .store(SAM)
        .merge_people(&sam(), &nora_dup, &nora(), &none())
        .unwrap();
    let chart = w.store(SAM).chores_on(d2).unwrap();
    let nora_row = chart.children.iter().find(|c| c.child == nora()).unwrap();
    assert_eq!(nora_row.stars, 3, "2 from bed + 1 from dish");
    assert_eq!(chart.family.as_ref().unwrap().have, 3);
    assert!(w
        .store(SAM)
        .chores()
        .unwrap()
        .iter()
        .find(|c| c.id == dish)
        .unwrap()
        .for_whom
        .contains(&nora()));
    // Undo brings nora_dup and its chores back.
    w.store(SAM).undo(merged.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(SAM).chores_on(d2).unwrap().family.unwrap().have, 5);

    // Delete a mistaken child: their chores_done no longer inflate the family goal.
    let del = w
        .store(SAM)
        .delete_entity(&sam(), &nora_dup, &none())
        .unwrap();
    assert_eq!(w.store(SAM).chores_on(d2).unwrap().family.unwrap().have, 2);
    w.store(SAM).undo(del.entry.unwrap(), sam()).unwrap();
    assert_eq!(w.store(SAM).chores_on(d2).unwrap().family.unwrap().have, 5);
}

#[test]
fn rebuild_preserves_sync_restart_after_a_gap() {
    use super::raw::{ch, clock_at_start, dev, incoming, opts, raw, rid};
    let dir = super::harness::test_dir();
    let time = clock_at_start();
    let mut store = crate::Store::open(dir.path().join("src.sqlite"), opts(&time, 1)).unwrap();
    let d1 = dev(1);
    let todo = rid(0xaa);
    let t = super::harness::START as u64;
    // Simulate a gap: entry #1 is missing, entry #2 and #3 arrive, and restart is recorded at #2.
    let e2 = raw(
        homefellow_protocol::EntryId::from_bytes([2; 16]),
        Kind::Add,
        Some(sam()),
        d1,
        2,
        t + 2000,
        0,
        None,
        1,
        vec![
            ch("todo", &todo, "title", Value::text("After gap")),
            ch("todo", &todo, "gone", Value::Bool(false)),
        ],
    );
    let e3 = raw(
        homefellow_protocol::EntryId::from_bytes([3; 16]),
        Kind::Edit,
        Some(sam()),
        d1,
        3,
        t + 3000,
        0,
        None,
        1,
        vec![ch("todo", &todo, "note", Value::text("Updated"))],
    );
    store
        .local_set(&format!("sync.restart.{}", d1.to_text()), "2")
        .unwrap();
    store.receive(&[
        incoming(&e2, 2, super::harness::START + 5000),
        incoming(&e3, 3, super::harness::START + 6000),
    ]);
    assert_eq!(
        store.row("todo", &todo).unwrap().unwrap().get("title"),
        &Value::text("After gap")
    );
    let snap = store.snapshot().unwrap();
    let rebuilt = store.rebuild(dir.path().join("rebuilt.sqlite")).unwrap();
    assert_eq!(
        rebuilt.row("todo", &todo).unwrap().unwrap().get("title"),
        &Value::text("After gap")
    );
    assert_eq!(
        rebuilt.row("todo", &todo).unwrap().unwrap().get("note"),
        &Value::text("Updated")
    );
    assert_eq!(
        snap.differences(&rebuilt.snapshot().unwrap()),
        Vec::<String>::new()
    );
}

#[test]
fn shared_screen_events_follow_events_edit_policy_code_and_undo() {
    use crate::calendar::NewEvent;
    use crate::events::{EventFamily, OwnEventChange};
    use homefellow_protocol::{EventStart, EventTime};

    let mut w = riveras();
    let sam_who = phone(&w, SAM);
    let screen_dev = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());

    // Default policy is "code": safe for toddlers out of the box.
    assert_eq!(
        w.store(SCREEN).this_device_settings().unwrap().events_edit,
        "code"
    );

    let make_event = |title: &str| NewEvent {
        title: title.into(),
        time: EventTime {
            starts: Some(EventStart::parse("2026-12-12T10:00").unwrap()),
            ends: Some(EventStart::parse("2026-12-12T11:00").unwrap()),
            all_day: Some(false),
            time_zone: Some("America/Chicago".into()),
            repeats: None,
        },
        place: Some("Library".into()),
    };
    let family = EventFamily {
        for_whom: vec![eli()],
        kind: None,
        note: None,
    };

    // Under "code": missing code -> NeedsCode; before a code is set -> NoScreenCode.
    assert_eq!(
        refusal(w.store(SCREEN).add_event_on_screen(
            &make_event("Story time"),
            &family,
            None,
            &none()
        )),
        Refusal::NeedsCode
    );
    assert_eq!(
        refusal(w.store(SCREEN).add_event_on_screen(
            &make_event("Story time"),
            &family,
            Some("2468"),
            &none()
        )),
        Refusal::NoScreenCode
    );

    // Sam sets a 4-digit code on the kitchen screen.
    w.store(SAM)
        .set_screen_code(&sam_who, &screen_dev, Some("2468"), &none())
        .unwrap();
    w.sync();

    // Wrong code is refused; right code adds the Homefellow-owned event with who it's for.
    assert_eq!(
        refusal(w.store(SCREEN).add_event_on_screen(
            &make_event("Story time"),
            &family,
            Some("0000"),
            &none()
        )),
        Refusal::WrongCode
    );
    let added = w
        .store(SCREEN)
        .add_event_on_screen(&make_event("Story time"), &family, Some("2468"), &none())
        .unwrap();
    assert!(added.write.is_none());
    w.sync();
    assert_eq!(
        w.store(SAM)
            .row("event", &added.event)
            .unwrap()
            .unwrap()
            .get("title"),
        &Value::text("Story time")
    );

    let first = w.store(SCREEN).event_view(&added.event, None).unwrap();
    // Adding the personal note field to an edit must not expand what the kitchen screen can do.
    for note in [
        crate::Field::Clear,
        crate::Field::Set("Bring the book".to_owned()),
    ] {
        assert_eq!(
            refusal(w.store(SCREEN).change_own_event_with_code(
                "2468",
                &added.event,
                &OwnEventChange {
                    title: crate::Field::Set("Unreviewed".into()),
                    note,
                    ..Default::default()
                },
                Some(&[]),
                &none()
            )),
            Refusal::NotOnAScreen
        );
    }
    assert_eq!(
        w.store(SCREEN).event_view(&added.event, None).unwrap(),
        first
    );

    // Editing title + who it's for with the code updates both in one entry.
    let edited = w
        .store(SCREEN)
        .change_own_event_with_code(
            "2468",
            &added.event,
            &OwnEventChange {
                title: crate::Field::Set("Library story time".into()),
                ..Default::default()
            },
            Some(&[eli(), nora()]),
            &none(),
        )
        .unwrap();
    assert!(edited.entry.is_some());
    w.sync();
    let view = w.store(SAM).event_view(&added.event, None).unwrap();
    assert_eq!(view.item.title.as_deref(), Some("Library story time"));
    assert_eq!(view.item.for_whom.len(), 2);

    // The confirmation sheet opened before the edit cannot remove the changed event.
    assert_eq!(
        refusal(w.store(SCREEN).edit_event_on_screen(
            Some("2468"),
            &added.event,
            crate::events::EventEdit::Remove,
            Some(&first.edit_revision),
            &none()
        )),
        Refusal::RecordChanged
    );

    // Removing with wrong code fails; right code marks gone.
    assert_eq!(
        refusal(
            w.store(SCREEN)
                .remove_own_event_with_code("1111", &added.event, &none())
        ),
        Refusal::WrongCode
    );
    w.store(SCREEN)
        .remove_own_event_with_code("2468", &added.event, &none())
        .unwrap();
    w.sync();
    assert!(!w.store(SAM).live("event", &added.event).unwrap());

    // Policy "anyone": anyone at the screen can add without a code, and undo within 10s!
    w.store(SAM)
        .set_device_settings(
            &sam_who,
            &screen_dev,
            &DeviceSettingsChange {
                events_edit: Some("anyone".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    assert_eq!(
        w.store(SCREEN).this_device_settings().unwrap().events_edit,
        "anyone"
    );
    let quick = w
        .store(SCREEN)
        .add_event_on_screen(&make_event("Playdate"), &family, None, &none())
        .unwrap();
    let quick_entry = quick.saved.entry.unwrap().id;
    assert!(w.store(SCREEN).live("event", &quick.event).unwrap());
    w.store(SCREEN)
        .undo_on_screen(&quick_entry, &none())
        .unwrap();
    assert!(!w.store(SCREEN).live("event", &quick.event).unwrap());
    w.sync();
    assert!(!w.store(SAM).live("event", &quick.event).unwrap());

    // Policy "off": even with the right code, adding/editing/removing on the screen is refused.
    w.store(SAM)
        .set_device_settings(
            &sam_who,
            &screen_dev,
            &DeviceSettingsChange {
                events_edit: Some("off".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    assert_eq!(
        refusal(w.store(SCREEN).add_event_on_screen(
            &make_event("Blocked"),
            &family,
            Some("2468"),
            &none()
        )),
        Refusal::NotOnAScreen
    );

    // Every copy converges identically.
    w.assert_converged();
}

#[test]
fn a_childs_device_ticks_a_chore_only_on_the_households_today() {
    let mut w = riveras();
    let feed = chore(&mut w, "Feed Biscuit", 1, vec![nora()]);
    // The household's zone: it's Wednesday, December 2 there (START is 13:10 in Chicago).
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add(
            "household",
            [
                ("name", Value::text("The Riveras")),
                ("time_zone", Value::text("America/Chicago")),
            ],
        )],
    );
    w.sync();
    let me = Who::person(nora());
    let yesterday = FullDate::parse("2026-12-01").unwrap();
    let tomorrow = FullDate::parse("2026-12-03").unwrap();
    let k = w.store(NORA_IPAD);
    for other in [yesterday, tomorrow] {
        assert_eq!(
            refusal(k.tick_chore(&me, &feed, &nora(), other, &none())),
            Refusal::ChildsDevice
        );
    }
    // Today's tick is hers, and taking it back with Undo still is.
    let tick = k.tick_chore(&me, &feed, &nora(), day(), &none()).unwrap();
    k.undo(tick.entry.unwrap(), nora()).unwrap();
    k.tick_chore(&me, &feed, &nora(), day(), &none()).unwrap();
    // A grown-up's chart and the family screen are not a child's device.
    let sam_who = phone(&w, SAM);
    w.store(SAM)
        .tick_chore(&sam_who, &feed, &nora(), yesterday, &none())
        .unwrap();
    w.store(SCREEN)
        .tick_chore(&screen_who(Some(nora())), &feed, &nora(), day(), &none())
        .unwrap();
    // Past midnight in Chicago, the household's today is Thursday.
    w.advance(12 * 60 * 60 * 1000);
    w.store(NORA_IPAD)
        .tick_chore(&me, &feed, &nora(), tomorrow, &none())
        .unwrap();
    let friday = FullDate::parse("2026-12-04").unwrap();
    assert_eq!(
        refusal(
            w.store(NORA_IPAD)
                .tick_chore(&me, &feed, &nora(), friday, &none())
        ),
        Refusal::ChildsDevice
    );
}

#[test]
fn a_childs_device_changes_no_ones_role_or_whether_they_live_here() {
    use crate::home::{EntityChange, KindFields, NewEntity, PersonFields};
    use crate::Field;
    let mut w = riveras();
    let person = |f: PersonFields| EntityChange {
        fields: Some(KindFields::Person(f)),
        ..Default::default()
    };
    let k = w.store(NORA_IPAD);
    for (who, change) in [
        (
            eli(),
            person(PersonFields {
                role: Field::Set("adult".into()),
                ..Default::default()
            }),
        ),
        (
            nora(),
            person(PersonFields {
                role: Field::Set("adult".into()),
                ..Default::default()
            }),
        ),
        (
            sam(),
            person(PersonFields {
                lives_here: Field::Set(false),
                ..Default::default()
            }),
        ),
        (
            jo(),
            person(PersonFields {
                role: Field::Clear,
                ..Default::default()
            }),
        ),
    ] {
        assert_eq!(
            refusal(k.change_entity(&nora(), &who, &change, &none())),
            Refusal::ChildsDevice,
            "{who:?}"
        );
    }
    // Nor marks anyone no longer here.
    assert_eq!(
        refusal(k.mark_gone(&nora(), &sam(), None, Some("Moved out"), &none())),
        Refusal::ChildsDevice
    );
    // Her other edits still pass: a birthday, a name, the role someone already has, and a person she adds with
    // their role and where they live.
    k.change_entity(
        &nora(),
        &eli(),
        &EntityChange {
            name: Field::Set("Elias".into()),
            fields: Some(KindFields::Person(PersonFields {
                birthday: Field::Set(homefellow_protocol::Date::parse("2020-06-12").unwrap()),
                role: Field::Set("child".into()),
                ..Default::default()
            })),
            ..Default::default()
        },
        &none(),
    )
    .unwrap();
    let gran = k
        .add_entity(
            &nora(),
            &NewEntity {
                name: "Gran".into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    role: Field::Set("adult".into()),
                    lives_here: Field::Set(false),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    // Once Gran is here, her role is a grown-up's to change; on Sam's phone it is.
    let to_other = person(PersonFields {
        role: Field::Set("other".into()),
        ..Default::default()
    });
    assert_eq!(
        refusal(k.change_entity(&nora(), &gran, &to_other, &none())),
        Refusal::ChildsDevice
    );
    w.sync();
    w.store(SAM)
        .change_entity(&sam(), &gran, &to_other, &none())
        .unwrap();
    w.store(SAM)
        .mark_gone(&sam(), &gran, None, None, &none())
        .unwrap();
}

/// A device says what kind it is on its own row (`device.type`); a family screen is for tablets and frames, so it's
/// refused for a phone or a computer, directly or by making it shared. One that never said is unknown, and may.
#[test]
fn a_family_screen_is_refused_for_a_phone_or_a_computer() {
    use crate::DeviceType;
    let mut w = riveras();
    let ipad = RowId::from_bytes(*w.store(NORA_IPAD).device_id().unwrap().as_bytes());
    // Nobody has said yet: unknown, everywhere.
    assert_eq!(
        w.store(SAM).device_type(&ipad).unwrap(),
        DeviceType::Unknown
    );
    let say = |w: &mut World, d: usize, kind: DeviceType| {
        let me = RowId::from_bytes(*w.store(d).device_id().unwrap().as_bytes());
        let who = phone(w, d);
        w.store(d)
            .save(
                who,
                Kind::Edit,
                vec![Write::set("device", me, [("type", kind.value())])],
            )
            .unwrap();
    };
    // Nora's device says it's a phone (any device may say its own kind, a child's too).
    say(&mut w, NORA_IPAD, DeviceType::Phone);
    w.sync();
    assert_eq!(w.store(SAM).device_type(&ipad).unwrap(), DeviceType::Phone);
    // Another device saying it's something else doesn't count: only the device itself says.
    let sam_who = phone(&w, SAM);
    w.store(SAM)
        .save_with(
            sam_who,
            Kind::Edit,
            vec![Write::set(
                "device",
                ipad.clone(),
                [("type", Value::text("tablet"))],
            )],
            &none(),
        )
        .ok();
    w.sync();
    assert_eq!(w.store(JO).device_type(&ipad).unwrap(), DeviceType::Phone);
    let on = DeviceSettingsChange {
        family_screen: Some(true),
        ..Default::default()
    };
    // Turning its family screen on is refused, on the phone itself and from a grown-up's.
    assert!(matches!(
        refusal(
            w.store(NORA_IPAD)
                .set_device_settings(&Who::person(nora()), &ipad, &on, &none())
        ),
        Refusal::NotA {
            wanted: "tablet or frame",
            ..
        }
    ));
    assert!(matches!(
        refusal(
            w.store(SAM)
                .set_device_settings(&Who::person(sam()), &ipad, &on, &none())
        ),
        Refusal::NotA {
            wanted: "tablet or frame",
            ..
        }
    ));
    // Making it the household's shows the family screen unless said otherwise: refused; shared with it off isn't.
    let shared = DeviceSettingsChange {
        shared: Some(true),
        ..Default::default()
    };
    assert!(matches!(
        refusal(
            w.store(SAM)
                .set_device_settings(&Who::person(sam()), &ipad, &shared, &none())
        ),
        Refusal::NotA {
            wanted: "tablet or frame",
            ..
        }
    ));
    w.store(SAM)
        .set_device_settings(
            &Who::person(sam()),
            &ipad,
            &DeviceSettingsChange {
                shared: Some(true),
                family_screen: Some(false),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    // What it shows, or turning it off, is still anyone's to set.
    w.store(SAM)
        .set_device_settings(
            &Who::person(sam()),
            &ipad,
            &DeviceSettingsChange {
                family_screen: Some(false),
                chores: Some(false),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    w.sync();
    // A computer is refused the same way; a tablet or a frame may.
    say(&mut w, JO, DeviceType::Computer);
    let jo_mac = RowId::from_bytes(*w.store(JO).device_id().unwrap().as_bytes());
    assert!(matches!(
        refusal(
            w.store(JO)
                .set_device_settings(&Who::person(jo()), &jo_mac, &on, &none())
        ),
        Refusal::NotA { .. }
    ));
    for kind in [DeviceType::Tablet, DeviceType::Frame] {
        say(&mut w, JO, kind);
        w.store(JO)
            .set_device_settings(&Who::person(jo()), &jo_mac, &on, &none())
            .unwrap();
    }
    w.sync();
    w.assert_converged();
    // A rebuild of the record agrees.
    let dir = super::harness::test_dir();
    let rebuilt = w
        .store(SAM)
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap();
    assert_eq!(rebuilt.device_type(&jo_mac).unwrap(), DeviceType::Frame);
    assert_eq!(rebuilt.device_type(&ipad).unwrap(), DeviceType::Phone);
}

#[test]
fn today_board_defaults_presets_roles_and_sync() {
    use crate::today_board::{TodayBoard, WidgetPlacement, WidgetSize};

    let mut w = riveras();
    let sam_dev = RowId::from_bytes(*w.store(SAM).device_id().unwrap().as_bytes());
    let nora_dev = RowId::from_bytes(*w.store(NORA_IPAD).device_id().unwrap().as_bytes());
    let kitchen = RowId::from_bytes(*w.store(SCREEN).device_id().unwrap().as_bytes());

    // Initially chores & lists apps are off: default falls back to "minimal" without chores.
    let initial = w.store(SAM).this_today_board().unwrap();
    assert!(!initial.customized);
    assert_eq!(initial.preset.as_deref(), Some("minimal"));
    assert!(!initial.widgets.iter().any(|w| w.id == "chores"));

    // Turning on chores + lists flips the automatic default for a household with kids to "family".
    w.store(SAM)
        .set_household_app(&sam(), "chores", true, &none())
        .unwrap();
    w.store(SAM)
        .set_household_app(&sam(), "lists", true, &none())
        .unwrap();
    w.sync();
    let with_apps = w.store(SAM).this_today_board().unwrap();
    assert!(!with_apps.customized);
    assert_eq!(with_apps.preset.as_deref(), Some("family"));
    assert!(with_apps.widgets.iter().any(|w| w.id == "chores" && w.on));
    assert!(with_apps
        .widgets
        .iter()
        .any(|w| w.id == "groceries" && w.on));

    // Sam sets the kitchen screen remotely to the Nori ("By person") preset.
    w.store(SAM)
        .set_today_board(
            &Who::person(sam()),
            &kitchen,
            None,
            Some("nori"),
            None,
            &none(),
        )
        .unwrap();
    w.sync();
    let kitchen_board = w.store(SCREEN).this_today_board().unwrap();
    assert!(kitchen_board.customized);
    assert_eq!(kitchen_board.preset.as_deref(), Some("nori"));
    assert_eq!(kitchen_board.widgets[0].id, "schedule");
    assert_eq!(kitchen_board.widgets[0].variant, "person");
    assert_eq!(kitchen_board.widgets[0].size, WidgetSize::TopWide);

    // Nora's iPad (child) can customize its own board, but cannot change Sam's or the kitchen's.
    let nora_custom = TodayBoard {
        preset: None,
        widgets: vec![
            WidgetPlacement {
                id: "schedule".into(),
                on: true,
                variant: "threeday".into(),
                size: WidgetSize::TopWide,
            },
            WidgetPlacement {
                id: "chores".into(),
                on: true,
                variant: "dots".into(),
                size: WidgetSize::Medium,
            },
        ],
    };
    w.store(NORA_IPAD)
        .set_today_board(
            &Who::person(nora()),
            &nora_dev,
            Some(&nora_custom),
            None,
            None,
            &none(),
        )
        .unwrap();
    assert_eq!(
        refusal(w.store(NORA_IPAD).set_today_board(
            &Who::person(nora()),
            &sam_dev,
            Some(&nora_custom),
            None,
            None,
            &none(),
        )),
        Refusal::ChildsDevice
    );

    // Shared kitchen screen needs the grown-ups' 4-digit code to change its own board.
    w.store(SAM)
        .set_screen_code(&Who::person(sam()), &kitchen, Some("2468"), &none())
        .unwrap();
    w.sync();
    assert_eq!(
        refusal(w.store(SCREEN).set_today_board(
            &Who::actor("screen"),
            &kitchen,
            None,
            Some("skylight"),
            None,
            &none(),
        )),
        Refusal::NeedsCode
    );
    assert_eq!(
        refusal(w.store(SCREEN).set_today_board(
            &Who::actor("screen"),
            &kitchen,
            None,
            Some("skylight"),
            Some("0000"),
            &none(),
        )),
        Refusal::WrongCode
    );
    w.store(SCREEN)
        .set_today_board(
            &Who::actor("screen"),
            &kitchen,
            None,
            Some("skylight"),
            Some("2468"),
            &none(),
        )
        .unwrap();
    // Shared screen can never change another device's board even with the code.
    assert_eq!(
        refusal(w.store(SCREEN).set_today_board(
            &Who::actor("screen"),
            &sam_dev,
            None,
            Some("minimal"),
            Some("2468"),
            &none(),
        )),
        Refusal::NotOnAScreen
    );

    // Resetting Sam's board back to default clears `today_board` cleanly.
    w.store(SAM)
        .set_today_board(
            &Who::person(sam()),
            &sam_dev,
            None,
            Some("minimal"),
            None,
            &none(),
        )
        .unwrap();
    assert!(w.store(SAM).this_today_board().unwrap().customized);
    w.store(SAM)
        .set_today_board(&Who::person(sam()), &sam_dev, None, None, None, &none())
        .unwrap();
    assert!(!w.store(SAM).this_today_board().unwrap().customized);

    w.sync();
    w.assert_converged();
    assert_eq!(
        w.store(SAM)
            .today_board(&kitchen)
            .unwrap()
            .preset
            .as_deref(),
        Some("skylight")
    );
    let dir = super::harness::test_dir();
    let rebuilt = w
        .store(SAM)
        .rebuild(dir.path().join("rebuilt-today-board.sqlite"))
        .unwrap();
    assert_eq!(
        rebuilt.today_board(&kitchen).unwrap().preset.as_deref(),
        Some("skylight")
    );
    assert_eq!(
        rebuilt.today_board(&nora_dev).unwrap().widgets[0].variant,
        "threeday"
    );
}

#[test]
fn refused_edit_group_leaves_no_entry_token_or_partial_undo() {
    let mut w = riveras();
    let me = phone(&w, SAM);
    let store = w.store(SAM);
    let before = store.unsent().unwrap();
    let own = SaveOptions::token("gift-list");
    let refused: crate::Result<()> = crate::edit_group(store, |s| {
        s.add_list(&me, "Gifts", None, &own)?;
        s.set_private(&me, "list", &groceries_id(), true, &none())?;
        Ok(())
    });
    assert!(matches!(refused, Err(CoreError::Refused(_))));
    assert_eq!(before, store.unsent().unwrap());
    assert!(store.lists().unwrap().iter().all(|l| l.name != "Gifts"));

    let (id, first, second) = crate::edit_group(store, |s| -> crate::Result<_> {
        let list = s.add_list(&me, "Gifts", None, &own)?;
        assert!(!list.repeated);
        let privacy = s.set_private(&me, "list", &list.id, true, &none())?;
        Ok((list.id, list.entry.unwrap(), privacy.entry.unwrap()))
    })
    .unwrap();
    assert!(store.list(&id).unwrap().unwrap().private);
    let entries = store.unsent().unwrap();
    assert_eq!(entries.len(), before.len() + 2);
    assert!(entries
        .iter()
        .filter(|e| e.id == first || e.id == second)
        .all(|e| e.by == Some(sam())));
    let failed: crate::Result<()> = crate::edit_group(store, |s| {
        s.undo(second, sam())?;
        assert!(!s.list(&id)?.unwrap().private);
        Err(CoreError::BadToken)
    });
    assert!(matches!(failed, Err(CoreError::BadToken)));
    assert_eq!(entries, store.unsent().unwrap());
    assert!(store.list(&id).unwrap().unwrap().private);
    crate::edit_group(store, |s| -> crate::Result<_> {
        s.undo(second, sam())?;
        s.undo(first, sam())
    })
    .unwrap();
    assert!(store.list(&id).unwrap().is_none());
}

#[test]
fn a_list_editor_cannot_expose_a_partial_name_or_override_an_unrelated_choice() {
    use crate::family_lists::ListForm;
    let mut w = riveras();
    let by = phone(&w, SAM);
    let kid = phone(&w, NORA_IPAD);
    let create = ListForm::Create {
        name: "Birthday gifts".into(),
        icon: Some("gift".into()),
        private: true,
    };
    assert_eq!(
        refusal(w.store(NORA_IPAD).save_list(&kid, &create, &none())),
        Refusal::ChildsDevice
    );
    let opts = SaveOptions::token("gifts");
    let made = w.store(SAM).save_list(&by, &create, &opts).unwrap();
    let again = w.store(SAM).save_list(&by, &create, &opts).unwrap();
    assert!(again.repeated);
    assert_eq!(made.id, again.id);
    assert_eq!(made.entry, again.entry);
    w.sync();
    assert!(w.store(SCREEN).list(&made.id).unwrap().is_none());
    let view = w.store(JO).list(&made.id).unwrap().unwrap();
    assert!(view.private);
    assert_eq!(view.name, "Birthday gifts");
    let icon = ListForm::Change {
        list: made.id.clone(),
        name: None,
        icon: Some("box".into()),
        private: None,
    };
    w.store(SAM).save_list(&by, &icon, &none()).unwrap();
    let bad = ListForm::Change {
        list: made.id.clone(),
        name: Some("   ".into()),
        icon: None,
        private: Some(false),
    };
    assert!(matches!(
        refusal(w.store(SAM).save_list(&by, &bad, &none())),
        Refusal::Blank { .. }
    ));
    w.sync();
    let view = w.store(JO).list(&made.id).unwrap().unwrap();
    assert!(view.private);
    assert_eq!(view.icon.as_deref(), Some("box"));
    assert!(w.store(SCREEN).list(&made.id).unwrap().is_none());

    // Reject the entire form if any field is invalid, even on a made list.
    let id = groceries_id();
    w.store(SAM)
        .add_list_items(&by, &id, &["Apples".into()], &none())
        .unwrap();
    let change = ListForm::Change {
        list: id.clone(),
        name: Some("Never committed".into()),
        icon: None,
        private: Some(true),
    };
    assert!(matches!(
        refusal(w.store(SAM).save_list(&by, &change, &none())),
        Refusal::NotA { .. }
    ));
    assert_eq!(w.store(SAM).list(&id).unwrap().unwrap().name, "Groceries");
}

#[test]
fn chart_choices_follow_the_reviewed_assignment_and_the_goal_slot() {
    use crate::chores::{ChartChange, ChoreChange};
    use crate::Field;
    let mut w = riveras();
    let sam = phone(&w, SAM);
    let feed = chore(&mut w, "Feed Biscuit", 2, vec![nora(), eli()]);
    let s = w.store(SAM);
    let first = s.chores_on(day()).unwrap();
    let key = &first.chores[0].edit_revision;
    assert_eq!(key, &first.children[0].chores[0].edit_revision);
    let assign = ChoreChange {
        for_whom: Some(vec![eli()]),
        ..Default::default()
    };
    let edit = ChartChange::EditChore(&feed, Some(key), &assign);
    let token = SaveOptions::token("eli-feeds-biscuit");
    let saved = s.change_chart(&sam, edit, None, &token).unwrap();
    let again = s.change_chart(&sam, edit, None, &token).unwrap();
    assert_eq!((saved.entry, saved.id), (again.entry, again.id));
    assert!(again.repeated);
    assert_eq!(
        refusal(s.change_chart(
            &sam,
            ChartChange::Tick(&feed, Some(key), &eli(), day()),
            None,
            &none()
        )),
        Refusal::RecordChanged
    );
    assert_eq!(s.stars().unwrap().1, 0);

    let reward = NewReward {
        title: "Picnic".into(),
        icon: None,
        stars: 2,
        child: None,
    };
    let empty = ChartChange::SetReward(&reward, &Field::Clear);
    let id = s.change_chart(&sam, empty, None, &none()).unwrap().id;
    let start = s.chores_on(day()).unwrap().family.unwrap();
    assert_eq!(
        refusal(s.change_chart(&sam, empty, None, &none())),
        Refusal::RecordChanged
    );
    let rename = ChartChange::EditReward(
        &id,
        Some(&start.edit_revision),
        Some("Bike ride"),
        None,
        None,
    );
    s.change_chart(&sam, rename, None, &none()).unwrap();
    assert_eq!(
        refusal(s.change_chart(
            &sam,
            ChartChange::RemoveReward(&id, Some(&start.edit_revision)),
            None,
            &none()
        )),
        Refusal::RecordChanged
    );
    let current = s.chores_on(day()).unwrap().family.unwrap();
    assert_eq!(current.title, "Bike ride");
    let replace = Field::Set(current.edit_revision.clone());
    let sam_gift = s
        .change_chart(
            &sam,
            ChartChange::SetReward(&reward, &replace),
            None,
            &none(),
        )
        .unwrap();
    assert_ne!(sam_gift.id, id);
    s.undo(sam_gift.entry.unwrap(), sam.by.unwrap()).unwrap();
    assert_eq!(s.chores_on(day()).unwrap().family.unwrap(), current);
}

#[test]
fn a_list_delivery_keeps_the_first_item_even_if_it_did_not_need_a_write() {
    let mut w = riveras();
    let by = phone(&w, SAM);
    let s = w.store(SAM);
    let list = groceries_id();
    let milk = s
        .add_list_items(&by, &list, &["Milk".into()], &none())
        .unwrap();
    s.undo(milk.entry.unwrap(), sam()).unwrap();
    for (token, order) in [
        ("start the list", vec!["Milk".into()]),
        ("also bread", vec!["Milk".into(), "Bread".into()]),
    ] {
        let opts = SaveOptions::token(token);
        let first = s.add_list_items(&by, &list, &order, &opts).unwrap();
        let retry = s.add_list_items(&by, &list, &order, &opts).unwrap();
        assert_eq!(first.id, milk.id);
        assert_eq!(retry.id, first.id);
        assert_eq!(retry.entry, first.entry);
        assert!(retry.repeated);
    }
    assert_eq!(s.list(&list).unwrap().unwrap().to_get.len(), 2);
}

#[test]
fn a_list_delivery_cannot_reapply_a_no_op_after_another_tap() {
    let mut w = riveras();
    let by = phone(&w, SAM);
    let s = w.store(SAM);
    let list = groceries_id();
    let add = SaveOptions::token("already on the list");
    let clear = SaveOptions::token("nothing ticked yet");
    let order = ["Milk".into()];
    let milk = s.add_list_items(&by, &list, &order, &none()).unwrap();
    assert_eq!(
        s.add_list_items(&by, &list, &order, &add).unwrap().entry,
        None
    );
    assert_eq!(s.clear_ticked(&by, &list, &clear).unwrap().entry, None);
    s.tick_list_item(&by, &milk.id, true, &none()).unwrap();
    let retry = s.add_list_items(&by, &list, &order, &add).unwrap();
    assert!(retry.repeated && retry.entry.is_none());
    let retry = s.clear_ticked(&by, &list, &clear).unwrap();
    assert!(retry.repeated && retry.entry.is_none());
    assert_eq!(s.list(&list).unwrap().unwrap().ticked[0].id, milk.id);
}

#[test]
fn a_list_delivery_survives_rename_clear_and_removal() {
    let mut w = riveras();
    let by = phone(&w, SAM);
    let s = w.store(SAM);
    let list = s.add_list(&by, "Packing", Some("box"), &none()).unwrap().id;
    let mat = s
        .add_list_items(&by, &list, &["Mat".into()], &none())
        .unwrap()
        .id;
    let edit = SaveOptions::token("change mat");
    let changed = s.edit_list_item(&by, &mat, "Tent", &edit).unwrap();
    let retry = s.edit_list_item(&by, &mat, "Tent", &edit).unwrap();
    assert!(retry.repeated);
    assert_eq!(retry.id, changed.id);
    assert_eq!(retry.entry, changed.entry);
    s.tick_list_item(&by, &changed.id, true, &none()).unwrap();
    let clear = SaveOptions::token("clear tent");
    let cleared = s.clear_ticked(&by, &list, &clear).unwrap();
    let retry = s.clear_ticked(&by, &list, &clear).unwrap();
    assert_eq!(retry.entry, cleared.entry);
    assert!(retry.repeated);
    let remove = SaveOptions::token("remove packing");
    let removed = s.remove_list(&by, &list, &remove).unwrap();
    let retry = s.remove_list(&by, &list, &remove).unwrap();
    assert_eq!(retry.entry, removed.entry);
    assert!(retry.repeated);
    s.undo(removed.entry.unwrap(), sam()).unwrap();
    s.undo(cleared.entry.unwrap(), sam()).unwrap();
    assert_eq!(s.list(&list).unwrap().unwrap().ticked[0].id, changed.id);
}

#[test]
fn a_repeated_duplicate_tick_does_not_earn_a_new_star_after_take_back() {
    use crate::chores::ChartChange;
    let mut w = riveras();
    let by = phone(&w, SAM);
    let job = chore(&mut w, "Feed Biscuit", 1, vec![nora()]);
    let s = w.store(SAM);
    let id = nora();
    let tick = ChartChange::Tick(&job, None, &id, day());
    let first = s.change_chart(&by, tick, None, &none()).unwrap();
    let opts = SaveOptions::token("second tap");
    let duplicate = s.change_chart(&by, tick, None, &opts).unwrap();
    assert!(duplicate.entry.is_none());
    s.take_back_star(&by, &first.id, &none()).unwrap();
    let repeated = s.change_chart(&by, tick, None, &opts).unwrap();
    assert_eq!(repeated.id, first.id);
    assert!(repeated.repeated && repeated.entry.is_none());
    assert_eq!(s.stars().unwrap().1, 0);
}

#[test]
fn a_late_tick_for_a_deleted_child_still_inflates_the_family_goal() {
    let mut w = riveras();
    let job = chore(&mut w, "Dishes", 1, vec![eli()]);
    let goal = NewReward {
        title: "Movie".into(),
        icon: None,
        child: None,
        stars: 3,
    };
    let by = phone(&w, SAM);
    w.store(SAM).add_reward(&by, &goal, &none()).unwrap();
    w.sync();
    let deleted = w.store(SAM).delete_entity(&sam(), &eli(), &none()).unwrap();
    let by = phone(&w, JO);
    let tick = w
        .store(JO)
        .tick_chore(&by, &job, &eli(), day(), &none())
        .unwrap();
    w.sync();
    w.assert_converged();
    for d in [SAM, JO] {
        let s = w.store(d);
        assert!(crate::deleting::is_deleted(&s.conn, &eli()).unwrap());
        assert!(s.live("chores_done", &tick.id).unwrap());
        let chart = s.chores_on(day()).unwrap();
        assert!(chart.children.iter().all(|c| c.child != eli()));
        // Separate deletion defect. The family still gets a star that no child shows.
        assert_eq!(chart.family.unwrap().have, 1);
    }
    w.store(SAM).undo(deleted.entry.unwrap(), sam()).unwrap();
    w.sync();
    w.assert_converged();
    for d in [SAM, JO] {
        let chart = w.store(d).chores_on(day()).unwrap();
        let child = chart.children.iter().find(|c| c.child == eli()).unwrap();
        assert_eq!(child.stars, 1);
        assert_eq!(chart.family.unwrap().have, 1);
    }
}
