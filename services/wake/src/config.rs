//! The relay's limits, read from the `WAKE_CONFIG` variable as JSON. Anything left out takes its default.

use serde::{Deserialize, Serialize};

/// The variable holding the limits.
pub const CONFIG_VAR: &str = "WAKE_CONFIG";

/// The relay's limits. Unknown JSON fields are ignored (and reported by [`Config::parse_with_unknown`])
/// so rolling back a Worker binary never breaks on newer `WAKE_CONFIG` or persisted shard settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// One ring per this many ms per wake address, once its burst is spent.
    pub ring_interval_ms: i64,
    /// Rings let through at once before the interval applies.
    pub ring_burst: u32,
    /// Registrations held in all: the circuit breaker. Counted by the tally across every shard.
    pub max_registrations: u64,
    /// Registrations one shard holds at most, whatever the total: far above its share, so that filling one
    /// takes thousands of registrations, not a handful.
    pub shard_cap: u64,
    /// The share of either cap at which an alert is logged, in percent.
    pub alert_percent: u64,
    /// Registrations (and removals) taken at once from one IPv4 address or IPv6 /64.
    pub registrations_burst: u32,
    /// One more from that source per this many ms.
    pub registration_refill_ms: i64,
    /// Registrations taken at once from one IPv6 /48 (all its /64s together).
    pub registrations_burst_48: u32,
    /// One more from that /48 per this many ms.
    pub registration_refill_48_ms: i64,
    /// A registration neither renewed nor rung for this long (ms) is removed.
    pub idle_ms: i64,
    /// The bundle ids pushed to. Empty: none.
    pub topics: Vec<String>,
    /// Whether sandbox tokens (apps run from Xcode) are served.
    pub sandbox: bool,
    /// How long APNs keeps a push for a device that's offline, in seconds.
    pub push_expiry_secs: i64,
    /// A push Apple refused for a while (403, 429, 5xx, or no answer) is tried again after this many ms,
    /// doubling each time,
    pub retry_base_ms: i64,
    /// up to this many ms between tries,
    pub retry_max_ms: i64,
    /// and given up after this many tries.
    pub retry_tries: u32,
    /// How long all sending pauses when Apple refuses the provider token, or answers 429 too often (ms).
    pub pause_ms: i64,
    /// How many 429s within a minute pause all sending.
    pub pause_after_429s: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ring_interval_ms: 20_000,
            ring_burst: 3,
            max_registrations: 1_000,
            shard_cap: 2_000,
            alert_percent: 80,
            registrations_burst: 30,
            registration_refill_ms: 60_000,
            registrations_burst_48: 300,
            registration_refill_48_ms: 6_000,
            idle_ms: 30 * DAY_MS,
            topics: Vec::new(),
            sandbox: true,
            push_expiry_secs: 86_400,
            retry_base_ms: 30_000,
            retry_max_ms: 3_600_000,
            retry_tries: 30,
            pause_ms: 600_000,
            pause_after_429s: 10,
        }
    }
}

/// Why a configuration is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    /// It isn't the configuration's JSON.
    Unreadable,
    /// A value is outside what the relay can work with.
    OutOfRange,
}

/// A day, in ms.
pub const DAY_MS: i64 = 86_400_000;

impl Config {
    /// Reads and checks a configuration, returning any unknown top-level JSON keys (sorted) so callers
    /// can log a warning without failing on Worker rollbacks. Every bound keeps arithmetic far from overflow.
    pub fn parse_with_unknown(text: &str) -> Result<(Config, Vec<String>), ConfigError> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|_| ConfigError::Unreadable)?;
        let mut unknown = Vec::new();
        if let Some(map) = value.as_object() {
            if let Ok(serde_json::Value::Object(known)) = serde_json::to_value(Config::default()) {
                for key in map.keys() {
                    if !known.contains_key(key) {
                        unknown.push(key.clone());
                    }
                }
                unknown.sort();
            }
        }
        let config: Config = serde_json::from_value(value).map_err(|_| ConfigError::Unreadable)?;
        Ok((config.checked()?, unknown))
    }

    /// Reads and checks a configuration. Every bound keeps the arithmetic on it far from overflow.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn parse(text: &str) -> Result<Config, ConfigError> {
        Self::parse_with_unknown(text).map(|(cfg, _)| cfg)
    }

    /// The configuration, if every value is in range.
    pub fn checked(self) -> Result<Config, ConfigError> {
        let ms = |v: i64| (1..=DAY_MS).contains(&v);
        let ok = ms(self.ring_interval_ms)
            && (1..=1_000).contains(&self.ring_burst)
            && (1..=100_000_000).contains(&self.max_registrations)
            && (1..=1_000_000).contains(&self.shard_cap)
            && (1..=100).contains(&self.alert_percent)
            && (1..=10_000).contains(&self.registrations_burst)
            && ms(self.registration_refill_ms)
            && (1..=100_000).contains(&self.registrations_burst_48)
            && ms(self.registration_refill_48_ms)
            && (60_000..=3_650 * DAY_MS).contains(&self.idle_ms)
            && (0..=30 * 86_400).contains(&self.push_expiry_secs)
            && ms(self.retry_base_ms)
            && (self.retry_base_ms..=DAY_MS).contains(&self.retry_max_ms)
            && (0..=1_000).contains(&self.retry_tries)
            && ms(self.pause_ms)
            && (1..=10_000).contains(&self.pause_after_429s)
            && self.topics.len() <= 100;
        if ok {
            Ok(self)
        } else {
            Err(ConfigError::OutOfRange)
        }
    }

    /// Whether `n` out of `cap` has just reached the alert share, going from `n - 1`.
    pub fn crossed(&self, before: u64, after: u64, cap: u64) -> bool {
        let line = cap.saturating_mul(self.alert_percent);
        before.saturating_mul(100) < line && after.saturating_mul(100) >= line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_anything_left_out_takes_them() {
        assert_eq!(Config::parse("{}"), Ok(Config::default()));
        let c = Config::parse(r#"{"ring_interval_ms": 1000, "topics": ["org.homefellow.app"]}"#)
            .unwrap();
        assert_eq!(c.ring_interval_ms, 1000);
        assert_eq!(c.ring_burst, 3);
    }

    #[test]
    fn values_out_of_range_are_refused_and_unknown_keys_are_reported() {
        for bad in [
            r#"{"ring_interval_ms": 0}"#,
            r#"{"ring_burst": 0}"#,
            r#"{"ring_burst": 1001}"#,
            r#"{"max_registrations": 0}"#,
            r#"{"shard_cap": 0}"#,
            r#"{"alert_percent": 101}"#,
            r#"{"push_expiry_secs": -1}"#,
            r#"{"idle_ms": 59999}"#,
            r#"{"retry_base_ms": 5000, "retry_max_ms": 4000}"#,
            r#"{"pause_ms": 0}"#,
        ] {
            assert_eq!(Config::parse(bad), Err(ConfigError::OutOfRange), "{bad}");
        }
        assert_eq!(
            Config::parse(r#"{"ring_burst": -1}"#),
            Err(ConfigError::Unreadable)
        );
        // Unknown keys are tolerated for rollback safety and returned for warning logs.
        let (cfg, unknown) =
            Config::parse_with_unknown(r#"{"ring_burst": 5, "future_knob": true, "rings": 3}"#)
                .unwrap();
        assert_eq!(cfg.ring_burst, 5);
        assert_eq!(unknown, vec!["future_knob", "rings"]);
        assert_eq!(Config::parse("not json"), Err(ConfigError::Unreadable));
    }

    #[test]
    fn an_alert_fires_once_on_the_way_up() {
        let c = Config::default();
        assert!(!c.crossed(78, 79, 100));
        assert!(c.crossed(79, 80, 100));
        assert!(!c.crossed(80, 81, 100));
        assert!(!c.crossed(81, 80, 100));
        assert!(c.crossed(0, 1, 1));
        assert!(!c.crossed(u64::MAX - 1, u64::MAX, u64::MAX));
    }
}
