//! Two additions the app's walks turned up: kept recovery keys told apart (when and on which device each was
//! set, newest first, stale ones dropped), and merging two people who are the same person (schema.md, "Merging
//! two people"), through the sim with devices converging.

use homefellow_core::edits::Refusal;
use homefellow_core::{CoreError, KeyItem, KeyStore, Person, SaveOptions, Write};
use homefellow_protocol::mailbox::DAY_MS;
use homefellow_protocol::{EventTime, GroupKind, Kind, RowId, Value};
use homefellow_sim::{Sim, SimDevice};

use crate::common::*;

fn opts() -> SaveOptions {
    SaveOptions::default()
}

fn person_of(d: &mut SimDevice) -> Option<RowId> {
    d.dev().person().unwrap()
}

fn gone(d: &mut SimDevice, id: &RowId) -> bool {
    let r = row(d.dev().store(), "entity", id).expect("the entity is there");
    r.get("gone") == &Value::Bool(true)
}

fn text(d: &mut SimDevice, table: &str, id: &RowId, column: &str) -> Option<String> {
    row(d.dev().store(), table, id).and_then(|r| r.get(column).as_text().map(str::to_owned))
}

fn live(d: &mut SimDevice, table: &str, id: &RowId) -> bool {
    row(d.dev().store(), table, id)
        .is_some_and(|r| r.get("gone") != &Value::Bool(true) && r.get("gone") != &Value::Number(1))
}

fn refusal<T: std::fmt::Debug>(r: Result<T, CoreError>) -> Refusal {
    match r {
        Err(CoreError::Refused(why)) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn recital() -> EventTime {
    EventTime {
        starts: Some(homefellow_protocol::EventStart::parse("2026-12-18T18:30").unwrap()),
        ends: Some(homefellow_protocol::EventStart::parse("2026-12-18T19:30").unwrap()),
        all_day: Some(false),
        time_zone: Some("America/Chicago".into()),
        repeats: None,
    }
}

/// Jo's phone joins and, before the household's people arrive, adds Jo by name; the household already has a Jo
/// (Sam added her, with a picture, a to-do, a note and an event). Jo's phone merges its Jo into the household's:
/// everything moves in one entry, both phones agree, and Jo's Undo takes it all back, on both.
#[test]
fn two_jos_merge_into_one_and_undo_takes_it_back() {
    let mut sim = Sim::new(401, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    // Jo is offline while Sam adds the household's Jo.
    jo.wire.set_offline(true);
    let jo_y = jo_p();
    save(
        sam,
        sam_p(),
        Kind::Add,
        vec![Write::add_with_id(
            "entity",
            jo_y.clone(),
            [
                ("type", t("person")),
                ("name", t("Jo")),
                ("picture", t("fox")),
            ],
        )],
    );
    let lunch = save(
        sam,
        sam_p(),
        Kind::Add,
        vec![Write::add(
            "todo",
            [("title", t("Pack Jo's lunch")), ("who", Value::from(&jo_y))],
        )],
    )
    .ids[0]
        .clone();
    let event = save(
        sam,
        sam_p(),
        Kind::Add,
        vec![Write::add(
            "event",
            [
                ("title", t("Piano recital")),
                (GroupKind::EventTime.column(), recital().to_value()),
            ],
        )],
    )
    .ids[0]
        .clone();
    save(
        sam,
        sam_p(),
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", Value::from(&event)),
                ("entity", Value::from(&jo_y)),
            ],
        )],
    );
    settle(&mut [sam]);

    // Jo's phone says it's a new Jo, and writes as her: a to-do she does and is about, and a note.
    let jo_x = RowId::random();
    jo.dev()
        .set_device_person(
            Person::New {
                id: jo_x.clone(),
                name: "Jo".into(),
            },
            false,
            "iPhone",
            &opts(),
        )
        .unwrap();
    assert_eq!(person_of(jo), Some(jo_x.clone()));
    let shoes = save(
        jo,
        jo_x.clone(),
        Kind::Add,
        vec![Write::add(
            "todo",
            [
                ("title", t("Buy running shoes")),
                ("who", Value::from(&jo_x)),
            ],
        )],
    )
    .ids[0]
        .clone();
    save(
        jo,
        jo_x.clone(),
        Kind::Add,
        vec![Write::add(
            "todo_about",
            [
                ("todo", Value::from(&shoes)),
                ("entity", Value::from(&jo_x)),
            ],
        )],
    );
    save(
        jo,
        jo_x.clone(),
        Kind::Add,
        vec![Write::add(
            "event_for",
            [
                ("event", Value::from(&event)),
                ("entity", Value::from(&jo_x)),
            ],
        )],
    );
    let on = homefellow_protocol::FullDate::parse("2026-11-24").unwrap();
    let note = save(
        jo,
        jo_x.clone(),
        Kind::Add,
        vec![Write::add(
            "note",
            [
                ("entity", Value::from(&jo_x)),
                ("on", Value::from(on)),
                ("text", t("Size 8")),
                ("by", Value::from(&jo_x)),
            ],
        )],
    )
    .ids[0]
        .clone();
    jo.wire.set_offline(false);
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);

    // Two Jos now. Jo's phone merges hers into the household's.
    let done = jo
        .dev()
        .store_mut()
        .merge_people(&jo_x, &jo_x, &jo_y, &opts())
        .unwrap();
    assert_eq!(done.id, jo_y);
    let entry = done.entry.expect("one entry");
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    for dev in [&mut *sam, &mut *jo] {
        assert!(gone(dev, &jo_x), "the first Jo is gone");
        assert!(!gone(dev, &jo_y));
        assert_eq!(
            text(dev, "entity", &jo_x, "gone_why").as_deref(),
            Some(homefellow_core::merge::MERGED_WHY)
        );
        assert_eq!(text(dev, "todo", &shoes, "who"), Some(jo_y.to_text()));
        assert_eq!(
            text(dev, "todo", &lunch, "who"),
            Some(jo_y.to_text()),
            "Sam's to-do is untouched"
        );
        assert!(live(dev, "todo_about", &RowId::todo_about(&shoes, &jo_y)));
        assert!(!live(dev, "todo_about", &RowId::todo_about(&shoes, &jo_x)));
        assert!(
            live(dev, "event_for", &RowId::event_for(&event, &jo_y)),
            "one row for the recital, the household Jo's"
        );
        assert!(!live(dev, "event_for", &RowId::event_for(&event, &jo_x)));
        assert_eq!(text(dev, "note", &note, "entity"), Some(jo_y.to_text()));
        assert_eq!(text(dev, "note", &note, "by"), Some(jo_y.to_text()));
        assert_eq!(
            text(dev, "entity", &jo_y, "picture").as_deref(),
            Some("fox"),
            "the household Jo keeps her picture"
        );
        // The same name: no other name made of it.
        assert!(!live(dev, "entity_name", &RowId::entity_name(&jo_y, "Jo")));
    }
    assert_eq!(
        person_of(jo),
        Some(jo_y.clone()),
        "Jo's phone is the household Jo's now"
    );
    let jo_row = RowId::from_bytes(*jo.dev().device_id().unwrap().as_bytes());
    assert_eq!(
        text(sam, "device", &jo_row, "person"),
        Some(jo_y.to_text()),
        "Sam's phone sees it too"
    );
    // The entry is Jo's, as the household's Jo: her Undo takes it all back, on both phones.
    let author = jo.dev().author().unwrap();
    assert_eq!(author, jo_y);
    jo.dev().store_mut().undo(entry, author).unwrap();
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    for dev in [&mut *sam, &mut *jo] {
        assert!(!gone(dev, &jo_x), "the first Jo is back");
        assert_eq!(text(dev, "todo", &shoes, "who"), Some(jo_x.to_text()));
        assert!(live(dev, "todo_about", &RowId::todo_about(&shoes, &jo_x)));
        assert!(!live(dev, "todo_about", &RowId::todo_about(&shoes, &jo_y)));
        assert!(live(dev, "event_for", &RowId::event_for(&event, &jo_x)));
        assert!(
            live(dev, "event_for", &RowId::event_for(&event, &jo_y)),
            "the household Jo's own row stays"
        );
        assert_eq!(text(dev, "note", &note, "by"), Some(jo_x.to_text()));
    }
    assert_eq!(person_of(jo), Some(jo_x));
}

/// Sam merges two people on his own phone: the entry is his, a job both have from the same provider is one row, the
/// picture goes to the one with none, a different name and the other names follow; Jo's phone keeps its own
/// person. Anything but two people is refused.
#[test]
fn merging_on_another_phone_and_what_is_refused() {
    let mut sim = Sim::new(402, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    let jo_y = jo_p();
    let jojo = RowId::random();
    let dentist = RowId::random();
    let biscuit = RowId::random();
    save(
        sam,
        sam_p(),
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                jo_y.clone(),
                [("type", t("person")), ("name", t("Jo"))],
            ),
            Write::add_with_id(
                "entity",
                jojo.clone(),
                [
                    ("type", t("person")),
                    ("name", t("Joanna")),
                    ("picture", t("owl")),
                ],
            ),
            Write::add_with_id(
                "entity",
                dentist.clone(),
                [("type", t("provider")), ("name", t("Dr. Patel"))],
            ),
            Write::add_with_id(
                "entity",
                biscuit.clone(),
                [("type", t("animal")), ("name", t("Biscuit"))],
            ),
        ],
    );
    let s = sam.dev().store_mut();
    s.add_other_name(&sam_p(), &jojo, "Jojo", &opts()).unwrap();
    s.add_use(&sam_p(), Some(&jojo), &dentist, "dentist", &opts())
        .unwrap();
    s.add_use(&sam_p(), Some(&jo_y), &dentist, "dentist", &opts())
        .unwrap();
    let vet = s
        .add_use(&sam_p(), Some(&jojo), &dentist, "doctor", &opts())
        .unwrap()
        .id;
    settle(&mut [sam, jo]);
    jo.dev()
        .set_device_person(Person::Existing(jojo.clone()), false, "iPhone", &opts())
        .unwrap();
    settle(&mut [sam, jo]);

    // Refused: one person twice, an animal, someone who isn't there.
    let s = sam.dev().store_mut();
    assert_eq!(
        refusal(s.merge_people(&sam_p(), &jojo, &jojo, &opts())),
        Refusal::MergeWithItself
    );
    assert!(matches!(
        refusal(s.merge_people(&sam_p(), &biscuit, &jo_y, &opts())),
        Refusal::NotA { .. }
    ));
    assert!(matches!(
        refusal(s.merge_people(&sam_p(), &jojo, &biscuit, &opts())),
        Refusal::NotA { .. }
    ));
    assert!(matches!(
        refusal(s.merge_people(&sam_p(), &RowId::random(), &jo_y, &opts())),
        Refusal::NotThere { .. }
    ));

    let done = s.merge_people(&sam_p(), &jojo, &jo_y, &opts()).unwrap();
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    for dev in [&mut *sam, &mut *jo] {
        assert!(gone(dev, &jojo));
        assert_eq!(
            text(dev, "entity", &jo_y, "picture").as_deref(),
            Some("owl"),
            "the picture goes to the one with none"
        );
        assert!(live(dev, "entity_name", &RowId::entity_name(&jo_y, "Jojo")));
        assert!(
            live(dev, "entity_name", &RowId::entity_name(&jo_y, "Joanna")),
            "the other name stays findable"
        );
        assert!(!live(
            dev,
            "entity_name",
            &RowId::entity_name(&jojo, "Jojo")
        ));
        let uses: Vec<Vec<Value>> = dev
            .dev()
            .store()
            .query(
                r#"SELECT "entity", "for" FROM "uses" WHERE "gone" IS NOT 1 ORDER BY "for""#,
                &[],
            )
            .unwrap();
        assert_eq!(
            uses,
            vec![
                vec![Value::from(&jo_y), t("dentist")],
                vec![Value::from(&jo_y), t("doctor")]
            ],
            "one dentist row, the doctor moved"
        );
        assert_eq!(text(dev, "uses", &vet, "entity"), Some(jo_y.to_text()));
    }
    // Another phone's row changes only by its own entries: Jo's phone still says Joanna until it says again.
    assert_eq!(person_of(jo), Some(jojo.clone()));
    // Sam's entry, so Sam's Undo.
    sam.dev()
        .store_mut()
        .undo(done.entry.unwrap(), sam_p())
        .unwrap();
    settle(&mut [sam, jo]);
    agree(&mut [sam, jo]);
    assert!(!gone(jo, &jojo));
    assert_eq!(text(jo, "entity", &jo_y, "picture"), None);
}

/// A phone whose keychain has seen several households of the same name tells them apart: each kept key says when
/// it was set and by which device, newest first.
#[test]
fn kept_keys_say_when_and_where_newest_first() {
    let mut sim = Sim::new(403, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    settle(&mut [sam, jo]);
    let first = sam.dev().household().unwrap().unwrap();
    let kept = sam.dev().kept_households().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].set_by.as_deref(), Some("Sam's iPhone"));
    let set_at = kept[0].set_at.expect("when it was set");
    // Jo's phone was given the words: set by Sam's iPhone, at the same time.
    let jo_kept = jo.dev().kept_households().unwrap();
    assert_eq!(
        (jo_kept[0].set_by.as_deref(), jo_kept[0].set_at),
        (Some("Sam's iPhone"), Some(set_at))
    );

    // A day on, the person starts another "The Riveras" on another phone the keychain reaches.
    sim.advance(DAY_MS);
    let mut other = sim.device("other");
    let item = sam.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    other.keys.put(KeyItem::RecoveryKey, &item).unwrap();
    other
        .dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPad", Some(sam_p()).into())
        .unwrap();
    settle(&mut [&mut other]);
    let kept = other.dev().kept_households().unwrap();
    assert_eq!(kept.len(), 2);
    assert!(kept
        .iter()
        .all(|k| k.name.as_deref() == Some("The Riveras")));
    assert_eq!(
        kept[0].set_by.as_deref(),
        Some("Sam's iPad"),
        "newest first: {kept:?}"
    );
    assert!(kept[0].set_at > kept[1].set_at);
    assert_eq!(
        (kept[1].household, kept[1].set_by.as_deref(), kept[1].set_at),
        (first, Some("Sam's iPhone"), Some(set_at))
    );

    // A new adult's phone given the words later says when and by whom they were given; sharing them again is no
    // new setting for the phones that had them.
    let text = sam.dev().invite(true).unwrap().to_text();
    let mut nora = sim.device("nora");
    nora.dev().join(&text, "Nora's iPad", None.into()).unwrap();
    settle(&mut [sam, jo, &mut nora]);
    let k = &nora.dev().kept_households().unwrap()[0];
    assert_eq!(k.set_by.as_deref(), Some("Sam's iPhone"));
    assert!(k.set_at > Some(set_at));
    for dev in [&mut *sam, &mut *jo] {
        let k = dev.dev().kept_households().unwrap().remove(0);
        assert_eq!(
            (k.set_by.as_deref(), k.set_at),
            (Some("Sam's iPhone"), Some(set_at))
        );
    }
}

/// The item drops a key the device knows is stale (its household's list names another key, set later), and keeps
/// a newer one the person's other phone put there.
#[test]
fn a_stale_kept_key_is_dropped_and_a_newer_one_kept() {
    let mut sim = Sim::new(404, 4);
    let (mut d, _) = family(&mut sim, &[("jo", true)]);
    let [sam, jo] = &mut d[..] else {
        unreachable!()
    };
    settle(&mut [sam, jo]);
    let old = jo.keys.get(KeyItem::RecoveryKey).unwrap().unwrap();
    // Sam chooses new words; both phones keep them.
    sam.dev().set_recovery().unwrap();
    sam.dev().recovery_shown().unwrap();
    settle(&mut [sam, jo]);
    assert_eq!(jo.dev().kept_households().unwrap().len(), 1);
    // The keychain brings back the old item (a copy from a phone that was off): Jo's phone knows it's stale.
    jo.keys.put(KeyItem::RecoveryKey, &old).unwrap();
    jo.dev().sync().unwrap();
    assert!(
        jo.dev().kept_households().unwrap().is_empty(),
        "the stale key went"
    );
    assert!(jo.keys.get(KeyItem::RecoveryKey).unwrap().is_none());
    // A key set later than anything Jo's phone has collected stays: it may be newer.
    let mut item: serde_json::Value = serde_json::from_slice(&old).unwrap();
    item["keys"][0]["number"] = serde_json::json!(1_000_000);
    jo.keys
        .put(KeyItem::RecoveryKey, &serde_json::to_vec(&item).unwrap())
        .unwrap();
    jo.dev().sync().unwrap();
    assert_eq!(jo.dev().kept_households().unwrap().len(), 1);
    // Forgetting a household it knows the key of: a stale one goes first.
    jo.keys.put(KeyItem::RecoveryKey, &old).unwrap();
    jo.dev().forget_household(true).unwrap();
    assert!(jo.keys.get(KeyItem::RecoveryKey).unwrap().is_none());
}
