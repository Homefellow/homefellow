//! Skipped occurrences judged by exact moments (from the review of K1: its s1, s2, s4 and s5, and a breakage
//! that survived): a phone's listing of what it returned is compared moment by moment; an occurrence in an hour
//! the clocks skip is never "skipped"; and a list that's empty, holds a start the pattern doesn't make, or is
//! past the bound judges nothing and says so.

use homefellow_protocol::{Kind, Moment};

use super::calendar::{cal, ev, ev_in, reading, take, SAM};
use super::harness::{jo, sam, t, World};
use crate::agenda::AgendaOptions;
use crate::calendar::{CalendarReading, ReadEvent, SkipsWhy};
use crate::Write;

/// The Riveras in Chicago.
fn chicago() -> World {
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
    w
}

/// December 2026 to March 2027 as a phone in Chicago reads it.
fn winter(events: Vec<ReadEvent>) -> CalendarReading {
    reading(
        cal("EK-family", "Family"),
        "2026-12-01",
        "2027-03-31",
        events,
    )
}

fn skipped(w: &World) -> Vec<String> {
    let mut v: Vec<String> = w.devices[SAM]
        .store
        .rows("event_change", false)
        .unwrap()
        .iter()
        .filter(|r| r.get("what") == &t("skipped"))
        .map(|r| r.get("original_start").as_text().unwrap().to_owned())
        .collect();
    v.sort();
    v
}

fn agenda_count(w: &World, from: &str, to: &str) -> usize {
    w.devices[SAM]
        .store
        .agenda(
            Moment::parse(from).unwrap(),
            Moment::parse(to).unwrap(),
            &AgendaOptions::default(),
        )
        .unwrap()
        .items
        .len()
}

/// Daily at 2:30 am in Chicago from March 10 to 19, 2027: on the 14th the clocks skip from 2:00 to 3:00.
fn night_feed(listed: Vec<String>) -> ReadEvent {
    let mut e = ev(
        "EK-night",
        "Night feed",
        "2027-03-10T02:30",
        "2027-03-10T03:00",
    );
    e.repeats = Some("FREQ=DAILY;UNTIL=20270320T000000Z".into());
    e.occurrence_starts = Some(listed);
    e
}

fn night_moments(march_14: &str) -> Vec<String> {
    (10..20)
        .map(|d| match d {
            14 => march_14.to_owned(),
            d if d < 14 => format!("2027-03-{d:02}T08:30:00.000Z"),
            d => format!("2027-03-{d:02}T07:30:00.000Z"),
        })
        .collect()
}

#[test]
fn an_occurrence_in_the_hour_the_clocks_skip_is_never_skipped() {
    // The phone puts March 14's at 3:30 daylight time (08:30Z), as this core does: nothing skipped.
    let mut w = chicago();
    let r = take(
        &mut w,
        SAM,
        &winter(vec![night_feed(night_moments("2027-03-14T08:30:00.000Z"))]),
    );
    assert!(r.skips_not_judged.is_empty());
    assert!(skipped(&w).is_empty());
    // A phone that puts it an hour earlier still doesn't make it skipped, and it stays on the agenda.
    let r = take(
        &mut w,
        SAM,
        &winter(vec![night_feed(night_moments("2027-03-14T07:30:00.000Z"))]),
    );
    assert!(r.skips_not_judged.is_empty());
    assert!(skipped(&w).is_empty());
    assert_eq!(
        agenda_count(&w, "2027-03-13T06:00:00.000Z", "2027-03-16T05:00:00.000Z"),
        3
    );
    // Left out of the list altogether, it still isn't judged: the phone and the core may place it differently.
    let mut without = night_moments("x");
    without.retain(|s| s != "x");
    take(&mut w, SAM, &winter(vec![night_feed(without.clone())]));
    assert!(skipped(&w).is_empty());
    // A clear day left out is skipped.
    without.retain(|s| !s.starts_with("2027-03-17"));
    take(&mut w, SAM, &winter(vec![night_feed(without)]));
    assert_eq!(skipped(&w), ["2027-03-17T02:30"]);
}

/// A London event every week, listed by a phone in Chicago.
fn standup(listed: Vec<String>) -> ReadEvent {
    let mut e = ev_in(
        "EK-london",
        "London standup",
        "2026-12-01T09:00",
        "2026-12-01T09:30",
        "Europe/London",
    );
    e.repeats = Some("FREQ=WEEKLY".into());
    e.occurrence_starts = Some(listed);
    e
}

/// The Tuesdays from December 1 to March 30 at the given hour UTC; London's clocks go forward on March 28,
/// so the last is an hour earlier.
fn tuesdays_at(hour: i64) -> Vec<String> {
    let first = Moment::parse("2026-12-01T00:00:00.000Z")
        .unwrap()
        .as_millis()
        + hour * 3_600_000;
    (0..18)
        .map(|w| {
            Moment::from_millis(first + w * 7 * 86_400_000 - if w == 17 { 3_600_000 } else { 0 })
                .unwrap()
                .to_text()
        })
        .collect()
}

#[test]
fn a_listing_compared_by_moments_and_one_in_another_form_judges_nothing() {
    let mut w = chicago();
    // Listed by its exact moments: nothing skipped, whatever zone the phone is in.
    let r = take(&mut w, SAM, &winter(vec![standup(tuesdays_at(9))]));
    assert!(r.skips_not_judged.is_empty() && skipped(&w).is_empty());
    // Listed at the wrong moments (the phone's wall time taken as UTC): not the pattern's starts, so nothing is
    // judged, and it says so.
    let r = take(&mut w, SAM, &winter(vec![standup(tuesdays_at(3))]));
    assert_eq!(
        r.skips_not_judged.iter().map(|s| s.why).collect::<Vec<_>>(),
        [SkipsWhy::StartNotInPattern]
    );
    assert!(skipped(&w).is_empty());
    assert_eq!(
        agenda_count(&w, "2026-12-01T06:00:00.000Z", "2027-04-01T05:00:00.000Z"),
        18
    );
    // A listing in the event's wall form isn't a moment: the reading is refused whole.
    let mut e = standup(vec![]);
    e.occurrence_starts = Some(vec!["2026-12-01T09:00".into()]);
    assert!(w
        .store(SAM)
        .take_calendar_reading(&winter(vec![e]), &Default::default())
        .is_err());
}

#[test]
fn an_empty_list_for_a_returned_series_judges_nothing() {
    let mut w = chicago();
    let r = take(&mut w, SAM, &winter(vec![standup(vec![])]));
    assert_eq!(
        r.skips_not_judged.iter().map(|s| s.why).collect::<Vec<_>>(),
        [SkipsWhy::EmptyList]
    );
    assert!(skipped(&w).is_empty());
}

#[test]
fn a_series_past_the_bound_judges_nothing_and_says_so() {
    let mut w = chicago();
    // A count that runs from the year 100: too much work to know which of its days are in the range.
    let mut e = ev("EK-old", "Old", "0100-01-01T09:00", "0100-01-01T10:00");
    e.starts_at = "0100-01-01T15:00:00.000Z".into();
    e.ends_at = "0100-01-01T16:00:00.000Z".into();
    e.repeats = Some("FREQ=DAILY;COUNT=4000000000".into());
    e.occurrence_starts = Some(vec!["2026-12-02T15:00:00.000Z".into()]);
    let r = take(&mut w, SAM, &winter(vec![e]));
    assert_eq!(
        r.skips_not_judged.iter().map(|s| s.why).collect::<Vec<_>>(),
        [SkipsWhy::TooMuchWork]
    );
    assert!(skipped(&w).is_empty());
}

#[test]
fn an_occurrence_only_partly_inside_the_range_is_never_skipped() {
    let mut w = chicago();
    // Every night 11:30 pm to 12:30 am: the one on November 30 runs into the range's start. The phone lists
    // only what's wholly inside.
    let mut e = ev("EK-late", "Late", "2026-11-20T23:30", "2026-11-21T00:30");
    e.starts_at = "2026-11-21T05:30:00.000Z".into();
    e.ends_at = "2026-11-21T06:30:00.000Z".into();
    e.repeats = Some("FREQ=DAILY".into());
    let z = crate::repeats::zone("America/Chicago").unwrap();
    let (from, to) = (
        Moment::parse("2026-12-01T06:00:00.000Z")
            .unwrap()
            .as_millis(),
        Moment::parse("2027-04-01T06:00:00.000Z")
            .unwrap()
            .as_millis(),
    );
    let all = crate::repeats::occurrences(
        &homefellow_protocol::EventTime {
            starts: Some(homefellow_protocol::EventStart::parse("2026-11-20T23:30").unwrap()),
            ends: Some(homefellow_protocol::EventStart::parse("2026-11-21T00:30").unwrap()),
            all_day: Some(false),
            time_zone: Some("America/Chicago".into()),
            repeats: Some("FREQ=DAILY".into()),
        },
        &z,
        &[],
        from,
        to,
        1000,
    );
    let inside: Vec<String> = all
        .occurrences
        .iter()
        .filter(|o| o.starts_at >= from && o.ends_at <= to)
        .map(|o| Moment::from_millis(o.starts_at).unwrap().to_text())
        .collect();
    assert_eq!(
        all.occurrences.len(),
        inside.len() + 1,
        "November 30's runs into the start"
    );
    e.occurrence_starts = Some(inside);
    let r = take(&mut w, SAM, &winter(vec![e]));
    assert!(r.skips_not_judged.is_empty());
    assert!(skipped(&w).is_empty(), "{:?}", skipped(&w));
}
