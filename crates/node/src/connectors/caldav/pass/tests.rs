use super::super::{build_reading, Window};
use super::*;
use homefellow_protocol::Value;
use jiff::tz::TimeZone;
use std::process::Command;

fn feed(ids: &[&str], exceptions: i64) -> Built {
    let day = ics::Day::from_ymd(2026, 12, 1).unwrap();
    let window = Window::new(day, 7, 500, "UTC".into(), TimeZone::UTC, true).unwrap();
    let mut text = String::from("BEGIN:VCALENDAR\nVERSION:2.0\n");
    for id in ids {
        text.push_str(&format!(
            "BEGIN:VEVENT\nUID:{id}\nSUMMARY:{id}\nDTSTART:20261201T120000Z\n"
        ));
        if exceptions > 0 {
            text.push_str("RRULE:FREQ=DAILY\n");
            for n in 1..=exceptions {
                let d = day.plus(n).to_text().replace('-', "");
                text.push_str(&format!("EXDATE:{d}T120000Z\n"));
            }
        }
        text.push_str("END:VEVENT\n");
    }
    text.push_str("END:VCALENDAR\n");
    build_reading(
        "School",
        &[ics::parse(&text).unwrap()],
        &window,
        &mut ics::Work::unbounded(),
    )
    .unwrap()
}

#[test]
fn exceptions_move_with_their_event_and_every_part_is_checked_first() {
    let mut full = feed(&["First"], 200);
    let one = full.reading.events[0].clone();
    for n in 1..100 {
        let mut next = one.clone();
        next.source_id = format!("School {n}");
        full.reading.events.push(next);
    }
    let pass = Pass::prepare(full.clone()).unwrap();
    assert_eq!(pass.parts.len(), 1);
    assert_eq!(pass.parts[0].events.len(), 100);
    assert!(pass.parts[0].part.is_none());
    let mut next = one;
    next.source_id = "Last".into();
    next.occurrences.truncate(1);
    full.reading.events.push(next);
    let pass = Pass::prepare(full.clone()).unwrap();
    assert_eq!(pass.parts.len(), 2);
    assert_eq!(pass.parts[0].events.len(), 100);
    assert_eq!(pass.parts[1].events.len(), 1);
    let a = pass.parts[0].part.as_ref().unwrap();
    let b = pass.parts[1].part.as_ref().unwrap();
    assert_eq!(a.pass, b.pass);
    assert!(!a.last && b.last);
    assert_eq!(pass.parts[1].events[0].occurrences.len(), 1);
    full.reading.events[100].starts = "missing".into();
    assert!(Pass::prepare(full).is_none());
    assert!(Pass::prepare(feed(&["First"], 201)).is_none());
}

#[test]
fn repeated_identifiers_are_checked_in_composed_form_across_parts() {
    let mut full = feed(&["Café"], 0);
    for n in 1..MAX_EVENTS {
        let mut next = full.reading.events[0].clone();
        next.source_id = format!("School {n}");
        full.reading.events.push(next);
    }
    let mut duplicate = full.reading.events[0].clone();
    duplicate.source_id = "Cafe\u{301}".into();
    full.reading.events.push(duplicate);
    assert!(Pass::prepare(full).is_none());
}

fn small_parts() -> Pass {
    let mut pass = Pass::prepare(feed(&["Practice", "Dentist"], 0)).unwrap();
    let mut final_part = pass.parts[0].clone();
    final_part.events = pass.parts[0].events.split_off(1);
    pass.parts.push(final_part);
    for (i, piece) in pass.parts.iter_mut().enumerate() {
        piece.part = Some(ReadPart {
            pass: hex::encode(pass.hash),
            last: i == 1,
        });
        piece.check().unwrap();
    }
    pass
}

fn snapshot(store: &Store) -> Vec<Vec<Value>> {
    store
        .query(
            r#"SELECT title, status, (SELECT count(*) FROM "log"),
              (SELECT count(*) FROM setting WHERE name LIKE 'calendar.pass.%')
           FROM event ORDER BY title"#,
            &[],
        )
        .unwrap()
}

#[test]
fn interruption_between_parts_cannot_publish_a_prefix_or_judge_absence() {
    const CHILD: &str = "HF_TEST_CALENDAR_INTERRUPTION";
    let pass = small_parts();
    if let Some(path) = std::env::var_os(CHILD) {
        let mut store = Store::open(path, Default::default()).unwrap();
        let mut calls = 0;
        edit_group(&mut store, |s| {
            pass.take(s, || {
                calls += 1;
                if calls == 2 {
                    // No destructors: the process died after taking part one.
                    std::process::exit(86);
                }
                false
            })
        })
        .unwrap();
        panic!("expected to stop between parts");
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("school.sqlite");
    let mut store = Store::open(&path, Default::default()).unwrap();
    store
        .take_calendar_reading(&feed(&["Dentist"], 0).reading, &SaveOptions::default())
        .unwrap();
    let baseline = snapshot(&store);
    assert_eq!(baseline.len(), 1);
    assert!(matches!(
        pass.commit(&mut store, || false),
        Err(Refused::Disabled)
    ));
    // Simulate a clean stop at every boundary, including after judgment.
    for stop_at in 1..=3 {
        let mut calls = 0;
        let result = edit_group(&mut store, |s| {
            pass.take(s, || {
                calls += 1;
                calls == stop_at
            })
        });
        assert!(matches!(result, Err(Refused::Stopped)), "{result:?}");
        assert_eq!(baseline, snapshot(&store));
    }
    drop(store);
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!(
                "{}::interruption_between_parts_cannot_publish_a_prefix_or_judge_absence",
                module_path!().split_once("::").unwrap().1
            ),
        ])
        .env(CHILD, &path)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(86));
    let mut reopened = Store::open(&path, Default::default()).unwrap();
    assert_eq!(baseline, snapshot(&reopened));
    let entries = edit_group(&mut reopened, |s| pass.take(s, || false)).unwrap();
    assert!(entries > 0);
    let after = snapshot(&reopened);
    assert_eq!(after.len(), 2);
    assert!(after
        .iter()
        .all(|row| row[1] != Value::text("gone_from_its_calendar") && row[3] == Value::Number(0)));
    assert_eq!(
        edit_group(&mut reopened, |s| pass.take(s, || false)).unwrap(),
        0
    );
    assert_eq!(after, snapshot(&reopened));
}
