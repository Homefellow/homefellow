//! Seed selection and replay for the four long random-history tests.
//! Each worker owns a range. A failure prints immediately, then the
//! remaining seeds still run so the receipt includes every failing case.

use serde_json::json;
use std::env;
use std::fs::File;
use std::io::Write;
use std::ops::{Range, RangeInclusive};
use std::panic::{catch_unwind, RefUnwindSafe};
use std::path::Path;
use std::time::Instant;

fn number(key: &str, default: u64) -> u64 {
    match env::var_os(key) {
        None => default,
        Some(value) => value
            .to_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| panic!("{key} must be an unsigned integer")),
    }
}

fn split(first: u64, count: u64, parts: u64) -> Vec<RangeInclusive<u64>> {
    assert!(count > 0, "RUNS must be positive");
    first
        .checked_add(count - 1)
        .expect("seed range overflows u64");
    assert!(
        (1..=16).contains(&parts) && parts <= count,
        "HF_HISTORY_PARTS must be 1 to min(RUNS, 16)"
    );
    let width = count / parts;
    let extra = count % parts;
    (0..parts)
        .map(|i| {
            let start = first + i * width + i.min(extra);
            let len = width + u64::from(i < extra);
            start..=start + (len - 1)
        })
        .collect()
}

pub fn check(
    test: &str,
    defaults: Range<u64>,
    devices: RangeInclusive<usize>,
    run: impl Fn(u64, usize, usize) -> Result<(), String> + Sync + RefUnwindSafe,
) {
    let first = number("FROM", defaults.start);
    let count = number("RUNS", defaults.end - defaults.start);
    let steps = usize::try_from(number("STEPS", 150)).expect("STEPS too large");
    assert!(steps > 0, "STEPS must be positive");
    let n = usize::try_from(number("DEVICES", *devices.end() as u64)).expect("DEVICES too large");
    assert!(devices.contains(&n), "{test} needs DEVICES in {devices:?}");
    let parts = split(first, count, number("HF_HISTORY_PARTS", 1));
    let check_part = |range: RangeInclusive<u64>| {
        let started = Instant::now();
        let mut failures = Vec::new();
        let mut completed = Vec::new();
        for seed in range {
            let failure = match catch_unwind(|| run(seed, steps, n)) {
                Ok(Ok(())) => {
                    completed.push(seed);
                    continue;
                }
                Ok(Err(e)) => e,
                Err(p) => p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "panicked".to_owned()),
            };
            // Bypass libtest capture so a failing seed is visible while
            // the rest of this history is still being exercised.
            let _ = writeln!(std::io::stderr().lock(),
                "{test} seed {seed} failed after {:?}: {failure}\nFROM={seed} RUNS=1 STEPS={steps} DEVICES={n} HF_HISTORY_PARTS=1 cargo test --locked -p homefellow-sim --test all {test} -- --nocapture", started.elapsed());
            failures.push(json!({"seed":seed,"reason":failure}));
        }
        json!({"passed":completed,"failed":failures,"elapsed_ms":started.elapsed().as_millis()})
    };
    let results = std::thread::scope(|scope| {
        let workers: Vec<_> = parts
            .into_iter()
            .map(|range| scope.spawn(|| check_part(range)))
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect::<Vec<_>>()
    });
    let failed: usize = results
        .iter()
        .map(|r| r["failed"].as_array().unwrap().len())
        .sum();
    let passed: usize = results
        .iter()
        .map(|r| r["passed"].as_array().unwrap().len())
        .sum();
    if let Some(dir) = env::var_os("HF_HISTORY_RECEIPTS") {
        let name = test.replace("::", "-");
        let f = File::create_new(Path::new(&dir).join(format!("{name}.json"))).unwrap();
        serde_json::to_writer(
            f,
            &json!({
                "test": test, "steps":steps, "devices":n, "parts":results,
                "revision":env::var("GITHUB_SHA").ok(),
                "run":env::var("GITHUB_RUN_ID").ok(), "attempt":env::var("GITHUB_RUN_ATTEMPT").ok()
            }),
        )
        .unwrap();
    }
    eprintln!("{test} FROM={first} RUNS={count} STEPS={steps} DEVICES={n} parts={} passed={passed} failed={failed}",results.len());
    assert_eq!(passed as u64, count, "{failed} of {count} failed");
}

#[test]
fn balanced_inclusive_ranges_never_overlap_or_lose_the_tail() {
    for (from, count) in [
        (0, 1),
        (5000, 200),
        (70000, 60),
        (80000, 60),
        (90000, 300),
        (u64::MAX - 6, 7),
    ] {
        let expected: Vec<_> = (0..count).map(|d| from + d).collect();
        for n in 1..=count.min(16) {
            let parts = split(from, count, n);
            assert_eq!(parts.len(), n as usize);
            let widths: Vec<_> = parts.iter().map(|p| p.clone().count()).collect();
            assert!(widths.iter().max().unwrap() - widths.iter().min().unwrap() <= 1);
            assert_eq!(parts.into_iter().flatten().collect::<Vec<_>>(), expected);
        }
    }
    for invalid in [(1, 0, 1), (1, 2, 3), (1, 2, 0), (u64::MAX, 2, 1)] {
        assert!(catch_unwind(|| split(invalid.0, invalid.1, invalid.2)).is_err());
    }
}
