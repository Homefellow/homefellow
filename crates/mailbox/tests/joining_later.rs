//! Saying who you are after joining or recovering, not before; and forgetting a household on a phone that no
//! longer belongs. Device instances against the real mailbox, in process.

use std::sync::Arc;

use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
use homefellow_protocol::RowId;

use homefellow_core::{
    fixed_mailbox, CoreError, Device, KeyItem, KeyStore, KeyStoreError, MemoryKeyStore, Person,
    Refusal, SaveOptions, Status, StoreOptions, SyncError, Who, Write,
};

const ADDRESS: &str = "https://mailbox.example";

struct Phones {
    dir: tempfile::TempDir,
    connector: homefellow_core::Connector,
}

impl Phones {
    fn new() -> Phones {
        let service = MailboxService::new(
            MemoryStorage::new(),
            Arc::new(SystemClock),
            Config::default(),
        );
        Phones {
            dir: tempfile::tempdir().unwrap(),
            connector: fixed_mailbox(Arc::new(service)),
        }
    }
    fn open(&self, name: &str, keys: &MemoryKeyStore) -> Device {
        self.open_with_keys(name, Box::new(keys.clone()))
    }
    fn open_with_keys(&self, name: &str, keys: Box<dyn KeyStore>) -> Device {
        Device::open(
            self.dir.path().join(format!("{name}.sqlite")),
            StoreOptions::default(),
            keys,
            self.connector.clone(),
        )
        .unwrap()
    }
}

fn person_of(d: &Device) -> Option<RowId> {
    d.person().unwrap()
}

fn people(d: &Device) -> Vec<String> {
    let mut v: Vec<String> = d
        .store()
        .rows("entity", false)
        .unwrap()
        .iter()
        .filter(|r| r.get("type").as_text() == Some("person"))
        .filter_map(|r| r.get("name").as_text().map(str::to_owned))
        .collect();
    v.sort();
    v
}

fn refusal<T: std::fmt::Debug>(r: homefellow_core::SyncResult<T>) -> Refusal {
    match r {
        Err(SyncError::Core(CoreError::Refused(r))) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn add_person(d: &mut Device, by: &RowId, name: &str, role: Option<&str>) -> RowId {
    use homefellow_core::home::{KindFields, NewEntity, PersonFields};
    let role = role.map_or(homefellow_core::Field::Keep, |r| {
        homefellow_core::Field::Set(r.to_owned())
    });
    d.store_mut()
        .add_entity(
            by,
            &NewEntity {
                name: name.into(),
                picture: None,
                fields: KindFields::Person(PersonFields {
                    role,
                    ..Default::default()
                }),
            },
            &SaveOptions::default(),
        )
        .unwrap()
        .id
}

fn role(d: &Device, p: &RowId) -> Option<String> {
    d.store()
        .row("person", p)
        .unwrap()
        .and_then(|r| r.get("role").as_text().map(str::to_owned))
}

fn no_person<T: std::fmt::Debug>(r: homefellow_core::SyncResult<T>) {
    assert_eq!(refusal(r), Refusal::NoPerson);
}

fn opts() -> SaveOptions {
    SaveOptions::default()
}

/// Sam's household, with Jo and Nora (grown-ups) and Eli (a child).
fn household(phones: &Phones) -> (Device, RowId, RowId, RowId, RowId) {
    let mut sam = phones.open("sam", &MemoryKeyStore::new());
    let sam_id = RowId::random();
    sam.start_household(
        ADDRESS,
        "The Riveras",
        "Sam's iPhone",
        Person::New {
            id: sam_id.clone(),
            name: "Sam".into(),
        },
    )
    .unwrap();
    let jo = add_person(&mut sam, &sam_id, "Jo", Some("adult"));
    let nora = add_person(&mut sam, &sam_id, "Nora", Some("adult"));
    let eli = add_person(&mut sam, &sam_id, "Eli", Some("child"));
    sam.sync().unwrap();
    (sam, sam_id, jo, nora, eli)
}

#[test]
fn notification_generations_are_single_use_and_bound_to_the_device_person() {
    let phones = Phones::new();
    let (mut sam, sam_id, jo_id, _, _) = household(&phones);
    let store = sam.store_mut();
    store
        .set_household(
            &sam_id,
            &homefellow_core::home::HouseholdChange {
                time_zone: homefellow_core::Field::Set("America/Chicago".into()),
                ..Default::default()
            },
            &opts(),
        )
        .unwrap();
    let settings = homefellow_core::notify::NotifySettings {
        person: Some(sam_id),
        adult: true,
        hour: 8,
        minute: 0,
    };
    let now = homefellow_protocol::WallDateTime::parse("2026-11-24T20:00").unwrap();
    let first = store.prepare_notifications(settings.clone(), now).unwrap();
    let current = store.prepare_notifications(settings.clone(), now).unwrap();
    assert_eq!(first.plan(), current.plan());
    assert_ne!(first.version(), current.version());
    assert!(!store.confirm_notifications(&first).unwrap());
    for invalid in [
        homefellow_core::notify::NotifySettings {
            person: Some(jo_id),
            ..settings.clone()
        },
        homefellow_core::notify::NotifySettings {
            adult: false,
            ..settings
        },
    ] {
        assert!(matches!(
            store.prepare_notifications(invalid, now),
            Err(CoreError::Refused(Refusal::RecordChanged))
        ));
    }
    assert!(store.confirm_notifications(&current).unwrap());
    assert!(!store.confirm_notifications(&current).unwrap());
}

#[test]
fn a_phone_joins_then_says_who_it_is_from_the_people_it_now_holds() {
    let phones = Phones::new();
    let (mut sam, sam_id, jo_id, _, eli_id) = household(&phones);

    // Jo's phone joins without saying who she is: the household arrives, the device's row has no person.
    let invite = sam.invite(true).unwrap().to_text();
    let mut jo = phones.open("jo", &MemoryKeyStore::new());
    jo.join(&invite, "Jo's iPhone", Person::Later).unwrap();
    assert!(matches!(jo.status().unwrap(), Status::Member { .. }));
    assert_eq!(
        (person_of(&jo), people(&jo)),
        (
            None,
            vec![
                "Eli".to_owned(),
                "Jo".to_owned(),
                "Nora".to_owned(),
                "Sam".to_owned()
            ]
        )
    );
    // A grown-up's phone can't be a child's.
    assert!(matches!(
        refusal(jo.set_device_person(Person::Existing(eli_id.clone()), false, "iPhone", &opts())),
        Refusal::NotA {
            wanted: "grown-up",
            ..
        }
    ));
    // Which one are you? Jo: one entry, nobody new.
    let done = jo
        .set_device_person(Person::Existing(jo_id.clone()), false, "iPhone", &opts())
        .unwrap();
    assert!(done.entry.is_some() && !done.existing);
    assert_eq!(
        (person_of(&jo), people(&jo).len()),
        (Some(jo_id.clone()), 4)
    );
    // Asked again: a clean repeat. Someone else: refused unless it says it's a change.
    assert_eq!(
        jo.set_device_person(Person::Existing(jo_id.clone()), false, "iPhone", &opts())
            .unwrap()
            .entry,
        None
    );
    assert_eq!(
        refusal(jo.set_device_person(Person::Existing(sam_id.clone()), false, "iPhone", &opts())),
        Refusal::PersonAlreadySet
    );
    assert!(jo
        .set_device_person(Person::Existing(sam_id.clone()), true, "iPhone", &opts())
        .unwrap()
        .entry
        .is_some());
    jo.set_device_person(Person::Existing(jo_id.clone()), true, "iPhone", &opts())
        .unwrap();
    jo.sync().unwrap();
    sam.sync().unwrap();
    let jo_device = RowId::from_bytes(*jo.device_id().unwrap().as_bytes());
    assert_eq!(
        sam.store()
            .row("device", &jo_device)
            .unwrap()
            .unwrap()
            .get("person")
            .as_text(),
        Some(jo_id.to_text().as_str())
    );

    // A child's phone is only ever a child: never Jo, with or without "change"; a new person is saved as a
    // child, in one entry with the device's line.
    let invite = sam.invite(false).unwrap().to_text();
    let mut kid = phones.open("kid", &MemoryKeyStore::new());
    kid.join(&invite, "The kids' iPad", Person::Later).unwrap();
    assert!(matches!(
        refusal(kid.set_device_person(Person::Existing(jo_id.clone()), false, "iPhone", &opts())),
        Refusal::NotA {
            wanted: "child",
            ..
        }
    ));
    assert!(
        matches!(
            refusal(kid.set_device_person(
                Person::New {
                    id: RowId::random(),
                    name: "jo".into()
                },
                false,
                "iPhone",
                &opts()
            )),
            Refusal::NotA { .. }
        ),
        "a new name that's a grown-up's"
    );
    let mia = RowId::random();
    let done = kid
        .set_device_person(
            Person::New {
                id: mia.clone(),
                name: "Mia".into(),
            },
            false,
            "iPad",
            &opts(),
        )
        .unwrap();
    let entry = kid.store().entry(&done.entry.unwrap()).unwrap().unwrap();
    assert_eq!(
        entry.changes.len(),
        6,
        "entity type, name and gone, the person's role, the device's person and its name: {:?}",
        entry.changes
    );
    assert_eq!(
        device_name(&kid).as_deref(),
        Some("Mia's iPad"),
        "still the name it joined with, so named for Mia"
    );
    assert_eq!(
        (person_of(&kid), role(&kid, &mia).as_deref()),
        (Some(mia.clone()), Some("child"))
    );
    assert_eq!(
        kid.set_device_person(Person::Existing(eli_id.clone()), true, "iPhone", &opts())
            .unwrap()
            .id,
        eli_id
    );
    assert!(matches!(
        refusal(kid.set_device_person(Person::Existing(jo_id.clone()), true, "iPhone", &opts())),
        Refusal::NotA { .. }
    ));

    // Refusals: nobody, a blank name, someone who isn't there, something that isn't a person, no household.
    assert_eq!(
        refusal(kid.set_device_person(Person::Nobody, false, "iPhone", &opts())),
        Refusal::Blank { field: "person" }
    );
    assert!(matches!(
        refusal(kid.set_device_person(
            Person::New {
                id: RowId::random(),
                name: "  ".into()
            },
            true,
            "iPhone",
            &opts()
        )),
        Refusal::Blank { .. }
    ));
    assert!(matches!(
        refusal(kid.set_device_person(Person::Existing(RowId::random()), true, "iPhone", &opts())),
        Refusal::NotThere { .. }
    ));
    assert!(kid
        .set_device_person(Person::Existing(RowId::HOUSEHOLD), true, "iPhone", &opts())
        .is_err());
    let mut lone = phones.open("lone", &MemoryKeyStore::new());
    assert!(matches!(
        lone.set_device_person(Person::Existing(jo_id), false, "iPhone", &opts()),
        Err(SyncError::NotSetUp)
    ));
}

#[test]
fn a_new_name_someone_already_goes_by_is_that_person() {
    let phones = Phones::new();
    let (mut sam, _, _, nora_id, _) = household(&phones);
    let invite = sam.invite(true).unwrap().to_text();
    let mut nora = phones.open("nora", &MemoryKeyStore::new());
    nora.join(&invite, "Nora's iPhone", Person::Later).unwrap();
    // Typed as the name search reads it: case and spaces don't matter.
    let done = nora
        .set_device_person(
            Person::New {
                id: RowId::random(),
                name: " NORA ".into(),
            },
            false,
            "iPhone",
            &opts(),
        )
        .unwrap();
    assert_eq!((done.id, done.existing), (nora_id.clone(), true));
    assert_eq!(
        people(&nora)
            .iter()
            .filter(|n| n.as_str() == "Nora")
            .count(),
        1
    );
    // Asked again the same way: a clean repeat.
    assert_eq!(
        nora.set_device_person(
            Person::New {
                id: RowId::random(),
                name: "Nora".into()
            },
            false,
            "iPhone",
            &opts()
        )
        .unwrap()
        .entry,
        None
    );
}

#[test]
fn until_its_person_is_said_a_phone_reads_and_keeps_in_step_and_changes_nothing() {
    let phones = Phones::new();
    let (mut sam, sam_id, jo_id, _, _) = household(&phones);
    let invite = sam.invite(true).unwrap().to_text();
    let mut jo = phones.open("jo", &MemoryKeyStore::new());
    jo.join(&invite, "Jo's iPhone", Person::Later).unwrap();
    // Sam adds something; Jo's phone collects it.
    let todo = sam
        .store_mut()
        .add_todo(
            &sam_id,
            &homefellow_core::NewTodo {
                title: "Buy milk".into(),
                ..Default::default()
            },
            &opts(),
        )
        .unwrap();
    sam.sync().unwrap();
    assert!(jo.sync().unwrap().stopped.is_none());
    assert!(jo.store().row("todo", &todo.id).unwrap().is_some());
    // Every way of changing something goes through the core's refusal.
    no_person(jo.author());
    no_person(
        jo.store_mut()
            .add_todo(
                &jo_id,
                &homefellow_core::NewTodo {
                    title: "x".into(),
                    ..Default::default()
                },
                &opts(),
            )
            .map_err(SyncError::Core),
    );
    no_person(
        jo.store_mut()
            .save(
                Who::person(jo_id.clone()),
                homefellow_protocol::Kind::Edit,
                vec![Write::set(
                    "todo",
                    todo.id.clone(),
                    [("title", homefellow_protocol::Value::text("y"))],
                )],
            )
            .map_err(SyncError::Core),
    );
    no_person(
        jo.store_mut()
            .save(
                Who::actor("rule:anything"),
                homefellow_protocol::Kind::Edit,
                vec![Write::set(
                    "todo",
                    todo.id.clone(),
                    [("note", homefellow_protocol::Value::text("y"))],
                )],
            )
            .map_err(SyncError::Core),
    );
    no_person(
        jo.store_mut()
            .undo(todo.entry.unwrap(), jo_id.clone())
            .map_err(SyncError::Core),
    );
    no_person(jo.add_file(&jo_id, b"a photo", "photo", &opts()));
    no_person(jo.invite(true));
    no_person(jo.set_recovery());
    no_person(jo.remove_device(sam.device_id().unwrap(), Some(jo_id.clone())));
    let reading = homefellow_core::CalendarReading {
        calendar: homefellow_core::ReadCalendar {
            key: "EK-work".into(),
            id: None,
            name: "Work".into(),
            colour: None,
            account: None,
            confirmed_new: false,
        },
        from: "2026-12-01".into(),
        to: "2026-12-31".into(),
        from_at: "2026-12-01T06:00:00.000Z".into(),
        to_at: "2027-01-01T06:00:00.000Z".into(),
        permission: true,
        finished: true,
        part: None,
        events: vec![],
    };
    no_person(jo.take_calendar_reading(&reading, &opts()));
    assert_eq!(
        jo.store().unsent().unwrap().len(),
        0,
        "nothing of its own to send"
    );
    // Saying who it is is the one change it makes; then the rest work.
    jo.set_device_person(Person::Existing(jo_id.clone()), false, "iPhone", &opts())
        .unwrap();
    assert!(jo
        .store_mut()
        .add_todo(
            &jo_id,
            &homefellow_core::NewTodo {
                title: "x".into(),
                ..Default::default()
            },
            &opts()
        )
        .is_ok());
    assert!(jo.take_calendar_reading(&reading, &opts()).is_ok());
    // A phone joined the old way (no person, and no promise to say one) is as before.
    let invite = sam.invite(true).unwrap().to_text();
    let mut old = phones.open("old", &MemoryKeyStore::new());
    old.join(&invite, "Old way", Person::Nobody).unwrap();
    assert!(old
        .store_mut()
        .add_todo(
            &sam_id,
            &homefellow_core::NewTodo {
                title: "z".into(),
                ..Default::default()
            },
            &opts()
        )
        .is_ok());
}

#[test]
fn a_recovered_phone_says_who_it_is_after_and_makes_no_second_sam() {
    let phones = Phones::new();
    let mut sam = phones.open("sam", &MemoryKeyStore::new());
    let sam_id = RowId::random();
    sam.start_household(
        ADDRESS,
        "The Riveras",
        "Sam's iPhone",
        Person::New {
            id: sam_id.clone(),
            name: "Sam".into(),
        },
    )
    .unwrap();
    // The recovery key is made when the household starts: there is one, and nobody is asked to write it down.
    assert_eq!(
        (
            sam.recovery_waiting().unwrap(),
            sam.has_recovery_code().unwrap()
        ),
        (false, true)
    );
    let words = sam.set_recovery().unwrap();
    // Waiting to be written down, without the words being read out to say so.
    assert_eq!(
        (
            sam.recovery_waiting().unwrap(),
            sam.has_recovery_code().unwrap()
        ),
        (true, true)
    );
    sam.recovery_shown().unwrap();
    assert_eq!(
        (
            sam.recovery_waiting().unwrap(),
            sam.has_recovery_code().unwrap()
        ),
        (false, true)
    );
    sam.sync().unwrap();
    let mut found = phones.open("found", &MemoryKeyStore::new());
    found
        .recover(ADDRESS, &words, "Sam's new iPhone", Person::Later)
        .unwrap();
    assert_eq!(
        (person_of(&found), people(&found)),
        (None, vec!["Sam".to_owned()])
    );
    // "Sam" typed again is Sam.
    let done = found
        .set_device_person(
            Person::New {
                id: RowId::random(),
                name: "Sam".into(),
            },
            false,
            "iPhone",
            &opts(),
        )
        .unwrap();
    assert!(done.existing);
    assert_eq!(
        (person_of(&found), people(&found)),
        (Some(sam_id), vec!["Sam".to_owned()])
    );
}

#[test]
fn a_removed_phone_forgets_the_household_and_can_join_again() {
    let phones = Phones::new();
    let mut sam = phones.open("sam", &MemoryKeyStore::new());
    let sam_id = RowId::random();
    sam.start_household(
        ADDRESS,
        "The Zanzibar-Riveras",
        "Sam's iPhone",
        Person::New {
            id: sam_id,
            name: "Sam".into(),
        },
    )
    .unwrap();
    let invite = sam.invite(true).unwrap().to_text();
    let jo_keys = MemoryKeyStore::new();
    let mut jo = phones.open("jo", &jo_keys);
    jo.join(
        &invite,
        "Jo's iPhone",
        Person::New {
            id: RowId::random(),
            name: "Jo Quixotic".into(),
        },
    )
    .unwrap();
    jo.add_file(
        &jo.person().unwrap().unwrap(),
        b"a photo of Biscuit",
        "photo",
        &SaveOptions::default(),
    )
    .unwrap();
    assert!(jo.files_dir().read_dir().unwrap().next().is_some());

    // While Jo's phone belongs, forgetting needs her to have asked.
    assert!(matches!(
        jo.forget_household(false),
        Err(SyncError::StillBelongs)
    ));
    let jo_device = jo.device_id().unwrap();
    sam.remove_device(jo_device, None).unwrap();
    jo.sync().unwrap();
    assert!(matches!(jo.status().unwrap(), Status::Removed { .. }));
    let old_id = jo.device_id().unwrap();
    jo.forget_household(false).unwrap();

    // Nothing of the household is left: no rows, no keys, no files, nothing in the database file.
    assert_eq!(jo.status().unwrap(), Status::NotSetUp);
    assert_ne!(jo.device_id().unwrap(), old_id);
    for table in ["entity", "device", "household", "event", "todo", "file"] {
        assert!(jo.store().rows(table, true).unwrap().is_empty(), "{table}");
    }
    assert_eq!(
        jo.store().query("SELECT count(*) FROM log", &[]).unwrap()[0][0],
        homefellow_protocol::Value::Number(0)
    );
    for item in [
        KeyItem::Identity,
        KeyItem::HouseholdKeys,
        KeyItem::RecoveryWords,
        KeyItem::RecoveryCodeInUse,
    ] {
        assert!(jo_keys.get(item).unwrap().is_none(), "{item:?}");
    }
    assert!(!jo.files_dir().exists());
    drop(jo);
    for f in ["jo.sqlite", "jo.sqlite-wal"] {
        let bytes = std::fs::read(phones.dir.path().join(f)).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !text.contains("Zanzibar") && !text.contains("Quixotic"),
            "{f} still holds the household"
        );
    }

    // Opened again, it joins as a new phone.
    let mut jo = phones.open("jo", &jo_keys);
    assert_eq!(jo.status().unwrap(), Status::NotSetUp);
    let invite = sam.invite(true).unwrap().to_text();
    jo.join(&invite, "Jo's iPhone", Person::Nobody).unwrap();
    assert!(matches!(jo.status().unwrap(), Status::Member { .. }));
    // Or starts a household of its own, after forgetting with her say-so.
    jo.forget_household(true).unwrap();
    jo.start_household(
        ADDRESS,
        "Jo's place",
        "Jo's iPhone",
        Person::New {
            id: RowId::random(),
            name: "Jo".into(),
        },
    )
    .unwrap();
    assert!(matches!(jo.status().unwrap(), Status::Member { .. }));
}

/// A phone removed from the household, with a photo of its own, for forgetting.
fn removed_phone(phones: &Phones, keys: &MemoryKeyStore) -> (Device, Device) {
    let mut sam = phones.open("sam", &MemoryKeyStore::new());
    sam.start_household(
        ADDRESS,
        "The Zanzibar-Riveras",
        "Sam's iPhone",
        Person::New {
            id: RowId::random(),
            name: "Sam".into(),
        },
    )
    .unwrap();
    let invite = sam.invite(true).unwrap().to_text();
    let mut jo = phones.open("jo", keys);
    jo.join(
        &invite,
        "Jo's iPhone",
        Person::New {
            id: RowId::random(),
            name: "Jo Quixotic".into(),
        },
    )
    .unwrap();
    jo.add_file(
        &jo.person().unwrap().unwrap(),
        b"a photo of Biscuit",
        "photo",
        &opts(),
    )
    .unwrap();
    let jo_device = jo.device_id().unwrap();
    sam.remove_device(jo_device, None).unwrap();
    jo.sync().unwrap();
    (sam, jo)
}

fn old_files(d: &Device) -> usize {
    d.files_dir().read_dir().map(|r| r.count()).unwrap_or(0)
}

// Stop via the platform boundary. The app can lose the acknowledgement
// of a deletion that actually completed, as well as fail to start one.
struct Interrupt {
    keys: MemoryKeyStore,
    stop: Option<(KeyItem, bool)>,
}

impl KeyStore for Interrupt {
    fn get(&self, item: KeyItem) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, KeyStoreError> {
        self.keys.get(item)
    }
    fn put(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        self.keys.put(item, bytes)
    }
    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError> {
        if self.stop == Some((item, false)) {
            return Err(KeyStoreError::Platform(-1));
        }
        self.keys.delete(item)?;
        if self.stop == Some((item, true)) {
            return Err(KeyStoreError::Platform(-1));
        }
        Ok(())
    }
}

#[test]
fn forgetting_stopped_after_any_step_can_be_asked_again_and_leaves_nothing_to_a_new_household() {
    for stop in [
        Some((KeyItem::RecoveryWords, false)),
        Some((KeyItem::RecoveryCodeInUse, false)),
        Some((KeyItem::PendingInvite, false)),
        Some((KeyItem::HouseholdKeys, false)),
        Some((KeyItem::Identity, false)),
        Some((KeyItem::Identity, true)),
        None,
    ] {
        let phones = Phones::new();
        let keys = MemoryKeyStore::new();
        let (_sam, jo) = removed_phone(&phones, &keys);
        assert_eq!(old_files(&jo), 1);
        drop(jo);
        let mut jo = phones.open_with_keys(
            "jo",
            Box::new(Interrupt {
                keys: keys.clone(),
                stop,
            }),
        );
        let result = jo.forget_household(false);
        if stop.is_some() {
            assert!(
                matches!(result, Err(SyncError::Keys(KeyStoreError::Platform(-1)))),
                "{stop:?} {result:?}"
            );
        } else {
            result.unwrap();
        }
        drop(jo);
        let mut jo = phones.open("jo", &keys);
        let status = jo.status().unwrap();
        match stop {
            Some((KeyItem::Identity, true)) => assert_eq!(status, Status::NeedsInvite),
            Some(_) => assert!(matches!(status, Status::Removed { .. }), "{status:?}"),
            None => assert_eq!(status, Status::NotSetUp),
        }
        assert_eq!(old_files(&jo), 0, "after {stop:?}");
        // Asked again, it finishes; a new household starts clean.
        jo.forget_household(false).unwrap();
        assert_eq!(jo.status().unwrap(), Status::NotSetUp);
        jo.start_household(
            ADDRESS,
            "Jo's place",
            "Jo's iPhone",
            Person::New {
                id: RowId::random(),
                name: "Jo".into(),
            },
        )
        .unwrap();
        assert_eq!(
            old_files(&jo),
            0,
            "a new household inherits nothing (after {stop:?})"
        );
        assert!(people(&jo) == vec!["Jo".to_owned()], "{:?}", people(&jo));
    }
}

#[test]
fn a_files_folder_left_with_no_household_is_cleared_on_opening() {
    // From the review: the record emptied first and then a stop, as the first order did.
    let phones = Phones::new();
    let keys = MemoryKeyStore::new();
    let (_sam, mut jo) = removed_phone(&phones, &keys);
    jo.store_mut().start_over_as_new_device().unwrap();
    drop(jo);
    let mut jo = phones.open("jo", &keys);
    assert_eq!(
        (jo.status().unwrap(), old_files(&jo)),
        (Status::NotSetUp, 0)
    );
    jo.start_household(
        ADDRESS,
        "Jo's place",
        "Jo's iPhone",
        Person::New {
            id: RowId::random(),
            name: "Jo".into(),
        },
    )
    .unwrap();
    assert_eq!(old_files(&jo), 0);
}

fn device_name(d: &Device) -> Option<String> {
    let me = RowId::from_bytes(*d.device_id().unwrap().as_bytes());
    d.store()
        .row("device", &me)
        .unwrap()
        .and_then(|r| r.get("name").as_text().map(str::to_owned))
}

#[test]
fn a_phone_that_joined_with_its_kind_alone_is_named_for_its_person() {
    let phones = Phones::new();
    let (mut sam, sam_id, jo_id, _, _) = household(&phones);
    let invite = sam.invite(true).unwrap().to_text();
    let mut jo = phones.open("jo", &MemoryKeyStore::new());
    jo.join(&invite, "iPhone", Person::Later).unwrap();
    assert_eq!(
        device_name(&jo).as_deref(),
        Some("iPhone"),
        "it joins with the name the app gave"
    );

    // Which one are you? Jo, and the phone is Jo's iPhone, in the same entry.
    jo.set_device_person(Person::Existing(jo_id.clone()), false, "iPhone", &opts())
        .unwrap();
    assert_eq!(device_name(&jo).as_deref(), Some("Jo's iPhone"));
    // Tapped the wrong person and changed: a name the core made follows the person.
    jo.set_device_person(Person::Existing(sam_id.clone()), true, "iPhone", &opts())
        .unwrap();
    assert_eq!(device_name(&jo).as_deref(), Some("Sam's iPhone"));
    jo.set_device_person(Person::Existing(jo_id.clone()), true, "iPhone", &opts())
        .unwrap();
    assert_eq!(device_name(&jo).as_deref(), Some("Jo's iPhone"));
    jo.sync().unwrap();
    sam.sync().unwrap();
    let mine = RowId::from_bytes(*jo.device_id().unwrap().as_bytes());
    assert_eq!(
        sam.store()
            .row("device", &mine)
            .unwrap()
            .and_then(|r| r.get("name").as_text().map(str::to_owned))
            .as_deref(),
        Some("Jo's iPhone"),
        "the other phones see the name"
    );

    // A name set some other way is left alone by a later change of person.
    let me = RowId::from_bytes(*jo.device_id().unwrap().as_bytes());
    jo.store_mut()
        .save_with(
            Who::person(jo_id.clone()),
            homefellow_protocol::Kind::Edit,
            vec![Write::set(
                "device",
                me,
                [("name", homefellow_protocol::Value::text("Jo's work phone"))],
            )],
            &opts(),
        )
        .unwrap();
    jo.set_device_person(Person::Existing(sam_id), true, "iPhone", &opts())
        .unwrap();
    assert_eq!(device_name(&jo).as_deref(), Some("Jo's work phone"));
}

#[test]
fn a_new_person_by_name_and_a_name_ending_in_s_are_named_too() {
    let phones = Phones::new();
    let (mut sam, _, _, _, _) = household(&phones);
    let invite = sam.invite(true).unwrap().to_text();
    let mut gran = phones.open("gran", &MemoryKeyStore::new());
    gran.join(&invite, "iPad", Person::Later).unwrap();
    gran.set_device_person(
        Person::New {
            id: RowId::random(),
            name: "Agnes".into(),
        },
        false,
        "iPad",
        &opts(),
    )
    .unwrap();
    assert_eq!(device_name(&gran).as_deref(), Some("Agnes' iPad"));
}

#[test]
fn the_one_who_starts_a_household_is_a_grown_up_who_lives_here() {
    let phones = Phones::new();
    let (mut sam, sam_id, _, _, _) = household(&phones);
    let row = sam.store().row("person", &sam_id).unwrap().unwrap();
    assert_eq!(
        (row.get("role").as_text(), row.get("lives_here").clone()),
        (Some("adult"), homefellow_protocol::Value::Bool(true))
    );
    // Recorded by the core, so a phone that joins has it too, whichever app started the household.
    let invite = sam.invite(true).unwrap().to_text();
    let mut jo = phones.open("jo", &MemoryKeyStore::new());
    jo.join(&invite, "Jo's iPhone", Person::Later).unwrap();
    assert_eq!(role(&jo, &sam_id).as_deref(), Some("adult"));
}

/// Who made the household's recovery code, and when, from the change that set it: on the phone that made it, on a
/// phone that joined after it was made, and on one recovered from its words; a code only shared again to a new
/// grown-up's phone made nothing, so it never becomes the sharer's.
#[test]
fn every_phone_knows_who_made_the_recovery_code_even_one_that_joined_after() {
    let phones = Phones::new();
    let (mut sam, sam_id, jo_id, nora_id, _) = household(&phones);
    let sam_device = sam.device_id().unwrap();
    // Made with the household, by Sam's iPhone.
    let made = sam
        .recovery_made()
        .unwrap()
        .expect("made with the household");
    assert_eq!(
        (made.device, made.device_name.as_deref()),
        (sam_device, Some("Sam's iPhone"))
    );
    assert_eq!(
        made.by.as_ref().map(|w| (w.entity.clone(), w.name.clone())),
        Some((sam_id.clone(), Some("Sam".to_owned())))
    );
    assert!(made.on.is_some());
    // Sam makes a new one; Jo's phone joins afterwards and still knows it was Sam, and when.
    let words = sam.set_recovery().unwrap();
    sam.recovery_shown().unwrap();
    sam.sync().unwrap();
    let new_one = sam.recovery_made().unwrap().unwrap();
    assert!(new_one.at >= made.at);
    let invite = sam.invite(true).unwrap().to_text();
    let mut jo = phones.open("jo", &MemoryKeyStore::new());
    jo.join(&invite, "Jo's iPhone", Person::Existing(jo_id.clone()))
        .unwrap();
    for _ in 0..3 {
        sam.sync().unwrap();
        jo.sync().unwrap();
    }
    let seen = jo
        .recovery_made()
        .unwrap()
        .expect("joined after it was made");
    assert_eq!(
        (seen.device, seen.at, seen.on),
        (sam_device, new_one.at, new_one.on)
    );
    assert_eq!(seen.by.and_then(|w| w.name).as_deref(), Some("Sam"));
    // A phone recovered from the words knows too.
    let mut found = phones.open("found", &MemoryKeyStore::new());
    found
        .recover(ADDRESS, &words, "Sam's new iPhone", Person::Later)
        .unwrap();
    found.sync().unwrap();
    assert_eq!(
        found.recovery_made().unwrap().map(|m| (m.device, m.at)),
        Some((sam_device, new_one.at))
    );
    // Jo makes a new code: every phone now says Jo.
    let jo_device = jo.device_id().unwrap();
    jo.set_recovery().unwrap();
    jo.recovery_shown().unwrap();
    for _ in 0..3 {
        jo.sync().unwrap();
        sam.sync().unwrap();
    }
    let by_jo = sam.recovery_made().unwrap().unwrap();
    assert_eq!(
        (by_jo.device, by_jo.device_name.as_deref()),
        (jo_device, Some("Jo's iPhone"))
    );
    assert_eq!(by_jo.by.map(|w| w.entity), Some(jo_id));
    // Nora's phone joins; a grown-up's phone shares the words with it by setting the same code again. That
    // made nothing: Jo still made it, on every phone.
    let invite = sam.invite(true).unwrap().to_text();
    let mut nora = phones.open("nora", &MemoryKeyStore::new());
    nora.join(&invite, "Nora's iPad", Person::Existing(nora_id))
        .unwrap();
    for _ in 0..4 {
        sam.sync().unwrap();
        jo.sync().unwrap();
        nora.sync().unwrap();
    }
    for d in [&sam, &jo, &nora] {
        assert_eq!(
            d.recovery_made().unwrap().map(|m| (m.device, m.at)),
            Some((jo_device, by_jo.at))
        );
    }
}
