//! Birthdays on the calendar: the one rule in version 1 that writes without being asked. Made the same on two
//! devices, following the birthday and the name, gone with the person, and never fighting the family.

use homefellow_protocol::{Kind, Moment, RowId, Value};

use super::harness::{eli, jo, sam, t, World};
use crate::agenda::AgendaOptions;
use crate::birthdays::{birthday_event, BIRTHDAY_ACTOR, BIRTHDAY_RULE};
use crate::{group, Write};

const SAM: usize = 0;
const JO: usize = 1;

fn nora() -> RowId {
    RowId::from_bytes([0x40; 16])
}
fn leap() -> RowId {
    RowId::from_bytes([0x29; 16])
}

fn person(w: &mut World, d: usize, id: &RowId, name: &str, birthday: Option<&str>) {
    let mut writes = vec![Write::add_with_id(
        "entity",
        id.clone(),
        [("type", t("person")), ("name", t(name))],
    )];
    if let Some(b) = birthday {
        writes.push(Write::add_with_id(
            "person",
            id.clone(),
            [("birthday", t(b))],
        ));
    }
    w.save(d, Kind::Add, writes);
}

fn household() -> World {
    let mut w = World::new(&[sam(), jo()]);
    w.save(
        SAM,
        Kind::Add,
        vec![Write::add(
            "household",
            [
                ("name", t("The Riveras")),
                ("time_zone", t("America/Chicago")),
            ],
        )],
    );
    person(&mut w, SAM, &eli(), "Eli", Some("2018-05-09"));
    person(&mut w, SAM, &nora(), "Nora", Some("--03-03"));
    person(&mut w, SAM, &leap(), "Lea", Some("--02-29"));
    w.sync();
    w
}

/// 2027's birthdays on a device's agenda: when each starts and its title.
fn year(w: &World, d: usize) -> Vec<(String, Option<String>)> {
    let (from, to) = (
        Moment::parse("2027-01-01T06:00:00.000Z").unwrap(),
        Moment::parse("2027-12-31T06:00:00.000Z").unwrap(),
    );
    w.devices[d]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap()
        .items
        .into_iter()
        .map(|i| (i.starts, i.title))
        .collect()
}

fn line(w: &World, d: usize, id: &RowId, column: &str) -> Value {
    w.row(d, "event", id)
        .map(|r| r.get(column).clone())
        .unwrap_or(Value::Null)
}

#[test]
fn birthdays_with_and_without_a_year_made_once_by_two_devices() {
    let mut w = household();
    // Both devices work the rule before hearing from each other: one row each, the same on both.
    let made = w.store(SAM).apply_birthday_rule().unwrap();
    assert_eq!(made.len(), 1, "the adds, in one entry");
    let e = made[0].entry.clone().unwrap();
    assert_eq!(
        (e.kind.clone(), e.by.clone(), e.actor.as_deref()),
        (Kind::Add, None, Some(BIRTHDAY_ACTOR))
    );
    w.store(JO).apply_birthday_rule().unwrap();
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(
            year(&w, d),
            [
                ("2027-02-28".to_owned(), Some("Lea's birthday".to_owned())),
                ("2027-03-03".to_owned(), Some("Nora's birthday".to_owned())),
                ("2027-05-09".to_owned(), Some("Eli's birthday".to_owned())),
            ]
        );
        let eli_bday = birthday_event(&eli());
        assert_eq!(line(&w, d, &eli_bday, "kind"), t("birthday"));
        assert_eq!(line(&w, d, &eli_bday, "made_by"), t(BIRTHDAY_RULE));
        assert_eq!(line(&w, d, &eli_bday, "calendar"), Value::Null);
        // A page knows it for a birthday, Homefellow's own, with no calendar's colour.
        let st = &w.devices[d].store;
        use crate::due::Occurrences as _;
        let on = crate::StoredEvents(st)
            .between(
                crate::tests::home::day("1990-01-01"),
                crate::tests::home::day("2030-12-31"),
            )
            .unwrap();
        let eli_on = on.iter().find(|o| o.event == eli_bday).unwrap();
        assert_eq!(
            (eli_on.made_by.as_deref(), eli_on.colour.as_deref()),
            (Some(BIRTHDAY_RULE), None)
        );
        let fors = w.devices[d].store.rows("event_for", false).unwrap();
        assert!(fors
            .iter()
            .any(|r| r.get("event") == &t(&eli_bday.to_text())
                && r.get("entity") == &t(&eli().to_text())));
    }
    // Having heard each other, neither has anything more to write.
    assert!(w.store(SAM).apply_birthday_rule().unwrap().is_empty());
    assert!(w.store(JO).apply_birthday_rule().unwrap().is_empty());
    // In a leap year Lea's is on the 29th.
    let (from, to) = (
        Moment::parse("2028-02-01T06:00:00.000Z").unwrap(),
        Moment::parse("2028-03-02T06:00:00.000Z").unwrap(),
    );
    let feb = w.devices[JO]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap();
    assert_eq!(
        feb.items
            .iter()
            .map(|i| i.starts.as_str())
            .collect::<Vec<_>>(),
        ["2028-02-29"]
    );
    w.assert_converged();
}

#[test]
fn a_birthday_follows_its_person_and_leaves_the_family_s_edits_alone() {
    let mut w = household();
    w.store(SAM).apply_birthday_rule().unwrap();
    w.sync();
    let eli_bday = birthday_event(&eli());
    // The family adds a note and renames it; the rule leaves both alone.
    w.save(
        JO,
        Kind::Edit,
        vec![Write::set(
            "event",
            eli_bday.clone(),
            [
                ("note", t("Party at the park")),
                ("title", t("Eli turns 9!")),
            ],
        )],
    );
    w.sync();
    assert!(w.store(SAM).apply_birthday_rule().unwrap().is_empty());
    assert_eq!(line(&w, SAM, &eli_bday, "title"), t("Eli turns 9!"));
    // The birthday was wrong: the event moves; the family's title stays, since the name didn't change.
    w.save(
        JO,
        Kind::Edit,
        vec![Write::set("person", eli(), [("birthday", t("2018-05-10"))])],
    );
    w.sync();
    assert_eq!(w.store(SAM).apply_birthday_rule().unwrap().len(), 1);
    w.sync();
    assert_eq!(line(&w, JO, &eli_bday, "starts"), t("2018-05-10"));
    assert_eq!(line(&w, JO, &eli_bday, "title"), t("Eli turns 9!"));
    assert_eq!(line(&w, JO, &eli_bday, "note"), t("Party at the park"));
    // Renamed: the title follows the name.
    w.save(
        JO,
        Kind::Edit,
        vec![Write::set("entity", eli(), [("name", t("Elias"))])],
    );
    w.sync();
    w.store(JO).apply_birthday_rule().unwrap();
    w.sync();
    assert_eq!(line(&w, SAM, &eli_bday, "title"), t("Elias's birthday"));
    // Nora's birthday emptied: hers goes. Lea moves out of the household: hers goes, and comes back with her.
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set("person", nora(), [("birthday", Value::Null)])],
    );
    let left = group([
        ("gone", Value::Bool(true)),
        ("gone_on", Value::Null),
        ("gone_why", t("moved away")),
    ]);
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set("entity", leap(), [("left", left)])],
    );
    w.store(SAM).apply_birthday_rule().unwrap();
    w.sync();
    assert_eq!(
        year(&w, JO)
            .iter()
            .map(|(_, t)| t.clone().unwrap())
            .collect::<Vec<_>>(),
        ["Elias's birthday"]
    );
    let back = group([
        ("gone", Value::Bool(false)),
        ("gone_on", Value::Null),
        ("gone_why", Value::Null),
    ]);
    w.save(
        JO,
        Kind::Edit,
        vec![Write::set("entity", leap(), [("left", back)])],
    );
    w.store(JO).apply_birthday_rule().unwrap();
    w.sync();
    assert_eq!(year(&w, SAM).len(), 2);
    w.assert_converged();
}

#[test]
fn a_birthday_the_family_removes_stays_removed() {
    let mut w = household();
    w.store(SAM).apply_birthday_rule().unwrap();
    w.sync();
    let nora_bday = birthday_event(&nora());
    w.save(
        JO,
        Kind::Edit,
        vec![Write::gone("event", nora_bday.clone())],
    );
    w.sync();
    assert!(w.store(SAM).apply_birthday_rule().unwrap().is_empty());
    assert_eq!(year(&w, SAM).len(), 2);
    // Someone added without a birthday has no event; one added later with a birthday gets one.
    person(&mut w, JO, &RowId::from_bytes([0x77; 16]), "Grandpa", None);
    assert!(w.store(JO).apply_birthday_rule().unwrap().is_empty());
    w.save(
        JO,
        Kind::Add,
        vec![Write::add_with_id(
            "person",
            RowId::from_bytes([0x77; 16]),
            [("birthday", t("1950-08-14"))],
        )],
    );
    assert_eq!(w.store(JO).apply_birthday_rule().unwrap().len(), 1);
    w.sync();
    assert_eq!(year(&w, SAM).len(), 3);
    w.assert_converged();
}

#[test]
fn display_keeps_parties_and_unrelated_names_and_filters_only_the_matching_day() {
    use super::calendar::{cal, ev, full, take};

    let mut w = household();
    let ann = RowId::from_bytes([0x54; 16]);
    let jo = RowId::from_bytes([0x55; 16]);
    let theo = RowId::from_bytes([0x56; 16]);
    person(&mut w, SAM, &ann, "Ann", Some("--12-09"));
    person(&mut w, SAM, &jo, "Jo", Some("--12-09"));
    person(&mut w, SAM, &theo, "Theo", Some("--12-09"));
    w.store(SAM).apply_birthday_rule().unwrap();
    let ann = birthday_event(&ann);
    let jo = birthday_event(&jo);
    let theo = birthday_event(&theo);
    let event = |id, title| ev(id, title, "2026-12-09", "2026-12-10");
    let mut events = vec![
        event("1", "Anniversary dinner"),
        event("2", "Banjo’s birthday"),
        event("3", "Theodore's party"),
        ev("4", "Ann's party", "2026-12-09T15:00", "2026-12-09T16:00"),
        ev("5", "Theo's birthday", "2026-12-10", "2026-12-11"),
    ];
    let read = |w: &mut World| {
        w.store(SAM)
            .agenda(
                Moment::parse("2026-12-09T06:00:00.000Z").unwrap(),
                Moment::parse("2026-12-11T06:00:00.000Z").unwrap(),
                &AgendaOptions::default(),
            )
            .unwrap()
    };
    let share = |w: &mut World, rows| {
        take(w, SAM, &full(cal("family", "Family"), rows));
    };
    share(&mut w, events.clone());
    let all = read(&mut w);
    assert_eq!(all.items.len(), 8);
    assert_eq!(all.clone().for_display(), all);

    events.push(event("6", "ANN turns 9!"));
    events.push(event("7", "Birthday - Theo"));
    share(&mut w, events);
    let all = read(&mut w);
    let mut expected = all.clone();
    expected.items.retain(|i| i.event != ann && i.event != theo);
    assert!(expected.items.iter().any(|i| i.event == jo));
    assert_eq!(expected.items.len(), 8);
    assert_eq!(all.clone().for_display(), expected);
    assert_eq!(read(&mut w), all);

    // A missing name, hidden title, cancelled or removed calendar copy is no match.
    for change in 0..5 {
        let mut partial = all.clone();
        let item = partial
            .items
            .iter_mut()
            .find(|i| i.title.as_deref() == Some("ANN turns 9!"))
            .unwrap();
        match change {
            0 => item.gone = true,
            1 => item.title = None,
            2 => item.status = Some("cancelled".into()),
            3 => item.calendar.as_mut().unwrap().busy_only = true,
            _ => {
                partial
                    .items
                    .iter_mut()
                    .find(|i| i.event == ann)
                    .unwrap()
                    .for_whom[0]
                    .name = None
            }
        }
        assert!(partial.for_display().items.iter().any(|i| i.event == ann));
    }
}

#[test]
fn display_hides_a_birthday_only_for_a_one_day_import_that_says_birthday_and_whose() {
    use super::calendar::{cal, ev, full, take};

    let mut w = household();
    let theo = RowId::from_bytes([0x56; 16]);
    let twin = RowId::from_bytes([0x57; 16]);
    person(&mut w, SAM, &nora(), "Nora", Some("--12-09"));
    person(&mut w, SAM, &theo, "Theo", Some("--12-09"));
    w.store(SAM).apply_birthday_rule().unwrap();
    let (nora_day, theo_day) = (birthday_event(&nora()), birthday_event(&theo));
    let read = |w: &mut World| {
        w.store(SAM)
            .agenda(
                Moment::parse("2026-12-09T06:00:00.000Z").unwrap(),
                Moment::parse("2026-12-13T06:00:00.000Z").unwrap(),
                &AgendaOptions::default(),
            )
            .unwrap()
    };
    let hidden = |a: &crate::agenda::Agenda| {
        let shown = a.clone().for_display();
        let mut gone: Vec<RowId> = [&nora_day, &theo_day]
            .into_iter()
            .filter(|id| !shown.items.iter().any(|i| &i.event == *id))
            .cloned()
            .collect();
        gone.sort();
        gone
    };
    let one = |title: &str| ev("x", title, "2026-12-09", "2026-12-10");
    let share = |w: &mut World, row| take(w, SAM, &full(cal("family", "Family"), vec![row]));
    // No birthday in it, more than one day, or a party: the generated birthday stays.
    for row in [
        one("Nora school trip"),
        one("Nora's party"),
        one("Theodore's birthday"),
        ev("x", "Nora's birthday trip", "2026-12-09", "2026-12-12"),
        ev(
            "x",
            "Nora's birthday",
            "2026-12-09T15:00",
            "2026-12-09T17:00",
        ),
    ] {
        let title = row.title.clone();
        share(&mut w, row);
        let all = read(&mut w);
        assert!(hidden(&all).is_empty(), "{title:?}");
        assert_eq!(read(&mut w), all, "the agenda itself is unchanged");
    }
    for title in ["Nora's birthday party", "NORA turns 9", "Nora’s b-day"] {
        share(&mut w, one(title));
        assert_eq!(
            hidden(&read(&mut w)),
            std::slice::from_ref(&nora_day),
            "{title}"
        );
    }
    // Two names in one title: whose is uncertain.
    share(&mut w, one("Nora and Theo's birthday"));
    assert!(hidden(&read(&mut w)).is_empty());

    share(&mut w, one("Cumpleaños"));
    let all = read(&mut w);
    let at = all.items.iter().position(|i| i.calendar.is_some()).unwrap();
    let whom = |id: &RowId, name: &str| crate::agenda::Whom {
        entity: id.clone(),
        name: Some(name.into()),
        colour: None,
    };
    let with = |f: &dyn Fn(&mut crate::agenda::AgendaItem)| {
        let mut a = all.clone();
        f(&mut a.items[at]);
        a
    };
    // A localized title says birthday by its kind, and whose by its own tags.
    assert!(hidden(&all).is_empty());
    let tagged = with(&|i| {
        i.kind = Some("birthday".into());
        i.for_whom = vec![whom(&theo, "Theo")];
    });
    assert_eq!(hidden(&tagged), std::slice::from_ref(&theo_day));
    // Legacy equal bounds are one day too.
    let legacy = with(&|i| {
        i.kind = Some("birthday".into());
        i.for_whom = vec![whom(&theo, "Theo")];
        i.ends = i.starts.clone();
    });
    assert_eq!(hidden(&legacy), std::slice::from_ref(&theo_day));
    // A calendar's owner standing in is no evidence of whose birthday it is.
    let inherited = with(&|i| {
        i.kind = Some("birthday".into());
        i.for_whom = vec![whom(&theo, "Theo")];
        i.for_whom_from_calendar = true;
    });
    assert!(hidden(&inherited).is_empty());
    // Tags that conflict with the title, or name two people, keep both.
    let conflicting = with(&|i| {
        i.title = Some("Nora's birthday".into());
        i.for_whom = vec![whom(&theo, "Theo")];
    });
    assert!(hidden(&conflicting).is_empty());
    let two = with(&|i| {
        i.kind = Some("birthday".into());
        i.for_whom = vec![whom(&theo, "Theo"), whom(&nora(), "Nora")];
    });
    assert!(hidden(&two).is_empty());

    // Namesakes: a title naming "Nora" can't say which.
    person(&mut w, SAM, &twin, "Nora", Some("--12-09"));
    w.store(SAM).apply_birthday_rule().unwrap();
    share(&mut w, one("Nora's birthday"));
    let all = read(&mut w);
    assert!(all.items.iter().any(|i| i.event == birthday_event(&twin)));
    assert_eq!(all.clone().for_display().items.len(), all.items.len());
}
