//! Known answers for repeats: the dates written out by hand for each pattern, daylight-saving changes in three
//! zones, the awkward ends of months, counts and ends, skipped and moved occurrences, and hostile patterns.

use std::time::Instant;

use homefellow_protocol::{EventStart, EventTime, Moment};

use super::*;

fn ms(text: &str) -> i64 {
    Moment::parse(text).unwrap().as_millis()
}

fn time(starts: &str, ends: &str, zone: &str, repeats: Option<&str>) -> EventTime {
    EventTime {
        starts: Some(EventStart::parse(starts).unwrap()),
        ends: Some(EventStart::parse(ends).unwrap()),
        all_day: Some(!starts.contains('T')),
        time_zone: Some(zone.into()),
        repeats: repeats.map(str::to_owned),
    }
}

/// The occurrences between two moments, as the time each starts on the wall.
fn walls(t: &EventTime, from: &str, to: &str) -> Vec<String> {
    worked(t, from, to, &[])
        .occurrences
        .iter()
        .map(|o| o.starts.to_text())
        .collect()
}

fn worked(t: &EventTime, from: &str, to: &str, changes: &[OccurrenceChange]) -> Worked {
    let z = zone(t.time_zone.as_deref().unwrap()).unwrap();
    occurrences(t, &z, changes, ms(from), ms(to), 10_000)
}

/// The occurrences as the exact moments each starts.
fn moments(t: &EventTime, from: &str, to: &str) -> Vec<String> {
    worked(t, from, to, &[])
        .occurrences
        .iter()
        .map(|o| Moment::from_millis(o.starts_at).unwrap().to_text())
        .collect()
}

fn days(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn days_and_weekdays_agree_with_the_calendar() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(civil_from_days(days_from_civil(2028, 2, 29)), (2028, 2, 29));
    assert_eq!(civil_from_days(days_from_civil(0, 1, 1)), (0, 1, 1));
    assert_eq!(
        civil_from_days(days_from_civil(9999, 12, 31)),
        (9999, 12, 31)
    );
    // 2027-01-04 is a Monday, 2026-12-25 a Friday.
    assert_eq!(weekday(days_from_civil(2027, 1, 4)), 0);
    assert_eq!(weekday(days_from_civil(2026, 12, 25)), 4);
    for z in [days_from_civil(0, 1, 1), -1, 0, 1, 20_000, max_day()] {
        let (y, m, d) = civil_from_days(z);
        assert_eq!(days_from_civil(y, m, d), z);
    }
}

#[test]
fn weekly_at_five_stays_at_five_across_both_changes_of_clocks_in_chicago() {
    let t = time(
        "2027-03-02T17:00",
        "2027-03-02T18:00",
        "America/Chicago",
        Some("FREQ=WEEKLY;BYDAY=TU"),
    );
    assert_eq!(
        walls(&t, "2027-03-01T00:00:00.000Z", "2027-03-24T00:00:00.000Z"),
        days(&[
            "2027-03-02T17:00",
            "2027-03-09T17:00",
            "2027-03-16T17:00",
            "2027-03-23T17:00"
        ])
    );
    // Central standard time is six hours behind, daylight time five: the clocks change on March 14.
    assert_eq!(
        moments(&t, "2027-03-01T00:00:00.000Z", "2027-03-24T00:00:00.000Z"),
        days(&[
            "2027-03-02T23:00:00.000Z",
            "2027-03-09T23:00:00.000Z",
            "2027-03-16T22:00:00.000Z",
            "2027-03-23T22:00:00.000Z"
        ])
    );
    // And back on November 7.
    assert_eq!(
        moments(&t, "2027-11-01T00:00:00.000Z", "2027-11-10T00:00:00.000Z"),
        days(&["2027-11-02T22:00:00.000Z", "2027-11-09T23:00:00.000Z"])
    );
    let w = worked(
        &t,
        "2027-11-09T00:00:00.000Z",
        "2027-11-10T00:00:00.000Z",
        &[],
    );
    assert_eq!(w.occurrences[0].ends.to_text(), "2027-11-09T18:00");
    assert_eq!(
        w.occurrences[0].ends_at - w.occurrences[0].starts_at,
        3_600_000
    );
    assert!(w.repeats && w.problem.is_none());
}

#[test]
fn a_time_skipped_or_repeated_by_the_clocks_in_london_takes_rfc_5545s_answer() {
    let t = time(
        "2027-03-26T01:30",
        "2027-03-26T02:00",
        "Europe/London",
        Some("FREQ=DAILY"),
    );
    // 01:30 doesn't happen on March 28; it's taken as 02:30 summer time, the same moment as 01:30 GMT.
    assert_eq!(
        moments(&t, "2027-03-26T00:00:00.000Z", "2027-03-30T00:00:00.000Z"),
        days(&[
            "2027-03-26T01:30:00.000Z",
            "2027-03-27T01:30:00.000Z",
            "2027-03-28T01:30:00.000Z",
            "2027-03-29T00:30:00.000Z"
        ])
    );
    assert_eq!(
        walls(&t, "2027-03-28T00:00:00.000Z", "2027-03-28T12:00:00.000Z"),
        days(&["2027-03-28T01:30"])
    );
    // 01:30 happens twice on October 31: the first, still summer time.
    assert_eq!(
        moments(&t, "2027-10-30T00:00:00.000Z", "2027-11-02T00:00:00.000Z"),
        days(&[
            "2027-10-30T00:30:00.000Z",
            "2027-10-31T00:30:00.000Z",
            "2027-11-01T01:30:00.000Z"
        ])
    );
}

#[test]
fn sundays_in_sydney_keep_their_time_when_summer_time_ends() {
    let t = time(
        "2027-03-28T09:00",
        "2027-03-28T10:30",
        "Australia/Sydney",
        Some("FREQ=WEEKLY"),
    );
    assert_eq!(
        moments(&t, "2027-03-27T00:00:00.000Z", "2027-04-12T00:00:00.000Z"),
        days(&[
            "2027-03-27T22:00:00.000Z",
            "2027-04-03T23:00:00.000Z",
            "2027-04-10T23:00:00.000Z"
        ])
    );
}

#[test]
fn monthly_on_the_31st_skips_months_without_one() {
    let t = time(
        "2027-01-31T08:00",
        "2027-01-31T09:00",
        "UTC",
        Some("FREQ=MONTHLY"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2028-01-01T00:00:00.000Z"),
        days(&[
            "2027-01-31T08:00",
            "2027-03-31T08:00",
            "2027-05-31T08:00",
            "2027-07-31T08:00",
            "2027-08-31T08:00",
            "2027-10-31T08:00",
            "2027-12-31T08:00"
        ])
    );
}

#[test]
fn the_last_day_of_each_month_finds_february_29_in_a_leap_year() {
    let t = time(
        "2027-11-30",
        "2027-12-01",
        "UTC",
        Some("FREQ=MONTHLY;BYMONTHDAY=-1"),
    );
    assert_eq!(
        walls(&t, "2027-11-01T00:00:00.000Z", "2028-04-01T00:00:00.000Z"),
        days(&[
            "2027-11-30",
            "2027-12-31",
            "2028-01-31",
            "2028-02-29",
            "2028-03-31"
        ])
    );
}

#[test]
fn a_leap_day_repeats_only_in_leap_years_and_the_last_of_february_every_year() {
    let t = time("2024-02-29", "2024-03-01", "UTC", Some("FREQ=YEARLY"));
    assert_eq!(
        walls(&t, "2024-01-01T00:00:00.000Z", "2033-01-01T00:00:00.000Z"),
        days(&["2024-02-29", "2028-02-29", "2032-02-29"])
    );
    let t = time(
        "2024-02-29",
        "2024-03-01",
        "UTC",
        Some("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1"),
    );
    assert_eq!(
        walls(&t, "2024-01-01T00:00:00.000Z", "2029-01-01T00:00:00.000Z"),
        days(&[
            "2024-02-29",
            "2025-02-28",
            "2026-02-28",
            "2027-02-28",
            "2028-02-29"
        ])
    );
}

#[test]
fn monthly_by_weekday_second_tuesday_and_last_friday() {
    let t = time(
        "2027-01-12T19:00",
        "2027-01-12T20:00",
        "America/Chicago",
        Some("FREQ=MONTHLY;BYDAY=2TU"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2027-05-01T00:00:00.000Z"),
        days(&[
            "2027-01-12T19:00",
            "2027-02-09T19:00",
            "2027-03-09T19:00",
            "2027-04-13T19:00"
        ])
    );
    let t = time(
        "2027-01-29",
        "2027-01-30",
        "America/Chicago",
        Some("FREQ=MONTHLY;BYDAY=-1FR"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T06:00:00.000Z", "2027-05-01T05:00:00.000Z"),
        days(&["2027-01-29", "2027-02-26", "2027-03-26", "2027-04-30"])
    );
}

#[test]
fn the_last_weekday_of_each_month_by_set_position() {
    let t = time(
        "2027-01-29T12:00",
        "2027-01-29T13:00",
        "UTC",
        Some("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2027-05-01T00:00:00.000Z"),
        days(&[
            "2027-01-29T12:00",
            "2027-02-26T12:00",
            "2027-03-31T12:00",
            "2027-04-30T12:00"
        ])
    );
}

#[test]
fn every_other_week_on_two_days_and_where_the_week_starts() {
    let t = time(
        "2027-01-04T16:00",
        "2027-01-04T17:00",
        "UTC",
        Some("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2027-02-05T00:00:00.000Z"),
        days(&[
            "2027-01-04T16:00",
            "2027-01-06T16:00",
            "2027-01-18T16:00",
            "2027-01-20T16:00",
            "2027-02-01T16:00",
            "2027-02-03T16:00"
        ])
    );
    // RFC 5545's own example: the week's first day changes which Sundays are in.
    let t = time(
        "1997-08-05T09:00",
        "1997-08-05T10:00",
        "UTC",
        Some("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO"),
    );
    assert_eq!(
        walls(&t, "1997-08-01T00:00:00.000Z", "1997-10-01T00:00:00.000Z"),
        days(&[
            "1997-08-05T09:00",
            "1997-08-10T09:00",
            "1997-08-19T09:00",
            "1997-08-24T09:00"
        ])
    );
    let t = time(
        "1997-08-05T09:00",
        "1997-08-05T10:00",
        "UTC",
        Some("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU"),
    );
    assert_eq!(
        walls(&t, "1997-08-01T00:00:00.000Z", "1997-10-01T00:00:00.000Z"),
        days(&[
            "1997-08-05T09:00",
            "1997-08-17T09:00",
            "1997-08-19T09:00",
            "1997-08-31T09:00"
        ])
    );
}

#[test]
fn counts_and_end_dates_end_it() {
    let t = time(
        "2027-01-01T07:00",
        "2027-01-01T07:30",
        "UTC",
        Some("FREQ=DAILY;COUNT=3"),
    );
    assert_eq!(
        walls(&t, "2026-12-01T00:00:00.000Z", "2027-02-01T00:00:00.000Z"),
        days(&["2027-01-01T07:00", "2027-01-02T07:00", "2027-01-03T07:00"])
    );
    // A count is counted from the first occurrence even when the range starts later.
    assert_eq!(
        walls(&t, "2027-01-03T00:00:00.000Z", "2027-02-01T00:00:00.000Z"),
        days(&["2027-01-03T07:00"])
    );
    // UNTIL is inclusive: 09:00 in Chicago on January 25 is 15:00 UTC.
    let t = time(
        "2027-01-04T09:00",
        "2027-01-04T10:00",
        "America/Chicago",
        Some("FREQ=WEEKLY;UNTIL=20270125T150000Z"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2027-03-01T00:00:00.000Z"),
        days(&[
            "2027-01-04T09:00",
            "2027-01-11T09:00",
            "2027-01-18T09:00",
            "2027-01-25T09:00"
        ])
    );
    let t = time(
        "2027-01-04T09:00",
        "2027-01-04T10:00",
        "America/Chicago",
        Some("FREQ=WEEKLY;UNTIL=20270125T145959Z"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2027-03-01T00:00:00.000Z").len(),
        3
    );
    let t = time(
        "2027-01-04",
        "2027-01-05",
        "America/Chicago",
        Some("FREQ=WEEKLY;UNTIL=20270118"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2027-03-01T00:00:00.000Z"),
        days(&["2027-01-04", "2027-01-11", "2027-01-18"])
    );
}

#[test]
fn yearly_on_the_fourth_thursday_of_november() {
    let t = time(
        "2026-11-26",
        "2026-11-27",
        "America/Chicago",
        Some("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH"),
    );
    assert_eq!(
        walls(&t, "2026-01-01T00:00:00.000Z", "2029-01-01T00:00:00.000Z"),
        days(&["2026-11-26", "2027-11-25", "2028-11-23"])
    );
}

#[test]
fn every_third_day_from_years_ago_lands_on_the_right_days() {
    // 2020-01-01 plus a multiple of three: 2027-01-01 is day 2557, so 2027-01-02 (2558) is not, 2027-01-03 is.
    let t = time(
        "2020-01-01T06:00",
        "2020-01-01T06:15",
        "UTC",
        Some("FREQ=DAILY;INTERVAL=3"),
    );
    assert_eq!(
        walls(&t, "2027-01-01T00:00:00.000Z", "2027-01-10T00:00:00.000Z"),
        days(&["2027-01-03T06:00", "2027-01-06T06:00", "2027-01-09T06:00"])
    );
}

#[test]
fn an_all_day_birthday_from_years_ago() {
    let t = time(
        "2018-05-09",
        "2018-05-10",
        "America/Chicago",
        Some("FREQ=YEARLY"),
    );
    let w = worked(
        &t,
        "2027-01-01T00:00:00.000Z",
        "2028-01-01T00:00:00.000Z",
        &[],
    );
    assert_eq!(w.occurrences.len(), 1);
    let o = &w.occurrences[0];
    assert_eq!(
        (
            o.starts.to_text(),
            o.ends.to_text(),
            o.original_start.to_text()
        ),
        (
            "2027-05-09".into(),
            "2027-05-10".into(),
            "2027-05-09".into()
        )
    );
    // Midnight in Chicago in May is 05:00 UTC.
    assert_eq!(
        Moment::from_millis(o.starts_at).unwrap().to_text(),
        "2027-05-09T05:00:00.000Z"
    );
    assert_eq!(o.ends_at - o.starts_at, 86_400_000);
}

#[test]
fn skipped_and_moved_occurrences() {
    let t = time(
        "2027-01-05T17:00",
        "2027-01-05T18:00",
        "America/Chicago",
        Some("FREQ=WEEKLY;BYDAY=TU"),
    );
    let skip = OccurrenceChange {
        original_start: EventStart::parse("2027-01-12T17:00").unwrap(),
        skipped: true,
        time: None,
        title: None,
        place: None,
        notes: Default::default(),
    };
    let moved = OccurrenceChange {
        original_start: EventStart::parse("2027-01-19T17:00").unwrap(),
        skipped: false,
        time: Some((
            EventStart::parse("2027-01-20T17:30").unwrap(),
            EventStart::parse("2027-01-20T18:30").unwrap(),
        )),
        title: None,
        place: Some("Field 3".into()),
        notes: Default::default(),
    };
    let renamed = OccurrenceChange {
        original_start: EventStart::parse("2027-01-26T17:00").unwrap(),
        skipped: false,
        time: None,
        title: Some("Soccer: picture day".into()),
        place: None,
        notes: Default::default(),
    };
    let w = worked(
        &t,
        "2027-01-01T00:00:00.000Z",
        "2027-02-01T00:00:00.000Z",
        &[skip, moved.clone(), renamed],
    );
    type Got = (String, String, bool, Option<String>, Option<String>);
    let got: Vec<Got> = w
        .occurrences
        .iter()
        .map(|o| {
            (
                o.original_start.to_text(),
                o.starts.to_text(),
                o.moved,
                o.title.clone(),
                o.place.clone(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "2027-01-05T17:00".into(),
                "2027-01-05T17:00".into(),
                false,
                None,
                None
            ),
            (
                "2027-01-19T17:00".into(),
                "2027-01-20T17:30".into(),
                true,
                None,
                Some("Field 3".into())
            ),
            (
                "2027-01-26T17:00".into(),
                "2027-01-26T17:00".into(),
                false,
                Some("Soccer: picture day".into()),
                None
            ),
        ]
    );
    // Moved from outside the range into it: found by its new time.
    let back = OccurrenceChange {
        original_start: EventStart::parse("2027-02-02T17:00").unwrap(),
        skipped: false,
        time: Some((
            EventStart::parse("2027-01-31T10:00").unwrap(),
            EventStart::parse("2027-01-31T11:00").unwrap(),
        )),
        title: None,
        place: None,
        notes: Default::default(),
    };
    let w = worked(
        &t,
        "2027-01-30T00:00:00.000Z",
        "2027-02-01T00:00:00.000Z",
        std::slice::from_ref(&back),
    );
    assert_eq!(
        w.occurrences
            .iter()
            .map(|o| o.starts.to_text())
            .collect::<Vec<_>>(),
        ["2027-01-31T10:00"]
    );
    // A change for a time that isn't one of the series' does nothing.
    let stray = OccurrenceChange {
        original_start: EventStart::parse("2027-02-03T17:00").unwrap(),
        ..back
    };
    assert!(worked(
        &t,
        "2027-01-30T00:00:00.000Z",
        "2027-02-01T00:00:00.000Z",
        &[stray]
    )
    .occurrences
    .is_empty());
}

#[test]
fn a_pattern_not_understood_still_shows_the_first_occurrence() {
    for (pattern, problem) in [
        (
            "FREQ=HOURLY",
            PatternProblem::NotSupported {
                part: "FREQ=HOURLY".into(),
            },
        ),
        (
            "FREQ=YEARLY;BYWEEKNO=20",
            PatternProblem::NotSupported {
                part: "BYWEEKNO".into(),
            },
        ),
        (
            "FREQ=WEEKLY;BYDAY=2TU",
            PatternProblem::NotSupported {
                part: "BYDAY".into(),
            },
        ),
        (
            "FREQ=DAILY;COUNT=2;UNTIL=20270101",
            PatternProblem::CountAndUntil,
        ),
        ("BYDAY=TU", PatternProblem::NoFrequency),
        (
            "FREQ=DAILY;INTERVAL=0",
            PatternProblem::BadValue {
                part: "INTERVAL".into(),
            },
        ),
        (
            "FREQ=DAILY;FREQ=DAILY",
            PatternProblem::BadValue {
                part: "FREQ".into(),
            },
        ),
        (
            "FREQ=MONTHLY;BYMONTHDAY=32",
            PatternProblem::BadValue {
                part: "BYMONTHDAY".into(),
            },
        ),
        (
            "FREQ=DAILY;BYSETPOS=1",
            PatternProblem::BadValue {
                part: "BYSETPOS".into(),
            },
        ),
        ("every tuesday", PatternProblem::Unreadable),
        ("", PatternProblem::Unreadable),
    ] {
        assert_eq!(Pattern::parse(pattern), Err(problem.clone()), "{pattern}");
        let t = time("2027-01-05T17:00", "2027-01-05T18:00", "UTC", Some(pattern));
        let w = worked(
            &t,
            "2027-01-01T00:00:00.000Z",
            "2027-03-01T00:00:00.000Z",
            &[],
        );
        assert_eq!(
            w.occurrences
                .iter()
                .map(|o| o.starts.to_text())
                .collect::<Vec<_>>(),
            ["2027-01-05T17:00"],
            "{pattern}"
        );
        assert_eq!(
            w.problem,
            Some(RepeatProblem::PatternNotUnderstood { problem }),
            "{pattern}"
        );
    }
    // Lower case and an `RRULE:` in front are read.
    assert!(Pattern::parse("rrule:freq=weekly;byday=tu").is_ok());
}

#[test]
fn hostile_patterns_are_bounded_in_time_and_memory() {
    let started = Instant::now();
    // A count of four billion, every day from the year 100: it can't count that far, and says so.
    let t = time(
        "0100-01-01T09:00",
        "0100-01-01T10:00",
        "UTC",
        Some("FREQ=DAILY;COUNT=4000000000"),
    );
    let w = worked(
        &t,
        "2027-01-01T00:00:00.000Z",
        "2027-02-01T00:00:00.000Z",
        &[],
    );
    assert!(w.occurrences.is_empty());
    assert_eq!(w.problem, Some(RepeatProblem::TooMuchWork));
    // A pattern that never matches (February 30), over a range of centuries.
    let t = time(
        "2027-01-01T09:00",
        "2027-01-01T10:00",
        "UTC",
        Some("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30"),
    );
    let w = worked(
        &t,
        "0001-01-01T00:00:00.000Z",
        "9999-12-31T00:00:00.000Z",
        &[],
    );
    assert_eq!(w.occurrences.len(), 1);
    // Every day for eight thousand years: no more than the limit, and it says there were more.
    let t = time(
        "2000-01-01T09:00",
        "2000-01-01T10:00",
        "UTC",
        Some("FREQ=DAILY"),
    );
    let z = zone("UTC").unwrap();
    let w = occurrences(
        &t,
        &z,
        &[],
        ms("2000-01-01T00:00:00.000Z"),
        ms("9999-12-31T00:00:00.000Z"),
        1000,
    );
    assert_eq!(
        (w.occurrences.len(), w.problem),
        (1000, Some(RepeatProblem::TooMany))
    );
    // The year 9999 is the end of time: a yearly pattern stops there.
    let t = time("9998-06-01", "9998-06-02", "UTC", Some("FREQ=YEARLY"));
    assert_eq!(
        walls(&t, "9990-01-01T00:00:00.000Z", "9999-12-31T23:59:59.999Z"),
        days(&["9998-06-01", "9999-06-01"])
    );
    // Absurd lists and lengths are refused, never worked through.
    let long = format!("FREQ=DAILY;BYMONTH={}", vec!["1"; 600].join(","));
    assert_eq!(Pattern::parse(&long), Err(PatternProblem::Unreadable));
    let many = format!(
        "FREQ=YEARLY;BYYEARDAY={}",
        (1..=366)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    assert_eq!(
        Pattern::parse(&many),
        Err(PatternProblem::Unreadable),
        "longer than a pattern may be"
    );
    assert_eq!(
        Pattern::parse("FREQ=DAILY;INTERVAL=99999999999999999999"),
        Err(PatternProblem::BadValue {
            part: "INTERVAL".into()
        })
    );
    assert_eq!(
        Pattern::parse("FREQ=YEARLY;BYDAY=-99MO"),
        Err(PatternProblem::BadValue {
            part: "BYDAY".into()
        })
    );
    assert_eq!(
        Pattern::parse("FREQ=WEEKLY;BYDAY=ÜX"),
        Err(PatternProblem::Unreadable)
    );
    assert_eq!(
        Pattern::parse("FREQ=YEARLY;UNTIL=99999999T999999Z"),
        Err(PatternProblem::BadValue {
            part: "UNTIL".into()
        })
    );
    // Every possible yearly day with a set position: each year looks at its days once.
    let t = time(
        "2027-01-01T09:00",
        "2027-01-01T10:00",
        "UTC",
        Some("FREQ=YEARLY;BYMONTH=1,2,3,4,5,6,7,8,9,10,11,12;BYSETPOS=-1,1;COUNT=100000"),
    );
    let w = worked(
        &t,
        "2500-01-01T00:00:00.000Z",
        "2500-02-01T00:00:00.000Z",
        &[],
    );
    assert_eq!(w.occurrences.len(), 1, "January 1, 2500");
    assert!(
        started.elapsed().as_millis() < 2000,
        "took {:?}",
        started.elapsed()
    );
}

#[test]
fn an_event_with_a_zone_the_database_lacks_or_no_start_is_handled_by_its_caller() {
    assert!(zone("Mars/Olympus_Mons").is_none());
    assert!(zone("America/Chicago").is_some());
    let t = EventTime {
        starts: None,
        ends: None,
        all_day: Some(false),
        time_zone: None,
        repeats: Some("FREQ=DAILY".into()),
    };
    assert!(occurrences(
        &t,
        &TimeZone::UTC,
        &[],
        0,
        ms("2030-01-01T00:00:00.000Z"),
        10
    )
    .occurrences
    .is_empty());
}

#[test]
fn whether_a_time_is_one_of_the_series() {
    let t = time(
        "2027-01-05T17:00",
        "2027-01-05T18:00",
        "America/Chicago",
        Some("FREQ=WEEKLY;BYDAY=TU"),
    );
    let z = zone("America/Chicago").unwrap();
    assert_eq!(
        is_original_start(&t, &z, EventStart::parse("2027-03-16T17:00").unwrap()),
        Some(true)
    );
    assert_eq!(
        is_original_start(&t, &z, EventStart::parse("2027-03-17T17:00").unwrap()),
        Some(false)
    );
    assert_eq!(
        is_original_start(&t, &z, EventStart::parse("2027-03-16").unwrap()),
        Some(false)
    );
}

/// Seeded random patterns of every part worked out here, each compared with the `rrule` crate (a port of
/// python-dateutil, run in UTC so only the pattern is compared; zones are the known answers above). Where the
/// two readings differ on purpose they're left out: a first occurrence the pattern doesn't make is one here
/// (as phone calendars show it) and not there, so a count is compared only when the first is one it makes;
/// a `BYDAY` mixing positioned and plain weekdays is read as RFC 5545's list here, as both there; and a set
/// position in a weekly pattern counts in the whole week here, from the first occurrence there.
#[test]
fn patterns_agree_with_an_independent_reading_of_rfc_5545() {
    use rrule::RRuleSet;
    let mut seed: u64 = 0x5eed_cafe;
    let mut next = |n: u64| {
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    };
    let (mut compared, mut with_count) = (0, 0);
    for case in 0..1500 {
        let freq = ["DAILY", "WEEKLY", "MONTHLY", "YEARLY"][next(4) as usize];
        let mut parts = vec![format!("FREQ={freq}")];
        if next(3) == 0 {
            parts.push(format!("INTERVAL={}", 1 + next(3)));
        }
        let wd = |n: u64| WEEKDAYS[n as usize];
        if next(2) == 0 {
            let k = 1 + next(3);
            let days: Vec<String> = (0..k)
                .map(|_| {
                    let pos = if matches!(freq, "MONTHLY" | "YEARLY") && next(3) == 0 {
                        [1i64, 2, 3, -1, -2][next(5) as usize].to_string()
                    } else {
                        String::new()
                    };
                    format!("{pos}{}", wd(next(7)))
                })
                .collect();
            parts.push(format!("BYDAY={}", days.join(",")));
        }
        if freq != "WEEKLY" && next(3) == 0 {
            let days: Vec<String> = (0..1 + next(2))
                .map(|_| [1i64, 15, 28, 29, 30, 31, -1, -2][next(8) as usize].to_string())
                .collect();
            parts.push(format!("BYMONTHDAY={}", days.join(",")));
        }
        if next(3) == 0 {
            let months: Vec<String> = (0..1 + next(3))
                .map(|_| (1 + next(12)).to_string())
                .collect();
            parts.push(format!("BYMONTH={}", months.join(",")));
        }
        if freq == "YEARLY" && next(5) == 0 {
            parts.push(format!(
                "BYYEARDAY={}",
                [1i64, 60, 100, 200, 365, 366, -1, -100][next(8) as usize]
            ));
        }
        if matches!(freq, "MONTHLY" | "YEARLY") && parts.len() > 1 && next(3) == 0 {
            parts.push(format!("BYSETPOS={}", [1i64, 2, -1, -2][next(4) as usize]));
        }
        if freq == "WEEKLY" && next(3) == 0 {
            parts.push(format!("WKST={}", wd(next(7))));
        }
        let start_day = days_from_civil(2020, 1, 1) + next(3650) as i64;
        let (y, m, d) = civil_from_days(start_day);
        let (h, mi) = (next(24), next(4) * 15);
        match next(4) {
            0 => parts.push(format!("COUNT={}", 1 + next(40))),
            1 => {
                let (uy, um, ud) = civil_from_days(start_day + next(900) as i64);
                parts.push(format!("UNTIL={uy:04}{um:02}{ud:02}T235959Z"));
            }
            _ => {}
        }
        let pattern = parts.join(";");
        let Ok(p) = Pattern::parse(&pattern) else {
            continue;
        };
        // A list mixing positioned and plain weekdays is every one of them here (RFC 5545's list); dateutil keeps
        // only days that are both.
        // And dateutil's first week of a weekly pattern starts at the first occurrence, not on the week's first day,
        // which a set position in that week can see.
        if (p.by_day.iter().any(|(n, _)| *n == 0) && p.by_day.iter().any(|(n, _)| *n != 0))
            || (p.frequency == Frequency::Weekly && !p.by_set_pos.is_empty())
        {
            continue;
        }
        let first = format!("{y:04}{m:02}{d:02}T{h:02}{mi:02}00");
        let Ok(set) = format!("DTSTART:{first}Z\nRRULE:{pattern}").parse::<RRuleSet>() else {
            continue;
        };
        let window_end = start_day + 3 * 365;
        let (ey, em, ed) = civil_from_days(window_end);
        let end = format!("{ey:04}{em:02}{ed:02}T000000");
        let t = EventTime {
            starts: Some(
                EventStart::parse(&format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}")).unwrap(),
            ),
            ends: Some(EventStart::parse(&format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}")).unwrap()),
            all_day: Some(false),
            time_zone: Some("UTC".into()),
            repeats: Some(pattern.clone()),
        };
        let w = occurrences(
            &t,
            &TimeZone::UTC,
            &[],
            start_day * MS_PER_DAY,
            window_end * MS_PER_DAY,
            5000,
        );
        assert_eq!(w.problem, None, "case {case}: {pattern}");
        // A pattern that hardly ever matches is the hostile test's; dateutil searches a long way to give up.
        if w.occurrences.len() < 2 {
            continue;
        }
        let theirs: Vec<String> = (&set)
            .into_iter()
            .take(5000)
            .map(|t| t.format("%Y%m%dT%H%M%S").to_string())
            .take_while(|t| !t.starts_with('+') && *t < end)
            .collect();
        if matches!(p.end, End::Count(_)) {
            if theirs.first() != Some(&first) {
                continue;
            }
            with_count += 1;
        }
        let mut ours: Vec<String> = w
            .occurrences
            .iter()
            .map(|o| o.starts.to_text().replace(['-', ':'], "") + "00")
            .collect();
        if theirs.first() != Some(&first) {
            ours.retain(|s| *s != first);
        }
        assert_eq!(ours, theirs, "case {case}: DTSTART {first} {pattern}");
        compared += 1;
    }
    assert!(
        compared > 900 && with_count > 100,
        "compared {compared}, with a count {with_count}"
    );
}

#[test]
fn a_first_occurrence_in_the_skipped_hour_still_gives_the_series_its_length() {
    // 2:30 to 3:00 am on March 14, 2027 in Chicago doesn't exist on the wall; the next days do.
    let t = time(
        "2027-03-14T02:30",
        "2027-03-14T03:00",
        "America/Chicago",
        Some("FREQ=DAILY;COUNT=3"),
    );
    let w = worked(
        &t,
        "2027-03-13T00:00:00.000Z",
        "2027-03-20T00:00:00.000Z",
        &[],
    );
    assert_eq!(w.occurrences.len(), 3);
    assert!(
        w.occurrences
            .iter()
            .all(|o| o.ends_at - o.starts_at == 30 * 60_000),
        "{:?}",
        w.occurrences
    );
    assert_eq!(w.occurrences[1].ends.to_text(), "2027-03-15T03:00");
}

#[test]
fn the_range_includes_its_start_and_not_its_end() {
    let t = time("2027-01-05T09:00", "2027-01-05T10:00", "UTC", None);
    // Ending exactly where the range starts: not in it. Starting exactly where it ends: not in it.
    assert!(walls(&t, "2027-01-05T10:00:00.000Z", "2027-01-06T00:00:00.000Z").is_empty());
    assert!(walls(&t, "2027-01-05T00:00:00.000Z", "2027-01-05T09:00:00.000Z").is_empty());
    assert_eq!(
        walls(&t, "2027-01-05T09:59:59.999Z", "2027-01-06T00:00:00.000Z").len(),
        1
    );
    // No length: in a range that starts at it, not one that ends at it.
    let zero = time("2027-01-05T09:00", "2027-01-05T09:00", "UTC", None);
    assert_eq!(
        walls(
            &zero,
            "2027-01-05T09:00:00.000Z",
            "2027-01-05T10:00:00.000Z"
        )
        .len(),
        1
    );
    assert!(walls(
        &zero,
        "2027-01-05T08:00:00.000Z",
        "2027-01-05T09:00:00.000Z"
    )
    .is_empty());
}

#[test]
fn an_occurrence_moved_in_from_far_outside_the_range_is_found() {
    let t = time(
        "2027-01-05T17:00",
        "2027-01-05T18:00",
        "UTC",
        Some("FREQ=WEEKLY;BYDAY=TU"),
    );
    // March 2's occurrence moved back to January 20: asked for January 19 to 21, it's there.
    let moved = OccurrenceChange {
        original_start: EventStart::parse("2027-03-02T17:00").unwrap(),
        skipped: false,
        time: Some((
            EventStart::parse("2027-01-20T12:00").unwrap(),
            EventStart::parse("2027-01-20T13:00").unwrap(),
        )),
        title: None,
        place: None,
        notes: Default::default(),
    };
    let w = worked(
        &t,
        "2027-01-20T00:00:00.000Z",
        "2027-01-21T00:00:00.000Z",
        std::slice::from_ref(&moved),
    );
    assert_eq!(
        w.occurrences
            .iter()
            .map(|o| (o.original_start.to_text(), o.starts.to_text()))
            .collect::<Vec<_>>(),
        [("2027-03-02T17:00".to_owned(), "2027-01-20T12:00".to_owned())]
    );
}

#[test]
fn a_yearly_event_costs_a_month_not_a_year_in_a_months_range() {
    let t = time(
        "2019-12-10T08:00",
        "2019-12-10T09:00",
        "UTC",
        Some("FREQ=YEARLY"),
    );
    let mut budget = 10_000;
    let w = occurrences_within(
        &t,
        &TimeZone::UTC,
        &[],
        ms("2026-12-01T00:00:00.000Z"),
        ms("2027-01-01T00:00:00.000Z"),
        100,
        &mut budget,
    );
    assert_eq!(w.occurrences.len(), 1);
    assert!(10_000 - budget < 100, "looked at {} days", 10_000 - budget);
}
