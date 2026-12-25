//! Does the typed description say what the occurrences do? Every description that isn't `complicated`, read
//! back into dates by the fields' own docs, must give exactly the days working out the pattern gives (adopted
//! from the review of package K3).
use super::*;
use homefellow_protocol::{EventStart, EventTime};
const WD: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

fn sim(r: &RepeatRule, start: i64, day: i64) -> bool {
    let (sy, sm, _) = civil_from_days(start);
    let (y, m, d) = civil_from_days(day);
    let iv = i64::from(r.interval);
    let aligned = match r.frequency.unwrap() {
        Frequency::Daily => (day - start) % iv == 0,
        Frequency::Weekly => {
            ((day - weekday(day) as i64) - (start - weekday(start) as i64)) / 7 % iv == 0
        }
        Frequency::Monthly => ((y - sy) * 12 + (m - sm)) % iv == 0,
        Frequency::Yearly => (y - sy) % iv == 0,
    };
    if !aligned {
        return false;
    }
    if !r.months.is_empty() && !r.months.contains(&(m as u32)) {
        return false;
    }
    let ml = days_in_month(y, m);
    if !r.days_of_month.is_empty()
        && !r
            .days_of_month
            .iter()
            .any(|n| i64::from(*n) == d || i64::from(*n) == d - ml - 1)
    {
        return false;
    }
    let wd = WD[weekday(day)];
    if !r.weekdays.is_empty() && !r.weekdays.contains(&wd) {
        return false;
    }
    if let Some(n) = r.position {
        // nth of the weekdays in the month (monthly, or yearly in given months), else in the year
        let in_month = r.frequency == Some(Frequency::Monthly) || !r.months.is_empty();
        let (a, b) = if in_month {
            (days_from_civil(y, m, 1), days_from_civil(y, m, 1) + ml - 1)
        } else {
            (days_from_civil(y, 1, 1), days_from_civil(y, 12, 31))
        };
        let set: Vec<i64> = (a..=b)
            .filter(|x| r.weekdays.contains(&WD[weekday(*x)]))
            .collect();
        let pick = if n > 0 {
            set.get((n - 1) as usize)
        } else {
            set.len()
                .checked_sub((-n) as usize)
                .and_then(|i| set.get(i))
        };
        if pick != Some(&day) {
            return false;
        }
    }
    if let Some(u) = r.until {
        if day > day_of(u) {
            return false;
        }
    }
    true
}

#[test]
fn every_plain_description_reads_back_as_the_occurrences() {
    let z = zone("America/Chicago").unwrap();
    let bydays: [&str; 7] = ["", "TU", "MO,TH", "2TU", "-1FR", "MO,TU,WE,TH,FR", "SA,SU"];
    let bymds: [&str; 5] = ["", "9", "-1", "13", "31"];
    let bymonths: [&str; 3] = ["", "3", "3,9"];
    let setpos: [&str; 4] = ["", "1", "-1", "2"];
    let ends: [&str; 5] = [
        "",
        "COUNT=5",
        "UNTIL=20290310",
        "UNTIL=20290310T060000Z",
        "UNTIL=20290309T235900",
    ];
    let mut classes: std::collections::BTreeMap<String, (usize, String)> = Default::default();
    let (mut n, mut complicated, mut bad) = (0, 0, 0);
    for timed in [false, true] {
        for start_txt in ["2027-01-05", "2027-03-09", "2027-01-31"] {
            for f in ["DAILY", "WEEKLY", "MONTHLY", "YEARLY"] {
                for iv in [1, 2, 3] {
                    for bd in bydays {
                        for md in bymds {
                            for bm in bymonths {
                                for sp in setpos {
                                    for e in ends {
                                        let mut parts = vec![format!("FREQ={f}")];
                                        if iv > 1 {
                                            parts.push(format!("INTERVAL={iv}"));
                                        }
                                        if !bd.is_empty() {
                                            parts.push(format!("BYDAY={bd}"));
                                        }
                                        if !md.is_empty() {
                                            parts.push(format!("BYMONTHDAY={md}"));
                                        }
                                        if !bm.is_empty() {
                                            parts.push(format!("BYMONTH={bm}"));
                                        }
                                        if !sp.is_empty() {
                                            parts.push(format!("BYSETPOS={sp}"));
                                        }
                                        if !e.is_empty() {
                                            parts.push(e.to_string());
                                        }
                                        let pattern = parts.join(";");
                                        if Pattern::parse(&pattern).is_err() {
                                            continue;
                                        }
                                        let st = if timed {
                                            format!("{start_txt}T17:00")
                                        } else {
                                            start_txt.to_string()
                                        };
                                        if timed != e.contains('T') && e.starts_with("UNTIL") {
                                            continue;
                                        }
                                        let start = EventStart::parse(&st).unwrap();
                                        let time = EventTime {
                                            starts: Some(start),
                                            ends: Some(start),
                                            all_day: Some(!timed),
                                            time_zone: Some("America/Chicago".into()),
                                            repeats: Some(pattern.clone()),
                                        };
                                        let Some(r) = describe(&time, &z) else {
                                            continue;
                                        };
                                        n += 1;
                                        if r.complicated {
                                            complicated += 1;
                                            continue;
                                        }
                                        let sd = wall_parts(start).0;
                                        let from = (sd - 2) * MS_PER_DAY;
                                        let to = (sd + 365 * 7) * MS_PER_DAY;
                                        let w = occurrences(&time, &z, &[], from, to, 5000);
                                        if w.problem.is_some() {
                                            continue;
                                        }
                                        let mut real: Vec<i64> = w
                                            .occurrences
                                            .iter()
                                            .map(|o| wall_parts(o.original_start).0)
                                            .collect();
                                        let mut want: Vec<i64> = (sd..sd + 365 * 7)
                                            .filter(|d| sim(&r, sd, *d))
                                            .collect();
                                        // the first occurrence is always one here; leave it out of both unless the description makes it
                                        let first_made = want.first() == Some(&sd);
                                        if !first_made {
                                            real.retain(|d| *d != sd);
                                            if r.count.is_some() {
                                                continue;
                                            }
                                        }
                                        if let Some(c) = r.count {
                                            want.truncate(c as usize);
                                        }
                                        if real != want {
                                            bad += 1;
                                            let key = format!("{f} byday={bd:?} bymd={md:?} bymonth={bm:?} setpos={sp:?} end={}", e.split('=').next().unwrap_or(""));
                                            let show = |v: &Vec<i64>| {
                                                v.iter()
                                                    .take(4)
                                                    .map(|d| {
                                                        full_date(*d)
                                                            .map(|x| x.to_text())
                                                            .unwrap_or_default()
                                                    })
                                                    .collect::<Vec<_>>()
                                                    .join(",")
                                            };
                                            let ent = classes.entry(key).or_insert((0, format!("{st} {pattern}\n      described {r:?}\n      real {} ({})  described-reading {} ({})", show(&real), real.len(), show(&want), want.len())));
                                            ent.0 += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let shown: Vec<String> = classes
        .iter()
        .map(|(k, (c, ex))| format!("[{c}] {k}\n    e.g. {ex}"))
        .collect();
    assert_eq!(
        bad,
        0,
        "of {n} described ({complicated} complicated), {bad} read back wrongly:\n{}",
        shown.join("\n")
    );
    assert!(n > 10_000 && complicated < n);
}
