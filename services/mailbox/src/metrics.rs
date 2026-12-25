//! Anonymous aggregate service metrics for Cloudflare Workers Analytics Engine (`METRICS` binding).
//!
//! Privacy invariants:
//! - Zero identifiers: never writes a `HouseholdId`, `DeviceId`, hashed identifier, IP address, wake URL,
//!   request body, or household content.
//! - Zero quasi-identifiers: daily and weekly pulses omit `cohort_month`, and stored bytes are rounded down
//!   to coarse whole megabytes (`used_mb * 1_000_000`) so no household has a unique byte footprint.
//! - Local deduplication: each `Household` Durable Object stores one integer watermark (`stats_day = YYYYMMDD`)
//!   in its existing `meta` table (cached in memory so warm same-day requests do 0 extra SQLite reads/writes)
//!   and emits at most one anonymous pulse per UTC day, ISO week, calendar month, and year.
//! - Operational counters (`start`, `invite_left`, `invite_cancelled`, `join`, `remove`, `send`, `file_put`,
//!   `file_get`, `recovery_used`, `copy_requested`, `watch_connect`, and `refusal`) write 0 SQLite rows.
//!
//! When the `METRICS` binding isn't configured (e.g. local `wrangler dev` tests), every helper is a silent
//! no-op and writes zero SQLite rows.

use worker::{AnalyticsEngineDataPointBuilder, AnalyticsEngineDataset, Env};

/// Name of the optional Cloudflare `[[analytics_engine_datasets]]` binding in `wrangler.toml`.
pub const BINDING: &str = "METRICS";
/// Key in the household DO's existing `meta` table recording packed `(YYYYMMDD * 100 + month_days)`.
/// Legacy plain `YYYYMMDD` integers unpack transparently as `(YYYYMMDD, 1)`.
pub const META_STATS_DAY: &str = "stats_day";

/// Unpacks a `meta.stats_day` integer into `(last_ymd, active_days_in_month)`.
pub fn unpack_stats_state(raw: i64) -> (i64, u32) {
    if raw >= 1_000_000_000 {
        (raw / 100, (raw % 100).clamp(1, 31) as u32)
    } else {
        (raw, 1)
    }
}

/// Advances `(prev_raw, cal.ymd)` into `(prev_ymd, next_days_in_month, next_packed)` or `None` if
/// already pulsed on or after `cal.ymd`. Zero extra SQLite rows or writes.
pub fn advance_stats_state(prev_raw: Option<i64>, ymd: i64) -> Option<(Option<i64>, u32, i64)> {
    let prev = prev_raw.map(unpack_stats_state);
    if prev.is_some_and(|(p_ymd, _)| p_ymd >= ymd) {
        return None;
    }
    let next_days = match prev {
        Some((p_ymd, p_days)) if p_ymd / 100 == ymd / 100 => p_days.saturating_add(1).min(31),
        _ => 1,
    };
    let packed = ymd * 100 + i64::from(next_days);
    Some((prev.map(|(p_ymd, _)| p_ymd), next_days, packed))
}

/// Optional L28 power-user habit milestone crossed on this day (`habit_4d` on 4th active day of month,
/// `habit_15d` on 15th active day of month). Bare counters with zero identifiers.
pub fn habit_milestone(days_in_month: u32) -> Option<&'static str> {
    match days_in_month {
        4 => Some("habit_4d"),
        15 => Some("habit_15d"),
        _ => None,
    }
}

/// UTC calendar breakdown derived from Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UtcCalendar {
    /// Compact `YYYYMMDD` integer (e.g. `20261203`).
    pub ymd: i64,
    /// `YYYY-MM-DD`.
    pub day: String,
    /// ISO-8601 week key `YYYY-Www` (e.g. `2026-W49`).
    pub week: String,
    /// `YYYY-MM`.
    pub month: String,
    /// `YYYY`.
    pub year: String,
}

/// Converts Unix day number (days since 1970-01-01) to `(year, month, day)`.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

/// Inverse of [`civil_from_days`]: days since 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// ISO-8601 week key (`YYYY-Www`) from Unix day number (1970-01-01 was Thursday = ISO weekday 4).
fn iso_week_from_days(days: i64) -> String {
    // ISO weekday: Monday = 1 .. Sunday = 7.
    let iso_dow = (days + 3).rem_euclid(7) + 1;
    // The Thursday of this ISO week determines the ISO week-numbering year.
    let thursday = days + (4 - iso_dow);
    let (iso_year, _, _) = civil_from_days(thursday);
    let jan4 = days_from_civil(iso_year, 1, 4);
    let jan4_dow = (jan4 + 3).rem_euclid(7) + 1;
    let week1_mon = jan4 - (jan4_dow - 1);
    let week = (days - week1_mon).div_euclid(7) + 1;
    format!("{iso_year:04}-W{week:02}")
}

/// ISO-8601 week key from a compact `YYYYMMDD` integer.
fn iso_week_from_ymd(ymd: i64) -> String {
    let year = ymd / 10_000;
    let month = (ymd / 100) % 100;
    let day = ymd % 100;
    iso_week_from_days(days_from_civil(year, month, day))
}

/// Converts Unix milliseconds to UTC calendar fields.
pub fn utc_calendar(ms: i64) -> UtcCalendar {
    let days = ms.div_euclid(86_400_000);
    let (year, m, d) = civil_from_days(days);
    let ymd = year * 10_000 + m * 100 + d;
    UtcCalendar {
        ymd,
        day: format!("{year:04}-{m:02}-{d:02}"),
        week: iso_week_from_days(days),
        month: format!("{year:04}-{m:02}"),
        year: format!("{year:04}"),
    }
}

/// Coarse household device-count bucket so individual household sizes aren't exposed verbatim.
pub fn size_bucket(active_devices: usize) -> &'static str {
    match active_devices {
        0 | 1 => "1",
        2 => "2",
        3..=4 => "3-4",
        _ => "5+",
    }
}

/// Rounds stored bytes down to whole megabytes (1,000,000-byte increments) to prevent exact-byte
/// quasi-fingerprinting while keeping aggregate storage sums accurate.
pub fn coarse_used_bytes(bytes: u64) -> f64 {
    ((bytes / 1_000_000) * 1_000_000) as f64
}

/// Keeps only clean semver-like `Homefellow-App` strings (up to 32 ASCII chars); drops everything else.
pub fn sanitize_app_version(raw: Option<&str>) -> String {
    let Some(s) = raw
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 32)
    else {
        return String::new();
    };
    if s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        s.to_owned()
    } else {
        String::new()
    }
}

/// Extracts the typed `"error"` code from a JSON refusal body (e.g. `"too_many_tries"`), or falls back
/// to `"http_<status>"`. Never inspects message text or request fields.
pub fn refusal_code(status: u16, body: &[u8]) -> String {
    #[derive(serde::Deserialize)]
    struct ErrCode {
        error: String,
    }
    if let Ok(parsed) = serde_json::from_slice::<ErrCode>(body) {
        let code = parsed.error.trim();
        if !code.is_empty()
            && code.len() <= 40
            && code
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return code.to_owned();
        }
    }
    format!("http_{status}")
}

/// Non-identifying household summary attached to once-per-window active pulses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseholdSnapshot {
    pub active_devices: usize,
    pub non_adult_devices: usize,
    pub has_recovery: bool,
    pub used_bytes: u64,
    /// `YYYY-MM` of the household's creation (`item #1`); emitted ONLY on `active_month` pulses.
    pub cohort_month: String,
}

/// Which cadence pulses (`active_day`, `active_week`, `active_month`, `active_year`) should be emitted
/// when moving from `prev_ymd` (last pulsed day, if any) to `cal`.
pub fn due_pulses(prev_ymd: Option<i64>, cal: &UtcCalendar) -> Vec<(&'static str, &str)> {
    let mut out = Vec::new();
    if prev_ymd.is_some_and(|p| p >= cal.ymd) {
        return out;
    }
    out.push(("active_day", cal.day.as_str()));
    let prev_week = prev_ymd.map(iso_week_from_ymd);
    if prev_week.as_deref() != Some(cal.week.as_str()) {
        out.push(("active_week", cal.week.as_str()));
    }
    let prev_month = prev_ymd.map(|p| p / 100);
    if prev_month != Some(cal.ymd / 100) {
        out.push(("active_month", cal.month.as_str()));
    }
    let prev_year = prev_ymd.map(|p| p / 10_000);
    if prev_year != Some(cal.ymd / 10_000) {
        out.push(("active_year", cal.year.as_str()));
    }
    out
}

/// Returns the optional `METRICS` Analytics Engine dataset, or `None` when unbound (local tests).
pub fn dataset(env: &Env) -> Option<AnalyticsEngineDataset> {
    env.analytics_engine(BINDING).ok()
}

/// Emits the due anonymous household activity pulses (`active_day`, `active_week`, `active_month`,
/// `active_year`) plus any L28 habit milestone (`habit_4d`, `habit_15d`). Fire-and-forget.
///
/// Privacy hardening:
/// - `cohort_month` is emitted ONLY on `active_month` (never on `active_day` / `active_week`).
/// - `used_bytes` is rounded down to whole MB (`coarse_used_bytes`).
/// - `active_year`, `habit_4d`, and `habit_15d` emit only bare counts.
pub fn emit_pulses(
    ds: &AnalyticsEngineDataset,
    prev_ymd: Option<i64>,
    days_in_month: u32,
    cal: &UtcCalendar,
    snap: &HouseholdSnapshot,
) {
    let bucket = size_bucket(snap.active_devices);
    let has_shared = if snap.non_adult_devices > 0 { "1" } else { "0" };
    let has_recovery = if snap.has_recovery { "1" } else { "0" };
    let coarse_bytes = coarse_used_bytes(snap.used_bytes);

    for (event, idx) in due_pulses(prev_ymd, cal) {
        if event == "active_year" {
            let _ = AnalyticsEngineDataPointBuilder::new()
                .indexes([idx])
                .blobs([event])
                .doubles([1.0])
                .write_to(ds);
            continue;
        }
        let cohort = if event == "active_month" {
            snap.cohort_month.as_str()
        } else {
            ""
        };
        let _ = AnalyticsEngineDataPointBuilder::new()
            .indexes([idx])
            .blobs([event, bucket, has_shared, has_recovery, cohort])
            .doubles([
                1.0,
                snap.active_devices as f64,
                snap.non_adult_devices as f64,
                coarse_bytes,
            ])
            .write_to(ds);
    }

    if let Some(milestone) = habit_milestone(days_in_month) {
        let _ = AnalyticsEngineDataPointBuilder::new()
            .indexes([cal.month.as_str()])
            .blobs([milestone])
            .doubles([1.0])
            .write_to(ds);
    }
}

/// Emits one anonymous operational event (`start`, `invite_left`, `invite_cancelled`, `join`, `remove`,
/// `send`, `file_put`, `file_get`, `recovery_used`, `copy_requested`, `watch_connect`).
/// Zero SQLite writes; fire-and-forget.
pub fn emit_event(
    ds: &AnalyticsEngineDataset,
    cal: &UtcCalendar,
    event: &str,
    app_version: &str,
    bytes: u64,
    total_households: u64,
) {
    let _ = AnalyticsEngineDataPointBuilder::new()
        .indexes([cal.day.as_str()])
        .blobs([event, app_version])
        .doubles([1.0, bytes as f64, total_households as f64])
        .write_to(ds);
}

/// Emits one anonymous refusal/error counter (`blob1 = "refusal"`, `blob2 = error_code`, `blob3 = path`).
/// Zero SQLite writes; zero IDs, IPs, or error message text.
pub fn emit_refusal(env: &Env, now_ms: i64, code: &str, path: &str) {
    let Some(ds) = dataset(env) else {
        return;
    };
    let cal = utc_calendar(now_ms);
    let _ = AnalyticsEngineDataPointBuilder::new()
        .indexes([cal.day.as_str()])
        .blobs(["refusal", code, path])
        .doubles([1.0])
        .write_to(&ds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_calendar_computes_dates_and_iso_weeks_accurately() {
        let epoch = utc_calendar(0);
        assert_eq!(epoch.ymd, 19700101);
        assert_eq!(epoch.day, "1970-01-01");
        assert_eq!(epoch.week, "1970-W01");
        assert_eq!(epoch.month, "1970-01");
        assert_eq!(epoch.year, "1970");

        // 2024-02-29 23:59:59.999 UTC (Thursday of ISO week 9)
        let leap = utc_calendar(1_709_251_199_999);
        assert_eq!(leap.ymd, 20240229);
        assert_eq!(leap.day, "2024-02-29");
        assert_eq!(leap.week, "2024-W09");

        // 2026-12-03 17:00:00 UTC (Thursday of ISO week 49)
        let dec = utc_calendar(1_796_317_200_000);
        assert_eq!(dec.ymd, 20261203);
        assert_eq!(dec.day, "2026-12-03");
        assert_eq!(dec.week, "2026-W49");
        assert_eq!(dec.month, "2026-12");
        assert_eq!(dec.year, "2026");
    }

    #[test]
    fn due_pulses_deduplicates_day_week_month_and_year() {
        let thu = utc_calendar(1_796_317_200_000); // 2026-12-03 (Thu, W49)
        assert_eq!(
            due_pulses(None, &thu),
            vec![
                ("active_day", "2026-12-03"),
                ("active_week", "2026-W49"),
                ("active_month", "2026-12"),
                ("active_year", "2026"),
            ]
        );
        // Same day emits nothing.
        assert!(due_pulses(Some(20261203), &thu).is_empty());
        // Earlier day in the same ISO week & month emits only active_day.
        assert_eq!(
            due_pulses(Some(20261201), &thu),
            vec![("active_day", "2026-12-03")]
        );
        // Sunday Nov 29 (W48) -> Thursday Dec 3 (W49): emits day, week, and month.
        assert_eq!(
            due_pulses(Some(20261129), &thu),
            vec![
                ("active_day", "2026-12-03"),
                ("active_week", "2026-W49"),
                ("active_month", "2026-12"),
            ]
        );
        // Monday Nov 30 (W49) -> Thursday Dec 3 (W49): same ISO week, new month -> day + month only.
        assert_eq!(
            due_pulses(Some(20261130), &thu),
            vec![("active_day", "2026-12-03"), ("active_month", "2026-12")]
        );
        // Previous year emits all four.
        assert_eq!(
            due_pulses(Some(20251231), &thu),
            vec![
                ("active_day", "2026-12-03"),
                ("active_week", "2026-W49"),
                ("active_month", "2026-12"),
                ("active_year", "2026"),
            ]
        );
    }

    #[test]
    fn coarse_used_bytes_erases_sub_megabyte_fingerprints() {
        assert_eq!(coarse_used_bytes(0), 0.0);
        assert_eq!(coarse_used_bytes(999_999), 0.0);
        assert_eq!(coarse_used_bytes(48_192_341), 48_000_000.0);
    }

    #[test]
    fn size_bucket_groups_devices_coarsely() {
        assert_eq!(size_bucket(0), "1");
        assert_eq!(size_bucket(1), "1");
        assert_eq!(size_bucket(2), "2");
        assert_eq!(size_bucket(3), "3-4");
        assert_eq!(size_bucket(4), "3-4");
        assert_eq!(size_bucket(5), "5+");
        assert_eq!(size_bucket(12), "5+");
    }

    #[test]
    fn sanitize_app_version_rejects_junk_and_oversized_values() {
        assert_eq!(sanitize_app_version(Some(" 0.1.0 ")), "0.1.0");
        assert_eq!(sanitize_app_version(Some("1.2.3-beta.1")), "1.2.3-beta.1");
        assert_eq!(sanitize_app_version(Some("")), "");
        assert_eq!(sanitize_app_version(None), "");
        assert_eq!(sanitize_app_version(Some("0.1.0 (iPhone 16 Pro)")), "");
        assert_eq!(sanitize_app_version(Some(&"a".repeat(33))), "");
    }

    #[test]
    fn refusal_code_parses_typed_error_and_ignores_message() {
        assert_eq!(
            refusal_code(429, br#"{"error":"too_many_tries","message":"slow down"}"#),
            "too_many_tries"
        );
        assert_eq!(
            refusal_code(507, br#"{"error":"storage_full"}"#),
            "storage_full"
        );
        assert_eq!(refusal_code(500, b"not json"), "http_500");
        assert_eq!(refusal_code(400, br#"{"error":"Bad Spaces!"}"#), "http_400");
    }

    #[test]
    fn stats_state_packs_month_days_backwards_compatibly_and_triggers_habit_milestones() {
        // Legacy unpacked YYYYMMDD integer unpacks with days=1.
        assert_eq!(unpack_stats_state(20261201), (20261201, 1));
        assert_eq!(
            advance_stats_state(Some(20261201), 20261202),
            Some((Some(20261201), 2, 2026120202))
        );
        // Same day returns None.
        assert_eq!(advance_stats_state(Some(2026120202), 20261202), None);
        // 4th active day in month crosses habit_4d; 15th crosses habit_15d.
        let (_, d4, p4) = advance_stats_state(Some(2026120303), 20261204).unwrap();
        assert_eq!(d4, 4);
        assert_eq!(habit_milestone(d4), Some("habit_4d"));
        assert_eq!(habit_milestone(5), None);
        assert_eq!(habit_milestone(15), Some("habit_15d"));
        // Rolling into next month resets day counter to 1.
        assert_eq!(
            advance_stats_state(Some(p4), 20270101),
            Some((Some(20261204), 1, 2027010101))
        );
    }
}
