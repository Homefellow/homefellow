//! What the relay's tests share: a scripted stand-in for Apple's push service on 127.0.0.1, which checks every
//! push's shape, headers and provider token (against the public half of the key check.sh made for the run) and
//! answers as a test asks; and small helpers for talking to the relay under `wrangler dev`.
//!
//! The stand-in speaks HTTP/1.1: that's what `wrangler dev` sends to a local address. Against Apple, the
//! platform's fetch negotiates HTTP/2.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use homefellow_wake_client::{ApnsEnvironment, PushAddress};
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey;
use sha2::{Digest, Sha256};

/// The key id and team id check.sh gives the relay.
pub const KEY_ID: &str = "ABC123DEFG";
pub const TEAM_ID: &str = "TEAM456789";
/// The app the local configuration serves.
pub const TOPIC: &str = "org.homefellow.app";

fn env(name: &str) -> String {
    std::env::var(name)
        .unwrap_or_else(|_| panic!("{name} isn't set: run these through services/wake/check.sh"))
}

/// One push as the stand-in received it.
#[derive(Debug, Clone)]
pub struct Push {
    /// `production` or `sandbox`: which of the stand-in's two services it reached.
    pub service: String,
    pub method: String,
    pub token: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    /// Whether the provider token is a good ES256 token from the run's key, and if not why.
    pub token_check: Result<(), String>,
    pub at: Instant,
}

/// The stand-in for Apple.
pub struct Apple {
    pushes: Mutex<Vec<Push>>,
    script: Mutex<HashMap<String, (u16, String, u64)>>,
    key: VerifyingKey,
}

impl Apple {
    /// The stand-in, started on the port check.sh pointed the relay at, once per test process.
    pub fn get() -> Arc<Apple> {
        static APPLE: OnceLock<Arc<Apple>> = OnceLock::new();
        APPLE
            .get_or_init(|| {
                let pem = std::fs::read_to_string(env("WAKE_APNS_PUBLIC_KEY")).unwrap();
                let apple = Arc::new(Apple {
                    pushes: Mutex::new(Vec::new()),
                    script: Mutex::new(HashMap::new()),
                    key: VerifyingKey::from_public_key_pem(&pem).unwrap(),
                });
                let listener =
                    TcpListener::bind(("127.0.0.1", env("WAKE_APNS_PORT").parse::<u16>().unwrap()))
                        .unwrap();
                let a = apple.clone();
                thread::spawn(move || {
                    for stream in listener.incoming().flatten() {
                        let a = a.clone();
                        thread::spawn(move || a.serve(stream));
                    }
                });
                apple
            })
            .clone()
    }

    /// Answer pushes to `token` with `status` and Apple's `reason` from now on.
    pub fn answer(&self, token: &str, status: u16, reason: &str) {
        self.script
            .lock()
            .unwrap()
            .insert(token.to_owned(), (status, reason.to_owned(), 0));
    }

    /// Answer pushes to `token` with 200, after `ms`.
    pub fn slow(&self, token: &str, ms: u64) {
        self.script
            .lock()
            .unwrap()
            .insert(token.to_owned(), (200, String::new(), ms));
    }

    /// The pushes received for `token` so far.
    pub fn pushes(&self, token: &str) -> Vec<Push> {
        self.pushes
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.token == token)
            .cloned()
            .collect()
    }

    /// Waits up to `within` for `n` pushes to `token`, and returns those received.
    pub fn wait_for(&self, token: &str, n: usize, within: Duration) -> Vec<Push> {
        let end = Instant::now() + within;
        loop {
            let got = self.pushes(token);
            if got.len() >= n || Instant::now() > end {
                return got;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn serve(&self, stream: TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut out = stream;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or_default().to_owned();
            let path = parts.next().unwrap_or_default().to_owned();
            let mut headers = HashMap::new();
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 {
                    return;
                }
                let h = h.trim_end();
                if h.is_empty() {
                    break;
                }
                if let Some((k, v)) = h.split_once(':') {
                    headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
                }
            }
            let body = if headers
                .get("transfer-encoding")
                .is_some_and(|t| t.eq_ignore_ascii_case("chunked"))
            {
                let mut body = Vec::new();
                loop {
                    let mut size = String::new();
                    reader.read_line(&mut size).unwrap();
                    let size = usize::from_str_radix(size.trim(), 16).unwrap();
                    let mut chunk = vec![0; size + 2];
                    reader.read_exact(&mut chunk).unwrap();
                    if size == 0 {
                        break;
                    }
                    body.extend_from_slice(&chunk[..size]);
                }
                body
            } else {
                let n = headers
                    .get("content-length")
                    .and_then(|l| l.parse().ok())
                    .unwrap_or(0);
                let mut body = vec![0; n];
                reader.read_exact(&mut body).unwrap();
                body
            };
            let (service, token) = match path.trim_start_matches('/').split_once("/3/device/") {
                Some((service, token)) => (service.to_owned(), token.to_owned()),
                None => (String::new(), path.clone()),
            };
            let token_check = self.check_token(
                headers
                    .get("authorization")
                    .map(String::as_str)
                    .unwrap_or_default(),
            );
            let (status, reason, delay) = self
                .script
                .lock()
                .unwrap()
                .get(&token)
                .cloned()
                .unwrap_or((200, String::new(), 0));
            self.pushes.lock().unwrap().push(Push {
                service,
                method,
                token,
                headers,
                body,
                token_check,
                at: Instant::now(),
            });
            thread::sleep(Duration::from_millis(delay));
            let answer = if status == 200 {
                String::new()
            } else {
                format!(r#"{{"reason":"{reason}"}}"#)
            };
            let _ = write!(out, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{answer}", answer.len());
            let _ = out.flush();
        }
    }

    /// Checks a provider token as Apple would: ES256 by the run's key, its key id, its team, and issued within
    /// the last hour and not in the future.
    fn check_token(&self, authorization: &str) -> Result<(), String> {
        let jwt = authorization
            .strip_prefix("bearer ")
            .ok_or("no bearer token")?;
        let parts: Vec<&str> = jwt.split('.').collect();
        if parts.len() != 3 {
            return Err("not three parts".into());
        }
        let decode = |s: &str| {
            URL_SAFE_NO_PAD
                .decode(s)
                .map_err(|_| "not base64url".to_string())
        };
        let header: serde_json::Value =
            serde_json::from_slice(&decode(parts[0])?).map_err(|_| "header not JSON")?;
        let claims: serde_json::Value =
            serde_json::from_slice(&decode(parts[1])?).map_err(|_| "claims not JSON")?;
        if header != serde_json::json!({"alg": "ES256", "kid": KEY_ID}) {
            return Err(format!("header {header}"));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let iat = claims["iat"].as_i64().ok_or("no iat")?;
        if claims["iss"] != TEAM_ID || iat > now + 5 || now - iat >= 3600 {
            return Err(format!("claims {claims}"));
        }
        let signature =
            Signature::from_slice(&decode(parts[2])?).map_err(|_| "not an r||s signature")?;
        self.key
            .verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &signature)
            .map_err(|_| "signature doesn't verify".to_string())
    }
}

/// The relay under test.
pub fn relay() -> String {
    env("WAKE_URL")
}

/// Fresh random bytes as hex.
pub fn random_hex(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::getrandom(&mut b).unwrap();
    hex::encode(b)
}

/// A namespace of the test's own: its own shards and its own registration limit.
pub fn namespace(name: &str) -> String {
    format!("{name}-{}", random_hex(4))
}

/// A new APNs push address in `environment`.
pub fn apns(environment: ApnsEnvironment) -> PushAddress {
    PushAddress::Apns {
        token: random_hex(32),
        environment,
        topic: TOPIC.into(),
    }
}

/// The shard the relay keeps a push address in: the first byte of the SHA-256 of its platform and token. The
/// same rule as wake/src/ids.rs, written again so a change there is noticed here.
pub fn shard_of(push: &PushAddress) -> u8 {
    Sha256::digest(format!("{}\n{}", push.platform(), push.token()).as_bytes())[0]
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

/// An answer: status, headers (lowercase names), body, and how long it took.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub took: Duration,
}

impl Answer {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap_or(serde_json::Value::Null)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// The agent every test request goes through, kept so connections are reused as a mailbox's would be.
fn shared() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(agent)
}

/// POSTs `body` to `url`, in namespace `ns` (if any) with the limits `config` (if any).
pub fn post(url: &str, ns: Option<&str>, config: Option<&str>, body: &str) -> Answer {
    post_with(url, ns, config, &[], body)
}

/// The same, with more headers.
pub fn post_with(
    url: &str,
    ns: Option<&str>,
    config: Option<&str>,
    extra: &[(&str, &str)],
    body: &str,
) -> Answer {
    let send = |agent: &ureq::Agent| {
        let mut req = agent.post(url);
        if let Some(ns) = ns {
            req = req.header("wake-test-namespace", ns);
        }
        if let Some(c) = config {
            req = req.header("wake-test-config", c);
        }
        for (k, v) in extra {
            req = req.header(*k, *v);
        }
        req.send(body)
    };
    let started = Instant::now();
    // A kept connection wrangler dev has since closed fails at once: then once more, on a new one.
    let mut res = match send(shared()) {
        Ok(res) => res,
        Err(_) => send(&agent()).unwrap(),
    };
    let headers = res
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_owned(), v.to_str().unwrap_or("").to_owned()))
        .collect();
    let body = res.body_mut().read_to_string().unwrap_or_default();
    Answer {
        status: res.status().as_u16(),
        headers,
        body,
        took: started.elapsed(),
    }
}

/// Registers `push`, renewing `current` if given.
pub fn register(
    ns: Option<&str>,
    config: Option<&str>,
    push: &PushAddress,
    current: Option<&str>,
) -> Answer {
    let body = serde_json::to_string(&homefellow_wake_client::RegisterRequest {
        push: push.clone(),
        current: current.map(str::to_owned),
    })
    .unwrap();
    post(
        &format!("{}{}", relay(), homefellow_wake_client::REGISTER_PATH),
        ns,
        config,
        &body,
    )
}

/// Registers `push` and returns its wake address.
pub fn wake_address(ns: Option<&str>, config: Option<&str>, push: &PushAddress) -> String {
    let a = register(ns, config, push, None);
    assert_eq!(a.status, 200, "{a:?}");
    serde_json::from_str::<homefellow_wake_client::RegisterReply>(&a.body)
        .unwrap()
        .wake
}

/// Rings `address` in namespace `ns`, as a mailbox would (no body, nothing else).
pub fn ring(ns: Option<&str>, config: Option<&str>, address: &str) -> Answer {
    post(address, ns, config, "")
}

/// A made-up wake address in the same shard as `address`.
pub fn same_shard(address: &str) -> String {
    let (base, id) = address.rsplit_once('/').unwrap();
    format!("{base}/{}{}", &id[..2], random_hex(32))
}

/// Runs a shard's alarm work now, as if at `at` (ms): the test build's `/test/sweep`.
pub fn sweep(ns: &str, config: Option<&str>, shard: u8, at: i64) {
    let a = post(
        &format!("{}/test/sweep", relay()),
        Some(ns),
        config,
        &format!(r#"{{"shard": {shard}, "at": {at}}}"#),
    );
    assert_eq!(a.status, 204, "{a:?}");
}

/// Now, in ms since 1970.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// The median and 90th percentile of some durations, in ms.
pub fn median_p90(mut d: Vec<Duration>) -> (f64, f64) {
    d.sort();
    let ms = |x: Duration| x.as_secs_f64() * 1000.0;
    (ms(d[d.len() / 2]), ms(d[d.len() * 9 / 10]))
}
