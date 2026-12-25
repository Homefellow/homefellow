//! What the app calls, made safe to call: an invite that carries the mailbox's address, a device that finds
//! its mailbox again after a restart, saves that can be delivered any number of times, a local write that goes
//! with a save, the person recorded with the device, and the rules raised on an open device.

use std::collections::HashMap;
use std::sync::Arc;

use homefellow_core::{
    Connector, CoreError, Device, Invite, MailboxAddress, MemoryKeyStore, Person, SaveOptions,
    SharedMailbox, Status, StoreOptions, SyncError, SyncResult, Who, Write,
};
use homefellow_protocol::mailbox::{JoinRequest, Request};
use homefellow_protocol::{Kind, RowId, Value};
use homefellow_sim::{temp_dir, Sim, SimDevice, Wire};

use crate::common::*;

#[test]
fn an_invite_carries_the_mailbox_the_household_and_the_code_in_a_text_safe_for_links_and_scans() {
    let mut sim = Sim::new(51, 50);
    let (mut d, _) = family(&mut sim, &[]);
    let invite = d[0].dev().invite(true).unwrap();
    let text = invite.to_text();
    assert!(text.starts_with("hf1-"));
    assert!(
        text.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        "{}",
        text.as_str()
    );
    let back = Invite::parse(&text).unwrap();
    assert_eq!(back.mailbox.as_str(), ADDRESS);
    assert_eq!(back.household, invite.household);
    assert_eq!(back.to_text(), text);
    // Scanned in capitals, or pasted with spaces around it, it reads the same.
    let shouted = format!("  {}\n", text.to_ascii_uppercase());
    assert_eq!(Invite::parse(&shouted).unwrap().to_text(), text);
    // Anything else is not an invite.
    let parts: Vec<&str> = text.split('-').collect();
    for bad in [
        String::new(),
        format!("hf2-{}-{}-{}", parts[1], parts[2], parts[3]),
        format!("hf1-{}-{}", parts[1], parts[2]),
        format!("hf1-{}-{}-{}0", parts[1], parts[2], parts[3]),
        format!("hf1-{}-{}-{}-x", parts[1], parts[2], parts[3]),
        format!("hf1-{}-{}-20", parts[1], parts[2]), // an address that's a space
        format!("hf1-{}-{}-ff", parts[1], parts[2]), // not UTF-8
        format!("hf1-{}-{}-", parts[1], parts[2]),
        format!("{}-{}", parts[1], parts[2]), // the old form
    ] {
        assert!(
            matches!(Invite::parse(&bad), Err(SyncError::BadInvite)),
            "{bad}"
        );
    }
}

/// Two mailboxes, A and B, each behind its own wire, and a connector that knows only them.
fn two_mailboxes(sim: &mut Sim) -> (Connector, Arc<Wire>, Arc<Wire>) {
    let (a, b) = (
        sim.device("wire-a").wire.clone(),
        sim.device("wire-b").wire.clone(),
    );
    let map: HashMap<String, SharedMailbox> = [
        ("sim://a".to_string(), a.clone() as SharedMailbox),
        ("sim://b".to_string(), b.clone() as SharedMailbox),
    ]
    .into_iter()
    .collect();
    let connector: Connector =
        Arc::new(move |addr: &MailboxAddress| -> SyncResult<SharedMailbox> {
            map.get(addr.as_str()).cloned().ok_or(SyncError::BadAddress)
        });
    (connector, a, b)
}

#[test]
fn a_device_keeps_its_mailboxs_address_and_a_refused_attempt_doesnt_move_it() {
    let mut sim = Sim::new(52, 50);
    let (connector, a, b) = two_mailboxes(&mut sim);
    let dir = temp_dir();
    let now_sim = Arc::new(std::sync::atomic::AtomicI64::new(sim.now().as_millis()));
    let now = now_sim.clone();
    let options = StoreOptions {
        rules_version: homefellow_protocol::RULES_VERSION,
        now: Arc::new(move || {
            homefellow_protocol::Moment::from_millis(now.load(std::sync::atomic::Ordering::SeqCst))
                .unwrap()
        }),
    };
    let open = |name: &str, keys: &MemoryKeyStore| {
        Device::open(
            dir.path().join(name),
            options.clone(),
            Box::new(keys.clone()),
            connector.clone(),
        )
        .unwrap()
    };
    let (sam_keys, jo_keys) = (MemoryKeyStore::new(), MemoryKeyStore::new());
    let mut sam = open("sam.sqlite", &sam_keys);
    // An address nobody can reach, then a mailbox that doesn't answer: Sam is left pointing nowhere.
    assert!(matches!(
        sam.start_household(
            "sim://nowhere",
            "The Riveras",
            "Sam's iPhone",
            Person::Nobody
        ),
        Err(SyncError::BadAddress)
    ));
    assert!(matches!(
        sam.start_household(
            "not an address",
            "The Riveras",
            "Sam's iPhone",
            Person::Nobody
        ),
        Err(SyncError::BadAddress)
    ));
    b.set_offline(true);
    assert!(sam
        .start_household("sim://b", "The Riveras", "Sam's iPhone", Person::Nobody)
        .is_err());
    assert_eq!(sam.mailbox_address().unwrap(), None);
    // Mailbox A answers.
    sam.start_household("sim://a", "The Riveras", "Sam's iPhone", Person::Nobody)
        .unwrap();
    assert_eq!(sam.mailbox_address().unwrap().unwrap().as_str(), "sim://a");
    // Jo joins from the invite alone; a refused join (a used ticket) leaves Jo pointing nowhere.
    let text = sam.invite(true).unwrap().to_text();
    let mut other = open("other.sqlite", &MemoryKeyStore::new());
    other.join(&text, "Someone else", Person::Nobody).unwrap();
    let mut jo = open("jo.sqlite", &jo_keys);
    assert!(matches!(
        jo.join(&text, "Jo's iPhone", Person::Nobody),
        Err(SyncError::Mailbox(_))
    ));
    assert_eq!(jo.mailbox_address().unwrap(), None);
    let text = sam.invite(true).unwrap().to_text();
    jo.join(&text, "Jo's iPhone", Person::Nobody).unwrap();
    // A refused recovery (words for no household) leaves a fresh device pointing nowhere too.
    let mut lost = open("lost.sqlite", &MemoryKeyStore::new());
    let words = homefellow_protocol::RecoveryCode::generate().words();
    assert!(lost
        .recover("sim://a", &words, "Lost", Person::Nobody)
        .is_err());
    assert_eq!(lost.mailbox_address().unwrap(), None);
    // Closed and opened again, with nothing but the connector: Jo finds mailbox A by itself.
    drop(jo);
    let mut jo = open("jo.sqlite", &jo_keys);
    assert_eq!(jo.mailbox_address().unwrap().unwrap().as_str(), "sim://a");
    sam.store_mut()
        .save(
            Who::person(sam_p()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("Feed the fish"))])],
        )
        .unwrap();
    assert!(sam.sync().unwrap().stopped.is_none());
    let r = jo.sync().unwrap();
    assert!(r.stopped.is_none() && !r.received.is_empty(), "{r:?}");
    // A device with a household trying another mailbox is refused, and keeps its own.
    assert!(matches!(
        jo.start_household("sim://b", "Elsewhere", "Jo", Person::Nobody),
        Err(SyncError::AlreadySetUp)
    ));
    assert_eq!(jo.mailbox_address().unwrap().unwrap().as_str(), "sim://a");
    assert!(jo.sync().unwrap().stopped.is_none());
    let _ = a;
}

fn todo_title(title: &str) -> Write {
    Write::add("todo", [("title", t(title))])
}

fn entries_by(d: &mut SimDevice) -> usize {
    let me = d.dev().device_id().unwrap();
    let rows = d
        .dev()
        .store()
        .query(
            r#"SELECT COUNT(*) FROM "log" WHERE "device" = ?1"#,
            &[Value::text(&me.to_text())],
        )
        .unwrap();
    match rows[0][0] {
        Value::Number(n) => n as usize,
        ref v => panic!("{v:?}"),
    }
}

#[test]
fn a_save_with_a_token_is_made_once_however_often_it_is_delivered() {
    let mut sim = Sim::new(53, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let before = entries_by(sam);
    let who = || Who::person(sam_p());
    // The same token twice.
    let w = todo_title("Buy milk");
    let first = sam
        .dev()
        .store_mut()
        .save_with(
            who(),
            Kind::Add,
            vec![w.clone()],
            &SaveOptions::token("cmd-1"),
        )
        .unwrap();
    assert!(!first.repeated);
    let again = sam
        .dev()
        .store_mut()
        .save_with(
            who(),
            Kind::Add,
            vec![w.clone()],
            &SaveOptions::token("cmd-1"),
        )
        .unwrap();
    assert!(again.repeated);
    assert_eq!(
        (again.entry.as_ref().map(|e| e.id), &again.ids),
        (first.entry.as_ref().map(|e| e.id), &first.ids)
    );
    assert_eq!(entries_by(sam), before + 1);
    // The same token after a restart.
    sam.restart();
    let after_restart = sam
        .dev()
        .store_mut()
        .save_with(
            who(),
            Kind::Add,
            vec![w.clone()],
            &SaveOptions::token("cmd-1"),
        )
        .unwrap();
    assert!(after_restart.repeated && after_restart.ids == first.ids);
    // Killed between the save and the caller hearing of it: the caller delivers the command again.
    let lost = sam
        .dev()
        .store_mut()
        .save_with(
            who(),
            Kind::Add,
            vec![todo_title("Buy eggs")],
            &SaveOptions::token("cmd-2"),
        )
        .unwrap();
    let lost_id = lost.entry.unwrap().id;
    drop(lost.ids);
    sam.restart();
    let redelivered = sam
        .dev()
        .store_mut()
        .save_with(
            who(),
            Kind::Add,
            vec![todo_title("Buy eggs")],
            &SaveOptions::token("cmd-2"),
        )
        .unwrap();
    assert!(redelivered.repeated);
    assert_eq!(redelivered.entry.unwrap().id, lost_id);
    // Two different tokens make two saves.
    sam.dev()
        .store_mut()
        .save_with(
            who(),
            Kind::Add,
            vec![todo_title("Buy bread")],
            &SaveOptions::token("cmd-3"),
        )
        .unwrap();
    sam.dev()
        .store_mut()
        .save_with(
            who(),
            Kind::Add,
            vec![todo_title("Buy bread")],
            &SaveOptions::token("cmd-4"),
        )
        .unwrap();
    assert_eq!(entries_by(sam), before + 4);
    // An undo with a token, delivered twice, is one undo.
    let u1 = sam
        .dev()
        .store_mut()
        .undo_with(
            first.entry.as_ref().unwrap().id,
            sam_p(),
            &SaveOptions::token("cmd-5"),
        )
        .unwrap();
    let u2 = sam
        .dev()
        .store_mut()
        .undo_with(
            first.entry.as_ref().unwrap().id,
            sam_p(),
            &SaveOptions::token("cmd-5"),
        )
        .unwrap();
    assert_eq!(u1.id, u2.id);
    assert_eq!(entries_by(sam), before + 5);
    // Tokens must be sensible.
    assert!(matches!(
        sam.dev().store_mut().save_with(
            who(),
            Kind::Add,
            vec![todo_title("x")],
            &SaveOptions::token("")
        ),
        Err(CoreError::BadToken)
    ));
    assert!(matches!(
        sam.dev().store_mut().save_with(
            who(),
            Kind::Add,
            vec![todo_title("x")],
            &SaveOptions::token(&"t".repeat(257))
        ),
        Err(CoreError::BadToken)
    ));
    // Nothing went out twice.
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert_eq!(
        jo.dev()
            .store()
            .rows("todo", false)
            .unwrap()
            .iter()
            .filter(|r| r.get("title") == &t("Buy eggs"))
            .count(),
        1
    );
}

#[test]
fn a_save_that_changes_nothing_with_a_token_repeats_as_nothing() {
    let mut sim = Sim::new(54, 50);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let todo = add_todo(sam, "Vacuum");
    let same = Write::set("todo", todo.clone(), [("title", t("Vacuum"))]);
    let a = sam
        .dev()
        .store_mut()
        .save_with(
            Who::person(sam_p()),
            Kind::Edit,
            vec![same.clone()],
            &SaveOptions::token("noop"),
        )
        .unwrap();
    assert!(a.entry.is_none() && !a.repeated);
    // Even if the title changes in between, the token stands for the first delivery: nothing more is saved.
    let b = sam
        .dev()
        .store_mut()
        .save_with(
            Who::person(sam_p()),
            Kind::Edit,
            vec![Write::set("todo", todo, [("title", t("Vacuum upstairs"))])],
            &SaveOptions::token("noop"),
        )
        .unwrap();
    assert!(b.entry.is_none() && b.repeated);
    assert!(matches!(
        sam.dev().store_mut().undo_with(
            homefellow_protocol::EntryId::random(),
            sam_p(),
            &SaveOptions::token("noop")
        ),
        Err(CoreError::BadToken)
    ));
}

#[test]
fn a_local_write_goes_with_its_save_or_not_at_all() {
    let mut sim = Sim::new(55, 50);
    let (mut d, _) = family(&mut sim, &[]);
    let sam = &mut d[0];
    let opts = SaveOptions {
        token: Some("cmd-a".into()),
        local: Some(("app.last_command".into(), "add-milk".into())),
    };
    sam.dev()
        .store_mut()
        .save_with(
            Who::person(sam_p()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("Milk"))])],
            &opts,
        )
        .unwrap();
    assert_eq!(
        sam.dev()
            .store()
            .local_get("app.last_command")
            .unwrap()
            .as_deref(),
        Some("add-milk")
    );
    // A refused save writes nothing of the caller's either.
    let refused = SaveOptions {
        token: Some("cmd-b".into()),
        local: Some(("app.last_command".into(), "edit-ghost".into())),
    };
    let ghost = Write::set("todo", RowId::random(), [("title", t("Ghost"))]);
    assert!(matches!(
        sam.dev().store_mut().save_with(
            Who::person(sam_p()),
            Kind::Edit,
            vec![ghost.clone()],
            &refused
        ),
        Err(CoreError::RowNotThere { .. })
    ));
    assert_eq!(
        sam.dev()
            .store()
            .local_get("app.last_command")
            .unwrap()
            .as_deref(),
        Some("add-milk")
    );
    // The token of a refused save isn't used up.
    let ok = sam
        .dev()
        .store_mut()
        .save_with(
            Who::person(sam_p()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("Bread"))])],
            &refused,
        )
        .unwrap();
    assert!(!ok.repeated);
    assert_eq!(
        sam.dev()
            .store()
            .local_get("app.last_command")
            .unwrap()
            .as_deref(),
        Some("edit-ghost")
    );
    // The names this crate keeps for itself are refused, and so are empty or huge ones.
    for bad in [
        ("sync.household".to_string(), "x".to_string()),
        (String::new(), "x".into()),
        ("a".repeat(129), "x".into()),
        ("big".into(), "x".repeat(64 * 1024 + 1)),
    ] {
        let o = SaveOptions {
            token: None,
            local: Some(bad),
        };
        assert!(matches!(
            sam.dev().store_mut().save_with(
                Who::person(sam_p()),
                Kind::Add,
                vec![Write::add("todo", [("title", t("x"))])],
                &o
            ),
            Err(CoreError::BadLocalWrite)
        ));
    }
}

/// The entry that recorded this device's own row, and the tables it touched.
fn own_join_tables(d: &mut SimDevice) -> Vec<String> {
    let me = d.dev().device_id().unwrap();
    let rows = d
        .dev()
        .store()
        .query(r#"SELECT DISTINCT c."table" FROM "change" c JOIN "log" l ON l."id" = c."log" WHERE l."device" = ?1 AND l."kind" = 'join' ORDER BY 1"#, &[Value::text(&me.to_text())])
        .unwrap();
    rows.into_iter()
        .map(|r| r[0].as_text().unwrap().to_owned())
        .collect()
}

#[test]
fn the_person_is_recorded_with_the_device_in_one_entry() {
    let mut sim = Sim::new(56, 50);
    let mut sam = sim.device("sam");
    let sam_person = RowId::random();
    sam.dev()
        .start_household(
            ADDRESS,
            "The Riveras",
            "Sam's iPhone",
            Person::New {
                id: sam_person.clone(),
                name: "Sam".into(),
            },
        )
        .unwrap();
    // The person who starts a household is recorded as a grown-up who lives here, in the same entry.
    assert_eq!(
        own_join_tables(&mut sam),
        vec!["device", "entity", "household", "person"]
    );
    let entity = row(sam.dev().store(), "entity", &sam_person).unwrap();
    assert_eq!(
        (entity.get("type"), entity.get("name")),
        (&t("person"), &t("Sam"))
    );
    let me = RowId::from_bytes(*sam.dev().device_id().unwrap().as_bytes());
    assert_eq!(
        row(sam.dev().store(), "device", &me).unwrap().get("person"),
        &t(&sam_person.to_text())
    );
    // Sam adds Jo by hand; Jo's phone joins as Jo.
    sam.dev()
        .store_mut()
        .save(
            Who::person(sam_person.clone()),
            Kind::Add,
            vec![Write::add_with_id(
                "entity",
                jo_p(),
                [("type", t("person")), ("name", t("Jo"))],
            )],
        )
        .unwrap();
    let text = sam.dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    jo.dev()
        .join(&text, "Jo's iPhone", Person::Existing(jo_p()))
        .unwrap();
    assert_eq!(own_join_tables(&mut jo), vec!["device"]);
    let jo_dev = RowId::from_bytes(*jo.dev().device_id().unwrap().as_bytes());
    // Eli's tablet joins and adds Eli with it.
    let text = sam.dev().invite(false).unwrap().to_text();
    let mut eli = sim.device("eli");
    let eli_person = RowId::random();
    eli.dev()
        .join(
            &text,
            "Eli's tablet",
            Person::New {
                id: eli_person.clone(),
                name: "Eli".into(),
            },
        )
        .unwrap();
    assert_eq!(own_join_tables(&mut eli), vec!["device", "entity"]);
    settle(&mut [&mut sam, &mut jo, &mut eli]);
    agree(&mut [&mut sam, &mut jo, &mut eli]);
    assert_eq!(
        row(sam.dev().store(), "device", &jo_dev)
            .unwrap()
            .get("person"),
        &t(&jo_p().to_text())
    );
    assert_eq!(
        row(sam.dev().store(), "entity", &eli_person)
            .unwrap()
            .get("name"),
        &t("Eli")
    );
    // Recovering adds the person this new phone belongs to in the same way.
    let words = sam.dev().set_recovery().unwrap().to_string();
    let mut found = sim.device("found");
    found
        .dev()
        .recover(
            ADDRESS,
            &words,
            "Sam's new phone",
            Person::Existing(sam_person.clone()),
        )
        .unwrap();
    assert_eq!(own_join_tables(&mut found), vec!["device"]);
    settle(&mut [&mut sam, &mut found]);
    agree(&mut [&mut sam, &mut found]);
    assert!(matches!(
        found.status(),
        Status::Member {
            adult: Some(true),
            ..
        }
    ));
}

#[test]
fn a_join_asked_again_adds_the_new_person_once() {
    let mut sim = Sim::new(57, 50);
    let (mut d, _) = family(&mut sim, &[]);
    let text = d[0].dev().invite(true).unwrap().to_text();
    let mut jo = sim.device("jo");
    let person = Person::New {
        id: jo_p(),
        name: "Jo".into(),
    };
    jo.wire.lose_answers(&[JoinRequest::PATH]);
    assert!(jo.dev().join(&text, "Jo's iPhone", person.clone()).is_err());
    jo.wire.lose_answers(&[]);
    jo.dev().join(&text, "Jo's iPhone", person).unwrap();
    let sam = &mut d[0];
    settle(&mut [sam, &mut jo]);
    agree(&mut [sam, &mut jo]);
    assert_eq!(sam.dev().store().rows("entity", false).unwrap().len(), 1);
}

#[test]
fn the_rules_are_raised_on_an_open_device_and_what_was_held_is_applied() {
    let mut sim = Sim::new(58, 50);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let todo = add_todo(sam, "Replace the smoke alarm battery");
    settle(&mut [sam, jo]);
    jo.upgrade(homefellow_protocol::RULES_VERSION + 1);
    jo.dev()
        .store_mut()
        .save_needing(
            Who::person(jo_p()),
            Kind::Edit,
            vec![Write::set("todo", todo.clone(), [("note", t("9V"))])],
            homefellow_protocol::RULES_VERSION + 1,
        )
        .unwrap();
    settle(&mut [jo, sam]);
    assert_eq!(sam.dev().store().held_count().unwrap(), 1);
    // The app is updated while Sam's device is open: one call.
    sam.dev()
        .upgrade(homefellow_protocol::RULES_VERSION + 1)
        .unwrap();
    assert_eq!(sam.dev().store().held_count().unwrap(), 0);
    assert_eq!(
        row(sam.dev().store(), "todo", &todo).unwrap().get("note"),
        &t("9V")
    );
    agree(&mut [sam, jo]);
    // A lower version is refused; the next launch opens with the new one.
    assert!(matches!(
        sam.dev().upgrade(1),
        Err(SyncError::Core(CoreError::RulesVersionLower { .. }))
    ));
    sam.rules_version = homefellow_protocol::RULES_VERSION + 1;
    sam.restart();
    assert!(sam.dev().sync().unwrap().stopped.is_none());
}
