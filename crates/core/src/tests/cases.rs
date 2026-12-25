//! The specific cases: what each kind of disagreement, undo and refusal must do.

use homefellow_protocol::{
    Bundle, Clock, DeviceId, DeviceSigningKey, Entry, EntryId, HouseholdId, HouseholdKey, KeyRing,
    Kind, Line, Moment, Received, RowId, Value,
};

use super::harness::*;
use crate::{group, CoreError, Incoming, Outcome, Standing, Who, Write};

fn add_todo(w: &mut World, d: usize, title: &str) -> (RowId, Entry) {
    let s = w.save(
        d,
        Kind::Add,
        vec![Write::add("todo", [("title", t(title))])],
    );
    (s.ids[0].clone(), made(s))
}

fn edit(w: &mut World, d: usize, table: &str, row: &RowId, column: &str, v: Value) -> Entry {
    made(w.save(
        d,
        Kind::Edit,
        vec![Write::set(table, row.clone(), [(column, v)])],
    ))
}

fn title(w: &World, d: usize, id: &RowId) -> Option<String> {
    text_of(&w.row(d, "todo", id), "title")
}

fn timing(members: &[(&str, Value)]) -> Value {
    let all = [
        "due",
        "before_event",
        "before_occurrence",
        "before_todo",
        "days_before",
        "repeats_every",
        "first_due",
        "appointment",
    ];
    group(all.iter().map(|k| {
        (
            *k,
            members
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Null),
        )
    }))
}

#[test]
fn different_lines_of_one_row_both_stay() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Change the furnace filter");
    w.sync();
    edit(
        &mut w,
        0,
        "todo",
        &todo,
        "title",
        t("Change the furnace filter (16x25x1)"),
    );
    edit(&mut w, 1, "todo", &todo, "note", t("Basement shelf"));
    w.sync();
    for d in 0..2 {
        let row = w.row(d, "todo", &todo);
        assert_eq!(
            text_of(&row, "title").as_deref(),
            Some("Change the furnace filter (16x25x1)")
        );
        assert_eq!(text_of(&row, "note").as_deref(), Some("Basement shelf"));
    }
    w.assert_converged();
}

#[test]
fn the_same_line_the_later_wins_and_the_earlier_stays_in_the_history() {
    let mut w = World::new(&[sam(), jo()]);
    let s = w.save(
        0,
        Kind::Add,
        vec![Write::add(
            "entity",
            [("type", t("vehicle")), ("name", t("the Honda"))],
        )],
    );
    let honda = s.ids[0].clone();
    w.sync();
    let sams = edit(&mut w, 0, "entity", &honda, "name", t("the CR-V"));
    w.advance(1000);
    let jos = edit(&mut w, 1, "entity", &honda, "name", t("Honda"));
    w.sync();
    for d in 0..2 {
        assert_eq!(
            text_of(&w.row(d, "entity", &honda), "name").as_deref(),
            Some("Honda")
        );
        let history = w.devices[d]
            .store
            .history(&Line::plain("entity", honda.clone(), "name").unwrap())
            .unwrap();
        let mine: Vec<_> = history
            .iter()
            .map(|h| (h.entry, h.standing, h.value.clone()))
            .collect();
        assert_eq!(mine.len(), 3);
        assert_eq!(mine[1], (sams.id, Standing::Lost, t("the CR-V")));
        assert_eq!(mine[2], (jos.id, Standing::Winning, t("Honda")));
        assert_eq!(history[2].by, Some(jo()));
    }
    w.assert_converged();
}

#[test]
fn two_people_changing_a_todos_timing_at_once_get_one_whole_timing() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Take Biscuit to the groomer");
    w.sync();
    // Offline, Sam gives it a date and Jo makes it repeat.
    edit(
        &mut w,
        0,
        "todo",
        &todo,
        "timing",
        timing(&[("due", t("2027-01-15"))]),
    );
    w.advance(10);
    edit(
        &mut w,
        1,
        "todo",
        &todo,
        "timing",
        timing(&[("repeats_every", t("P8W")), ("first_due", t("2027-02-01"))]),
    );
    w.sync();
    for d in 0..2 {
        let row = w.row(d, "todo", &todo).unwrap();
        // Jo's is later: all of hers, none of Sam's.
        assert_eq!(row.get("due"), &Value::Null);
        assert_eq!(row.get("repeats_every"), &t("P8W"));
        assert_eq!(row.get("first_due"), &t("2027-02-01"));
    }
    w.assert_converged();
}

#[test]
fn two_ticks_on_one_todo_and_one_taken_back() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    let tick = |w: &mut World, d: usize, by: &RowId| {
        made(w.save(
            d,
            Kind::Done,
            vec![Write::add(
                "todo_done",
                [
                    ("todo", t(&todo.to_text())),
                    ("on", t("2026-12-02")),
                    ("by", t(&by.to_text())),
                ],
            )],
        ))
    };
    let sams = tick(&mut w, 0, &sam());
    tick(&mut w, 1, &jo());
    w.sync();
    assert_eq!(
        w.devices[0].store.rows("todo_done", false).unwrap().len(),
        2
    );
    w.store(0).undo(sams.id, sam()).unwrap();
    w.sync();
    for d in 0..2 {
        let ticks = w.devices[d].store.rows("todo_done", false).unwrap();
        assert_eq!(ticks.len(), 1, "Jo's tick stands, so it's still done");
        assert_eq!(ticks[0].get("by"), &t(&jo().to_text()));
    }
    w.assert_converged();
}

#[test]
fn sam_changes_a_value_jo_corrects_it_sam_undoes_and_jos_stays() {
    let mut w = World::new(&[sam(), jo()]);
    let honda = RowId::random();
    w.save(
        0,
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                honda.clone(),
                [("type", t("vehicle")), ("name", t("the Honda"))],
            ),
            Write::add_with_id("vehicle", honda.clone(), [("plate", t("ABC 120"))]),
        ],
    );
    w.sync();
    let sams = edit(&mut w, 0, "vehicle", &honda, "plate", t("ABC 123"));
    w.sync();
    w.advance(1000);
    edit(&mut w, 1, "vehicle", &honda, "plate", t("ABD 123"));
    w.sync();
    w.store(0).undo(sams.id, sam()).unwrap();
    w.sync();
    for d in 0..2 {
        assert_eq!(
            text_of(&w.row(d, "vehicle", &honda), "plate").as_deref(),
            Some("ABD 123")
        );
    }
    // Undoing alone goes back to the value before.
    let sams = edit(&mut w, 0, "vehicle", &honda, "plate", t("XYZ 999"));
    w.store(0).undo(sams.id, sam()).unwrap();
    assert_eq!(
        text_of(&w.row(0, "vehicle", &honda), "plate").as_deref(),
        Some("ABD 123")
    );
    w.sync();
    w.assert_converged();
}

#[test]
fn sam_adds_a_row_jo_edits_it_sam_undoes_the_add_and_it_is_not_there_on_either() {
    let mut w = World::new(&[sam(), jo()]);
    // An entity: Jo fixes the name, not the anchor.
    let s = w.save(
        0,
        Kind::Add,
        vec![Write::add(
            "entity",
            [("type", t("animal")), ("name", t("Biscut"))],
        )],
    );
    let (biscut, add) = (s.ids[0].clone(), made(s));
    // A to-do: Jo edits the title, which is the anchor itself.
    let (todo, todo_add) = add_todo(&mut w, 0, "Buy stmps");
    w.sync();
    edit(&mut w, 1, "entity", &biscut, "name", t("Biscuit"));
    edit(&mut w, 1, "todo", &todo, "title", t("Buy stamps"));
    w.sync();
    w.store(0).undo(add.id, sam()).unwrap();
    w.store(0).undo(todo_add.id, sam()).unwrap();
    w.sync();
    for d in 0..2 {
        assert!(w.row(d, "entity", &biscut).is_none());
        assert!(w.row(d, "todo", &todo).is_none());
        // Jo's edits stay in the history.
        let h = w.devices[d]
            .store
            .history(&Line::plain("todo", todo.clone(), "title").unwrap())
            .unwrap();
        assert_eq!(
            h.last().map(|i| (i.by.clone(), i.value.clone())),
            Some((Some(jo()), t("Buy stamps")))
        );
    }
    w.assert_converged();
}

#[test]
fn an_undo_by_a_different_person_does_nothing() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    let undo = w.store(1).undo(add.id, jo()).unwrap();
    assert_eq!(undo.undoes, Some(add.id));
    w.sync();
    for d in 0..2 {
        assert_eq!(title(&w, d, &todo).as_deref(), Some("Buy stamps"));
    }
    w.assert_converged();
}

#[test]
fn undoing_an_undo_does_nothing() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Buy stamps");
    let undo = w.store(0).undo(add.id, sam()).unwrap();
    assert!(title(&w, 0, &todo).is_none());
    w.store(0).undo(undo.id, sam()).unwrap();
    w.sync();
    for d in 0..2 {
        assert!(
            title(&w, d, &todo).is_none(),
            "no redo: make the change again"
        );
    }
    w.assert_converged();
}

#[test]
fn a_made_from_row_removed_and_added_again_comes_back_as_the_same_row() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Book Biscuit's grooming");
    let biscuit = RowId::random();
    let about = |todo: &RowId| {
        Write::add(
            "todo_about",
            [
                ("todo", t(&todo.to_text())),
                ("entity", t(&biscuit.to_text())),
            ],
        )
    };
    let first = w.save(0, Kind::Add, vec![about(&todo)]).ids[0].clone();
    assert_eq!(first, RowId::todo_about(&todo, &biscuit));
    w.save(
        0,
        Kind::Edit,
        vec![Write::gone("todo_about", first.clone())],
    );
    assert!(w.devices[0]
        .store
        .rows("todo_about", false)
        .unwrap()
        .is_empty());
    assert_eq!(
        w.row(0, "todo_about", &first).unwrap().get("gone"),
        &Value::Bool(true)
    );
    w.sync();
    w.advance(1000);
    let again = w.save(1, Kind::Add, vec![about(&todo)]).ids[0].clone();
    assert_eq!(again, first);
    w.sync();
    for d in 0..2 {
        let rows = w.devices[d].store.rows("todo_about", false).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, first.to_text());
    }
    w.assert_converged();
}

#[test]
fn two_devices_adding_the_same_made_from_row_make_one_row() {
    let mut w = World::new(&[sam(), jo()]);
    let jo_entity = jo();
    let name = |n: &str| {
        Write::add(
            "entity_name",
            [("entity", t(&jo_entity.to_text())), ("name", t(n))],
        )
    };
    let a = w.save(0, Kind::Add, vec![name("Mom")]).ids[0].clone();
    let b = w.save(1, Kind::Add, vec![name(" mom ")]).ids[0].clone();
    assert_eq!(a, b, "the plain form of the name makes the id");
    w.sync();
    for d in 0..2 {
        assert_eq!(
            w.devices[d].store.rows("entity_name", false).unwrap().len(),
            1
        );
    }
    w.assert_converged();
}

#[test]
fn details_set_by_two_people_both_stay_and_one_removed_stays_removed() {
    let mut w = World::new(&[sam(), jo()]);
    let biscuit = RowId::random();
    w.save(
        0,
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                biscuit.clone(),
                [("type", t("animal")), ("name", t("Biscuit"))],
            ),
            Write::add_with_id("animal", biscuit.clone(), [("kind", t("dog"))]),
        ],
    );
    w.sync();
    edit(
        &mut w,
        0,
        "entity",
        &biscuit,
        "details/microchip",
        t("985112004"),
    );
    edit(
        &mut w,
        1,
        "entity",
        &biscuit,
        "details/rabies_shot_due",
        t("2027-03-01"),
    );
    edit(
        &mut w,
        1,
        "entity",
        &biscuit,
        "details/free:Favourite toy",
        t("the green ball"),
    );
    w.sync();
    for d in 0..2 {
        let row = w.row(d, "entity", &biscuit).unwrap();
        assert_eq!(row.detail("microchip"), Some(&t("985112004")));
        assert_eq!(row.detail("rabies_shot_due"), Some(&t("2027-03-01")));
        let chip = row
            .details
            .iter()
            .find(|e| e.key.to_text() == "microchip")
            .unwrap();
        assert_eq!((chip.label, chip.fits), (Some("Microchip"), true));
    }
    edit(
        &mut w,
        0,
        "entity",
        &biscuit,
        "details/free:Favourite toy",
        Value::Null,
    );
    w.sync();
    for d in 0..2 {
        let row = w.row(d, "entity", &biscuit).unwrap();
        assert_eq!(row.detail("free:Favourite toy"), None);
        assert_eq!(row.details.len(), 2);
    }
    w.assert_converged();
}

#[test]
fn an_entry_that_doesnt_fit_the_kind_any_more_is_kept_and_comes_back() {
    let mut w = World::new(&[jo()]);
    let biscuit = RowId::random();
    w.save(
        0,
        Kind::Add,
        vec![
            Write::add_with_id(
                "entity",
                biscuit.clone(),
                [("type", t("animal")), ("name", t("Biscuit"))],
            ),
            Write::add_with_id("animal", biscuit.clone(), [("kind", t("dog"))]),
        ],
    );
    edit(
        &mut w,
        0,
        "entity",
        &biscuit,
        "details/licence_renews",
        t("2027-06-01"),
    );
    edit(&mut w, 0, "animal", &biscuit, "kind", t("cat"));
    let fits = |w: &World| {
        w.row(0, "entity", &biscuit)
            .unwrap()
            .details
            .iter()
            .find(|e| e.key.to_text() == "licence_renews")
            .map(|e| e.fits)
    };
    assert_eq!(fits(&w), Some(false));
    // And while he's a cat, the door won't take a new licence date.
    let refused = w.store(0).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set(
            "entity",
            biscuit.clone(),
            [("details/licence_renews", t("2028-06-01"))],
        )],
    );
    assert!(matches!(refused, Err(CoreError::DetailsWrongKind { .. })));
    edit(&mut w, 0, "animal", &biscuit, "kind", t("dog"));
    assert_eq!(fits(&w), Some(true));
}

#[test]
fn a_device_with_its_clock_a_day_ahead_does_not_win_once_stamps_are_known() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    w.devices[1]
        .offset
        .store(86_400_000, std::sync::atomic::Ordering::SeqCst);
    // Jo's device, a day ahead, renames it, then renames it again.
    let first = edit(&mut w, 1, "todo", &todo, "title", t("Buy stamps (Jo)"));
    w.advance(1000);
    let second = edit(
        &mut w,
        1,
        "todo",
        &todo,
        "title",
        t("Buy stamps (Jo, again)"),
    );
    assert!(second.clock > first.clock);
    w.sync();
    // Ten minutes later by the true time, Sam renames it.
    w.advance(10 * 60 * 1000);
    edit(&mut w, 0, "todo", &todo, "title", t("Buy forever stamps"));
    w.sync();
    for d in 0..2 {
        assert_eq!(title(&w, d, &todo).as_deref(), Some("Buy forever stamps"));
        // Jo's two stay in their order in the history.
        let h = w.devices[d]
            .store
            .history(&Line::plain("todo", todo.clone(), "title").unwrap())
            .unwrap();
        let ids: Vec<EntryId> = h.iter().map(|i| i.entry).collect();
        let (a, b) = (
            ids.iter().position(|i| *i == first.id).unwrap(),
            ids.iter().position(|i| *i == second.id).unwrap(),
        );
        assert!(a < b);
    }
    w.assert_converged();
}

#[test]
fn before_its_stamp_is_known_an_entry_ahead_wins_and_its_stamp_changes_that() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    w.devices[1]
        .offset
        .store(86_400_000, std::sync::atomic::Ordering::SeqCst);
    let jos = edit(&mut w, 1, "todo", &todo, "title", t("Jo's"));
    // Sam hears of Jo's entry before it's stamped (as if handed over directly), then edits later in true time.
    let now = w.now();
    deliver(
        w.store(0),
        &[Incoming {
            entry: Received::Known(jos.clone()),
            mailbox_number: 99,
            stamp: now,
        }],
    );
    w.advance(10 * 60 * 1000);
    edit(&mut w, 0, "todo", &todo, "title", t("Sam's"));
    // On Jo's device, before the mailbox has stamped her entry, Sam's earlier-looking entry loses.
    w.send(0);
    let sams: Vec<_> = w
        .mailbox
        .iter()
        .filter(|i| matches!(&i.entry, Received::Known(e) if e.device != jos.device))
        .cloned()
        .collect();
    deliver(w.store(1), &sams);
    assert_eq!(title(&w, 1, &todo).as_deref(), Some("Jo's"));
    // The mailbox stamps Jo's entry at the true time it got it, which is earlier than Sam's.
    let stamp = Moment::from_millis(START).unwrap();
    w.store(1).stamped(&[jos.id], stamp, 99).unwrap();
    assert_eq!(title(&w, 1, &todo).as_deref(), Some("Sam's"));
}

#[test]
fn an_older_device_holds_an_entry_it_doesnt_understand_and_matches_after_upgrade() {
    let mut w = World::with_versions(&[sam(), jo()], &[1, 2]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    w.sync();
    // An entry made by a newer build: it needs version 2. It arrives sealed in a bundle, as F would open it.
    let device = DeviceId::random();
    let newer = Entry {
        id: EntryId::random(),
        kind: Kind::Edit,
        by: Some(jo()),
        actor: None,
        device,
        number: 1,
        at: w.now(),
        clock: Clock::new(START as u64 + 5_000, 0, device).unwrap(),
        undoes: None,
        needs: 2,
        audience: homefellow_protocol::Audience::Household,
        rank: 0,
        changes: vec![homefellow_protocol::Change::new(
            Line::plain("todo", todo.clone(), "title").unwrap(),
            "Buy stamps (v2)",
        )],
    };
    let key = HouseholdKey::generate(1);
    let signing = DeviceSigningKey::generate();
    let bundle = Bundle::seal(
        HouseholdId::random(),
        std::slice::from_ref(&newer),
        &key,
        device,
        &signing,
    )
    .unwrap();
    let ring: KeyRing = [key].into_iter().collect();
    let opened = bundle.open(&ring).unwrap();
    assert!(matches!(opened.entries[0], Received::Held(_)));
    let incoming = Incoming {
        entry: opened.entries[0].clone(),
        mailbox_number: 7,
        stamp: w.now(),
    };
    let (clock_before, _) = w.devices[0].store.clock_state().unwrap();
    assert_eq!(
        deliver(w.store(0), std::slice::from_ref(&incoming)),
        vec![Outcome::Held]
    );
    assert_eq!(deliver(w.store(1), &[incoming]), vec![Outcome::Applied]);
    // The older device changed nothing, but its clock moved.
    assert_eq!(title(&w, 0, &todo).as_deref(), Some("Buy stamps"));
    assert_eq!(title(&w, 1, &todo).as_deref(), Some("Buy stamps (v2)"));
    assert_eq!(w.devices[0].store.held_count().unwrap(), 1);
    assert!(w.devices[0].store.clock_state().unwrap().0 != clock_before);
    // After the app is updated, it matches the other.
    w.store(0).upgrade(2).unwrap();
    assert_eq!(title(&w, 0, &todo).as_deref(), Some("Buy stamps (v2)"));
    assert_eq!(w.devices[0].store.held_count().unwrap(), 0);
    w.assert_converged();
}

#[test]
fn opening_with_newer_rules_applies_what_was_held_and_older_rules_are_refused() {
    let mut w = World::with_versions(&[sam()], &[1]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    let device = DeviceId::random();
    let mut newer = homefellow_protocol::NewEntry::edit(
        jo(),
        vec![homefellow_protocol::Change::new(
            Line::plain("todo", todo.clone(), "note").unwrap(),
            "v2",
        )],
    )
    .finish(device, 1, &mut homefellow_protocol::Hlc::default(), w.now())
    .unwrap();
    newer.needs = 2;
    let now = w.now();
    assert_eq!(
        deliver(
            w.store(0),
            &[Incoming {
                entry: Received::Known(newer),
                mailbox_number: 1,
                stamp: now
            }]
        ),
        vec![Outcome::Held]
    );
    w.restart(0, 2);
    assert_eq!(w.row(0, "todo", &todo).unwrap().get("note"), &t("v2"));
    let path = w.devices[0].path.clone();
    let opts = w.options(&w.devices[0].offset, 1);
    drop(w.devices.remove(0));
    assert!(matches!(
        crate::Store::open(path, opts),
        Err(CoreError::RulesVersionLower {
            stored: 2,
            build: 1
        })
    ));
}

#[test]
fn refusals_are_typed() {
    let mut w = World::new(&[sam()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    let mut try_save = |writes: Vec<Write>| {
        w.store(0)
            .save(Who::person(sam()), Kind::Edit, writes)
            .unwrap_err()
    };
    // A value of the wrong type.
    assert!(matches!(
        try_save(vec![Write::set(
            "todo",
            todo.clone(),
            [("title", Value::Number(3))]
        )]),
        CoreError::WrongType { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "todo",
            todo.clone(),
            [("shows_before", t("two weeks"))]
        )]),
        CoreError::WrongType { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::add("person", [("birthday", t("2018-05"))])]),
        CoreError::WrongType { .. } | CoreError::IdRequired { .. }
    ));
    // An unknown list word in a local save.
    assert!(matches!(
        try_save(vec![Write::set("todo", todo.clone(), [("status", t("snoozed"))])]),
        CoreError::UnknownWord { ref word, .. } if word == "snoozed"
    ));
    // A change to a made-from part.
    let about = RowId::todo_about(&todo, &eli());
    assert!(matches!(
        try_save(vec![Write::set(
            "todo_about",
            about.clone(),
            [("entity", t(&sam().to_text()))]
        )]),
        CoreError::MadeFromPartChanged { .. }
    ));
    // Two writes to one line in one save.
    assert!(matches!(
        try_save(vec![
            Write::set("todo", todo.clone(), [("note", t("a"))]),
            Write::set("todo", todo.clone(), [("note", t("b"))])
        ]),
        CoreError::TwoWritesToOneLine { .. }
    ));
    // And the rest of the door's rules.
    assert!(matches!(
        try_save(vec![Write::set(
            "todo",
            todo.clone(),
            [("due", t("2027-01-01"))]
        )]),
        CoreError::NotWritable { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set("todo", todo.clone(), [("id", t("x"))])]),
        CoreError::NotWritable { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "todo",
            todo.clone(),
            [("colour", t("red"))]
        )]),
        CoreError::UnknownColumn { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set("todos", todo.clone(), [("title", t("x"))])]),
        CoreError::UnknownTable(_)
    ));
    assert!(matches!(
        try_save(vec![Write::set("todo", todo.clone(), [("who", t("Sam"))])]),
        CoreError::BadReference { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "todo",
            todo.clone(),
            [("timing", t("soon"))]
        )]),
        CoreError::WrongType { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "todo",
            todo.clone(),
            [("details/free:x", t("y"))]
        )]),
        CoreError::NoDetails { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "entity",
            eli(),
            [("details/shoe_size", t("3"))]
        )]),
        CoreError::UnknownDetailsEntry { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "entity",
            eli(),
            [("details/meals:diet", t("veg"))]
        )]),
        CoreError::UnknownDetailsEntry { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "entity",
            eli(),
            [("details/rabies_shot_due", t("--03-01"))]
        )]),
        CoreError::WrongType { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::add(
            "todo",
            [("title", t("x")), ("gone", Value::Bool(true))]
        )]),
        CoreError::AddSetsGone { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::add("animal", [("kind", t("dog"))])]),
        CoreError::IdRequired { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::add("file", [("kind", t("photo"))])]),
        CoreError::IdRequired { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::add(
            "todo_about",
            [("todo", t(&todo.to_text()))]
        )]),
        CoreError::MissingPart { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::add_with_id(
            "todo_about",
            RowId::random(),
            [
                ("todo", t(&todo.to_text())),
                ("entity", t(&eli().to_text()))
            ]
        )]),
        CoreError::WrongMadeFromId { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::gone("person", eli())]),
        CoreError::NoGone { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "household",
            todo.clone(),
            [("name", t("x"))]
        )]),
        CoreError::BadReference { .. }
    ));
    assert!(matches!(
        try_save(vec![Write::set(
            "todo",
            todo.clone(),
            [("title", Value::Text("Ze\u{301}".into()))]
        )]),
        CoreError::WrongType { .. }
    ));
    assert!(matches!(
        w.store(0)
            .save(Who::person(sam()), Kind::Undo, vec![])
            .unwrap_err(),
        CoreError::BadKind(_)
    ));
    assert!(matches!(
        w.devices[0]
            .store
            .query("DELETE FROM todo", &[])
            .unwrap_err(),
        CoreError::NotReadOnly
    ));
    assert!(matches!(
        w.store(0)
            .save(Who::person(sam()), Kind::Edit, vec![])
            .unwrap_err(),
        CoreError::EmptyWrite
    ));
    assert!(matches!(
        w.store(0)
            .save(
                Who::person(sam()),
                Kind::Edit,
                vec![Write::set(
                    "todo",
                    todo.clone(),
                    Vec::<(&str, Value)>::new()
                )]
            )
            .unwrap_err(),
        CoreError::EmptyWrite
    ));
    assert!(matches!(
        w.store(0)
            .save(
                Who::person(sam()),
                Kind::Add,
                vec![Write::add("todo", [("note", t("no title"))])]
            )
            .unwrap_err(),
        CoreError::AddWithoutAnchor { .. }
    ));
    assert!(matches!(
        w.store(0)
            .save(
                Who::actor(" "),
                Kind::Calendar,
                vec![Write::set("todo", todo.clone(), [("note", t("x"))])]
            )
            .unwrap_err(),
        CoreError::EmptyActor
    ));
    // None of them recorded anything.
    assert_eq!(w.devices[0].store.clock_state().unwrap().1, 1);
}

#[test]
fn a_todo_cant_be_timed_from_itself() {
    let mut w = World::new(&[jo()]);
    let (a, _) = add_todo(&mut w, 0, "Take Biscuit to the groomer");
    let (b, _) = add_todo(&mut w, 0, "Book Biscuit's grooming");
    let from = |other: &RowId| {
        timing(&[
            ("before_todo", t(&other.to_text())),
            ("days_before", Value::Number(14)),
        ])
    };
    edit(&mut w, 0, "todo", &b, "timing", from(&a));
    let refused = w.store(0).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set("todo", a.clone(), [("timing", from(&b))])],
    );
    assert!(matches!(refused, Err(CoreError::TimingLoop { .. })));
    let refused = w.store(0).save(
        Who::person(jo()),
        Kind::Edit,
        vec![Write::set("todo", a.clone(), [("timing", from(&a))])],
    );
    assert!(matches!(refused, Err(CoreError::TimingLoop { .. })));
}

#[test]
fn a_loop_made_on_two_devices_at_once_ignores_the_later_link() {
    let mut w = World::new(&[sam(), jo()]);
    let (a, _) = add_todo(&mut w, 0, "A");
    let (b, _) = add_todo(&mut w, 0, "B");
    w.sync();
    let from = |other: &RowId| {
        timing(&[
            ("before_todo", t(&other.to_text())),
            ("days_before", Value::Number(1)),
        ])
    };
    edit(&mut w, 0, "todo", &a, "timing", from(&b));
    w.advance(5);
    edit(&mut w, 1, "todo", &b, "timing", from(&a));
    w.sync();
    for d in 0..2 {
        let links = w.devices[d].store.timing_links().unwrap();
        assert_eq!(links.len(), 2);
        assert_eq!(crate::rounds::ignored_links(&links), [b.clone()].into());
    }
}

#[test]
fn an_unknown_list_word_from_elsewhere_is_kept() {
    let mut w = World::new(&[sam()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    let device = DeviceId::random();
    let e = homefellow_protocol::NewEntry::edit(
        jo(),
        vec![homefellow_protocol::Change::new(
            Line::plain("todo", todo.clone(), "status").unwrap(),
            "snoozed",
        )],
    )
    .finish(device, 1, &mut homefellow_protocol::Hlc::default(), w.now())
    .unwrap();
    let now = w.now();
    assert_eq!(
        deliver(
            w.store(0),
            &[Incoming {
                entry: Received::Known(e),
                mailbox_number: 1,
                stamp: now
            }]
        ),
        vec![Outcome::Applied]
    );
    assert_eq!(
        w.row(0, "todo", &todo).unwrap().get("status"),
        &t("snoozed")
    );
}

#[test]
fn an_entity_that_is_gone_leaves_lists_and_can_still_be_opened() {
    let mut w = World::new(&[sam()]);
    let s = w.save(
        0,
        Kind::Add,
        vec![Write::add(
            "entity",
            [("type", t("vehicle")), ("name", t("the Sienna"))],
        )],
    );
    let sienna = s.ids[0].clone();
    edit(
        &mut w,
        0,
        "entity",
        &sienna,
        "left",
        group([
            ("gone", Value::Bool(false)),
            ("gone_on", t("2027-01-10")),
            ("gone_why", t("sold")),
        ]),
    );
    w.save(0, Kind::Edit, vec![Write::gone("entity", sienna.clone())]);
    assert!(w.devices[0].store.rows("entity", false).unwrap().is_empty());
    assert_eq!(w.devices[0].store.rows("entity", true).unwrap().len(), 1);
    let row = w.row(0, "entity", &sienna).unwrap();
    // Marking gone kept when and why.
    assert_eq!(
        (row.get("gone"), row.get("gone_on"), row.get("gone_why")),
        (&Value::Bool(true), &t("2027-01-10"), &t("sold"))
    );
}

#[test]
fn a_save_that_changes_nothing_records_nothing() {
    let mut w = World::new(&[sam()]);
    let (todo, _) = add_todo(&mut w, 0, "Buy stamps");
    let s = w
        .store(0)
        .save(
            Who::person(sam()),
            Kind::Edit,
            vec![Write::set(
                "todo",
                todo.clone(),
                [("title", t("Buy stamps")), ("note", Value::Null)],
            )],
        )
        .unwrap();
    assert_eq!(s.entry, None);
    assert_eq!(w.devices[0].store.clock_state().unwrap().1, 1);
    // Only what changed is recorded.
    let e = edit(&mut w, 0, "todo", &todo, "note", t("x"));
    let e2 = made(
        w.store(0)
            .save(
                Who::person(sam()),
                Kind::Edit,
                vec![Write::set(
                    "todo",
                    todo,
                    [("title", t("Buy stamps")), ("note", t("y"))],
                )],
            )
            .unwrap(),
    );
    assert_eq!((e.changes.len(), e2.changes.len()), (1, 1));
}

#[test]
fn a_household_row_and_a_calendar_reading() {
    let mut w = World::new(&[sam(), jo()]);
    w.save(
        0,
        Kind::Add,
        vec![Write::add(
            "household",
            [("name", t("The Riveras")), ("animals_list", t("none"))],
        )],
    );
    // The calendar is sent by device 0, so device 0's calendar readings may set its events' lines.
    let me = w.devices[0].store.device_id().unwrap().to_text();
    let cal = w
        .save(
            0,
            Kind::Add,
            vec![Write::add(
                "calendar",
                [
                    ("name", t("Family")),
                    ("shown_as", t("busy_only")),
                    ("sent_by", t(&me)),
                ],
            )],
        )
        .ids[0]
        .clone();
    let event = RowId::random();
    let time = group([
        ("starts", t("2027-01-14T09:00")),
        ("ends", t("2027-01-14T10:00")),
        ("all_day", Value::Bool(false)),
        ("time_zone", t("America/Chicago")),
        ("repeats", Value::Null),
    ]);
    let read = w
        .store(0)
        .save(
            Who::actor("Family calendar"),
            Kind::Calendar,
            vec![Write::add_with_id(
                "event",
                event.clone(),
                [("time", time), ("calendar", t(&cal.to_text()))],
            )],
        )
        .unwrap();
    assert_eq!(read.entry.as_ref().map(|e| e.by.clone()), Some(None));
    w.sync();
    for d in 0..2 {
        assert_eq!(
            text_of(&w.row(d, "household", &RowId::HOUSEHOLD), "name").as_deref(),
            Some("The Riveras")
        );
        let e = w.row(d, "event", &event).unwrap();
        assert_eq!(
            (e.get("starts"), e.get("all_day")),
            (&t("2027-01-14T09:00"), &Value::Bool(false))
        );
    }
    // A calendar reading can't be undone.
    let id = read.entry.unwrap().id;
    w.store(0).undo(id, sam()).unwrap();
    assert!(w.row(0, "event", &event).is_some());
    w.sync();
    w.assert_converged();
}

#[test]
fn entries_read_back_exactly_as_they_were_made_or_received() {
    let mut w = World::new(&[sam(), jo()]);
    let (todo, add) = add_todo(&mut w, 0, "Ze\u{301}ro waste");
    let e = edit(
        &mut w,
        0,
        "todo",
        &todo,
        "timing",
        timing(&[("repeats_every", t("P8W")), ("first_due", t("2027-02-01"))]),
    );
    assert_eq!(
        w.devices[0].store.unsent().unwrap(),
        vec![add.clone(), e.clone()]
    );
    w.sync();
    for d in 0..2 {
        assert_eq!(
            w.devices[d].store.entry(&add.id).unwrap().as_ref(),
            Some(&add)
        );
        assert_eq!(w.devices[d].store.entry(&e.id).unwrap().as_ref(), Some(&e));
    }
    assert!(w.devices[0].store.unsent().unwrap().is_empty());
}

#[test]
fn values_kept_on_this_device_only() {
    let mut w = World::new(&[sam()]);
    let s = w.store(0);
    assert_eq!(s.local_get("mailbox_clock_offset").unwrap(), None);
    s.local_set("mailbox_clock_offset", "-1200").unwrap();
    s.local_set("mailbox_clock_offset", "-1300").unwrap();
    assert_eq!(
        s.local_get("mailbox_clock_offset").unwrap().as_deref(),
        Some("-1300")
    );
    s.local_remove("mailbox_clock_offset").unwrap();
    assert_eq!(s.local_get("mailbox_clock_offset").unwrap(), None);
    assert!(s.unsent().unwrap().is_empty(), "nothing local is ever sent");
}

#[test]
fn the_app_reads_with_plain_sql() {
    let mut w = World::new(&[sam()]);
    add_todo(&mut w, 0, "Buy stamps");
    let rows = w.devices[0]
        .store
        .query(
            r#"SELECT "title", "gone" FROM "todo" WHERE "title" LIKE ?1"#,
            &[t("Buy%")],
        )
        .unwrap();
    assert_eq!(rows, vec![vec![t("Buy stamps"), Value::Number(0)]]);
}

#[test]
fn schema_too_new_and_rules_version_lower_refuse_before_mutating_db() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("household.sqlite");

    // 1. SchemaTooNew refuses open without touching PRAGMA user_version.
    {
        let _store = crate::Store::open(&path, crate::StoreOptions::default()).unwrap();
    }
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        let cur: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(cur, crate::sql::SCHEMA_VERSION);
        conn.pragma_update(None, "user_version", crate::sql::SCHEMA_VERSION + 1)
            .unwrap();
    }
    let err = crate::Store::open(&path, crate::StoreOptions::default()).unwrap_err();
    assert!(
        matches!(err, CoreError::SchemaTooNew { stored, build } if stored == crate::sql::SCHEMA_VERSION + 1 && build == crate::sql::SCHEMA_VERSION),
        "{err:?}"
    );
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        let still: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(still, crate::sql::SCHEMA_VERSION + 1);
        // Reset schema version and raise rules_version + rights_version to test pre-check non-mutation.
        conn.pragma_update(None, "user_version", crate::sql::SCHEMA_VERSION)
            .unwrap();
        conn.execute(
            r#"UPDATE "device_state" SET "rules_version" = 2 WHERE "one" = 1"#,
            [],
        )
        .unwrap();
        conn.execute(
            r#"INSERT OR REPLACE INTO "setting" ("name", "value") VALUES ('core.rights_version', '99')"#,
            [],
        )
        .unwrap();
    }
    let err = crate::Store::open(&path, crate::StoreOptions::default()).unwrap_err();
    assert!(
        matches!(
            err,
            CoreError::RulesVersionLower {
                stored: 2,
                build: homefellow_protocol::RULES_VERSION
            }
        ),
        "{err:?}"
    );
    let conn = rusqlite::Connection::open(&path).unwrap();
    let rights: String = conn
        .query_row(
            r#"SELECT "value" FROM "setting" WHERE "name" = 'core.rights_version'"#,
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        rights, "99",
        "older binary must not mutate core.rights_version before failing RulesVersionLower"
    );
}

#[test]
fn newer_rules_in_a_wal_block_a_downgrade_without_checkpointing() {
    use rusqlite::{config::DbConfig, Connection};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let wal = dir.path().join("household.sqlite-wal");
    let options = crate::StoreOptions::default();
    drop(crate::Store::open(&path, options.clone()).unwrap());
    let writer = Connection::open(&path).unwrap();
    writer
        .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .unwrap();
    let future = options.rules_version + 1;
    writer
        .execute("UPDATE device_state SET rules_version = ?", [future])
        .unwrap();
    let original = std::fs::read(&path).unwrap();
    let frames = std::fs::read(&wal).unwrap();
    assert!(!frames.is_empty());
    let verify = || {
        assert!(matches!(
            crate::check_existing_household(&path, options.rules_version),
            Err(CoreError::RulesVersionLower { stored, .. }) if stored == future
        ));
        assert!(matches!(
            crate::Store::open(&path, options.clone()),
            Err(CoreError::RulesVersionLower { stored, .. }) if stored == future
        ));
        assert!(std::fs::read(&path).unwrap() == original);
        assert!(std::fs::read(&wal).unwrap() == frames);
    };
    // The shared path must see a peer's committed frames without waiting
    // for its next write transaction. The cold path sees those same frames.
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    verify();
    writer.execute_batch("ROLLBACK").unwrap();
    drop(writer);
    verify();
    let newer = crate::StoreOptions {
        rules_version: future,
        ..options
    };
    assert_eq!(
        crate::Store::open(path, newer)
            .unwrap()
            .rules_version()
            .unwrap(),
        future
    );
}

#[test]
fn household_app_enforces_made_from_id_at_door() {
    let mut w = World::new(&[sam()]);
    let saved = w
        .store(0)
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add(
                "household_app",
                [("app", t("lists")), ("enabled", Value::Bool(true))],
            )],
        )
        .unwrap();
    assert_eq!(
        saved.ids[0],
        crate::schema::made_from("household_app", &["lists"])
    );
    // Supplying a wrong random id for a MadeFrom table is refused by the door.
    let err = w
        .store(0)
        .save(
            Who::person(sam()),
            Kind::Add,
            vec![Write::add_with_id(
                "household_app",
                RowId::random(),
                [("app", t("chores")), ("enabled", Value::Bool(true))],
            )],
        )
        .unwrap_err();
    assert!(matches!(err, CoreError::WrongMadeFromId { .. }), "{err:?}");
}

#[test]
fn status_counts_only_the_entries_the_sender_can_find() {
    let mut w = World::new(&[sam(), jo()]);
    w.sync();
    assert_eq!(w.store(0).unsent_count().unwrap(), 0);
    let (_, first) = add_todo(&mut w, 0, "Pears");
    let (_, second) = add_todo(&mut w, 0, "Coffee");
    let store = w.store(0);
    // An orphan queue marker cannot be sent. Counting every marker is wrong.
    store
        .conn
        .execute(
            r#"INSERT INTO "unsent" ("log") VALUES (?1)"#,
            [EntryId::from_bytes([42; 16]).to_text()],
        )
        .unwrap();
    assert_eq!(store.unsent_count().unwrap(), 2);
    assert_eq!(store.unsent().unwrap(), [first.clone(), second.clone()]);
    store.mark_sent(&[first.id]).unwrap();
    assert_eq!(
        store.unsent_count().unwrap(),
        store.unsent().unwrap().len() as u64
    );
    store.mark_sent(&[second.id]).unwrap();
    assert_eq!(store.unsent_count().unwrap(), 0);
    assert!(store.unsent().unwrap().is_empty());

    store.conn.execute_batch(r#"DROP TABLE "unsent""#).unwrap();
    assert!(store.unsent_count().is_err());
    assert!(store.unsent().is_err());
}

#[test]
fn copy_selection_stays_fixed_while_a_second_connection_learns_a_receipt() {
    use crate::copy::CopyMaker;
    use homefellow_protocol::copy::{CopyKey, CopySeal};

    struct AtHeader<F>(Option<F>);
    impl<F: FnOnce()> std::io::Write for AtHeader<F> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if let Some(acknowledge) = self.0.take() {
                acknowledge();
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let mut w = World::new(&[sam(), jo()]);
    add_todo(&mut w, 1, "Earlier on Jo's phone");
    w.sync();
    add_todo(&mut w, 0, "Sam's own later confirmed work");
    w.sync();
    add_todo(&mut w, 1, "Outside the position");
    w.sync();
    let (_, pending) = add_todo(&mut w, 0, "Waiting for confirmation");
    // Acknowledgement can lag removal from the unsent queue.
    w.store(0).mark_sent(&[pending.id]).unwrap();
    let mut writer =
        crate::Store::open(&w.devices[0].path, crate::StoreOptions::default()).unwrap();
    let maker = CopyMaker {
        household: HouseholdId::random(),
        device: w.store(0).device_id().unwrap(),
        signing: &DeviceSigningKey::generate(),
        list_version: 1,
        key_number: 1,
        position: 1,
        now: w.now(),
        gaps: vec![],
        recovery_signing: None,
    };
    let mut out = AtHeader(Some(|| {
        writer.stamped(&[pending.id], maker.now, 4).unwrap()
    }));
    let key = CopyKey::generate();
    let recovery_key = homefellow_protocol::RecoveryCode::generate()
        .public()
        .sealing_key;
    let seal = CopySeal::Recovery {
        key: key.seal_to(&recovery_key).unwrap(),
        recovery_key,
    };
    let receipt = w.store(0).write_copy(&maker, seal, key, &mut out).unwrap();
    assert!(out.0.is_none());
    assert_eq!(receipt.records, 2);
    assert_eq!(receipt.omitted, 2);
    assert_eq!(receipt.unconfirmed, 1);
}
