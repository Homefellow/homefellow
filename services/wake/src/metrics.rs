//! Anonymous aggregate service metrics for Cloudflare Workers Analytics Engine (`METRICS` binding).
//!
//! Privacy invariant: nothing written here ever carries a wake URL, wake ID, push token, IP address,
//! or device identifier. Only coarse event types, push platform/environment, delivery outcomes, and
//! aggregate active registration totals are emitted.
//!
//! When `METRICS` isn't bound (e.g. local `wrangler dev` tests), every call is a silent no-op.

use homefellow_wake_client::PushAddress;
use worker::{AnalyticsEngineDataPointBuilder, Env};

/// Name of the optional Cloudflare `[[analytics_engine_datasets]]` binding in `wrangler.toml`.
pub const BINDING: &str = "METRICS";

/// Formats Unix milliseconds as a UTC `YYYY-MM-DD` day string.
pub fn utc_day(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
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
    format!("{year:04}-{m:02}-{d:02}")
}

/// Platform and environment labels for a push address (`("apns", "production" | "sandbox")` or `("fcm", "")`).
pub fn push_labels(push: &PushAddress) -> (&'static str, &'static str) {
    match push {
        PushAddress::Apns { environment, .. } => ("apns", environment.as_str()),
        PushAddress::Fcm { .. } => ("fcm", ""),
    }
}

/// Emits an anonymous registration, renewal, or unregistration event.
///
/// Schema (`homefellow_wake_metrics`):
/// - `blob1`: event (`"register" | "renew" | "unregister"`)
/// - `blob2`: platform (`"apns" | "fcm"`)
/// - `blob3`: environment (`"production" | "sandbox" | ""`)
/// - `double1`: `1.0` (event count)
/// - `double2`: `active_total` snapshot across shards (or `0.0` when not known)
/// - `index1`: UTC day (`YYYY-MM-DD`)
pub fn emit_registration(
    env: &Env,
    now_ms: i64,
    event: &'static str,
    push: &PushAddress,
    active_total: u64,
) {
    let Ok(ds) = env.analytics_engine(BINDING) else {
        return;
    };
    let (platform, environment) = push_labels(push);
    let day = utc_day(now_ms);
    let _ = AnalyticsEngineDataPointBuilder::new()
        .indexes([day.as_str()])
        .blobs([event, platform, environment])
        .doubles([1.0, active_total as f64])
        .write_to(&ds);
}

/// Emits an anonymous ring outcome event (`"delivered" | "held" | "retried" | "dead" | "dropped" | "unknown"`).
///
/// Schema (`homefellow_wake_metrics`):
/// - `blob1`: `"ring"`
/// - `blob2`: platform (`"apns" | "fcm" | ""`)
/// - `blob3`: outcome (`"delivered" | "held" | "retried" | "dead" | "dropped" | "unknown"`)
/// - `double1`: `1.0`
/// - `index1`: UTC day (`YYYY-MM-DD`)
pub fn emit_ring(env: &Env, now_ms: i64, platform: &str, outcome: &'static str) {
    let Ok(ds) = env.analytics_engine(BINDING) else {
        return;
    };
    let day = utc_day(now_ms);
    let _ = AnalyticsEngineDataPointBuilder::new()
        .indexes([day.as_str()])
        .blobs(["ring", platform, outcome])
        .doubles([1.0])
        .write_to(&ds);
}

/// Emits an anonymous refusal counter (`"full" | "too_many_tries" | "topic_not_served" | ...`).
/// Zero tokens, zero URLs, zero IP addresses.
pub fn emit_refusal(env: &Env, now_ms: i64, code: &'static str, path: &str) {
    let Ok(ds) = env.analytics_engine(BINDING) else {
        return;
    };
    let day = utc_day(now_ms);
    let _ = AnalyticsEngineDataPointBuilder::new()
        .indexes([day.as_str()])
        .blobs(["refusal", code, path])
        .doubles([1.0])
        .write_to(&ds);
}

#[cfg(test)]
mod tests {
    use super::*;
    use homefellow_wake_client::ApnsEnvironment;

    #[test]
    fn utc_day_formats_dates_accurately() {
        assert_eq!(utc_day(0), "1970-01-01");
        assert_eq!(utc_day(1_709_251_199_999), "2024-02-29");
        assert_eq!(utc_day(1_796_317_200_000), "2026-12-03");
    }

    #[test]
    fn push_labels_extracts_platform_and_env_without_token() {
        let p = PushAddress::Apns {
            token: "0".repeat(64),
            environment: ApnsEnvironment::Production,
            topic: "org.homefellow.app".into(),
        };
        assert_eq!(push_labels(&p), ("apns", "production"));
        let s = PushAddress::Apns {
            token: "1".repeat(64),
            environment: ApnsEnvironment::Sandbox,
            topic: "org.homefellow.app".into(),
        };
        assert_eq!(push_labels(&s), ("apns", "sandbox"));
    }
}
