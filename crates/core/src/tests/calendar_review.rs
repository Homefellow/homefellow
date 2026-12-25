//! The review of package H, its cases ported to assert what formats section 12 now says, and a test for each
//! of the changes that came with it.

use homefellow_protocol::{Entry, EntryId, EventStart, EventTime, Kind, RowId, Value};

use super::calendar::*;
use super::harness::{eli, jo, sam, t, test_dir, Rng, World, START};
use super::raw::{ch, dev, incoming, opts, raw};
use crate::calendar::{link_for, MatchedBy, ReadPart};
use crate::{CoreError, Incoming, SaveOptions, Store, Who, Write};

fn delivered(store: &mut Store, entries: &[Incoming]) {
    for e in entries {
        for r in store.receive(std::slice::from_ref(e)) {
            r.unwrap();
        }
    }
}

/// A store and its rebuild hold the same.
#[track_caller]
fn rebuilds(store: &Store, dir: &std::path::Path) {
    let r = store
        .rebuild(dir.join(format!("rb-{}.sqlite", RowId::random().to_text())))
        .unwrap();
    let (a, b) = (store.snapshot().unwrap(), r.snapshot().unwrap());
    assert!(
        a == b,
        "differs from its rebuild in {:?}",
        a.differences(&b)
    );
}

/// Every order of `extra`, after the household's own entries and before them: each into a fresh store, all
/// equal to one another and each to its rebuild. Returns the first store's event row `x`'s title.
fn every_order(base: &[Incoming], extra: &[Incoming], x: &RowId) -> Value {
    let dir = test_dir();
    let time = super::raw::clock_at_start();
    let mut orders: Vec<Vec<usize>> = Vec::new();
    permutations(&mut (0..extra.len()).collect(), 0, &mut orders);
    let mut first: Option<(crate::Snapshot, Value)> = None;
    for (n, order) in orders.iter().enumerate() {
        for before in [false, true] {
            let mut s = Store::open(
                dir.path().join(format!("s{n}-{before}.sqlite")),
                opts(&time, 1),
            )
            .unwrap();
            let picked: Vec<Incoming> = order.iter().map(|i| extra[*i].clone()).collect();
            if before {
                delivered(&mut s, &picked);
                delivered(&mut s, base);
            } else {
                delivered(&mut s, base);
                delivered(&mut s, &picked);
            }
            rebuilds(&s, dir.path());
            let title = s
                .row("event", x)
                .unwrap()
                .map(|r| r.get("title").clone())
                .unwrap_or(Value::Null);
            let snap = s.snapshot().unwrap();
            match &first {
                None => first = Some((snap, title)),
                Some((f, ft)) => {
                    assert!(
                        *f == snap,
                        "order {order:?} (extra first: {before}) differs in {:?}",
                        f.differences(&snap)
                    );
                    assert_eq!(*ft, title);
                }
            }
        }
    }
    first.map(|f| f.1).unwrap_or(Value::Null)
}

fn permutations(v: &mut Vec<usize>, k: usize, out: &mut Vec<Vec<usize>>) {
    if k == v.len() {
        out.push(v.clone());
        return;
    }
    for i in k..v.len() {
        v.swap(k, i);
        permutations(v, k + 1, out);
        v.swap(k, i);
    }
}

/// Sam's device reads Family with the dentist; synced to Jo. Returns the event.
fn base() -> (World, RowId) {
    let mut w = riveras();
    let x = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .events[0]
        .event
        .clone();
    w.sync();
    (w, x)
}

fn tv(starts: &str, ends: &str) -> Value {
    EventTime {
        starts: Some(EventStart::parse(starts).unwrap()),
        ends: Some(EventStart::parse(ends).unwrap()),
        all_day: Some(false),
        time_zone: Some("America/Chicago".into()),
        repeats: None,
    }
    .to_value()
}

fn at_ms(min: i64) -> u64 {
    (START + min * 60_000) as u64
}

fn give(e: &Entry, n: u64) -> Incoming {
    incoming(e, n, e.at.as_millis())
}

// ----- C: the calendar outranks the add, in every order -----

#[test]
fn r1_an_add_from_any_device_never_changes_an_event_the_calendar_has() {
    let (mut w, x) = base();
    let forged = raw(
        EntryId::random(),
        Kind::Add,
        Some(jo()),
        dev(0xf0),
        1,
        at_ms(10),
        0,
        None,
        1,
        vec![
            ch("event", &x, "gone", Value::Bool(false)),
            ch("event", &x, "title", t("Hijacked by an add")),
            ch(
                "event",
                &x,
                "time",
                tv("2026-12-25T09:00", "2026-12-25T10:00"),
            ),
        ],
    );
    let i = give(&forged, 900);
    for d in [SAM, JO] {
        delivered(w.store(d), std::slice::from_ref(&i));
        assert_eq!(get(&w, d, &x, "title"), t("Dentist"));
        assert_eq!(get(&w, d, &x, "starts"), t("2026-12-09T09:00"));
    }
    w.assert_converged();
    // Sam's next reading, with the calendar unchanged, has nothing to put back.
    assert!(take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()])
    )
    .entries
    .is_empty());
    assert_eq!(every_order(&w.mailbox.clone(), &[i], &x), t("Dentist"));
}

#[test]
fn r2_two_adds_of_a_calendar_event_agree_in_every_order() {
    let (w, x) = base();
    let f1 = raw(
        EntryId::random(),
        Kind::Add,
        Some(eli()),
        dev(0xf0),
        1,
        at_ms(10),
        0,
        None,
        1,
        vec![ch("event", &x, "gone", Value::Bool(false))],
    );
    let g1 = raw(
        EntryId::random(),
        Kind::Add,
        Some(jo()),
        dev(0x60),
        1,
        at_ms(12),
        0,
        None,
        1,
        vec![
            ch("event", &x, "gone", Value::Bool(false)),
            ch("event", &x, "title", t("G's add")),
        ],
    );
    assert_eq!(
        every_order(&w.mailbox, &[give(&f1, 900), give(&g1, 901)], &x),
        t("Dentist")
    );
}

#[test]
fn r3_an_undone_add_agrees_in_every_order() {
    let (w, x) = base();
    let f1 = raw(
        EntryId::random(),
        Kind::Add,
        Some(eli()),
        dev(0xf0),
        1,
        at_ms(10),
        0,
        None,
        1,
        vec![ch("event", &x, "gone", Value::Bool(false))],
    );
    let g1 = raw(
        EntryId::random(),
        Kind::Add,
        Some(jo()),
        dev(0x60),
        1,
        at_ms(12),
        0,
        None,
        1,
        vec![
            ch("event", &x, "gone", Value::Bool(false)),
            ch("event", &x, "title", t("G's add")),
        ],
    );
    let f2 = raw(
        EntryId::random(),
        Kind::Undo,
        Some(eli()),
        dev(0xf0),
        2,
        at_ms(14),
        0,
        Some(f1.id),
        1,
        vec![],
    );
    assert_eq!(
        every_order(
            &w.mailbox,
            &[give(&f1, 900), give(&g1, 901), give(&f2, 902)],
            &x
        ),
        t("Dentist")
    );
}

#[test]
fn r3b_an_event_of_homefellow_s_own_takes_the_latest_add_whatever_the_order() {
    // No calendar has the event: the latest add that made it wins its calendar lines, and an undo moves it back.
    let x = RowId::random();
    let a1 = raw(
        EntryId::random(),
        Kind::Add,
        Some(sam()),
        dev(0x51),
        1,
        at_ms(1),
        0,
        None,
        1,
        vec![
            ch("event", &x, "gone", Value::Bool(false)),
            ch(
                "event",
                &x,
                "time",
                tv("2026-12-09T09:00", "2026-12-09T10:00"),
            ),
            ch("event", &x, "title", t("First")),
        ],
    );
    let a2 = raw(
        EntryId::random(),
        Kind::Add,
        Some(jo()),
        dev(0x70),
        1,
        at_ms(2),
        0,
        None,
        1,
        vec![
            ch("event", &x, "gone", Value::Bool(false)),
            ch("event", &x, "title", t("Second")),
        ],
    );
    let u2 = raw(
        EntryId::random(),
        Kind::Undo,
        Some(jo()),
        dev(0x70),
        2,
        at_ms(3),
        0,
        Some(a2.id),
        1,
        vec![],
    );
    assert_eq!(
        every_order(&[], &[give(&a1, 1), give(&a2, 2)], &x),
        t("Second")
    );
    assert_eq!(
        every_order(&[], &[give(&a1, 1), give(&a2, 2), give(&u2, 3)], &x),
        t("First")
    );
}

#[test]
fn r4_an_add_held_until_an_update_changes_nothing_once_applied() {
    let mut w = World::with_versions(&[sam(), jo()], &[1, 2]);
    let x = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .events[0]
        .event
        .clone();
    w.sync();
    let f1 = raw(
        EntryId::random(),
        Kind::Add,
        Some(eli()),
        dev(0xf0),
        1,
        at_ms(10),
        0,
        None,
        2,
        vec![ch("event", &x, "gone", Value::Bool(false))],
    );
    let g1 = raw(
        EntryId::random(),
        Kind::Add,
        Some(jo()),
        dev(0x60),
        1,
        at_ms(12),
        0,
        None,
        1,
        vec![
            ch("event", &x, "gone", Value::Bool(false)),
            ch("event", &x, "title", t("G's add")),
        ],
    );
    let all = [give(&f1, 900), give(&g1, 901)];
    for d in [SAM, JO] {
        delivered(w.store(d), &all);
        assert_eq!(get(&w, d, &x, "title"), t("Dentist"));
    }
    w.restart(SAM, 2);
    w.assert_converged();
}

/// R5: random histories from six devices, of the review's kinds (calendars and their senders, events moved,
/// taken over, edited, undone, forged adds), delivered in random order with restarts: each store equal to its
/// rebuild, and to a store given the same entries in the mailbox's order.
fn fuzz(with_adds: bool, trials: usize) {
    let mut rng = Rng::new(7);
    let (c, c2, x) = (
        RowId::from_bytes([0xc1; 16]),
        RowId::from_bytes([0xc2; 16]),
        RowId::from_bytes([0xee; 16]),
    );
    const S: u8 = 0x51;
    const J: u8 = 0x70;
    const F: u8 = 0xf0;
    const G: u8 = 0x60;
    let dir = test_dir();
    for trial in 0..trials {
        type Spec = (
            u8,
            &'static str,
            Kind,
            Option<RowId>,
            Vec<homefellow_protocol::Change>,
            Option<&'static str>,
        );
        let tvd = |d: &str| tv(&format!("2026-12-{d}T09:00"), &format!("2026-12-{d}T10:00"));
        let mut pool: Vec<Spec> = vec![
            (
                S,
                "S1",
                Kind::Calendar,
                None,
                vec![
                    ch("calendar", &c, "name", t("Family")),
                    ch("calendar", &c, "sent_by", t(&dev(S).to_text())),
                    ch("calendar", &c, "gone", Value::Bool(false)),
                ],
                None,
            ),
            (
                S,
                "S2",
                Kind::Calendar,
                None,
                vec![
                    ch("event", &x, "title", t("Dentist")),
                    ch("event", &x, "time", tvd("09")),
                    ch("event", &x, "status", t("confirmed")),
                    ch("event", &x, "calendar", t(&c.to_text())),
                    ch("event", &x, "gone", Value::Bool(false)),
                ],
                None,
            ),
            (
                S,
                "S3",
                Kind::Calendar,
                None,
                vec![
                    ch("event", &x, "title", t("Dentist moved")),
                    ch("event", &x, "time", tvd("10")),
                ],
                None,
            ),
            (
                S,
                "S4",
                Kind::Calendar,
                None,
                vec![ch("event", &x, "status", t("gone_from_its_calendar"))],
                None,
            ),
            (
                J,
                "J1",
                Kind::Edit,
                Some(jo()),
                vec![ch("event", &x, "title", t("J edit"))],
                None,
            ),
            (
                J,
                "J2",
                Kind::Edit,
                Some(jo()),
                vec![
                    ch("event", &x, "calendar", Value::Null),
                    ch("event", &x, "place", t("J place")),
                ],
                None,
            ),
            (J, "J3", Kind::Undo, Some(jo()), vec![], Some("J2")),
            (
                J,
                "J4",
                Kind::Edit,
                Some(jo()),
                vec![ch("event", &x, "status", t("cancelled"))],
                None,
            ),
            (
                F,
                "F1",
                Kind::Edit,
                Some(eli()),
                vec![ch("calendar", &c, "sent_by", t(&dev(F).to_text()))],
                None,
            ),
            (
                F,
                "F2",
                Kind::Calendar,
                None,
                vec![
                    ch("event", &x, "title", t("F reading")),
                    ch("event", &x, "place", t("F place")),
                ],
                None,
            ),
            (F, "F3", Kind::Undo, Some(eli()), vec![], Some("F1")),
            (
                F,
                "F4",
                Kind::Edit,
                Some(eli()),
                vec![ch("calendar", &c, "sent_by", t(&dev(F).to_text()))],
                None,
            ),
            (
                G,
                "G1",
                Kind::Add,
                Some(sam()),
                vec![
                    ch("calendar", &c2, "name", t("Kids")),
                    ch("calendar", &c2, "sent_by", t(&dev(G).to_text())),
                    ch("calendar", &c2, "gone", Value::Bool(false)),
                ],
                None,
            ),
            (
                G,
                "G2",
                Kind::Edit,
                Some(sam()),
                vec![ch("event", &x, "calendar", t(&c2.to_text()))],
                None,
            ),
            (
                G,
                "G3",
                Kind::Calendar,
                None,
                vec![
                    ch("event", &x, "calendar", t(&c2.to_text())),
                    ch("event", &x, "title", t("G reading")),
                    ch("event", &x, "time", tvd("12")),
                ],
                None,
            ),
            (
                G,
                "G4",
                Kind::Calendar,
                None,
                vec![ch("calendar", &c, "sent_by", t(&dev(S).to_text()))],
                None,
            ),
        ];
        if with_adds {
            pool.push((
                0xa1,
                "A1",
                Kind::Add,
                Some(eli()),
                vec![ch("event", &x, "gone", Value::Bool(false))],
                None,
            ));
            pool.push((0xa1, "A2", Kind::Undo, Some(eli()), vec![], Some("A1")));
            pool.push((
                0xa2,
                "B1",
                Kind::Add,
                Some(jo()),
                vec![
                    ch("event", &x, "gone", Value::Bool(false)),
                    ch("event", &x, "title", t("B add")),
                    ch("event", &x, "calendar", t(&c.to_text())),
                ],
                None,
            ));
            pool.push((0xa2, "B2", Kind::Undo, Some(jo()), vec![], Some("B1")));
        }
        let mut entries: Vec<Entry> = Vec::new();
        let mut ids: std::collections::BTreeMap<&str, EntryId> = Default::default();
        for d in [S, J, F, G, 0xa1, 0xa2] {
            let mine: Vec<&Spec> = pool.iter().filter(|p| p.0 == d).collect();
            if mine.is_empty() {
                continue;
            }
            let keep = rng.below(mine.len() + 1);
            let mut time = START + rng.below(50) as i64 * 1000;
            for (n, p) in mine.iter().take(keep).enumerate() {
                time += 1000 + rng.below(40) as i64 * 1000;
                let undoes = p.5.map(|l| ids[l]);
                let e = raw(
                    EntryId::random(),
                    p.2.clone(),
                    p.3.clone(),
                    dev(d),
                    n as u64 + 1,
                    time as u64,
                    0,
                    undoes,
                    1,
                    p.4.clone(),
                );
                ids.insert(p.1, e.id);
                entries.push(e);
            }
        }
        let incoming_all: Vec<Incoming> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| incoming(e, 100 + i as u64, e.at.as_millis()))
            .collect();
        let mut order: Vec<usize> = (0..entries.len()).collect();
        rng.shuffle(&mut order);
        let time = super::raw::clock_at_start();
        let path = dir.path().join(format!("f{trial}-{with_adds}.sqlite"));
        let mut s = Store::open(&path, opts(&time, 1)).unwrap();
        for (k, &i) in order.iter().enumerate() {
            delivered(&mut s, std::slice::from_ref(&incoming_all[i]));
            if k % 5 == 4 && rng.below(3) == 0 {
                drop(s);
                s = Store::open(&path, opts(&time, 1)).unwrap();
            }
        }
        rebuilds(&s, dir.path());
        let mut tidy = Store::open(
            dir.path().join(format!("t{trial}-{with_adds}.sqlite")),
            opts(&time, 1),
        )
        .unwrap();
        delivered(&mut tidy, &incoming_all);
        let (a, b) = (s.snapshot().unwrap(), tidy.snapshot().unwrap());
        assert!(
            a == b,
            "trial {trial}: shuffled differs from the mailbox's order in {:?}",
            a.differences(&b)
        );
    }
}

#[test]
fn r5_random_histories_match_their_rebuild_and_any_order() {
    fuzz(false, 60);
    fuzz(true, 60);
}

// ----- B: one link, one event -----

#[test]
fn b_two_events_with_one_link_read_in_either_order_settle() {
    let (mut w, _c) = with_family();
    let e = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap()
        .event;
    w.store(SAM).event_written(&e, "a").unwrap();
    let a = || recital_in_calendar(&e, "a");
    let b = || {
        let mut x = recital_in_calendar(&e, "b");
        x.title = Some("Piano recital copy".into());
        x
    };
    let first = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![b(), a()]),
    );
    let by_sid = |r: &crate::ReadingTaken, sid: &str| {
        r.events
            .iter()
            .find(|m| m.source_id == sid)
            .unwrap()
            .clone()
    };
    assert_eq!(by_sid(&first, "a").event, e);
    let copy = by_sid(&first, "b").event;
    assert_ne!(copy, e);
    for i in 0..4 {
        let evs = if i % 2 == 0 {
            vec![a(), b()]
        } else {
            vec![b(), a()]
        };
        let r = take(&mut w, SAM, &full(cal("EK-family", "Family"), evs));
        assert!(r.entries.is_empty(), "reading {i} made entries");
        assert_eq!(
            (by_sid(&r, "a").event, by_sid(&r, "b").event),
            (e.clone(), copy.clone())
        );
    }
    assert_eq!(w.devices[SAM].store.rows("event", true).unwrap().len(), 2);
    w.sync();
    w.assert_converged();
}

#[test]
fn b_one_link_in_two_calendars_is_two_events_and_quiet() {
    let (mut w, _c) = with_family();
    let e = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap()
        .event;
    w.store(SAM).event_written(&e, "a").unwrap();
    let fam = || {
        full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&e, "a")],
        )
    };
    let kids = || {
        let mut x = ev(
            "b",
            "Recital (copy for Nora)",
            "2026-12-20T10:00",
            "2026-12-20T11:00",
        );
        x.link = Some(link_for(&e));
        full(cal("EK-kids", "Kids"), vec![x])
    };
    take(&mut w, SAM, &fam());
    let k = take(&mut w, SAM, &kids());
    let copy = k.events[0].event.clone();
    assert_ne!(copy, e);
    for _ in 0..3 {
        assert!(take(&mut w, SAM, &fam()).entries.is_empty());
        assert!(take(&mut w, SAM, &kids()).entries.is_empty());
    }
    assert_eq!(get(&w, SAM, &e, "title"), t("Piano recital"));
    assert_eq!(get(&w, SAM, &copy, "title"), t("Recital (copy for Nora)"));
    w.sync();
    w.assert_converged();
}

#[test]
fn b_a_link_pasted_onto_another_event_changes_neither() {
    for dentist_first in [true, false] {
        let (mut w, _c) = with_family();
        let e = w
            .store(SAM)
            .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
            .unwrap()
            .event;
        w.store(SAM).event_written(&e, "r").unwrap();
        let r0 = take(
            &mut w,
            SAM,
            &full(
                cal("EK-family", "Family"),
                vec![dentist(), recital_in_calendar(&e, "r")],
            ),
        );
        let den = r0.events[0].event.clone();
        let mut pasted = dentist();
        pasted.link = Some(link_for(&e));
        let evs = if dentist_first {
            vec![pasted.clone(), recital_in_calendar(&e, "r")]
        } else {
            vec![recital_in_calendar(&e, "r"), pasted.clone()]
        };
        for _ in 0..2 {
            let r = take(&mut w, SAM, &full(cal("EK-family", "Family"), evs.clone()));
            assert!(r.entries.is_empty());
            let ids: Vec<RowId> = r.events.iter().map(|m| m.event.clone()).collect();
            assert!(ids.contains(&e) && ids.contains(&den));
        }
        assert_eq!(titles(&w, SAM), ["Dentist", "Piano recital"]);
    }
}

// ----- A (a) and J: a link names its event even before its add arrives -----

#[test]
fn a_a_link_names_its_event_before_the_add_arrives() {
    let (mut w, family) = with_family();
    // Jo adds the recital on her phone; it reaches the shared Family calendar before her entry reaches Sam.
    let added = w
        .store(JO)
        .add_event(Who::person(jo()), &recital(), &SaveOptions::default())
        .unwrap();
    let r = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-jo")],
        ),
    );
    assert_eq!(
        (
            r.events[0].event.clone(),
            r.events[0].by,
            r.events[0].unknown_link
        ),
        (added.event.clone(), MatchedBy::Link, true)
    );
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
        assert_eq!(get(&w, d, &added.event, "calendar"), t(&family.to_text()));
    }
    w.assert_converged();
}

#[test]
fn j_undoing_the_add_of_an_event_in_the_calendar_brings_back_the_same_event() {
    let (mut w, _c) = with_family();
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    let e = added.event.clone();
    w.store(SAM).event_written(&e, "a").unwrap();
    let fam = || {
        full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&e, "a")],
        )
    };
    take(&mut w, SAM, &fam());
    w.save(
        JO,
        Kind::Add,
        vec![Write::add(
            "event_for",
            [("event", t(&e.to_text())), ("entity", t(&eli().to_text()))],
        )],
    );
    w.sync();
    w.advance(1000);
    w.store(SAM)
        .undo(added.saved.entry.unwrap().id, sam())
        .unwrap();
    assert!(titles(&w, SAM).is_empty(), "taken out of Homefellow");
    let r = take(&mut w, SAM, &fam());
    assert_eq!(
        (r.events[0].event.clone(), r.events[0].by),
        (e.clone(), MatchedBy::Link)
    );
    assert!(take(&mut w, SAM, &fam()).entries.is_empty());
    w.sync();
    for d in [SAM, JO] {
        assert_eq!(titles(&w, d), ["Piano recital"]);
        assert_eq!(for_whom(&w, d, &e), [eli().to_text()]);
    }
    w.assert_converged();
}

// ----- A (c): read_at -----

#[test]
fn c_read_at_is_refreshed_after_a_day_and_not_before() {
    let mut w = riveras();
    take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    );
    w.advance(23 * 3_600_000);
    assert!(take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()])
    )
    .entries
    .is_empty());
    w.advance(2 * 3_600_000);
    let r = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    );
    assert_eq!(r.entries.len(), 1);
    let e = w.devices[SAM].store.entry(&r.entries[0]).unwrap().unwrap();
    assert_eq!(e.changes.len(), 1);
    assert_eq!(e.changes[0].line.column().to_text(), "read_at");
    assert!(take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()])
    )
    .entries
    .is_empty());
}

// ----- A (d): who may set what -----

#[test]
fn d_sent_by_and_event_source_are_the_sender_s() {
    let (mut w, x) = base();
    let family = w.devices[SAM].store.rows("calendar", false).unwrap()[0]
        .id
        .clone();
    let family = RowId::parse(&family).unwrap();
    let sam_dev = w.devices[SAM].store.device_id().unwrap().to_text();
    let jo_dev = w.devices[JO].store.device_id().unwrap().to_text();
    // Jo can't name another device as the sender, nor make an `event_source` row for Sam's calendar.
    let refuse = |w: &mut World, writes: Vec<Write>| {
        w.store(JO)
            .save(Who::person(jo()), Kind::Edit, writes)
            .unwrap_err()
    };
    for other in [sam_dev.clone(), RowId::random().to_text()] {
        assert!(matches!(
            refuse(
                &mut w,
                vec![Write::set(
                    "calendar",
                    family.clone(),
                    [("sent_by", t(&other))]
                )]
            ),
            CoreError::NotYoursToSet { .. }
        ));
    }
    let src = [
        ("event", t(&x.to_text())),
        ("calendar", t(&family.to_text())),
        ("source_id", t("forged")),
    ];
    let e = w
        .store(JO)
        .save(
            Who::actor("calendar:x"),
            Kind::Calendar,
            vec![Write::add("event_source", src.clone())],
        )
        .unwrap_err();
    assert!(matches!(e, CoreError::NotYoursToSet { .. }));
    assert!(matches!(
        refuse(
            &mut w,
            vec![Write::set("event", x.clone(), [("calendar", Value::Null)])]
        ),
        CoreError::NotYoursToSet { .. }
    ));
    // From elsewhere, the same are kept and never count.
    let rogue = dev(0x99);
    let bad = raw(
        EntryId::random(),
        Kind::Calendar,
        None,
        rogue,
        1,
        at_ms(10),
        0,
        None,
        1,
        vec![
            ch("calendar", &family, "sent_by", t(&jo_dev)),
            ch(
                "event_source",
                &RowId::event_source(&family, "forged"),
                "event",
                t(&x.to_text()),
            ),
            ch(
                "event_source",
                &RowId::event_source(&family, "forged"),
                "calendar",
                t(&family.to_text()),
            ),
            ch(
                "event_source",
                &RowId::event_source(&family, "forged"),
                "source_id",
                t("forged"),
            ),
            ch(
                "event_source",
                &RowId::event_source(&family, "forged"),
                "gone",
                Value::Bool(false),
            ),
            ch("event", &x, "calendar", Value::Null),
        ],
    );
    let i = give(&bad, 900);
    for d in [SAM, JO] {
        delivered(w.store(d), std::slice::from_ref(&i));
        assert_eq!(
            w.row(d, "calendar", &family).unwrap().get("sent_by"),
            &t(&sam_dev)
        );
        assert!(w
            .row(d, "event_source", &RowId::event_source(&family, "forged"))
            .is_none());
        assert_eq!(get(&w, d, &x, "calendar"), t(&family.to_text()));
    }
    w.assert_converged();
    // Jo's phone taking it over by naming itself counts; then Sam's readings are refused.
    w.store(JO)
        .save(
            Who::person(jo()),
            Kind::Edit,
            vec![Write::set(
                "calendar",
                family.clone(),
                [("sent_by", t(&jo_dev))],
            )],
        )
        .unwrap();
    w.sync();
    assert!(matches!(
        refused(
            &mut w,
            SAM,
            &full(cal("EK-family", "Family"), vec![dentist()])
        ),
        CoreError::CalendarSentByAnother { .. }
    ));
    w.assert_converged();
}

// ----- D: exact moments -----

#[test]
fn d_events_in_other_zones_at_the_edges_are_judged_by_their_moments() {
    let mut w = riveras();
    let c = || cal("EK-family", "Family");
    // 08:00 in Tokyo on the 1st is the evening of the 30th in Chicago: before a range starting on the 1st there.
    let tokyo = ev_in(
        "t",
        "Call Tokyo",
        "2026-12-01T08:00",
        "2026-12-01T09:00",
        "Asia/Tokyo",
    );
    // 23:00 in Chicago on the last day: inside.
    let late = ev("late", "Late", "2026-12-20T23:00", "2026-12-20T23:30");
    // All day on the last day: inside.
    let allday = ev("ad", "Holiday", "2026-12-20", "2026-12-21");
    // 15:00 in Tokyo on the 21st is 00:00 Chicago on the 21st: ends exactly at the range's end... starts there too.
    let edge = ev_in(
        "edge",
        "Edge",
        "2026-12-21T14:00",
        "2026-12-21T15:00",
        "Asia/Tokyo",
    );
    // Spans the end of the range.
    let span = ev("span", "Party", "2026-12-20T22:00", "2026-12-21T01:00");
    take(
        &mut w,
        SAM,
        &reading(
            c(),
            "2026-11-25",
            "2026-12-31",
            vec![tokyo, late, allday, edge, span],
        ),
    );
    let r = take(
        &mut w,
        SAM,
        &reading(c(), "2026-12-01", "2026-12-20", vec![]),
    );
    let gone_titles: Vec<Value> = r.gone.iter().map(|g| get(&w, SAM, g, "title")).collect();
    assert_eq!(gone_titles.len(), 3, "{gone_titles:?}");
    for want in ["Late", "Holiday", "Edge"] {
        assert!(
            gone_titles.contains(&t(want)),
            "{want} should be gone: {gone_titles:?}"
        );
    }
    w.sync();
    w.assert_converged();
}

// ----- F: incomplete readings and parts -----

#[test]
fn f_a_reading_cut_short_changes_nothing_at_all() {
    let mut w = riveras();
    let c = take(
        &mut w,
        SAM,
        &full(cal("EK-family", "Family"), vec![dentist()]),
    )
    .calendar
    .unwrap();
    let before = w.devices[SAM].store.snapshot().unwrap();
    w.advance(3 * 86_400_000);
    for (permission, finished) in [(false, true), (true, false)] {
        let mut r = reading(
            cal("EK-family", "Family"),
            "2027-03-01",
            "2027-06-30",
            vec![ev("x", "New", "2027-03-02T09:00", "2027-03-02T10:00")],
        );
        r.permission = permission;
        r.finished = finished;
        let taken = take(&mut w, SAM, &r);
        assert!(!taken.taken && taken.entries.is_empty() && taken.calendar == Some(c.clone()));
    }
    assert!(w.devices[SAM].store.snapshot().unwrap() == before);
    let mut r = reading(cal("EK-work", "Work"), "2027-03-01", "2027-06-30", vec![]);
    r.permission = false;
    let t2 = take(&mut w, SAM, &r);
    assert!(!t2.new_calendar && t2.calendar.is_none() && t2.entries.is_empty());
    assert_eq!(
        w.devices[SAM].store.rows("calendar", true).unwrap().len(),
        1
    );
}

fn part(mut r: crate::CalendarReading, pass: &str, last: bool) -> crate::CalendarReading {
    r.part = Some(ReadPart {
        pass: pass.into(),
        last,
    });
    r
}

#[test]
fn f_a_range_read_in_parts_judges_gone_once_over_the_whole_pass() {
    let mut w = riveras();
    let c = || cal("EK-family", "Family");
    let dec = || ev("d", "Dentist", "2026-12-09T09:00", "2026-12-09T10:00");
    let nye = || {
        ev(
            "nye",
            "New Year's party",
            "2026-12-31T21:00",
            "2027-01-01T01:00",
        )
    };
    let jan = || ev("p", "Practice", "2027-01-09T09:00", "2027-01-09T10:00");
    // Each part gives the pass's whole range.
    let p = |pass: &str, last: bool, evs: Vec<crate::ReadEvent>| part(full(c(), evs), pass, last);
    take(&mut w, SAM, &p("1", false, vec![dec(), nye()]));
    let end = take(&mut w, SAM, &p("1", true, vec![nye(), jan()]));
    assert!(end.judged && end.gone.is_empty());
    // Unchanged passes make no entry, part by part.
    for n in 2..4 {
        assert!(
            take(&mut w, SAM, &p(&n.to_string(), false, vec![dec(), nye()]))
                .entries
                .is_empty()
        );
        assert!(
            take(&mut w, SAM, &p(&n.to_string(), true, vec![nye(), jan()]))
                .entries
                .is_empty()
        );
    }
    // The party, deleted, spans the two parts: judged gone at the last part, over the whole pass.
    let first = take(&mut w, SAM, &p("4", false, vec![dec()]));
    assert!(first.gone.is_empty() && !first.judged);
    let last = take(&mut w, SAM, &p("4", true, vec![jan()]));
    assert_eq!(last.gone.len(), 1);
    assert_eq!(get(&w, SAM, &last.gone[0], "title"), t("New Year's party"));
    // A pass that never finishes judges nothing: the practice, deleted, stays until a pass ends without it.
    take(&mut w, SAM, &p("5", false, vec![dec()]));
    let restarted = take(&mut w, SAM, &p("6", false, vec![dec()]));
    assert!(restarted.gone.is_empty());
    let done = take(&mut w, SAM, &p("6", true, vec![jan()]));
    assert!(done.gone.is_empty(), "the practice was seen in pass 6");
    let cal_row = w.devices[SAM].store.rows("calendar", false).unwrap();
    assert_eq!(
        (cal_row[0].get("read_from"), cal_row[0].get("read_to")),
        (&t("2026-12-01"), &t("2027-01-31"))
    );
    w.sync();
    w.assert_converged();
}

// ----- E and G: writing and the intent -----

#[test]
fn e_an_event_written_by_the_app_reads_back_with_no_entry() {
    let (mut w, _c) = with_family();
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    w.store(SAM).event_written(&added.event, "EK-r").unwrap();
    let r = take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-r")],
        ),
    );
    assert!(r.entries.is_empty(), "{r:?}");
    // With no zone given, the household's is recorded; with neither, it's refused.
    let mut no_zone = recital();
    no_zone.time.time_zone = None;
    assert!(matches!(
        w.store(SAM)
            .add_event(Who::person(sam()), &no_zone, &SaveOptions::default())
            .unwrap_err(),
        CoreError::BadNewEvent
    ));
    w.save(
        SAM,
        Kind::Edit,
        vec![Write::set(
            "household",
            RowId::HOUSEHOLD,
            [("time_zone", t("America/Chicago"))],
        )],
    );
    let a = w
        .store(SAM)
        .add_event(Who::person(sam()), &no_zone, &SaveOptions::default())
        .unwrap();
    assert_eq!(get(&w, SAM, &a.event, "time_zone"), t("America/Chicago"));
    assert_eq!(
        a.write.unwrap().time.unwrap().time_zone.as_deref(),
        Some("America/Chicago")
    );
}

#[test]
fn g_a_reading_that_meets_the_link_settles_the_intent() {
    let (mut w, _c) = with_family();
    let added = w
        .store(SAM)
        .add_event(Who::person(sam()), &recital(), &SaveOptions::default())
        .unwrap();
    // Written, then the app stopped before recording it; a reading meets the link first.
    take(
        &mut w,
        SAM,
        &full(
            cal("EK-family", "Family"),
            vec![recital_in_calendar(&added.event, "EK-r")],
        ),
    );
    assert_eq!(
        w.devices[SAM].store.write_intent(&added.event).unwrap(),
        Some(("written".into(), Some("EK-r".into())))
    );
    // Deleted in the calendar: it's gone, and not handed back to be written again on launch.
    let g = take(&mut w, SAM, &full(cal("EK-family", "Family"), vec![]));
    assert_eq!(g.gone, std::slice::from_ref(&added.event));
    w.restart(SAM, 1);
    assert!(w.devices[SAM].store.calendar_writes().unwrap().is_empty());
}
