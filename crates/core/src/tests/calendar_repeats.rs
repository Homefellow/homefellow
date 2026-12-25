//! Repeating events read from a phone's calendar, with their repeats worked out: a series is gone when the
//! calendar no longer has it, wherever its first occurrence is; an occurrence the calendar stops returning is
//! recorded as skipped; and nothing is guessed.

use homefellow_protocol::{RowId, Value};

use super::calendar::{cal, ev, reading, refused, riveras, take, JO, SAM};
use super::harness::{t, World};
use crate::agenda::AgendaOptions;
use crate::calendar::{
    CalendarReading, ReadEvent, ReadOccurrence, ReadingProblem, MAX_OCCURRENCE_STARTS,
};
use crate::CoreError;

/// Piano on Tuesdays at 4:00 pm since January 2026.
fn piano() -> ReadEvent {
    let mut e = ev("EK-piano", "Piano", "2026-01-06T16:00", "2026-01-06T16:45");
    e.repeats = Some("FREQ=WEEKLY;BYDAY=TU".into());
    e
}

/// The Tuesdays from December 1, 2026 to January 26, 2027 at 4:00 pm.
fn tuesdays() -> Vec<String> {
    [
        "2026-12-01",
        "2026-12-08",
        "2026-12-15",
        "2026-12-22",
        "2026-12-29",
        "2027-01-05",
        "2027-01-12",
        "2027-01-19",
        "2027-01-26",
    ]
    .iter()
    .map(|d| format!("{d}T22:00:00.000Z"))
    .collect()
}

fn family(events: Vec<ReadEvent>) -> CalendarReading {
    reading(
        cal("EK-family", "Family"),
        "2026-12-01",
        "2027-01-31",
        events,
    )
}

fn status(w: &World, d: usize, event: &RowId) -> Value {
    w.row(d, "event", event)
        .map(|r| r.get("status").clone())
        .unwrap_or(Value::Null)
}

/// The occurrences on the agenda in the range read, by when each starts on the wall.
fn agenda(w: &World, d: usize) -> Vec<String> {
    let from = homefellow_protocol::Moment::parse("2026-12-01T06:00:00.000Z").unwrap();
    let to = homefellow_protocol::Moment::parse("2027-02-01T06:00:00.000Z").unwrap();
    w.devices[d]
        .store
        .agenda(from, to, &AgendaOptions::default())
        .unwrap()
        .items
        .into_iter()
        .map(|i| i.starts)
        .collect()
}

/// The `event_change` rows that are there and not gone: original start and what.
fn changes(w: &World, d: usize) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = w.devices[d]
        .store
        .rows("event_change", false)
        .unwrap()
        .iter()
        .map(|r| {
            (
                r.get("original_start").as_text().unwrap_or("").to_owned(),
                r.get("what").as_text().unwrap_or("").to_owned(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn a_series_that_began_before_the_range_and_is_deleted_is_gone() {
    let mut w = riveras();
    let first = take(&mut w, SAM, &family(vec![piano()]));
    let id = first.events[0].event.clone();
    w.sync();
    assert_eq!(agenda(&w, JO).len(), 9);
    // Deleted in the calendar: its first occurrence is long before the range, but its Tuesdays are inside it.
    let after = take(&mut w, SAM, &family(vec![]));
    assert_eq!(after.gone, std::slice::from_ref(&id));
    w.sync();
    assert_eq!(status(&w, JO, &id), t("gone_from_its_calendar"));
    assert!(agenda(&w, JO).is_empty());
    w.assert_converged();
}

#[test]
fn a_series_with_no_occurrence_in_the_range_is_not_judged() {
    let mut w = riveras();
    // Ended in the autumn: nothing of it is in December or January, so its absence says nothing.
    let mut ended = piano();
    ended.repeats = Some("FREQ=WEEKLY;BYDAY=TU;UNTIL=20261031T000000Z".into());
    let first = take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-01-01",
            "2027-01-31",
            vec![ended],
        ),
    );
    let id = first.events[0].event.clone();
    let after = take(&mut w, SAM, &family(vec![]));
    assert!(after.gone.is_empty());
    assert_eq!(status(&w, SAM, &id), t("confirmed"));
    // A pattern not understood falls back to its first occurrence, which is outside the range: not judged.
    let mut odd = piano();
    odd.source_id = "EK-odd".into();
    odd.repeats = Some("FREQ=YEARLY;BYWEEKNO=1".into());
    let odd_id = take(&mut w, SAM, &family(vec![odd])).events[0]
        .event
        .clone();
    assert!(take(&mut w, SAM, &family(vec![])).gone.is_empty());
    assert_eq!(status(&w, SAM, &odd_id), t("confirmed"));
}

#[test]
fn an_occurrence_the_calendar_stops_returning_is_skipped_and_comes_back_when_it_returns() {
    let mut w = riveras();
    let mut p = piano();
    p.occurrence_starts = Some(tuesdays());
    let id = take(&mut w, SAM, &family(vec![p.clone()])).events[0]
        .event
        .clone();
    assert!(changes(&w, SAM).is_empty());
    // The family skipped December 22 in Apple Calendar: the phone no longer returns it.
    p.occurrence_starts = Some(
        tuesdays()
            .into_iter()
            .filter(|s| !s.starts_with("2026-12-22"))
            .collect(),
    );
    let taken = take(&mut w, SAM, &family(vec![p.clone()]));
    assert!(!taken.entries.is_empty());
    w.sync();
    assert_eq!(
        changes(&w, JO),
        [("2026-12-22T16:00".to_owned(), "skipped".to_owned())]
    );
    assert_eq!(agenda(&w, JO).len(), 8);
    assert!(!agenda(&w, JO).contains(&"2026-12-22T16:00".to_owned()));
    // The same reading again changes nothing: the skip isn't taken back and made again.
    assert!(take(&mut w, SAM, &family(vec![p.clone()]))
        .entries
        .is_empty());
    // A reading that doesn't list what was returned judges nothing about skips.
    let mut unlisted = p.clone();
    unlisted.occurrence_starts = None;
    take(&mut w, SAM, &family(vec![unlisted]));
    assert_eq!(
        changes(&w, SAM),
        [("2026-12-22T16:00".to_owned(), "skipped".to_owned())]
    );
    // Put back: the phone returns it again, and the skip is gone.
    p.occurrence_starts = Some(tuesdays());
    take(&mut w, SAM, &family(vec![p]));
    w.sync();
    assert!(changes(&w, JO).is_empty());
    assert_eq!(agenda(&w, JO).len(), 9);
    assert_eq!(w.row(JO, "event", &id).unwrap().get("title"), &t("Piano"));
    w.assert_converged();
}

#[test]
fn a_moved_occurrence_is_never_taken_for_skipped() {
    let mut w = riveras();
    let mut p = piano();
    // January 12 moved to the 13th; the phone reports it changed, and lists its original start as returned.
    p.occurrences = vec![ReadOccurrence {
        original_start: "2027-01-12T16:00".into(),
        skipped: false,
        starts: Some("2027-01-13T16:00".into()),
        ends: Some("2027-01-13T16:45".into()),
        title: None,
        place: None,
        notes: Default::default(),
    }];
    p.occurrence_starts = Some(tuesdays());
    take(&mut w, SAM, &family(vec![p.clone()]));
    assert_eq!(
        changes(&w, SAM),
        [("2027-01-12T16:00".to_owned(), "moved".to_owned())]
    );
    // A phone that lists the moved one only by its new day, or not at all, still doesn't skip it.
    p.occurrence_starts = Some(
        tuesdays()
            .into_iter()
            .filter(|s| !s.starts_with("2027-01-12"))
            .collect(),
    );
    take(&mut w, SAM, &family(vec![p.clone()]));
    assert_eq!(
        changes(&w, SAM),
        [("2027-01-12T16:00".to_owned(), "moved".to_owned())]
    );
    // Moved again, out to February: a reading through February sees it there.
    p.occurrences[0].starts = Some("2027-02-02T16:00".into());
    p.occurrences[0].ends = Some("2027-02-02T16:45".into());
    let mut wider = p.clone();
    wider.occurrence_starts = None;
    take(
        &mut w,
        SAM,
        &reading(
            cal("EK-family", "Family"),
            "2026-12-01",
            "2027-02-28",
            vec![wider],
        ),
    );
    // A reading of December and January neither reports nor returns it: it stays moved, and isn't skipped.
    p.occurrences.clear();
    take(&mut w, SAM, &family(vec![p.clone()]));
    assert_eq!(
        changes(&w, SAM),
        [("2027-01-12T16:00".to_owned(), "moved".to_owned())]
    );
    assert!(!agenda(&w, SAM).contains(&"2027-01-12T16:00".to_owned()));
    // Moved back within the range and then no longer reported: put back where it was.
    p.occurrences = vec![ReadOccurrence {
        original_start: "2027-01-12T16:00".into(),
        skipped: false,
        starts: Some("2027-01-13T16:00".into()),
        ends: Some("2027-01-13T16:45".into()),
        title: None,
        place: None,
        notes: Default::default(),
    }];
    take(&mut w, SAM, &family(vec![p.clone()]));
    p.occurrences.clear();
    p.occurrence_starts = Some(tuesdays());
    take(&mut w, SAM, &family(vec![p]));
    assert!(changes(&w, SAM).is_empty());
}

#[test]
fn listed_occurrences_are_checked_like_everything_else() {
    let mut w = riveras();
    let mut once = ev("EK-once", "Dentist", "2026-12-09T09:00", "2026-12-09T10:00");
    once.occurrence_starts = Some(vec!["2026-12-09T09:00".into()]);
    assert!(matches!(
        refused(&mut w, SAM, &family(vec![once])),
        CoreError::BadReading(ReadingProblem::BadOccurrence { .. })
    ));
    let mut wrong_form = piano();
    wrong_form.occurrence_starts = Some(vec!["2026-12-01".into()]);
    assert!(matches!(
        refused(&mut w, SAM, &family(vec![wrong_form])),
        CoreError::BadReading(ReadingProblem::BadOccurrence { .. })
    ));
    let mut flood = piano();
    flood.occurrence_starts = Some(vec![
        "2026-12-01T22:00:00.000Z".into();
        MAX_OCCURRENCE_STARTS + 1
    ]);
    assert!(matches!(
        refused(&mut w, SAM, &family(vec![flood])),
        CoreError::BadReading(ReadingProblem::TooManyOccurrences)
    ));
    // Listing the same start twice is harmless.
    let mut twice = piano();
    twice.occurrence_starts = Some([tuesdays(), tuesdays()].concat());
    take(&mut w, SAM, &family(vec![twice]));
    assert!(changes(&w, SAM).is_empty());
}

#[test]
fn a_skipped_occurrence_across_the_parts_of_a_pass() {
    let mut w = riveras();
    let p = piano();
    let part = |n: &str, last: bool, starts: Vec<String>| {
        let mut e = p.clone();
        e.occurrence_starts = Some(starts);
        let mut r = family(vec![e]);
        r.part = Some(crate::calendar::ReadPart {
            pass: n.into(),
            last,
        });
        r
    };
    let all = tuesdays();
    take(&mut w, SAM, &part("one", false, all[..5].to_vec()));
    take(&mut w, SAM, &part("one", true, all[5..].to_vec()));
    assert!(
        changes(&w, SAM).is_empty(),
        "December in one part, January in the other: nothing skipped"
    );
    take(&mut w, SAM, &part("two", false, all[..5].to_vec()));
    take(&mut w, SAM, &part("two", true, all[6..].to_vec()));
    assert_eq!(
        changes(&w, SAM),
        [("2027-01-05T16:00".to_owned(), "skipped".to_owned())]
    );
    // A part that doesn't list them leaves the pass judging nothing about skips.
    let mut silent = family(vec![p.clone()]);
    silent.part = Some(crate::calendar::ReadPart {
        pass: "three".into(),
        last: false,
    });
    take(&mut w, SAM, &silent);
    take(&mut w, SAM, &part("three", true, all.clone()));
    assert_eq!(
        changes(&w, SAM),
        [("2027-01-05T16:00".to_owned(), "skipped".to_owned())]
    );
}
