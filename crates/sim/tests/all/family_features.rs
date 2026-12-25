//! Multi-device simulation tests for lists, chores, device settings, screen calendars, colours, private items,
//! shared devices joining by copy, backup/recovery, and `rebuild()` convergence across all 9 new tables.

use homefellow_core::chores::{NewChore, NewReward, EVERY_DAY};
use homefellow_core::family_lists::groceries_id;
use homefellow_core::family_screen::DeviceSettingsChange;
use homefellow_core::home::PersonFields;
use homefellow_core::limits::Role;
use homefellow_core::{
    AgendaOptions, CopyState, Field, KindFields, NewEntity, NewTodo, SaveOptions, Timing, Who,
    Write,
};
use homefellow_protocol::mailbox::{QueueSettings, DAY_MS};
use homefellow_protocol::{FullDate, Kind, Moment, RowId, Value};
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn day(s: &str) -> FullDate {
    FullDate::parse(s).unwrap()
}

fn drop_what_all_hold(sim: &Sim) {
    sim.queue.prune();
    sim.advance(4 * DAY_MS);
    sim.queue.prune();
}

/// Sets up Sam (adult), Jo (adult), Nora's iPad (child), and a Kitchen screen (shared) with Nora & Eli as
/// children in the household.
fn riveras_family(
    seed: u64,
) -> (
    Sim,
    SimDevice,
    SimDevice,
    SimDevice,
    SimDevice,
    String,
    RowId,
    RowId,
) {
    let mut sim = Sim::new(seed, 5);
    sim.queue.set_settings(Some(QueueSettings::default()));

    let mut sam = sim.device("sam");
    sam.dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    let words = sam.dev().set_recovery().unwrap().to_string();
    sam.dev().recovery_shown().unwrap();
    // Add Sam, Jo, Nora, Eli as people.
    sam.dev()
        .store_mut()
        .save(
            Who::person(sam_p()),
            Kind::Add,
            vec![
                Write::add_with_id(
                    "entity",
                    sam_p(),
                    [("type", t("person")), ("name", t("Sam"))],
                ),
                Write::set("person", sam_p(), [("role", t("adult"))]),
                Write::add_with_id("entity", jo_p(), [("type", t("person")), ("name", t("Jo"))]),
                Write::set("person", jo_p(), [("role", t("adult"))]),
            ],
        )
        .unwrap();
    let nora = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Nora".into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    role: Field::Set("child".into()),
                    birthday: Field::Set(homefellow_protocol::Date::parse("2017-04-02").unwrap()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    let eli = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Eli".into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    role: Field::Set("child".into()),
                    birthday: Field::Set(homefellow_protocol::Date::parse("2020-06-11").unwrap()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;

    // Jo joins as adult; Nora's iPad joins as child; Kitchen screen joins as shared via invite with copy.
    let jo_inv = sam.dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    jo.dev()
        .join(&jo_inv, "Jo's iPhone", Some(jo_p()).into())
        .unwrap();

    let nora_inv = sam.dev().invite(false).unwrap().to_text();
    let mut nora_ipad = sim.device("nora_ipad");
    nora_ipad
        .dev()
        .join(&nora_inv, "Nora's iPad", Some(nora.clone()).into())
        .unwrap();

    settle(&mut [&mut sam, &mut jo, &mut nora_ipad]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad]);

    let (screen_inv, left) = sam.dev().invite_with_copy(false, true).unwrap();
    assert!(left);
    let mut screen = sim.device("kitchen_screen");
    screen
        .dev()
        .join_as_shared(&screen_inv.to_text(), "Kitchen iPad")
        .unwrap();
    let screen_id = RowId::from_bytes(*screen.dev().device_id().unwrap().as_bytes());
    sam.dev()
        .store_mut()
        .set_device_settings(
            &Who::person(sam_p()),
            &screen_id,
            &DeviceSettingsChange {
                shared: Some(true),
                name: Some("The kitchen screen".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    sam.dev()
        .store_mut()
        .set_screen_code(&Who::person(sam_p()), &screen_id, Some("2468"), &none())
        .unwrap();

    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    assert_eq!(sam.dev().store().role().unwrap(), Role::GrownUp);
    assert_eq!(nora_ipad.dev().store().role().unwrap(), Role::Child);
    assert_eq!(screen.dev().store().role().unwrap(), Role::Shared);

    (sim, sam, jo, nora_ipad, screen, words, nora, eli)
}

#[test]
fn a_stale_admission_cannot_reclassify_a_phone_on_other_devices() {
    use homefellow_core::DeviceType;
    let (_sim, mut sam, mut jo, ..) = riveras_family(879);
    let here = RowId::from_bytes(*sam.dev().device_id().unwrap().as_bytes());
    sam.dev().say_device_type(DeviceType::Phone).unwrap();
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(
        jo.dev().store().device_type(&here).unwrap(),
        DeviceType::Phone
    );
    sam.dev().setup_device_type(DeviceType::Tablet).unwrap();
    assert!(sam
        .dev()
        .join("invalid", "Sam's tablet", Some(sam_p()).into())
        .is_err());
    settle(&mut [&mut sam, &mut jo]);
    assert_eq!(sam.dev().device_type().unwrap(), DeviceType::Phone);
    assert_eq!(
        jo.dev().store().device_type(&here).unwrap(),
        DeviceType::Phone
    );
    agree(&mut [&mut sam, &mut jo]);
}

#[test]
fn adults_can_repeatedly_toggle_an_app_across_the_household() {
    let (_sim, mut sam, mut jo, mut child, mut screen, ..) = riveras_family(925);
    for enabled in [true, false, true] {
        let (device, person) = if enabled {
            (&mut sam, sam_p())
        } else {
            (&mut jo, jo_p())
        };
        device
            .dev()
            .store_mut()
            .set_household_app(&person, "lists", enabled, &none())
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut child, &mut screen]);
        agree(&mut [&mut sam, &mut jo, &mut child, &mut screen]);
        for d in [&mut sam, &mut jo, &mut child, &mut screen] {
            assert_eq!(d.dev().store().household_apps().unwrap()["lists"], enabled);
        }
    }
}

#[test]
fn a_personal_tablet_limits_photo_reads_while_showing_the_family_screen() {
    use homefellow_core::{NewPhotoCollection, PhotoCollectionsFilter};
    let (_sim, mut sam, mut jo, mut child, mut screen, ..) = riveras_family(926);
    for (title, kind) in [("Riveras", "holiday_card"), ("Kitchen", "frame")] {
        sam.dev()
            .store_mut()
            .add_photo_collection(
                &sam_p(),
                &NewPhotoCollection {
                    title: title.into(),
                    kind: Some(kind.into()),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
    }
    let tablet = RowId::from_bytes(*jo.dev().device_id().unwrap().as_bytes());
    for enabled in [true, false] {
        sam.dev()
            .store_mut()
            .set_device_settings(
                &Who::person(sam_p()),
                &tablet,
                &DeviceSettingsChange {
                    family_screen: Some(enabled),
                    ..Default::default()
                },
                &none(),
            )
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut child, &mut screen]);
        agree(&mut [&mut sam, &mut jo, &mut child, &mut screen]);
        assert_eq!(jo.dev().store().role().unwrap(), Role::GrownUp);
        for (device, expected) in [
            (&mut sam, 2),
            (&mut jo, if enabled { 1 } else { 2 }),
            (&mut child, 2),
            (&mut screen, 1),
        ] {
            let visible = device
                .dev()
                .store()
                .photo_collections(&PhotoCollectionsFilter::default())
                .unwrap();
            assert_eq!(visible.len(), expected);
            if expected == 1 {
                assert_eq!(visible[0].kind, "frame");
            }
        }
    }
}

#[test]
fn lists_private_lists_and_concurrent_edits_converge_across_all_devices() {
    let (_sim, mut sam, mut jo, mut nora_ipad, mut screen, _words, nora, _eli) =
        riveras_family(901);
    let sam_who = Who::person(sam_p());
    let jo_who = Who::person(jo_p());
    let nora_who = Who::person(nora.clone());
    let screen_who = Who::actor("screen");

    // Sam creates a custom private list; Groceries stays public.
    let gifts = sam
        .dev()
        .store_mut()
        .add_list(&sam_who, "Birthday gifts", Some("gift"), &none())
        .unwrap()
        .id;
    sam.dev()
        .store_mut()
        .set_private(&sam_who, "list", &gifts, true, &none())
        .unwrap();
    sam.dev()
        .store_mut()
        .add_list_items(&sam_who, &gifts, &["Bicycle".into()], &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);

    // Concurrent offline list_item adds, ticks, edits, and clears across all 4 devices.
    let milk = sam
        .dev()
        .store_mut()
        .add_list_items(
            &sam_who,
            &groceries_id(),
            &["milk".into(), "Bread".into()],
            &none(),
        )
        .unwrap()
        .id;
    jo.dev()
        .store_mut()
        .add_list_items(
            &jo_who,
            &groceries_id(),
            &["Milk".into(), "Eggs".into()],
            &none(),
        )
        .unwrap();
    nora_ipad
        .dev()
        .store_mut()
        .add_list_items(&nora_who, &groceries_id(), &["Apples".into()], &none())
        .unwrap();
    screen
        .dev()
        .store_mut()
        .add_list_items(&screen_who, &groceries_id(), &["Bananas".into()], &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);

    // Tick milk, capitalization-edit it preserving ticked state, then clear ticked.
    jo.dev()
        .store_mut()
        .tick_list_item(&jo_who, &milk, true, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    sam.dev()
        .store_mut()
        .edit_list_item(&sam_who, &milk, "Milk", &none())
        .unwrap();
    let v = sam.dev().store().list(&groceries_id()).unwrap().unwrap();
    assert!(v.ticked.iter().any(|i| i.text == "Milk" && i.ticked));
    sam.dev()
        .store_mut()
        .clear_ticked(&sam_who, &groceries_id(), &none())
        .unwrap();

    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);

    // Private list is visible on Sam/Jo/Nora (family_screen=false) and hidden on shared screen & when family_screen=true.
    assert_eq!(jo.dev().store().lists().unwrap().len(), 2);
    assert!(jo.dev().store().list(&gifts).unwrap().unwrap().private);
    assert_eq!(screen.dev().store().lists().unwrap().len(), 1);
    assert!(screen.dev().store().list(&gifts).unwrap().is_none());

    let jo_dev = RowId::from_bytes(*jo.dev().device_id().unwrap().as_bytes());
    jo.dev()
        .store_mut()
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
    assert_eq!(jo.dev().store().lists().unwrap().len(), 1);
    assert!(jo.dev().store().list(&gifts).unwrap().is_none());

    // Rebuild convergence check.
    let dir = tempfile::tempdir().unwrap();
    let rebuilt = sam
        .dev()
        .store()
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap();
    assert_eq!(
        sam.snapshot().differences(&rebuilt.snapshot().unwrap()),
        Vec::<String>::new()
    );
}

#[test]
fn chores_concurrent_offline_ticks_and_rewards_across_midnight_and_same_day_have_no_debt() {
    let (sim, mut sam, mut jo, mut nora_ipad, mut screen, _words, nora, eli) = riveras_family(902);
    let sam_who = Who::person(sam_p());
    let jo_who = Who::person(jo_p());
    let nora_who = Who::person(nora.clone());

    let feed = sam
        .dev()
        .store_mut()
        .add_chore(
            &sam_who,
            &NewChore {
                title: "Feed Biscuit".into(),
                icon: Some("bowl".into()),
                days: EVERY_DAY,
                stars: 3,
                for_whom: vec![nora.clone(), eli.clone()],
            },
            &none(),
        )
        .unwrap()
        .id;
    let movie = sam
        .dev()
        .store_mut()
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Movie night".into(),
                icon: Some("film".into()),
                stars: 6,
                child: Some(nora.clone()),
            },
            &none(),
        )
        .unwrap()
        .id;
    let pancakes = sam
        .dev()
        .store_mut()
        .add_reward(
            &sam_who,
            &NewReward {
                title: "Pancake Saturday".into(),
                icon: Some("treat".into()),
                stars: 9,
                child: None,
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);

    // Offline ticks from Nora's iPad, kitchen screen, and Jo at the same time.
    let d1 = day("2026-12-01");
    let d2 = day("2026-12-02");
    let t_nora_1 = nora_ipad
        .dev()
        .store_mut()
        .tick_chore(&nora_who, &feed, &nora, d1, &none())
        .unwrap()
        .id;
    nora_ipad
        .dev()
        .store_mut()
        .tick_chore(&nora_who, &feed, &nora, d2, &none())
        .unwrap();
    // Duplicate tick from Jo on d2 counts once.
    jo.dev()
        .store_mut()
        .tick_chore(&jo_who, &feed, &nora, d2, &none())
        .unwrap();
    screen
        .dev()
        .store_mut()
        .tick_chore(
            &Who {
                by: Some(eli.clone()),
                actor: Some("screen".into()),
            },
            &feed,
            &eli,
            d2,
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);

    // Nora has 6 stars; family has 9 stars.
    let chart = sam.dev().store().chores_on(d2).unwrap();
    assert_eq!(
        chart
            .children
            .iter()
            .find(|c| c.child == nora)
            .unwrap()
            .stars,
        6
    );
    assert_eq!(chart.family.as_ref().unwrap().have, 9);

    // Two offline grown-ups give Nora's 6-star reward ACROSS MIDNIGHT (Dec 2 & Dec 3).
    sim.advance(5_000);
    sam.dev()
        .store_mut()
        .give_reward(&sam_who, &movie, d2, &none())
        .unwrap();
    sim.advance(5_000);
    jo.dev()
        .store_mut()
        .give_reward(&jo_who, &movie, day("2026-12-03"), &none())
        .unwrap();
    // Screen gives the family reward with the grown-ups' code.
    sim.advance(5_000);
    screen
        .dev()
        .store_mut()
        .give_reward_with_code("2468", &pancakes, d2, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);

    // Take back one pre-reward star: must NOT create negative debt!
    sim.advance(5_000);
    sam.dev()
        .store_mut()
        .take_back_star(&sam_who, &t_nora_1, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    assert_eq!(
        jo.dev()
            .store()
            .chores_on(d2)
            .unwrap()
            .children
            .iter()
            .find(|c| c.child == nora)
            .unwrap()
            .stars,
        0
    );

    // Earn 3 new stars on d3: must show 3 (zero debt!).
    sim.advance(5_000);
    let d3 = day("2026-12-03");
    nora_ipad
        .dev()
        .store_mut()
        .tick_chore(&nora_who, &feed, &nora, d3, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    assert_eq!(
        sam.dev()
            .store()
            .chores_on(d3)
            .unwrap()
            .children
            .iter()
            .find(|c| c.child == nora)
            .unwrap()
            .stars,
        3
    );
    assert_eq!(
        sam.dev()
            .store()
            .chores_on(d3)
            .unwrap()
            .family
            .as_ref()
            .unwrap()
            .have,
        3
    );

    // Same-day concurrent offline give_reward from both Sam and Jo -> resets to 0, no debt on d4!
    sim.advance(5_000);
    sam.dev()
        .store_mut()
        .give_reward(&sam_who, &movie, d3, &none())
        .unwrap();
    sim.advance(5_000);
    jo.dev()
        .store_mut()
        .give_reward(&jo_who, &movie, d3, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    assert_eq!(
        nora_ipad
            .dev()
            .store()
            .chores_on(d3)
            .unwrap()
            .children
            .iter()
            .find(|c| c.child == nora)
            .unwrap()
            .stars,
        0
    );

    sim.advance(5_000);
    let d4 = day("2026-12-04");
    nora_ipad
        .dev()
        .store_mut()
        .tick_chore(&nora_who, &feed, &nora, d4, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    assert_eq!(
        jo.dev()
            .store()
            .chores_on(d4)
            .unwrap()
            .children
            .iter()
            .find(|c| c.child == nora)
            .unwrap()
            .stars,
        3
    );

    // Rebuild produces identical state and star counts.
    let dir = tempfile::tempdir().unwrap();
    let rebuilt = jo
        .dev()
        .store()
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap();
    assert_eq!(
        jo.snapshot().differences(&rebuilt.snapshot().unwrap()),
        Vec::<String>::new()
    );
    assert_eq!(
        rebuilt
            .chores_on(d4)
            .unwrap()
            .children
            .iter()
            .find(|c| c.child == nora)
            .unwrap()
            .stars,
        3
    );
}

#[test]
fn settings_screen_calendars_colours_private_items_copy_backup_recovery_and_rebuild_converge() {
    let (mut sim, mut sam, mut jo, mut nora_ipad, mut screen, words, nora, _eli) =
        riveras_family(903);
    let sam_who = Who::person(sam_p());
    let nora_who = Who::person(nora.clone());

    // Colours, private to-do, private note, private list, calendar + screen_calendar on screen & Nora's iPad.
    sam.dev()
        .store_mut()
        .set_colour(&sam_who, &nora, Some("rose"), &none())
        .unwrap();
    let gifts = sam
        .dev()
        .store_mut()
        .add_list(&sam_who, "Gifts", Some("gift"), &none())
        .unwrap()
        .id;
    sam.dev()
        .store_mut()
        .set_private(&sam_who, "list", &gifts, true, &none())
        .unwrap();
    sam.dev()
        .store_mut()
        .add_list_items(&sam_who, &gifts, &["Scooter".into()], &none())
        .unwrap();
    let priv_todo = sam
        .dev()
        .store_mut()
        .add_todo(
            &sam_p(),
            &NewTodo {
                title: "Secret errand".into(),
                timing: Timing::On {
                    due: day("2026-12-02"),
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    sam.dev()
        .store_mut()
        .set_private(&sam_who, "todo", &priv_todo, true, &none())
        .unwrap();
    let priv_note = sam
        .dev()
        .store_mut()
        .add_note(
            &sam_p(),
            &sam_p(),
            day("2026-12-02"),
            "Private note",
            &none(),
        )
        .unwrap()
        .id;
    sam.dev()
        .store_mut()
        .set_private(&sam_who, "note", &priv_note, true, &none())
        .unwrap();

    let cal = RowId::random();
    let ev = RowId::random();
    let sam_dev = RowId::from_bytes(*sam.dev().device_id().unwrap().as_bytes());
    let time = homefellow_core::group([
        ("starts", t("2026-12-02T14:00")),
        ("ends", t("2026-12-02T15:00")),
        ("all_day", Value::Bool(false)),
        ("time_zone", t("UTC")),
        ("repeats", Value::Null),
    ]);
    sam.dev()
        .store_mut()
        .save(
            sam_who.clone(),
            Kind::Add,
            vec![
                Write::add_with_id(
                    "calendar",
                    cal.clone(),
                    [
                        ("name", t("Work")),
                        ("sent_by", Value::from(&sam_dev)),
                        ("shown_as", t("everything")),
                    ],
                ),
                Write::add_with_id(
                    "event",
                    ev.clone(),
                    [
                        ("title", t("1:1")),
                        ("note", t("Private note")),
                        ("time", time),
                        ("calendar", Value::from(&cal)),
                    ],
                ),
            ],
        )
        .unwrap();
    let screen_id = RowId::from_bytes(*screen.dev().device_id().unwrap().as_bytes());
    sam.dev()
        .store_mut()
        .set_screen_calendar(&sam_who, &screen_id, &cal, Some("busy_only"), &none())
        .unwrap();

    // Child device sets its own family_screen and screen_calendar!
    let nora_dev = RowId::from_bytes(*nora_ipad.dev().device_id().unwrap().as_bytes());
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    nora_ipad
        .dev()
        .store_mut()
        .set_device_settings(
            &nora_who,
            &nora_dev,
            &DeviceSettingsChange {
                family_screen: Some(true),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    nora_ipad
        .dev()
        .store_mut()
        .set_screen_calendar(&nora_who, &nora_dev, &cal, Some("off"), &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen]);

    // Check screen & Nora's iPad visibility.
    let from = Moment::parse("2026-12-02T00:00:00.000Z").unwrap();
    let to = Moment::parse("2026-12-03T00:00:00.000Z").unwrap();
    let sc_agenda = screen
        .dev()
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    assert_eq!(sc_agenda.items.len(), 1);
    assert_eq!(
        (
            sc_agenda.items[0].title.as_deref(),
            sc_agenda.items[0].note.as_deref()
        ),
        (None, None)
    );
    assert!(nora_ipad
        .dev()
        .agenda(from, to, &AgendaOptions::default())
        .unwrap()
        .items
        .is_empty());
    assert!(nora_ipad.dev().store().list(&gifts).unwrap().is_none());
    assert!(nora_ipad.dev().store().notes(&sam_p()).unwrap().is_empty());

    // Write a backup, drop mailbox history, and verify a second shared device joining by copy AND a recovered
    // device loading the backup converge identically to all existing devices!
    let backup = sim.dir().join("family.backup");
    sam.dev().write_backup(&backup).unwrap();
    drop_what_all_hold(&sim);

    let (second_inv, left) = sam.dev().invite_with_copy(false, true).unwrap();
    assert!(left);
    let mut screen2 = sim.device("hall_screen");
    screen2
        .dev()
        .join_as_shared(&second_inv.to_text(), "Hall screen")
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen, &mut screen2]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut screen, &mut screen2]);
    assert_eq!(
        screen2.dev().store().colours().unwrap()[&nora].colour,
        "rose"
    );
    assert!(screen2.dev().store().list(&gifts).unwrap().is_none());

    // Recover a new adult phone and load the backup.
    let mut recovered = sim.device("recovered");
    let r = recovered
        .dev()
        .recover(ADDRESS, &words, "Sam's new iPhone", Some(sam_p()).into())
        .unwrap();
    assert!(
        r.stopped.is_none() || r.stopped == Some(homefellow_core::Stop::WaitingForCopy),
        "{r:?}"
    );
    let loaded = recovered.dev().load_backup(&backup, Some(&words)).unwrap();
    assert_eq!(loaded.state, CopyState::Filled);
    settle(&mut [
        &mut sam,
        &mut jo,
        &mut nora_ipad,
        &mut screen,
        &mut screen2,
        &mut recovered,
    ]);
    agree(&mut [
        &mut sam,
        &mut jo,
        &mut nora_ipad,
        &mut screen,
        &mut screen2,
        &mut recovered,
    ]);
    assert!(
        recovered
            .dev()
            .store()
            .list(&gifts)
            .unwrap()
            .unwrap()
            .private
    );
    assert_eq!(
        recovered.dev().store().colours().unwrap()[&nora].colour,
        "rose"
    );

    // Rebuild convergence on the recovered store.
    let dir = tempfile::tempdir().unwrap();
    let rebuilt = recovered
        .dev()
        .store()
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap();
    assert_eq!(
        recovered
            .snapshot()
            .differences(&rebuilt.snapshot().unwrap()),
        Vec::<String>::new()
    );
}

#[test]
fn ask_list_changes_and_one_undo_reach_the_other_phone_together() {
    use homefellow_core::ask::proposals::{commit_proposal, propose, undo_applied_proposal};
    let (_sim, mut sam, mut jo, ..) = riveras_family(834);
    let today = day("2026-11-24");
    let list = groceries_id();
    sam.dev()
        .store_mut()
        .add_list_items(
            &Who::person(sam_p()),
            &list,
            &["Milk".into(), "Eggs".into()],
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);
    for op in ["tick", "remove_items"] {
        let store = sam.dev().store_mut();
        let mut card = propose(
            store,
            "list_write",
            &serde_json::json!({"op": op, "list":"Groceries", "items":"Milk, Eggs"}),
            today,
            "prop_1".into(),
        )
        .unwrap()
        .unwrap();
        let opts = SaveOptions::token(op);
        let saved = commit_proposal(store, &sam_p(), &mut card, None, today, &opts).unwrap();
        let replay = commit_proposal(store, &sam_p(), &mut card, None, today, &opts).unwrap();
        assert!(replay.repeated);
        assert_eq!(saved.entry, replay.entry);

        settle(&mut [&mut sam, &mut jo]);
        let view = jo.dev().store().list(&list).unwrap().unwrap();
        assert!(view.to_get.is_empty());
        assert_eq!(view.ticked.len(), if op == "tick" { 2 } else { 0 });

        undo_applied_proposal(
            sam.dev().store_mut(),
            &sam_p(),
            &saved.entry.unwrap().to_text(),
            &none(),
        )
        .unwrap();
        settle(&mut [&mut sam, &mut jo]);
        agree(&mut [&mut sam, &mut jo]);
        let view = jo.dev().store().list(&list).unwrap().unwrap();
        assert_eq!(view.to_get.len(), 2);
        assert!(view.ticked.is_empty());
    }
}

#[test]
fn ask_cannot_remove_a_whole_series_using_a_card_for_a_single_event() {
    use homefellow_core::ask::proposals::{commit_proposal, propose};
    let (_sim, mut sam, mut jo, _, _, _, nora, _) = riveras_family(835);
    let today = day("2026-11-24");
    let mut add = propose(
        sam.dev().store(),
        "calendar_write",
        &serde_json::json!({
            "op":"add", "title":"Piano", "starts":"2026-11-26T16:00",
            "who":"Nora", "notes":"Bring music"
        }),
        today,
        "prop_1".into(),
    )
    .unwrap()
    .unwrap();
    let saved = commit_proposal(
        sam.dev().store_mut(),
        &sam_p(),
        &mut add,
        None,
        today,
        &none(),
    )
    .unwrap();
    let mut remove = propose(
        sam.dev().store(),
        "calendar_write",
        &serde_json::json!({
            "op":"remove", "title":"Piano", "match_date":"2026-11-26"
        }),
        today,
        "prop_2".into(),
    )
    .unwrap()
    .unwrap();
    settle(&mut [&mut sam, &mut jo]);

    let store = jo.dev().store_mut();
    assert_eq!(
        store.row("event", &saved.id).unwrap().unwrap().get("note"),
        &t("Bring music")
    );
    assert!(store
        .rows("event_for", false)
        .unwrap()
        .iter()
        .any(|row| row.get("event") == &Value::from(&saved.id)
            && row.get("entity") == &Value::from(&nora)));
    store
        .change_own_event(
            &jo_p(),
            &saved.id,
            &homefellow_core::OwnEventChange {
                repeats: Field::Set("FREQ=WEEKLY".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo]);

    let store = sam.dev().store_mut();
    assert!(commit_proposal(store, &sam_p(), &mut remove, None, today, &none()).is_err());
    let events = store.rows("event", false).unwrap();
    let piano = events
        .iter()
        .find(|row| row.id == saved.id.to_text())
        .unwrap();
    assert_eq!(piano.get("repeats"), &t("FREQ=WEEKLY"));
    agree(&mut [&mut sam, &mut jo]);
}

#[test]
fn edit_group_refusal_and_retry_only_deliver_the_completed_form() {
    let (_sim, mut sam, mut jo, mut nora, mut screen, ..) = riveras_family(990);
    let by = Who::person(sam_p());
    let create = SaveOptions::token("gift-list");
    let save = |store: &mut homefellow_core::Store, refuse: bool| {
        homefellow_core::edit_group(store, |s| -> homefellow_core::Result<RowId> {
            let row = s.add_list(&by, "Gifts", None, &create)?;
            let target = if refuse {
                groceries_id()
            } else {
                row.id.clone()
            };
            s.set_private(
                &by,
                "list",
                &target,
                true,
                &SaveOptions::token("hide-gifts"),
            )?;
            Ok(row.id)
        })
    };
    assert!(save(sam.dev().store_mut(), true).is_err());
    settle(&mut [&mut sam, &mut jo, &mut nora, &mut screen]);
    assert!(jo
        .dev()
        .store()
        .lists()
        .unwrap()
        .iter()
        .all(|l| l.name != "Gifts"));
    let id = save(sam.dev().store_mut(), false).unwrap();
    assert_eq!(save(sam.dev().store_mut(), false).unwrap(), id);
    settle(&mut [&mut sam, &mut jo, &mut nora, &mut screen]);
    let lists = jo.dev().store().lists().unwrap();
    assert_eq!(lists.iter().filter(|l| l.name == "Gifts").count(), 1);
    assert!(jo.dev().store().list(&id).unwrap().unwrap().private);
    assert!(screen.dev().store().list(&id).unwrap().is_none());
}

#[test]
fn setup_apps_cross_a_copy_but_never_reapply_on_join_recovery_or_later_edits() {
    use homefellow_core::{HouseholdSetup, Person};
    for children in [false, true] {
        let mut sim = Sim::new(731 + u64::from(children), 4);
        let mut sam = sim.device("sam");
        let setup = HouseholdSetup {
            time_zone: "America/Chicago",
            week_starts: "sunday",
            has_children: Some(children),
        };
        sam.dev()
            .start_with_setup(
                ADDRESS,
                "The Riveras",
                "Sam's phone",
                Person::New {
                    id: sam_p(),
                    name: "Sam".into(),
                },
                setup,
            )
            .unwrap();
        let words = sam.dev().set_recovery().unwrap().to_string();
        sam.dev().recovery_shown().unwrap();
        let invite = sam.dev().invite(true).unwrap().to_text();
        let mut jo = sim.device("jo");
        jo.dev()
            .join(
                &invite,
                "Jo's phone",
                Person::New {
                    id: jo_p(),
                    name: "Jo".into(),
                },
            )
            .unwrap();
        settle(&mut [&mut sam, &mut jo]);
        agree(&mut [&mut sam, &mut jo]);
        let choices = jo.dev().store().household_apps().unwrap();
        assert!(choices["lists"]);
        assert_eq!(choices["chores"], children);
        for app in ["lists", "chores"] {
            jo.dev()
                .store_mut()
                .set_household_app(&jo_p(), app, false, &none())
                .unwrap();
        }
        let eli = sam
            .dev()
            .store_mut()
            .add_entity(
                &sam_p(),
                &NewEntity {
                    name: "Eli".into(),
                    picture: None,
                    fields: KindFields::Person(PersonFields {
                        role: Field::Set("child".into()),
                        ..Default::default()
                    }),
                },
                &none(),
            )
            .unwrap()
            .id;
        settle(&mut [&mut sam, &mut jo]);
        let mut tablet = sim.device("tablet");
        let (invite, _) = sam.dev().invite_with_copy(false, true).unwrap();
        tablet
            .dev()
            .join(&invite.to_text(), "Eli's tablet", Person::Existing(eli))
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut tablet]);
        let mut restored = sim.device("restored");
        restored
            .dev()
            .recover(
                ADDRESS,
                &words,
                "Sam's new phone",
                Person::Existing(sam_p()),
            )
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut tablet, &mut restored]);
        agree(&mut [&mut sam, &mut jo, &mut tablet, &mut restored]);
        for d in [&mut sam, &mut jo, &mut tablet, &mut restored] {
            let apps = d.dev().store().household_apps().unwrap();
            assert!(!apps["lists"] && !apps["chores"]);
        }
        restored
            .dev()
            .store_mut()
            .set_household_app(&sam_p(), "lists", true, &none())
            .unwrap();
        settle(&mut [&mut sam, &mut jo, &mut tablet, &mut restored]);
        agree(&mut [&mut sam, &mut jo, &mut tablet, &mut restored]);
        assert!(tablet.dev().store().household_apps().unwrap()["lists"]);
    }
}

#[test]
fn a_private_list_stays_private_on_first_sync_and_one_undo_reverts_the_form() {
    use homefellow_core::family_lists::ListForm;
    let (_sim, mut sam, mut jo, mut ipad, mut screen, ..) = riveras_family(921);
    let who = Who::person(sam_p());
    let opts = SaveOptions::token("one-list");
    let create = ListForm::Create {
        name: "Birthday gifts".into(),
        icon: Some("gift".into()),
        private: true,
    };
    let made = sam
        .dev()
        .store_mut()
        .save_list(&who, &create, &opts)
        .unwrap();
    // No intervening call on this phone. A screen receives just the first entry.
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    assert!(screen.dev().store().list(&made.id).unwrap().is_none());
    assert!(jo.dev().store().list(&made.id).unwrap().unwrap().private);
    let retry = sam
        .dev()
        .store_mut()
        .save_list(&who, &create, &opts)
        .unwrap();
    assert_eq!(retry.id, made.id);
    assert!(retry.repeated);
    let edit = ListForm::Change {
        list: made.id.clone(),
        name: Some("School supplies".into()),
        icon: Some("box".into()),
        private: Some(false),
    };
    let updated = jo
        .dev()
        .store_mut()
        .save_list(&Who::person(jo_p()), &edit, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    let view = screen.dev().store().list(&made.id).unwrap().unwrap();
    assert_eq!(view.name, "School supplies");
    assert!(!view.private);
    jo.dev()
        .store_mut()
        .undo(updated.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    assert!(screen.dev().store().list(&made.id).unwrap().is_none());
    let restored = sam.dev().store().list(&made.id).unwrap().unwrap();
    assert_eq!(restored.name, "Birthday gifts");
    assert_eq!(restored.icon.as_deref(), Some("gift"));
    assert!(restored.private);
    sam.dev()
        .store_mut()
        .undo(made.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    assert!(jo.dev().store().list(&made.id).unwrap().is_none());
}

#[test]
fn a_private_todo_stays_hidden_on_delivery_and_after_an_offline_rename() {
    use homefellow_core::TodoChange;
    let (_sim, mut sam, mut jo, mut ipad, mut screen, ..) = riveras_family(922);
    let made = sam
        .dev()
        .store_mut()
        .add_todo(
            &sam_p(),
            &NewTodo {
                title: "Plan a surprise".into(),
                private: true,
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let id = &made.id;
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    assert!(!screen.dev().store().todo_facts().unwrap().contains_key(id));
    assert!(jo.dev().store().todo_facts().unwrap()[id].private);
    sam.dev()
        .store_mut()
        .change_todo(
            &sam_p(),
            id,
            &TodoChange {
                title: Field::Set("Order a cake".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    jo.dev()
        .store_mut()
        .change_todo(
            &jo_p(),
            id,
            &TodoChange {
                about: Some(vec![jo_p()]),
                timing: Some(Timing::On {
                    due: day("2026-12-21"),
                }),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    assert!(!screen.dev().store().todo_facts().unwrap().contains_key(id));
    let shared = sam
        .dev()
        .store_mut()
        .change_todo(
            &sam_p(),
            id,
            &TodoChange {
                title: Field::Set("Bring dessert".into()),
                private: Some(false),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    let visible = screen.dev().store().todo_facts().unwrap();
    assert_eq!(visible[id].title, "Bring dessert");
    assert_eq!(visible[id].about, [jo_p()]);
    assert_eq!(visible[id].timing.due, Some(day("2026-12-21")));
    sam.dev()
        .store_mut()
        .undo(shared.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    agree(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    assert!(!screen.dev().store().todo_facts().unwrap().contains_key(id));
    assert_eq!(
        jo.dev().store().todo_facts().unwrap()[id].title,
        "Order a cake"
    );
}

#[test]
fn booking_a_round_reaches_other_devices_and_one_undo_clears_it() {
    use homefellow_core::{todos::Booking, EventFamily, NewEvent};
    use homefellow_protocol::{EventStart, EventTime, Length};

    let (_sim, mut sam, mut jo, mut ipad, mut screen, ..) = riveras_family(923);
    let todo = sam
        .dev()
        .store_mut()
        .add_todo(
            &sam_p(),
            &NewTodo {
                title: "Take Biscuit to the groomer".into(),
                timing: Timing::Repeats {
                    every: Length::parse("P8W").unwrap(),
                    first_due: Some(day("2026-12-04")),
                },
                ..Default::default()
            },
            &none(),
        )
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    sam.dev()
        .store_mut()
        .skip(&sam_p(), &todo, day("2026-12-04"), &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    let booking = Booking {
        revision: jo.dev().store().todo_revision(&todo).unwrap(),
        todo: todo.clone(),
    };
    let visit = NewEvent {
        title: "Grooming".into(),
        time: EventTime {
            starts: Some(EventStart::Day(day("2026-12-05"))),
            ends: Some(EventStart::Day(day("2026-12-06"))),
            all_day: Some(true),
            time_zone: Some("America/Chicago".into()),
            repeats: None,
        },
        place: None,
    };
    let family = EventFamily::default();
    assert!(screen
        .dev()
        .store_mut()
        .book_appointment(&jo_p(), &visit, &family, &booking, &none())
        .is_err());
    let mut skipped = visit.clone();
    skipped.time.starts = Some(EventStart::Day(day("2026-12-04")));
    assert!(matches!(
        jo.dev()
            .store_mut()
            .book_appointment(&jo_p(), &skipped, &family, &booking, &none()),
        Err(homefellow_core::CoreError::Refused(
            homefellow_core::Refusal::RecordChanged
        ))
    ));
    let added = jo
        .dev()
        .store_mut()
        .book_appointment(&jo_p(), &visit, &family, &booking, &none())
        .unwrap();
    let entry = added.saved.entry.unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    for device in [&mut sam, &mut jo, &mut ipad, &mut screen] {
        let store = device.dev().store();
        assert_eq!(
            store.todo_facts().unwrap()[&todo]
                .timing
                .appointment
                .as_ref(),
            Some(&added.event)
        );
        assert!(store.row("event", &added.event).unwrap().is_some());
    }
    jo.dev().store_mut().undo(entry.id, jo_p()).unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    for device in [&mut sam, &mut jo, &mut ipad, &mut screen] {
        let store = device.dev().store();
        assert_eq!(store.todo_facts().unwrap()[&todo].timing.appointment, None);
        assert!(store.row("event", &added.event).unwrap().is_none());
    }
    assert!(same(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]));
}

#[test]
fn a_delayed_reward_confirmation_never_spends_the_next_rounds_stars() {
    use homefellow_core::{chores::ChartChange, CoreError, Refusal};
    let (_sim, mut sam, mut jo, mut ipad, mut screen, _, nora, _) = riveras_family(939);
    let by = Who::person(sam_p());
    let d = day("2026-12-02");
    let feed = sam
        .dev()
        .store_mut()
        .add_chore(
            &by,
            &NewChore {
                title: "Feed Biscuit".into(),
                icon: None,
                stars: 2,
                days: EVERY_DAY,
                for_whom: vec![nora.clone()],
            },
            &none(),
        )
        .unwrap()
        .id;
    let goal = sam
        .dev()
        .store_mut()
        .add_reward(
            &by,
            &NewReward {
                title: "Movie night".into(),
                icon: None,
                stars: 2,
                child: Some(nora.clone()),
            },
            &none(),
        )
        .unwrap()
        .id;
    let current = |store: &homefellow_core::Store| {
        store
            .chores_on(d)
            .unwrap()
            .children
            .into_iter()
            .find(|c| c.child == nora)
            .unwrap()
    };
    let version = current(sam.dev().store()).chores[0].edit_revision.clone();
    let tick = ChartChange::Tick(&feed, Some(&version), &nora, d);
    sam.dev()
        .store_mut()
        .change_chart(&by, tick, None, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    let first = current(screen.dev().store()).goal.unwrap();
    assert!(first.reached);
    let give = ChartChange::Give(&goal, Some(&first.edit_revision), d);
    let jo_who = Who::person(jo_p());
    let receipt = SaveOptions::token("movie-night");
    let given = jo
        .dev()
        .store_mut()
        .change_chart(&jo_who, give, None, &receipt)
        .unwrap();
    jo.dev()
        .store_mut()
        .change_chart(
            &jo_who,
            ChartChange::Tick(&feed, Some(&version), &nora, day("2026-12-03")),
            None,
            &none(),
        )
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    let second = current(screen.dev().store()).goal.unwrap();
    assert_eq!(second.have, first.have);
    assert_ne!(second.edit_revision, first.edit_revision);
    assert!(matches!(
        screen
            .dev()
            .store_mut()
            .change_chart(&Who::actor("screen"), give, Some("2468"), &none()),
        Err(CoreError::Refused(Refusal::RecordChanged))
    ));
    let retry = jo
        .dev()
        .store_mut()
        .change_chart(&jo_who, give, None, &receipt)
        .unwrap();
    assert_eq!(given.entry, retry.entry);
    assert_eq!(given.id, retry.id);
    assert!(retry.repeated);
    let dir = tempfile::tempdir().unwrap();
    let rebuilt = sam
        .dev()
        .store()
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap();
    assert_eq!(current(&rebuilt).goal.unwrap(), second);
    jo.dev()
        .store_mut()
        .undo(given.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    for copy in [&mut sam, &mut jo, &mut ipad, &mut screen] {
        assert_eq!(current(copy.dev().store()).stars, 4);
    }
}

#[test]
fn an_acknowledged_empty_list_action_cannot_change_a_later_shopping_trip() {
    let (_sim, mut sam, mut jo, mut ipad, mut screen, _, _, _) = riveras_family(940);
    let list = groceries_id();
    let sam_who = Who::person(sam_p());
    let jo_who = Who::person(jo_p());
    let words = ["Milk".into()];
    let milk = sam
        .dev()
        .store_mut()
        .add_list_items(&sam_who, &list, &words, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);

    // Sam adds Milk again, sees nothing to clear, then goes offline. Jo shops.
    let add = SaveOptions::token("milk already there");
    let clear = SaveOptions::token("clear before shopping");
    let phone = sam.dev().store_mut();
    assert!(phone
        .add_list_items(&sam_who, &list, &words, &add)
        .unwrap()
        .entry
        .is_none());
    assert!(phone
        .clear_ticked(&sam_who, &list, &clear)
        .unwrap()
        .entry
        .is_none());
    let bought = jo
        .dev()
        .store_mut()
        .tick_list_item(&jo_who, &milk.id, true, &none())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);

    let phone = sam.dev().store_mut();
    for result in [
        phone.add_list_items(&sam_who, &list, &words, &add).unwrap(),
        phone.clear_ticked(&sam_who, &list, &clear).unwrap(),
    ] {
        assert!(result.repeated && result.entry.is_none());
    }
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    for copy in [&mut sam, &mut jo, &mut ipad, &mut screen] {
        let current = copy.dev().store().list(&list).unwrap().unwrap();
        assert!(current.to_get.is_empty());
        assert_eq!(current.ticked[0].id, milk.id);
        assert_eq!(current.chips, ["Milk"]);
    }
    let dir = tempfile::tempdir().unwrap();
    let rebuilt = sam
        .dev()
        .store()
        .rebuild(dir.path().join("rebuilt.sqlite"))
        .unwrap();
    assert_eq!(
        rebuilt.list(&list).unwrap(),
        jo.dev().store().list(&list).unwrap()
    );
    jo.dev()
        .store_mut()
        .undo(bought.entry.unwrap(), jo_p())
        .unwrap();
    settle(&mut [&mut sam, &mut jo, &mut ipad, &mut screen]);
    for copy in [&mut sam, &mut jo, &mut ipad, &mut screen] {
        let current = copy.dev().store().list(&list).unwrap().unwrap();
        assert_eq!(current.to_get[0].id, milk.id);
        assert_eq!(
            current.to_get[0].added.as_ref().unwrap().person,
            Some(sam_p())
        );
        assert!(current.ticked.is_empty());
    }
}

#[test]
fn merge_moves_contact_link_but_keeps_offline_label_and_late_link() {
    use homefellow_core::{ContactChange, NewContact};

    let (sim, mut sam, mut jo, _, _, _, nora, _) = riveras_family(1904);
    let from = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &NewEntity {
                name: "Nora R".into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    role: Field::Set("child".into()),
                    ..Default::default()
                }),
            },
            &none(),
        )
        .unwrap()
        .id;
    let contact = NewContact {
        label: "Nora".into(),
        person: Some(from.clone()),
        ..Default::default()
    };
    let id = sam
        .dev()
        .store_mut()
        .add_contact(&sam_p(), &contact, &none())
        .unwrap()
        .id;
    settle(&mut [&mut sam, &mut jo]);

    jo.wire.set_offline(true);
    let merged = sam
        .dev()
        .store_mut()
        .merge_people(&sam_p(), &from, &nora, &none())
        .unwrap()
        .entry
        .unwrap();
    jo.dev()
        .store_mut()
        .change_contact(
            &jo_p(),
            &id,
            &ContactChange {
                label: Field::Set("The Riveras".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();
    let late = jo
        .dev()
        .store_mut()
        .add_contact(&jo_p(), &contact, &none())
        .unwrap()
        .id;
    jo.wire.set_offline(false);

    for (pass, expected) in [nora, from.clone()].into_iter().enumerate() {
        if pass == 1 {
            sam.dev().store_mut().undo(merged, sam_p()).unwrap();
        }
        settle(&mut [&mut sam, &mut jo]);
        agree(&mut [&mut sam, &mut jo]);
        for d in [&mut sam, &mut jo] {
            d.restart();
            let path = sim.dir().join(format!("contacts-{pass}-{}.sqlite", d.name));
            let store = d.dev().store();
            let rebuilt = store.rebuild(&path).unwrap();
            for copy in [store, &rebuilt] {
                let edited = copy.contact_get(&id).unwrap().unwrap();
                assert_eq!(edited.person.as_ref(), Some(&expected));
                assert_eq!(edited.label, "The Riveras");
                assert_eq!(
                    copy.contact_get(&late).unwrap().unwrap().person.as_ref(),
                    Some(&from)
                );
            }
        }
    }
}
