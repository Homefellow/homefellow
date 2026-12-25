//! Apple's push service: the provider token, the request for one empty background push, and what an answer
//! means. Everything here but [`send`] is plain code, tested natively.
//!
//! The token is a JWT signed ES256 with the team's push key. Apple wants it renewed at most every 20 minutes and
//! at least every hour. Its time is the start of the current 40-minute period, and its signature is
//! deterministic (RFC 6979), so every copy of the Worker anywhere makes the very same token in a period: no
//! copy ever changes it more often than Apple allows, and none needs to ask another.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::DecodePrivateKey;

use crate::config::Config;

/// Seconds a provider token is used for.
pub const TOKEN_PERIOD_SECS: i64 = 40 * 60;
/// The whole of every push: wake in the background, show nothing.
pub const BODY: &str = r#"{"aps":{"content-available":1}}"#;
/// Pushes not yet delivered to a device that's offline replace each other under this id.
pub const COLLAPSE_ID: &str = "wake";
/// Apple's production service.
pub const PRODUCTION: &str = "https://api.push.apple.com";
/// Apple's sandbox service, for apps run from Xcode.
pub const SANDBOX: &str = "https://api.sandbox.push.apple.com";

/// Why the push key's settings can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialsError {
    /// The key isn't a P-256 private key in PKCS #8 PEM (an Apple `.p8` file).
    Key,
    /// The key id or team id isn't Apple's shape: ten capital letters or digits.
    Id,
}

/// The team's push key and what names it.
pub struct Credentials {
    key: SigningKey,
    key_id: String,
    team_id: String,
}

fn apple_id(id: &str) -> bool {
    id.len() == 10
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

impl Credentials {
    /// Reads the key (the `.p8` file's text) and its ids.
    pub fn new(p8: &str, key_id: &str, team_id: &str) -> Result<Credentials, CredentialsError> {
        let key_id = key_id.trim();
        let team_id = team_id.trim();
        if !apple_id(key_id) || !apple_id(team_id) {
            return Err(CredentialsError::Id);
        }
        let key = SigningKey::from_pkcs8_pem(p8.trim()).map_err(|_| CredentialsError::Key)?;
        Ok(Credentials {
            key,
            key_id: key_id.to_owned(),
            team_id: team_id.to_owned(),
        })
    }

    /// The provider token for the period holding `now_secs`.
    pub fn token(&self, now_secs: i64) -> String {
        let iat = period_start(now_secs);
        // Both ids are ten letters or digits: nothing in them needs escaping.
        let header = format!(r#"{{"alg":"ES256","kid":"{}"}}"#, self.key_id);
        let claims = format!(r#"{{"iss":"{}","iat":{iat}}}"#, self.team_id);
        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header),
            URL_SAFE_NO_PAD.encode(claims)
        );
        let signature: Signature = self.key.sign(signing_input.as_bytes());
        format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        )
    }
}

/// The start of the token period holding `now_secs`.
pub fn period_start(now_secs: i64) -> i64 {
    now_secs.saturating_sub(now_secs.rem_euclid(TOKEN_PERIOD_SECS))
}

/// One push, ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushRequest {
    /// Where it goes.
    pub url: String,
    /// Its headers.
    pub headers: Vec<(&'static str, String)>,
}

/// The push waking the app `topic` on the device `token`, through the service at `base`.
pub fn request(
    base: &str,
    token: &str,
    topic: &str,
    bearer: &str,
    now_secs: i64,
    expiry_secs: i64,
) -> PushRequest {
    PushRequest {
        url: format!("{}/3/device/{token}", base.trim_end_matches('/')),
        headers: vec![
            ("authorization", format!("bearer {bearer}")),
            ("apns-topic", topic.to_owned()),
            ("apns-push-type", "background".to_owned()),
            // Background pushes must be sent at priority 5.
            ("apns-priority", "5".to_owned()),
            ("apns-collapse-id", COLLAPSE_ID.to_owned()),
            (
                "apns-expiration",
                now_secs.saturating_add(expiry_secs).to_string(),
            ),
            ("content-type", "application/json".to_owned()),
        ],
    }
}

/// What became of a push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Apple took it.
    Delivered,
    /// The token is no good for good: the registration should go.
    Dead {
        /// Apple's status.
        status: u16,
        /// Apple's reason.
        reason: String,
    },
    /// Anything else: the registration stays, this push is lost.
    Failed {
        /// Apple's status, or 0 if no answer came.
        status: u16,
        /// Apple's reason, if it gave one.
        reason: String,
    },
    /// The platform isn't served yet.
    NotServed,
}

/// Apple's reason from an error answer, if it reads: letters only, as all of Apple's are, so nothing else can
/// reach a log through it.
pub fn reason(body: &str) -> String {
    let reason = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("reason").and_then(|r| r.as_str()).map(str::to_owned))
        .unwrap_or_default();
    if !reason.is_empty() && reason.len() <= 64 && reason.bytes().all(|b| b.is_ascii_alphabetic()) {
        reason
    } else {
        "unstated".to_owned()
    }
}

impl Outcome {
    /// Whether the push should be tried again later: Apple refused for a while, or didn't answer.
    pub fn retryable(&self) -> bool {
        matches!(self, Outcome::Failed { status, .. } if *status == 0 || *status == 403 || *status == 429 || *status >= 500)
    }

    /// Whether this refusal is about the publisher, not the device, so all sending should pause: Apple refused
    /// the provider token (403), or the relay has no usable key.
    pub fn pauses(&self) -> bool {
        matches!(self, Outcome::Failed { status: 403, .. })
            || matches!(self, Outcome::Failed { status: 0, reason } if reason == "NoCredentials")
    }
}

/// How long to wait before trying a refused push again, after `tries` tries already: doubling from the base up
/// to the most; none once the tries are spent.
pub fn retry_delay(tries: u32, config: &Config) -> Option<i64> {
    if tries >= config.retry_tries {
        return None;
    }
    let factor = 1i64.checked_shl(tries.min(40)).unwrap_or(i64::MAX);
    Some(
        config
            .retry_base_ms
            .saturating_mul(factor)
            .min(config.retry_max_ms),
    )
}

/// The pause on all sending: set when Apple refuses the provider token, or answers 429 too often. Each copy of
/// the relay keeps its own; each learns from its own next push, so at most one push per copy reaches Apple in a
/// pause it hasn't heard of.
#[derive(Debug, Default)]
pub struct Breaker {
    until: i64,
    recent_429s: std::collections::VecDeque<i64>,
}

impl Breaker {
    /// When sending may start again, if it is paused at `now`.
    pub fn paused(&self, now: i64) -> Option<i64> {
        (now < self.until).then_some(self.until)
    }

    /// Notes what became of a push at `now`; true if this starts a pause.
    pub fn note(&mut self, outcome: &Outcome, now: i64, config: &Config) -> bool {
        let was = self.paused(now).is_some();
        if outcome.pauses() {
            self.until = now.saturating_add(config.pause_ms);
        } else if matches!(outcome, Outcome::Failed { status: 429, .. }) {
            self.recent_429s.push_back(now);
            while self
                .recent_429s
                .front()
                .is_some_and(|t| now.saturating_sub(*t) > 60_000)
                || self.recent_429s.len() > config.pause_after_429s as usize
            {
                self.recent_429s.pop_front();
            }
            if self.recent_429s.len() >= config.pause_after_429s as usize {
                self.until = now.saturating_add(config.pause_ms);
                self.recent_429s.clear();
            }
        }
        !was && self.paused(now).is_some()
    }
}

/// One copy's provider token: the period it is for, and the token. A new one is made only when the period
/// changes.
#[derive(Debug, Default)]
pub struct TokenCache {
    held: Option<(i64, String)>,
}

impl TokenCache {
    /// The token for the period holding `now_secs`, made with `mint` if this copy hasn't one for it yet.
    pub fn get(&mut self, now_secs: i64, mint: impl FnOnce() -> Option<String>) -> Option<String> {
        let period = period_start(now_secs);
        if let Some((p, t)) = &self.held {
            if *p == period {
                return Some(t.clone());
            }
        }
        let t = mint()?;
        self.held = Some((period, t.clone()));
        Some(t)
    }
}

/// What Apple's answer means for the registration.
pub fn classify(status: u16, body: &str) -> Outcome {
    if (200..300).contains(&status) {
        return Outcome::Delivered;
    }
    let reason = reason(body);
    // 410: the app is gone from the device. 400 with these: the token was never good for this app here.
    let dead = status == 410
        || (status == 400 && (reason == "BadDeviceToken" || reason == "DeviceTokenNotForTopic"));
    if dead {
        Outcome::Dead { status, reason }
    } else {
        Outcome::Failed { status, reason }
    }
}

mod send_impl {
    use std::cell::RefCell;

    use homefellow_wake_client::ApnsEnvironment;
    use worker::{Env, Fetch, Headers, Method, Request, RequestInit};

    use super::*;

    thread_local! {
        /// This copy's token.
        static TOKEN: RefCell<TokenCache> = RefCell::new(TokenCache::default());
        /// This copy's pauses on sending, by namespace: only ever one ("") when deployed; the test build
        /// gives each test its own.
        static BREAKERS: RefCell<std::collections::HashMap<String, Breaker>> = RefCell::new(std::collections::HashMap::new());
    }

    fn setting(env: &Env, name: &str) -> Option<String> {
        env.secret(name)
            .ok()
            .map(|s| s.to_string())
            .or_else(|| env.var(name).ok().map(|v| v.to_string()))
    }

    fn token(env: &Env, now_secs: i64) -> Option<String> {
        // A key that doesn't read answers "NoCredentials", which pauses sending and says so once.
        TOKEN.with(|cache| {
            cache.borrow_mut().get(now_secs, || {
                let c = Credentials::new(
                    &setting(env, "APNS_KEY")?,
                    &setting(env, "APNS_KEY_ID")?,
                    &setting(env, "APNS_TEAM_ID")?,
                )
                .ok()?;
                Some(c.token(now_secs))
            })
        })
    }

    /// Runs `f` on namespace `ns`'s breaker.
    pub fn breaker<T>(ns: &str, f: impl FnOnce(&mut Breaker) -> T) -> T {
        BREAKERS.with(|b| {
            let mut all = b.borrow_mut();
            if all.len() >= 1_000 && !all.contains_key(ns) {
                all.clear();
            }
            f(all.entry(ns.to_owned()).or_default())
        })
    }

    /// Sends one empty background push to an APNs device token.
    pub async fn send(
        env: &Env,
        config: &Config,
        token_hex: &str,
        environment: ApnsEnvironment,
        topic: &str,
    ) -> Outcome {
        let now_secs = (js_sys::Date::now() / 1000.0) as i64;
        let Some(bearer) = token(env, now_secs) else {
            return Outcome::Failed {
                status: 0,
                reason: "NoCredentials".to_owned(),
            };
        };
        let base = match environment {
            ApnsEnvironment::Production => {
                setting(env, "APNS_PRODUCTION_URL").unwrap_or_else(|| PRODUCTION.to_owned())
            }
            ApnsEnvironment::Sandbox => {
                setting(env, "APNS_SANDBOX_URL").unwrap_or_else(|| SANDBOX.to_owned())
            }
        };
        let push = request(
            &base,
            token_hex,
            topic,
            &bearer,
            now_secs,
            config.push_expiry_secs,
        );
        let headers = Headers::new();
        for (name, value) in &push.headers {
            if headers.set(name, value).is_err() {
                return Outcome::Failed {
                    status: 0,
                    reason: "Headers".to_owned(),
                };
            }
        }
        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(BODY.into()));
        let Ok(req) = Request::new_with_init(&push.url, &init) else {
            return Outcome::Failed {
                status: 0,
                reason: "Request".to_owned(),
            };
        };
        crate::store::note("fetch");
        match Fetch::Request(req).send().await {
            Ok(mut res) => {
                let status = res.status_code();
                let body = if (200..300).contains(&status) {
                    String::new()
                } else {
                    res.text().await.unwrap_or_default()
                };
                classify(status, &body)
            }
            Err(_) => Outcome::Failed {
                status: 0,
                reason: "Unreachable".to_owned(),
            },
        }
    }
}

pub use send_impl::{breaker, send};

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::signature::Verifier;
    use p256::ecdsa::VerifyingKey;
    use p256::pkcs8::{EncodePrivateKey, LineEnding};

    fn test_key() -> (String, VerifyingKey) {
        // A fixed key made for this test; it signs nothing anywhere else.
        let key = SigningKey::from_slice(&[7u8; 32]).unwrap();
        let pem = key.to_pkcs8_pem(LineEnding::LF).unwrap().to_string();
        (pem, *key.verifying_key())
    }

    fn part(token: &str, i: usize) -> Vec<u8> {
        URL_SAFE_NO_PAD
            .decode(token.split('.').nth(i).unwrap())
            .unwrap()
    }

    #[test]
    fn the_token_is_es256_signed_by_the_key_for_its_period() {
        let (pem, public) = test_key();
        let c = Credentials::new(&pem, "ABC123DEFG", "TEAM456789").unwrap();
        let now = 1_795_000_123;
        let token = c.token(now);
        assert_eq!(part(&token, 0), br#"{"alg":"ES256","kid":"ABC123DEFG"}"#);
        let claims: serde_json::Value = serde_json::from_slice(&part(&token, 1)).unwrap();
        assert_eq!(claims["iss"], "TEAM456789");
        let iat = claims["iat"].as_i64().unwrap();
        assert!(iat <= now && now - iat < TOKEN_PERIOD_SECS && iat % TOKEN_PERIOD_SECS == 0);
        let input = token.rsplit_once('.').unwrap().0;
        let signature = Signature::from_slice(&part(&token, 2)).unwrap();
        assert!(public.verify(input.as_bytes(), &signature).is_ok());
    }

    #[test]
    fn every_copy_makes_the_same_token_within_a_period_and_a_new_one_after() {
        let (pem, _) = test_key();
        let a = Credentials::new(&pem, "ABC123DEFG", "TEAM456789").unwrap();
        let b = Credentials::new(&pem, "ABC123DEFG", "TEAM456789").unwrap();
        let start = period_start(1_795_000_123);
        assert_eq!(a.token(start), b.token(start + TOKEN_PERIOD_SECS - 1));
        assert_ne!(a.token(start), a.token(start + TOKEN_PERIOD_SECS));
        // Within Apple's bounds: renewed no more than every 20 minutes, never used past an hour.
        const { assert!(TOKEN_PERIOD_SECS >= 20 * 60 && TOKEN_PERIOD_SECS < 60 * 60) };
    }

    #[test]
    fn bad_settings_are_refused_by_kind() {
        let (pem, _) = test_key();
        assert!(matches!(
            Credentials::new("not a key", "ABC123DEFG", "TEAM456789"),
            Err(CredentialsError::Key)
        ));
        assert!(matches!(
            Credentials::new(&pem, "abc123defg", "TEAM456789"),
            Err(CredentialsError::Id)
        ));
        assert!(matches!(
            Credentials::new(&pem, "ABC123DEFG", "TEAM45678"),
            Err(CredentialsError::Id)
        ));
        assert!(matches!(
            Credentials::new(&pem, "ABC123DEFG\"", "TEAM456789"),
            Err(CredentialsError::Id)
        ));
        assert!(Credentials::new(&format!("\n{pem}\n"), " ABC123DEFG", "TEAM456789\n").is_ok());
    }

    #[test]
    fn a_push_is_a_background_wake_and_nothing_more() {
        let token = "ab".repeat(32);
        let push = request(
            "https://api.push.apple.com/",
            &token,
            "org.homefellow.app",
            "jwt",
            1_000,
            86_400,
        );
        assert_eq!(
            push.url,
            format!("https://api.push.apple.com/3/device/{token}")
        );
        let h = |name: &str| {
            push.headers
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(h("authorization"), Some("bearer jwt"));
        assert_eq!(h("apns-topic"), Some("org.homefellow.app"));
        assert_eq!(h("apns-push-type"), Some("background"));
        assert_eq!(h("apns-priority"), Some("5"));
        assert_eq!(h("apns-collapse-id"), Some("wake"));
        assert_eq!(h("apns-expiration"), Some("87400"));
        let body: serde_json::Value = serde_json::from_str(BODY).unwrap();
        assert_eq!(body, serde_json::json!({"aps": {"content-available": 1}}));
    }

    #[test]
    fn answers_mean_what_apple_says() {
        assert_eq!(classify(200, ""), Outcome::Delivered);
        assert!(matches!(
            classify(410, r#"{"reason":"Unregistered"}"#),
            Outcome::Dead { status: 410, .. }
        ));
        assert!(matches!(
            classify(400, r#"{"reason":"BadDeviceToken"}"#),
            Outcome::Dead { .. }
        ));
        assert!(matches!(
            classify(400, r#"{"reason":"DeviceTokenNotForTopic"}"#),
            Outcome::Dead { .. }
        ));
        assert!(matches!(
            classify(400, r#"{"reason":"BadCollapseId"}"#),
            Outcome::Failed { status: 400, .. }
        ));
        assert!(matches!(
            classify(429, r#"{"reason":"TooManyRequests"}"#),
            Outcome::Failed { status: 429, .. }
        ));
        assert!(matches!(
            classify(403, r#"{"reason":"ExpiredProviderToken"}"#),
            Outcome::Failed { status: 403, .. }
        ));
        assert!(matches!(
            classify(500, "not json"),
            Outcome::Failed { status: 500, .. }
        ));
    }

    #[test]
    fn the_cached_token_is_renewed_at_the_period_boundary_and_only_there() {
        let (pem, _) = test_key();
        let c = Credentials::new(&pem, "ABC123DEFG", "TEAM456789").unwrap();
        let mut cache = TokenCache::default();
        let mut minted = 0;
        let start = period_start(1_795_000_123);
        let at = |cache: &mut TokenCache, now: i64, minted: &mut i32| {
            cache.get(now, || {
                *minted += 1;
                Some(c.token(now))
            })
        };
        let first = at(&mut cache, start, &mut minted).unwrap();
        assert_eq!(at(&mut cache, start + 1, &mut minted).unwrap(), first);
        assert_eq!(
            at(&mut cache, start + TOKEN_PERIOD_SECS - 1, &mut minted).unwrap(),
            first
        );
        assert_eq!(minted, 1);
        let second = at(&mut cache, start + TOKEN_PERIOD_SECS, &mut minted).unwrap();
        assert_ne!(second, first);
        assert_eq!(minted, 2);
        assert_eq!(
            at(&mut cache, start + 2 * TOKEN_PERIOD_SECS - 1, &mut minted).unwrap(),
            second
        );
        assert_eq!(minted, 2);
        // No key: nothing cached, and tried again next time.
        let mut empty = TokenCache::default();
        assert_eq!(empty.get(start, || None), None);
        assert_eq!(empty.get(start, || Some("t".into())), Some("t".into()));
    }

    #[test]
    fn refused_pushes_are_retried_with_backoff_then_given_up() {
        let config = Config {
            retry_base_ms: 30_000,
            retry_max_ms: 3_600_000,
            retry_tries: 30,
            ..Config::default()
        };
        assert_eq!(retry_delay(0, &config), Some(30_000));
        assert_eq!(retry_delay(1, &config), Some(60_000));
        assert_eq!(retry_delay(6, &config), Some(1_920_000));
        assert_eq!(retry_delay(7, &config), Some(3_600_000));
        assert_eq!(retry_delay(29, &config), Some(3_600_000));
        assert_eq!(retry_delay(30, &config), None);
        assert_eq!(
            retry_delay(
                u32::MAX,
                &Config {
                    retry_tries: 1000,
                    ..config.clone()
                }
            ),
            None
        );
        assert_eq!(
            retry_delay(
                999,
                &Config {
                    retry_tries: 1000,
                    ..config
                }
            ),
            Some(3_600_000)
        );
        let failed = |status: u16, reason: &str| Outcome::Failed {
            status,
            reason: reason.into(),
        };
        for (o, retry) in [
            (failed(429, "TooManyRequests"), true),
            (failed(500, "x"), true),
            (failed(503, "x"), true),
            (failed(403, "ExpiredProviderToken"), true),
            (failed(0, "Unreachable"), true),
            (failed(400, "BadCollapseId"), false),
            (failed(413, "PayloadTooLarge"), false),
            (Outcome::Delivered, false),
            (Outcome::NotServed, false),
        ] {
            assert_eq!(o.retryable(), retry, "{o:?}");
        }
    }

    #[test]
    fn the_breaker_pauses_on_a_refused_token_or_many_429s() {
        let config = Config {
            pause_ms: 600_000,
            pause_after_429s: 3,
            ..Config::default()
        };
        let failed = |status: u16, reason: &str| Outcome::Failed {
            status,
            reason: reason.into(),
        };
        let mut b = Breaker::default();
        assert!(!b.note(&Outcome::Delivered, 1_000, &config));
        assert!(!b.note(&failed(500, "x"), 1_000, &config));
        assert_eq!(b.paused(1_000), None);
        assert!(
            b.note(&failed(403, "InvalidProviderToken"), 2_000, &config),
            "a pause starts"
        );
        assert!(
            !b.note(&failed(403, "InvalidProviderToken"), 3_000, &config),
            "already paused: said once"
        );
        assert_eq!(b.paused(2_000 + 599_999), Some(602_000 + 1_000));
        assert_eq!(b.paused(603_000), None);
        let mut b = Breaker::default();
        assert!(b.note(&failed(0, "NoCredentials"), 0, &config));
        // 429s: three within a minute pause; spread out they don't.
        let mut b = Breaker::default();
        assert!(!b.note(&failed(429, "TooManyRequests"), 0, &config));
        assert!(!b.note(&failed(429, "TooManyRequests"), 61_000, &config));
        assert!(!b.note(&failed(429, "TooManyRequests"), 122_000, &config));
        assert_eq!(b.paused(122_000), None);
        assert!(!b.note(&failed(429, "TooManyRequests"), 130_000, &config));
        assert!(b.note(&failed(429, "TooManyRequests"), 140_000, &config));
        assert_eq!(b.paused(140_000), Some(740_000));
    }

    #[test]
    fn only_a_plain_reason_reaches_a_log() {
        assert_eq!(reason(r#"{"reason":"BadDeviceToken"}"#), "BadDeviceToken");
        assert_eq!(reason(r#"{"reason":"ab12"}"#), "unstated");
        assert_eq!(reason(r#"{"reason":""}"#), "unstated");
        assert_eq!(
            reason(&format!(r#"{{"reason":"{}"}}"#, "a".repeat(65))),
            "unstated"
        );
        assert_eq!(reason("{}"), "unstated");
    }
}
