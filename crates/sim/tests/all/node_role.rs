//! The household's always-on home hub (`limits::Role::Node`) across real devices and the real mailbox: who's a
//! grown-up's comes first, so no member writing `device_settings.node` (or `shared`) for a parent's phone makes it
//! anything less; a hub joined with `join_as_node` reads everything (the address book and private notes included,
//! for backups and lookups) and writes nothing until a grown-up lets it, one kind at a time; and whatever it's let,
//! it never touches devices' settings, the address book, the household's apps, chores, photo picks or who belongs,
//! and never removes anything. Every store ends equal to the others.

use homefellow_core::chores::{NewChore, EVERY_DAY};
use homefellow_core::family_lists::groceries_id;
use homefellow_core::family_screen::{DeviceSettingsChange, NodeSettingsChange};
use homefellow_core::limits::Role;
use homefellow_core::photos::NewPhotoCollection;
use homefellow_core::{
    CalendarReading, ContactsFilter, CoreError, Field, KindFields, NewContact, NewEntity,
    ReadCalendar, ReadEvent, Refusal, SaveOptions, SyncError, Who, Write,
};
use homefellow_protocol::{EntityLeft, FullDate, GroupKind, Kind, RowId, Value};
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

fn none() -> SaveOptions {
    SaveOptions::default()
}

fn device_row(d: &mut SimDevice) -> RowId {
    RowId::from_bytes(*d.dev().device_id().unwrap().as_bytes())
}

/// What the hub's API names as having made its writes.
fn api() -> Who {
    Who::actor("api:home-assistant")
}

/// Refused at the device's own door, as a device that isn't a grown-up's is (`ChildsDevice`).
#[track_caller]
fn refused<T: std::fmt::Debug>(r: homefellow_core::Result<T>) {
    match r {
        Err(CoreError::Refused(Refusal::ChildsDevice)) => {}
        other => panic!("not refused at the device's door: {other:?}"),
    }
}

fn school(events: Vec<ReadEvent>) -> CalendarReading {
    CalendarReading {
        calendar: ReadCalendar {
            key: "home-hub:school".into(),
            id: None,
            name: "School".into(),
            colour: Some("#3A7BD5".into()),
            account: Some("Home hub".into()),
            confirmed_new: false,
        },
        from: "2026-12-01".into(),
        to: "2027-01-31".into(),
        from_at: "2026-12-01T00:00:00.000Z".into(),
        to_at: "2027-02-01T00:00:00.000Z".into(),
        part: None,
        permission: true,
        finished: true,
        events,
    }
}

fn ev(sid: &str, title: &str, starts: &str, ends: &str) -> ReadEvent {
    ReadEvent {
        source_id: sid.into(),
        link: None,
        title: Some(title.into()),
        starts: starts.into(),
        ends: ends.into(),
        starts_at: format!("{starts}:00.000Z"),
        ends_at: format!("{ends}:00.000Z"),
        all_day: false,
        time_zone: Some("UTC".into()),
        repeats: None,
        place: None,
        cancelled: false,
        changed_at: None,
        occurrences: Vec::new(),
        occurrence_starts: None,
        notes: Default::default(),
    }
}

struct Riveras {
    sim: Sim,
    sam: SimDevice,
    jo: SimDevice,
    nora_ipad: SimDevice,
    hub: SimDevice,
    biscuit: RowId,
    nora: RowId,
}

/// Sam (a grown-up) starts the Riveras with Biscuit the dog, a private note about him and the Okafors in the
/// address book; Jo (a grown-up) and Nora's iPad (a child's) join; the home hub joins with `join_as_node`.
fn riveras_with_a_hub(seed: u64) -> Riveras {
    let mut sim = Sim::new(seed, 5);
    let mut sam = sim.device("sam");
    sam.dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    save(
        &mut sam,
        sam_p(),
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                sam_p(),
                [("type", t("person")), ("name", t("Sam"))],
            ),
            Write::add_with_id("entity", jo_p(), [("type", t("person")), ("name", t("Jo"))]),
        ],
    );
    let new = |name: &str, fields| NewEntity {
        name: name.into(),
        picture: None,
        fields,
    };
    let nora = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &new(
                "Nora",
                KindFields::Person(homefellow_core::home::PersonFields {
                    role: Field::Set("child".into()),
                    ..Default::default()
                }),
            ),
            &none(),
        )
        .unwrap()
        .id;
    let biscuit = sam
        .dev()
        .store_mut()
        .add_entity(
            &sam_p(),
            &new("Biscuit", KindFields::Animal(Default::default())),
            &none(),
        )
        .unwrap()
        .id;
    let note = sam
        .dev()
        .store_mut()
        .add_note(
            &sam_p(),
            &biscuit,
            FullDate::parse("2026-11-20").unwrap(),
            "Vet says watch his left hip",
            &none(),
        )
        .unwrap()
        .id;
    sam.dev()
        .store_mut()
        .set_private(&Who::person(sam_p()), "note", &note, true, &none())
        .unwrap();
    sam.dev()
        .store_mut()
        .add_contact(
            &sam_p(),
            &NewContact {
                label: "The Okafors".into(),
                city: Some("Springfield".into()),
                ..Default::default()
            },
            &none(),
        )
        .unwrap();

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
    let hub_inv = sam.dev().invite(false).unwrap().to_text();
    let mut hub = sim.device("hub");
    hub.dev().join_as_node(&hub_inv, "Home hub").unwrap();
    settle(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut hub]);
    agree(&mut [&mut sam, &mut jo, &mut nora_ipad, &mut hub]);
    Riveras {
        sim,
        sam,
        jo,
        nora_ipad,
        hub,
        biscuit,
        nora,
    }
}

/// Sam lets the hub write what `change` says, and everyone keeps in step.
fn sam_lets_the_hub(r: &mut Riveras, change: NodeSettingsChange) {
    let hub = device_row(&mut r.hub);
    r.sam
        .dev()
        .store_mut()
        .set_node_settings(&Who::person(sam_p()), &hub, &change, &none())
        .unwrap();
    settle(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
}

#[test]
fn a_member_marking_a_grown_ups_phone_as_the_hub_or_shared_changes_nothing_on_it() {
    let mut r = riveras_with_a_hub(7101);
    let sam_dev = device_row(&mut r.sam);
    assert_eq!(r.sam.dev().role().unwrap(), Role::GrownUp);

    // Nora's iPad can't say anything about Sam's phone: its own door refuses.
    let rogue = Write::add_with_id(
        "device_settings",
        sam_dev.clone(),
        [
            ("device", Value::from(&sam_dev)),
            ("node", Value::Bool(true)),
            ("shared", Value::Bool(true)),
            ("node_write_lists", Value::Bool(true)),
        ],
    );
    refused(r.nora_ipad.dev().store_mut().save(
        Who::person(r.nora.clone()),
        Kind::Edit,
        vec![rogue.clone()],
    ));
    // A grown-up's typed call refuses too.
    match r.jo.dev().store_mut().set_node_settings(
        &Who::person(jo_p()),
        &sam_dev,
        &NodeSettingsChange {
            node: Some(true),
            ..Default::default()
        },
        &none(),
    ) {
        Err(CoreError::Refused(Refusal::NotA { .. })) => {}
        other => panic!("{other:?}"),
    }

    // A member's entry that says it anyway (made past the typed calls, as a buggy or rogue device could) is taken
    // by every device, as anyone's entry is; on Sam's phone it changes nothing.
    save(&mut r.jo, jo_p(), Kind::Edit, vec![rogue]);
    settle(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    agree(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    let said = r.sam.dev().store().node_settings(&sam_dev).unwrap();
    assert!(said.node, "the line is there");
    assert!(r.sam.dev().store().device_is_shared(&sam_dev).unwrap());
    assert_eq!(r.sam.dev().role().unwrap(), Role::GrownUp);
    assert!(!r.sam.dev().store().on_family_screen().unwrap());

    // Sam's phone still does what a grown-up's does: invites, says what the hub may write, removes a note.
    r.sam.dev().invite(false).unwrap();
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_lists: Some(true),
            ..Default::default()
        },
    );
    let page = r.sam.dev().store().notes(&r.biscuit).unwrap();
    let note = page[0].id.clone();
    r.sam
        .dev()
        .store_mut()
        .remove_note(&sam_p(), &note, &none())
        .unwrap();
    settle(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    agree(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    assert_eq!(r.sam.dev().role().unwrap(), Role::GrownUp);
    assert_eq!(r.jo.dev().role().unwrap(), Role::GrownUp);
}

#[test]
fn a_hub_reads_everything_and_writes_only_what_a_grown_up_lets_it() {
    let mut r = riveras_with_a_hub(7102);
    assert_eq!(r.hub.dev().role().unwrap(), Role::Node);
    let hub_dev = device_row(&mut r.hub);
    assert!(r.sam.dev().store().node_settings(&hub_dev).is_ok());

    // It reads everything: the home's pages and private notes, the address book, Ask's lookups. It has no
    // family screen.
    let store = r.hub.dev().store();
    store.refuse_on_screen().unwrap();
    assert!(!store.on_family_screen().unwrap());
    let notes = store.notes(&r.biscuit).unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].text, "Vet says watch his left hip");
    let contacts = store.contacts_list(&ContactsFilter::default()).unwrap();
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].label, "The Okafors");
    let today = FullDate::parse("2026-11-28").unwrap();
    let found = r
        .hub
        .dev()
        .lookup(
            "address_book",
            &serde_json::json!({"query": "Okafor"}),
            today,
        )
        .unwrap();
    assert!(format!("{found:?}").contains("Okafors"), "{found:?}");

    // It writes nothing until a grown-up lets it.
    let hub_store = r.hub.dev().store_mut();
    refused(hub_store.add_list_items(&api(), &groceries_id(), &["Milk".to_owned()], &none()));
    refused(hub_store.save(
        api(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Fix the garden gate"))])],
    ));
    refused(hub_store.take_calendar_reading(
        &school(vec![ev(
            "night",
            "Back to school night",
            "2026-12-03T18:00",
            "2026-12-03T19:30",
        )]),
        &none(),
    ));
    refused(hub_store.set_free_detail(
        &sam_p(),
        &r.biscuit,
        "Favourite toy",
        "The squeaky duck",
        &none(),
    ));
    let no_write = r.hub.dev().store().node_settings(&hub_dev).unwrap();
    assert!(no_write.node);
    assert_eq!(no_write.node_writes, Default::default());

    // Lists: it adds to Groceries (making it) and ticks, and never removes an item.
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_lists: Some(true),
            ..Default::default()
        },
    );
    let hub_store = r.hub.dev().store_mut();
    hub_store
        .add_list_items(&api(), &groceries_id(), &["Milk".to_owned()], &none())
        .unwrap();
    let milk = hub_store.list(&groceries_id()).unwrap().unwrap().to_get[0]
        .id
        .clone();
    hub_store
        .tick_list_item(&api(), &milk, true, &none())
        .unwrap();
    refused(hub_store.remove_list_item(&api(), &milk, &none()));
    refused(hub_store.save(
        api(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Fix the garden gate"))])],
    ));

    // To-dos: it adds one and says it's done, and never removes one.
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_todos: Some(true),
            ..Default::default()
        },
    );
    let hub_store = r.hub.dev().store_mut();
    let gate = hub_store
        .save(
            api(),
            Kind::Add,
            vec![Write::add(
                "todo",
                [("title", t("Fix the garden gate")), ("status", t("open"))],
            )],
        )
        .unwrap()
        .ids[0]
        .clone();
    hub_store
        .save(
            api(),
            Kind::Done,
            vec![Write::add(
                "todo_done",
                [
                    ("todo", Value::from(&gate)),
                    ("on", Value::from(today)),
                    ("by", Value::from(&sam_p())),
                    ("skipped", Value::Bool(false)),
                ],
            )],
        )
        .unwrap();
    refused(hub_store.save(api(), Kind::Edit, vec![Write::gone("todo", gate.clone())]));

    // Calendars: its feeds' readings, and never a whole calendar removed.
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_calendars: Some(true),
            ..Default::default()
        },
    );
    let hub_store = r.hub.dev().store_mut();
    let taken = hub_store
        .take_calendar_reading(
            &school(vec![ev(
                "night",
                "Back to school night",
                "2026-12-03T18:00",
                "2026-12-03T19:30",
            )]),
            &none(),
        )
        .unwrap();
    let calendar = taken.calendar.expect("the school's calendar");
    refused(hub_store.save(
        api(),
        Kind::Edit,
        vec![Write::gone("calendar", calendar.clone())],
    ));
    // Not a reading, it's not a calendar feed's: an event added by hand is a person's.
    refused(hub_store.add_event(
        api(),
        &homefellow_core::NewEvent {
            title: "Bake sale".into(),
            time: homefellow_protocol::EventTime {
                starts: Some(homefellow_protocol::EventStart::parse("2026-12-12T09:00").unwrap()),
                ends: Some(homefellow_protocol::EventStart::parse("2026-12-12T12:00").unwrap()),
                all_day: Some(false),
                time_zone: Some("UTC".into()),
                repeats: None,
            },
            place: None,
        },
        &none(),
    ));

    // The home: its details and notes, and never a note removed.
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_home: Some(true),
            ..Default::default()
        },
    );
    let hub_store = r.hub.dev().store_mut();
    hub_store
        .set_free_detail(
            &sam_p(),
            &r.biscuit,
            "Favourite toy",
            "The squeaky duck",
            &none(),
        )
        .unwrap();
    let walk = hub_store
        .add_note(&sam_p(), &r.biscuit, today, "Walked at 7am", &none())
        .unwrap()
        .id;
    refused(hub_store.remove_note(&sam_p(), &walk, &none()));
    refused(hub_store.save(
        api(),
        Kind::Edit,
        vec![Write::set(
            "entity",
            r.biscuit.clone(),
            [("name", t("Biscuit II"))],
        )],
    ));

    // Everything it was let write reached every phone.
    settle(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    agree(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    let jo = r.jo.dev().store();
    let groceries = jo.list(&groceries_id()).unwrap().unwrap();
    assert_eq!(groceries.ticked[0].text, "Milk");
    assert!(row(jo, "todo", &gate).is_some());
    assert!(jo
        .notes(&r.biscuit)
        .unwrap()
        .iter()
        .any(|n| n.text == "Walked at 7am"));
    let events = jo.rows("event", false).unwrap();
    assert!(events
        .iter()
        .any(|e| e.get("title").as_text() == Some("Back to school night")));

    // Sam takes calendars back: the next reading is refused again.
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_calendars: Some(false),
            ..Default::default()
        },
    );
    refused(r.hub.dev().store_mut().take_calendar_reading(
        &school(vec![ev(
            "night",
            "Back to school night",
            "2026-12-10T18:00",
            "2026-12-10T19:30",
        )]),
        &none(),
    ));
    let _ = &r.sim;
}

#[test]
fn a_hub_let_write_calendars_changes_only_its_own_and_never_takes_over_a_phones() {
    let mut r = riveras_with_a_hub(7104);
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_calendars: Some(true),
            ..Default::default()
        },
    );
    let sam_dev = device_row(&mut r.sam);
    let hub_dev = device_row(&mut r.hub);
    // Sam's phone sends its own work calendar; the hub sends the school's.
    let mut work = school(vec![ev(
        "standup",
        "Team standup",
        "2026-12-02T09:00",
        "2026-12-02T09:15",
    )]);
    work.calendar.key = "phone:work".into();
    work.calendar.name = "Sam's work".into();
    work.calendar.account = Some("Sam's iPhone".into());
    let sams = r
        .sam
        .dev()
        .store_mut()
        .take_calendar_reading(&work, &none())
        .unwrap()
        .calendar
        .expect("Sam's calendar");
    settle(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    let hubs = r
        .hub
        .dev()
        .store_mut()
        .take_calendar_reading(
            &school(vec![ev(
                "night",
                "Back to school night",
                "2026-12-03T18:00",
                "2026-12-03T19:30",
            )]),
            &none(),
        )
        .unwrap()
        .calendar
        .expect("the school's calendar");

    let hub_store = r.hub.dev().store_mut();
    let feed = Who::actor(&format!("calendar:{}", sams.to_text()));
    // Taking Sam's calendar over by writing its own id into `sent_by`, alone or with a new name.
    refused(hub_store.save(
        feed.clone(),
        Kind::Calendar,
        vec![Write::set(
            "calendar",
            sams.clone(),
            [("sent_by", Value::from(&hub_dev))],
        )],
    ));
    refused(hub_store.save(
        feed.clone(),
        Kind::Calendar,
        vec![Write::set(
            "calendar",
            sams.clone(),
            [("name", t("School")), ("sent_by", Value::from(&hub_dev))],
        )],
    ));
    // Changing Sam's calendar at all, even as a reading.
    refused(hub_store.save(
        feed.clone(),
        Kind::Calendar,
        vec![Write::set(
            "calendar",
            sams.clone(),
            [("name", t("Hijacked"))],
        )],
    ));
    // A new calendar said to be sent by Sam's phone, or with no sender at all.
    refused(hub_store.save(
        feed.clone(),
        Kind::Calendar,
        vec![Write::add_with_id(
            "calendar",
            RowId::random(),
            [
                ("name", t("Sam's other")),
                ("sent_by", Value::from(&sam_dev)),
            ],
        )],
    ));
    refused(hub_store.save(
        feed,
        Kind::Calendar,
        vec![Write::add_with_id(
            "calendar",
            RowId::random(),
            [("name", t("Nobody's"))],
        )],
    ));
    // Its own calendar's reading, named after Sam's, is refused by the reading itself.
    let mut take_over = work.clone();
    take_over.calendar.key = "home-hub:work".into();
    take_over.calendar.id = Some(sams.to_text());
    assert!(matches!(
        hub_store.take_calendar_reading(&take_over, &none()),
        Err(CoreError::CalendarSentByAnother { .. })
    ));
    // Its own calendar is still its to change, but never to hand to another device.
    let own = Who::actor(&format!("calendar:{}", hubs.to_text()));
    hub_store
        .save(
            own.clone(),
            Kind::Calendar,
            vec![Write::set(
                "calendar",
                hubs.clone(),
                [("colour", t("#22AA55"))],
            )],
        )
        .unwrap();
    refused(hub_store.save(
        own,
        Kind::Calendar,
        vec![Write::set(
            "calendar",
            hubs.clone(),
            [("sent_by", Value::from(&sam_dev))],
        )],
    ));

    settle(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    agree(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    let jo = r.jo.dev().store();
    let sams_row = row(jo, "calendar", &sams).unwrap();
    assert_eq!(
        sams_row.get("sent_by").as_text(),
        Some(sam_dev.to_text().as_str())
    );
    assert_eq!(sams_row.get("name").as_text(), Some("Sam's work"));
    let hubs_row = row(jo, "calendar", &hubs).unwrap();
    assert_eq!(
        hubs_row.get("sent_by").as_text(),
        Some(hub_dev.to_text().as_str())
    );
    assert_eq!(hubs_row.get("colour").as_text(), Some("#22AA55"));
    let _ = &r.sim;
}

#[test]
fn a_hub_never_changes_devices_settings_the_address_book_the_households_apps_or_who_belongs() {
    let mut r = riveras_with_a_hub(7103);
    sam_lets_the_hub(
        &mut r,
        NodeSettingsChange {
            write_lists: Some(true),
            write_calendars: Some(true),
            write_todos: Some(true),
            write_home: Some(true),
            ..Default::default()
        },
    );
    let hub_dev = device_row(&mut r.hub);
    let nora_dev = device_row(&mut r.nora_ipad);
    let before = r.sam.snapshot();
    let s = r.hub.dev().store_mut();

    // Devices' settings, its own included, and what it may write.
    refused(s.set_device_settings(
        &api(),
        &hub_dev,
        &DeviceSettingsChange {
            family_screen: Some(true),
            ..Default::default()
        },
        &none(),
    ));
    refused(s.save(
        api(),
        Kind::Edit,
        vec![Write::add_with_id(
            "device_settings",
            nora_dev.clone(),
            [
                ("device", Value::from(&nora_dev)),
                ("node", Value::Bool(true)),
            ],
        )],
    ));
    refused(s.set_node_settings(
        &api(),
        &hub_dev,
        &NodeSettingsChange {
            node: Some(false),
            ..Default::default()
        },
        &none(),
    ));
    // The address book, the household's apps, chores and photo picks.
    refused(s.add_contact(
        &sam_p(),
        &NewContact {
            label: "The Lindqvists".into(),
            ..Default::default()
        },
        &none(),
    ));
    refused(s.set_household_app(&sam_p(), "lists", false, &none()));
    refused(s.add_chore(
        &api(),
        &NewChore {
            title: "Feed Biscuit".into(),
            icon: None,
            days: EVERY_DAY,
            stars: 1,
            for_whom: vec![r.nora.clone()],
        },
        &none(),
    ));
    refused(s.add_photo_collection(
        &sam_p(),
        &NewPhotoCollection {
            title: "Summer".into(),
            kind: None,
            year: None,
            note: None,
            external_source: None,
        },
        &none(),
    ));
    // Removing anything: an entity, a list, Biscuit by mistake; and taking anyone's entry back.
    let left = EntityLeft {
        gone: Some(true),
        gone_on: None,
        gone_why: Some("moved_out".into()),
    };
    refused(s.save(
        api(),
        Kind::Edit,
        vec![Write::set(
            "entity",
            r.biscuit.clone(),
            [(GroupKind::EntityLeft.column(), left.to_value())],
        )],
    ));
    refused(s.delete_entity(&sam_p(), &r.biscuit, &none()));
    refused(s.save(
        api(),
        Kind::Add,
        vec![Write::add("list", [("name", t("Hardware"))])],
    ));
    let some_entry = r
        .sam
        .dev()
        .store()
        .query(r#"SELECT "id" FROM "log" ORDER BY rowid DESC LIMIT 1"#, &[])
        .unwrap()[0][0]
        .as_text()
        .map(|t| homefellow_protocol::EntryId::parse(t).unwrap())
        .unwrap();
    refused(
        r.hub
            .dev()
            .store_mut()
            .undo(some_entry, sam_p())
            .map(|_| ()),
    );

    // Who belongs: the member list refuses everything but a grown-up's device, everywhere.
    assert!(matches!(
        r.hub.dev().invite(false).unwrap_err(),
        SyncError::NotAdult
    ));
    let nora_id = r.nora_ipad.dev().device_id().unwrap();
    assert!(matches!(
        r.hub.dev().remove_device(nora_id, None).unwrap_err(),
        SyncError::NotAdult
    ));

    // Nothing of it reached anyone.
    settle(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    agree(&mut [&mut r.sam, &mut r.jo, &mut r.nora_ipad, &mut r.hub]);
    assert_eq!(r.sam.snapshot(), before);

    // And a hub let in by a grown-up's invite deletes its keys and its copy at once.
    let adult = r.sam.dev().invite(true).unwrap().to_text();
    let mut other = r.sim.device("other_hub");
    assert!(matches!(
        other.dev().join_as_node(&adult, "Home hub").unwrap_err(),
        SyncError::GrownUpsDevice
    ));
    assert_eq!(
        other.dev().status().unwrap(),
        homefellow_core::Status::NotSetUp
    );
}
