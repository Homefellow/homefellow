//! A device whose saves could never reach anyone (removed from the household, or restored without its keys and
//! waiting to be invited again) has every save refused by the door, with a typed error for each; it can still
//! read; and once it rejoins as a new device it saves again.

use homefellow_core::{CoreError, NewEvent, SaveOptions, Status, SyncError, Who, Write};
use homefellow_protocol::{EventStart, EventTime, Kind};
use homefellow_sim::{retry, Sim};

use crate::common::*;

fn dentist() -> NewEvent {
    let t = EventTime {
        starts: Some(EventStart::parse("2026-12-09T09:00").unwrap()),
        ends: Some(EventStart::parse("2026-12-09T10:00").unwrap()),
        all_day: Some(false),
        time_zone: Some("UTC".into()),
        repeats: None,
    };
    NewEvent {
        title: "Dentist".into(),
        time: t,
        place: None,
    }
}

#[test]
fn a_removed_device_saves_nothing_reads_everything_and_saves_again_once_back() {
    let mut sim = Sim::new(120, 2);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let mut jo = d.pop().unwrap();
    let mut sam = d.pop().unwrap();
    let todo = add_todo(&mut sam, "Fix the porch light");
    settle(&mut [&mut sam, &mut jo]);
    let jo_id = jo.dev().device_id().unwrap();
    retry(20, || sam.dev().remove_device(jo_id, Some(sam_p()))).unwrap();
    jo.dev().sync().unwrap();
    assert!(matches!(jo.status(), Status::Removed { .. }));
    let refused = jo.dev().store_mut().save(
        Who::person(jo_p()),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Never sent"))])],
    );
    assert!(
        matches!(refused, Err(CoreError::DeviceRemoved)),
        "{refused:?}"
    );
    assert!(matches!(
        jo.dev()
            .add_event(Who::person(jo_p()), &dentist(), &SaveOptions::default()),
        Err(SyncError::Core(CoreError::DeviceRemoved))
    ));
    assert!(matches!(
        jo.dev().store_mut().add_todo(
            &jo_p(),
            &homefellow_core::NewTodo {
                title: "x".into(),
                ..Default::default()
            },
            &SaveOptions::default()
        ),
        Err(CoreError::DeviceRemoved)
    ));
    // It still reads what it had.
    assert_eq!(
        title(&mut jo, &todo).as_deref(),
        Some("Fix the porch light")
    );
    // Invited again, it starts over as a new device and saves.
    let text = sam.dev().invite(true).unwrap().to_text();
    jo.dev()
        .join(&text, "Jo's iPhone", Some(jo_p()).into())
        .unwrap();
    save(
        &mut jo,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("Back again"))])],
    );
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
}

#[test]
fn a_device_restored_without_its_keys_saves_nothing_until_it_is_invited_again() {
    let mut sim = Sim::new(121, 2);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let todo = add_todo(&mut d[0], "Schedule the furnace service");
    {
        let (a, b) = d.split_at_mut(1);
        settle(&mut [&mut a[0], &mut b[0]]);
    }
    let mut restored = d[1].restored_copy(&mut sim, "jo-restored");
    assert_eq!(restored.status(), Status::NeedsInvite);
    let refused = restored.dev().store_mut().save(
        Who::person(jo_p()),
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("title", t("Lost"))])],
    );
    assert!(
        matches!(refused, Err(CoreError::DeviceNeedsInvite)),
        "{refused:?}"
    );
    assert!(matches!(
        restored
            .dev()
            .store_mut()
            .undo(homefellow_protocol::EntryId::random(), jo_p()),
        Err(CoreError::DeviceNeedsInvite)
    ));
    assert_eq!(
        title(&mut restored, &todo).as_deref(),
        Some("Schedule the furnace service")
    );
    // Opened again, still refused; invited, it saves.
    restored.restart();
    assert!(matches!(
        restored.dev().store_mut().save(
            Who::person(jo_p()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("x"))])]
        ),
        Err(CoreError::DeviceNeedsInvite)
    ));
    let text = d[0].dev().invite(true).unwrap().to_text();
    restored
        .dev()
        .join(&text, "Jo's iPhone (restored)", Some(jo_p()).into())
        .unwrap();
    rename(
        &mut restored,
        jo_p(),
        &todo,
        "Schedule the furnace service (from the restored phone)",
    );
    restored.restart();
    save(
        &mut restored,
        jo_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t("And after a restart"))])],
    );
    let sam = &mut d[0];
    settle(&mut [sam, &mut restored]);
    agree(&mut [sam, &mut restored]);
}
