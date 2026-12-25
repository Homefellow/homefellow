//! Reading at size: a range of four years read in four parts, with text as long as a reading may carry, every
//! entry small enough for a bundle, what's gone judged once over the whole pass, and the other device ending
//! with the same.

use std::time::Instant;

use homefellow_protocol::{Bundle, DeviceSigningKey, HouseholdId, HouseholdKey, MAX_BUNDLE_BYTES};

use super::calendar::{cal, ev, reading, riveras, take, titles, JO, SAM};
use super::harness::World;
use crate::calendar::{ReadEvent, ReadOccurrence, ReadPart, ReadingTaken, MAX_TEXT};

/// Event `n` of a four-year range: on day `n * 7 % 1460` from 2026-01-01, with a title and place as long as a
/// reading may carry when `long`, in characters JSON writes as six bytes each. Every tenth repeats weekly with
/// `changed` changed or skipped weeks.
fn event(n: usize, long: bool, changed: i64) -> ReadEvent {
    let day = homefellow_protocol::Moment::from_millis(
        1_767_225_600_000 + (n as i64 * 7 % 1460) * 86_400_000,
    )
    .unwrap()
    .to_text()[..10]
        .to_owned();
    let title = if long {
        format!("{n:05}{}", "\u{1}".repeat(MAX_TEXT - 5))
    } else {
        format!("Event {n}")
    };
    let mut e = ev(
        &format!("EK-{n:05}"),
        &title,
        &format!("{day}T09:00"),
        &format!("{day}T10:00"),
    );
    if long {
        e.place = Some("é".repeat(MAX_TEXT / 2));
    }
    if n.is_multiple_of(10) {
        e.repeats = Some("FREQ=WEEKLY;COUNT=150".into());
        let first = homefellow_protocol::Moment::parse(&format!("{day}T09:00:00.000Z"))
            .unwrap()
            .as_millis();
        e.occurrences = (1..=changed)
            .map(|w| {
                let at = homefellow_protocol::Moment::from_millis(first + w * 7 * 86_400_000)
                    .unwrap()
                    .to_text();
                ReadOccurrence {
                    original_start: at[..16].to_owned(),
                    skipped: w % 3 == 0,
                    starts: None,
                    ends: None,
                    title: (w % 3 != 0).then(|| format!("Week {w} {}", "x".repeat(200))),
                    place: None,
                    notes: Default::default(),
                }
            })
            .collect();
    }
    e
}

/// One pass over 2026 to 2029 in four parts of a year each, the events of each year in its part.
fn pass(w: &mut World, name: &str, events: &[ReadEvent]) -> Vec<ReadingTaken> {
    let years = ["2026", "2027", "2028", "2029"];
    let mut out = Vec::new();
    for (i, y) in years.iter().enumerate() {
        let mine: Vec<ReadEvent> = events
            .iter()
            .filter(|e| e.starts.starts_with(y))
            .cloned()
            .collect();
        let mut r = reading(cal("EK-family", "Family"), "2026-01-01", "2029-12-31", mine);
        r.part = Some(ReadPart {
            pass: name.into(),
            last: i == years.len() - 1,
        });
        out.push(take(w, SAM, &r));
    }
    out
}

/// Whether an entry fits a bundle on its own: sealed as one, as a device sends it.
fn fits_a_bundle(e: &homefellow_protocol::Entry) -> bool {
    let key = HouseholdKey::generate(1);
    let signing = DeviceSigningKey::generate();
    Bundle::seal_all(
        HouseholdId::random(),
        std::slice::from_ref(e),
        &key,
        e.device,
        &signing,
    )
    .is_ok_and(|b| b.len() == 1)
        && e.to_canonical_json()
            .is_ok_and(|j| j.len() < MAX_BUNDLE_BYTES)
}

#[test]
fn four_years_in_four_parts_with_the_longest_text_fit_bundles_and_judge_gone_once() {
    let mut w = riveras();
    let events: Vec<ReadEvent> = (0..120).map(|n| event(n, true, 60)).collect();
    let first = pass(&mut w, "one", &events);
    assert!(first[..3].iter().all(|r| !r.judged) && first[3].judged);
    let entries: Vec<_> = first.iter().flat_map(|r| r.entries.clone()).collect();
    assert!(
        entries.len() > 20,
        "split into many entries: {}",
        entries.len()
    );
    // The largest entry, sealed alone as a device sends it, fits a bundle.
    let largest = entries
        .iter()
        .map(|id| w.devices[SAM].store.entry(id).unwrap().unwrap())
        .max_by_key(|e| e.to_canonical_json().map_or(usize::MAX, |j| j.len()))
        .unwrap();
    assert!(
        fits_a_bundle(&largest),
        "an entry of {} changes doesn't fit a bundle",
        largest.changes.len()
    );
    w.sync();
    assert_eq!(titles(&w, JO).len(), 120);
    // Ten events of 2026 deleted: nothing is judged until the last part, then exactly those ten.
    let kept: Vec<ReadEvent> = events
        .iter()
        .filter(|e| !(e.starts.starts_with("2026") && e.source_id.ends_with('1')))
        .cloned()
        .collect();
    let deleted = events.len() - kept.len();
    let second = pass(&mut w, "two", &kept);
    assert!(second[..3].iter().all(|r| r.gone.is_empty()));
    assert_eq!(second[3].gone.len(), deleted);
    w.sync();
    w.assert_converged();
}

/// Six thousand events over four years in four parts, more than one reading may carry: run by hand with
/// `--ignored` to measure. The measured times are in crates/core/README.md.
#[test]
#[ignore]
fn six_thousand_events_over_four_years() {
    let mut w = riveras();
    let events: Vec<ReadEvent> = (0..6000).map(|n| event(n, false, 3)).collect();
    let started = Instant::now();
    pass(&mut w, "one", &events);
    eprintln!("first pass: {:?}", started.elapsed());
    let started = Instant::now();
    let again = pass(&mut w, "two", &events);
    eprintln!(
        "unchanged pass: {:?}, {} entries",
        started.elapsed(),
        again.iter().map(|r| r.entries.len()).sum::<usize>()
    );
    let started = Instant::now();
    w.sync();
    eprintln!("the other device taking it: {:?}", started.elapsed());
    assert_eq!(titles(&w, JO).len(), 6000);
}

/// Three thousand events over four years in one reading (every tenth repeating weekly): run by hand with `--ignored --nocapture` in a release
/// build to measure a first reading and an unchanged one.
#[test]
#[ignore]
fn three_thousand_events_read_and_read_again() {
    let mut w = riveras();
    let events: Vec<ReadEvent> = (0..3000).map(|n| event(n, false, 0)).collect();
    let r = reading(
        cal("EK-family", "Family"),
        "2026-01-01",
        "2029-12-31",
        events.clone(),
    );
    let started = Instant::now();
    take(&mut w, SAM, &r);
    eprintln!(
        "{} events, first reading: {:?}",
        events.len(),
        started.elapsed()
    );
    let started = Instant::now();
    let again = take(&mut w, SAM, &r);
    eprintln!(
        "unchanged reading: {:?}, {} entries",
        started.elapsed(),
        again.entries.len()
    );
}
