//! The wake relay's shapes, shared by the relay (`wake/`), the app's core and every mailbox, and [`ring`], the one
//! call a mailbox makes.
//!
//! A device registers its platform push address with the relay ([`RegisterRequest`]) and gets back a wake
//! address ([`RegisterReply`]): an unguessable URL. It gives that URL to its mailbox. When the mailbox has
//! something new for the household it calls [`ring`] with the URL, and the relay sends the device one empty
//! background push. The URL is the only capability: whoever holds it can wake that device, and nothing else.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Where a device registers: `POST` a [`RegisterRequest`] as JSON, answered with a [`RegisterReply`] or a
/// [`Refusal`].
pub const REGISTER_PATH: &str = "/v1/register";
/// Where a device removes its registration: `POST` an [`UnregisterRequest`]. Always answered 204 once it reads,
/// whether or not there was anything to remove.
pub const UNREGISTER_PATH: &str = "/v1/unregister";
/// Every wake address is the relay's origin, this, and the wake id.
pub const WAKE_PATH_PREFIX: &str = "/w/";
/// The longest wake address a mailbox need accept.
pub const MAX_WAKE_ADDRESS_LEN: usize = 512;

/// A platform push address: where the platform's push service delivers to one app on one device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "platform", rename_all = "snake_case")]
pub enum PushAddress {
    /// Apple's push service.
    Apns {
        /// The device token, as lowercase hex.
        token: String,
        /// Which of Apple's push services issued the token: a build from Xcode gets sandbox tokens.
        environment: ApnsEnvironment,
        /// The app's bundle id, which APNs calls the topic.
        topic: String,
    },
    /// Firebase Cloud Messaging, for Android later. The relay reads it but doesn't serve it yet.
    Fcm {
        /// The FCM registration token.
        token: String,
    },
}

/// Which of Apple's push services a token belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApnsEnvironment {
    /// `api.push.apple.com`: apps from the App Store and TestFlight.
    Production,
    /// `api.sandbox.push.apple.com`: apps built and run from Xcode.
    Sandbox,
}

impl ApnsEnvironment {
    /// The name used on the wire and in the relay's storage.
    pub fn as_str(self) -> &'static str {
        match self {
            ApnsEnvironment::Production => "production",
            ApnsEnvironment::Sandbox => "sandbox",
        }
    }
}

/// What is wrong with a request's shape. Each is its own value so a caller can act without reading a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// The body isn't the request's JSON.
    NotJson,
    /// The body is larger than any request of its kind.
    TooLarge,
    /// The push token isn't the platform's shape (APNs: lowercase hex, 32 to 100 bytes).
    Token,
    /// The topic isn't a bundle id's shape.
    Topic,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Problem::NotJson => "the body isn't the request's JSON",
            Problem::TooLarge => "the body is too large",
            Problem::Token => "the push token isn't the platform's shape",
            Problem::Topic => "the topic isn't a bundle id",
        })
    }
}

impl std::error::Error for Problem {}

/// The shortest and longest APNs token, in hex characters (32 and 100 bytes). Apple's are 32 bytes today and
/// Apple says they may grow.
const APNS_TOKEN_HEX: std::ops::RangeInclusive<usize> = 64..=200;
/// The longest bundle id Apple allows.
const MAX_TOPIC: usize = 155;
/// The longest FCM token read (they are about 160 characters today).
const MAX_FCM_TOKEN: usize = 4096;

impl PushAddress {
    /// Checks the address's shape, both edges of every length. Whatever passes is stored and sent exactly as
    /// given, so it reads back identical.
    pub fn check(&self) -> Result<(), Problem> {
        match self {
            PushAddress::Apns { token, topic, .. } => {
                let hex = token
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
                if !hex || token.len() % 2 != 0 || !APNS_TOKEN_HEX.contains(&token.len()) {
                    return Err(Problem::Token);
                }
                let shape = topic
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
                let ends = topic.starts_with('.') || topic.ends_with('.') || topic.contains("..");
                if topic.is_empty() || topic.len() > MAX_TOPIC || !shape || ends {
                    return Err(Problem::Topic);
                }
                Ok(())
            }
            PushAddress::Fcm { token } => {
                let shape = token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b));
                if token.is_empty() || token.len() > MAX_FCM_TOKEN || !shape {
                    return Err(Problem::Token);
                }
                Ok(())
            }
        }
    }

    /// The platform's name, as stored.
    pub fn platform(&self) -> &'static str {
        match self {
            PushAddress::Apns { .. } => "apns",
            PushAddress::Fcm { .. } => "fcm",
        }
    }

    /// The token, whatever the platform.
    pub fn token(&self) -> &str {
        match self {
            PushAddress::Apns { token, .. } | PushAddress::Fcm { token } => token,
        }
    }
}

/// A device registering, or renewing its registration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterRequest {
    /// The device's push address.
    pub push: PushAddress,
    /// The wake address the device holds now, if any. If it is still this push address's, the same address is
    /// returned and its registration kept fresh; otherwise any registration for this push address is replaced
    /// by a new one with a new wake address. Knowing a push address alone never reveals its wake address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
}

/// The relay's answer to a registration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterReply {
    /// The wake address: give it to the mailbox. If it differs from the one the device sent as `current`, the
    /// old one no longer wakes anything.
    pub wake: String,
}

/// A device removing its registration. It must name both its wake address and its push address, so neither a
/// mailbox (which knows only the first) nor anyone holding a token (only the second) can remove it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnregisterRequest {
    /// The wake address to stop.
    pub wake: String,
    /// The push address it was registered for.
    pub push: PushAddress,
}

/// Why the relay refused a registration. The body of every refusal, as JSON, tagged by `error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum Refusal {
    /// The request's shape is wrong (HTTP 400).
    BadRequest {
        /// What is wrong.
        problem: Problem,
    },
    /// This relay doesn't push to that app, or not in that environment (HTTP 403).
    TopicNotServed,
    /// This relay doesn't push to that platform yet (HTTP 501): FCM for now.
    PlatformNotServed,
    /// Too many registrations from this network lately (HTTP 429). Try again after this many seconds.
    TooManyTries {
        /// Seconds until a registration from here is taken again.
        retry_after_secs: u64,
    },
    /// The relay holds as many registrations as it is set to (HTTP 503). Waking is optional: carry on without.
    Full,
    /// The relay can't serve now (HTTP 503).
    Unavailable,
}

impl Refusal {
    /// The HTTP status the relay answers this refusal with.
    pub fn status(&self) -> u16 {
        match self {
            Refusal::BadRequest { .. } => 400,
            Refusal::TopicNotServed => 403,
            Refusal::PlatformNotServed => 501,
            Refusal::TooManyTries { .. } => 429,
            Refusal::Full | Refusal::Unavailable => 503,
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::BadRequest { problem } => write!(f, "bad request: {problem}"),
            Refusal::TopicNotServed => f.write_str("this relay doesn't push to that app"),
            Refusal::PlatformNotServed => {
                f.write_str("this relay doesn't push to that platform yet")
            }
            Refusal::TooManyTries { retry_after_secs } => write!(
                f,
                "too many registrations; try again in {retry_after_secs} s"
            ),
            Refusal::Full => f.write_str("the relay is full"),
            Refusal::Unavailable => f.write_str("the relay can't serve now"),
        }
    }
}

impl std::error::Error for Refusal {}

/// Why a mailbox won't keep, or ring, a wake address. Each is its own value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeAddressError {
    /// Not a wake address's shape: too long, not visible ASCII, a fragment, a query, a user, no host, or a path
    /// not under `/w/`.
    Shape,
    /// Not `https://`.
    NotHttps,
    /// The host is a loopback, private, link-local or local name or address.
    PrivateHost,
    /// The origin isn't one of the relays the mailbox's operator listed.
    OriginNotAllowed,
}

impl std::fmt::Display for WakeAddressError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            WakeAddressError::Shape => "not a wake address",
            WakeAddressError::NotHttps => "a wake address must be https",
            WakeAddressError::PrivateHost => {
                "a wake address can't be on a loopback, private or local host"
            }
            WakeAddressError::OriginNotAllowed => "not one of the relays this mailbox rings",
        })
    }
}

impl std::error::Error for WakeAddressError {}

/// An origin as compared: `https://` + lowercase host + `:port` unless 443.
fn split_origin(scheme_rest: &str) -> Option<(String, String)> {
    let (authority, path) = match scheme_rest.find('/') {
        Some(i) => scheme_rest.split_at(i),
        None => (scheme_rest, ""),
    };
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let (h, after) = rest.split_once(']')?;
        (
            format!("[{}]", h.to_ascii_lowercase()),
            after
                .strip_prefix(':')
                .map(str::to_owned)
                .or_else(|| after.is_empty().then(String::new))?,
        )
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_ascii_lowercase(), p.to_owned()),
            None => (authority.to_ascii_lowercase(), String::new()),
        }
    };
    if host.is_empty()
        || host == "[]"
        || !port.bytes().all(|b| b.is_ascii_digit())
        || port.len() > 5
    {
        return None;
    }
    let port = match port.as_str() {
        "" | "443" => String::new(),
        p => format!(
            ":{}",
            match p.trim_start_matches('0') {
                "" => "0",
                t => t,
            }
        ),
    };
    Some((format!("https://{host}{port}"), path.to_owned()))
}

/// Whether `host` (lowercase, IPv6 in brackets) names this machine, a private network or a link.
fn private_host(host: &str) -> bool {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    let v4 = |a: Ipv4Addr| {
        let o = a.octets();
        a.is_loopback() || a.is_private() || a.is_link_local() || a.is_unspecified() || a.is_broadcast()
            // 100.64.0.0/10, shared by carriers and by Tailscale.
            || (o[0] == 100 && (64..128).contains(&o[1]))
            || o[0] == 0
    };
    let v6 = |a: Ipv6Addr| {
        let s = a.segments();
        a.is_loopback()
            || a.is_unspecified()
            || (s[0] & 0xfe00) == 0xfc00
            || (s[0] & 0xffc0) == 0xfe80
            || a.to_ipv4_mapped().is_some_and(v4)
    };
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return inner.parse::<Ipv6Addr>().map_or(true, v6);
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => v4(a),
        Ok(IpAddr::V6(a)) => v6(a),
        Err(_) => {
            let name = host.trim_end_matches('.');
            name == "localhost"
                || name.ends_with(".localhost")
                || name.ends_with(".local")
                || name.ends_with(".internal")
                || !name.contains('.')
        }
    }
}

/// Checks a wake address before a mailbox keeps it, and again before it rings it: `https://`, a host that
/// isn't loopback, private, link-local or local, an origin among `relays` (the relays the mailbox's operator
/// has chosen, such as `https://wake.homefellow.org`), a path under `/w/`, at most [`MAX_WAKE_ADDRESS_LEN`]
/// bytes of visible ASCII, and no user, query or fragment. A name that only resolves to a private address
/// can't be seen here: the list is what keeps a mailbox from being pointed elsewhere.
pub fn check_wake_address(address: &str, relays: &[&str]) -> Result<(), WakeAddressError> {
    let visible = address
        .bytes()
        .all(|b| (0x21..=0x7e).contains(&b) && b != b'#' && b != b'?');
    if address.len() > MAX_WAKE_ADDRESS_LEN || !visible {
        return Err(WakeAddressError::Shape);
    }
    let Some(rest) = address
        .get(..8)
        .filter(|s| s.eq_ignore_ascii_case("https://"))
        .map(|_| &address[8..])
    else {
        let http = address
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("http://"));
        return Err(if http {
            WakeAddressError::NotHttps
        } else {
            WakeAddressError::Shape
        });
    };
    let (origin, path) = split_origin(rest).ok_or(WakeAddressError::Shape)?;
    if path
        .strip_prefix(WAKE_PATH_PREFIX)
        .is_none_or(|id| id.is_empty() || id.contains('/'))
    {
        return Err(WakeAddressError::Shape);
    }
    let host = origin.trim_start_matches("https://");
    let host = match host.rfind(':') {
        Some(i) if !host.ends_with(']') => &host[..i],
        _ => host,
    };
    if private_host(host) {
        return Err(WakeAddressError::PrivateHost);
    }
    let allowed = relays.iter().any(|r| {
        let r = r.trim_end_matches('/');
        r.get(..8)
            .filter(|s| s.eq_ignore_ascii_case("https://"))
            .and_then(|_| split_origin(&r[8..]))
            .is_some_and(|(o, p)| p.is_empty() && o == origin)
    });
    if !allowed {
        return Err(WakeAddressError::OriginNotAllowed);
    }
    Ok(())
}

#[cfg(feature = "client")]
mod client {
    use std::io::Read;
    use std::sync::OnceLock;
    use std::time::Duration;

    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

    use super::check_wake_address;

    /// How long a ring may take before it's given up: the mailbox's own answer must never wait on a relay.
    pub const RING_TIMEOUT: Duration = Duration::from_secs(2);
    /// The most of an answer's body read: a relay's answer has none.
    pub const RING_RESPONSE_LIMIT: u64 = 1024;

    /// What became of a ring. Only for the mailbox's own counts: neither value is an error to act on.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Rang {
        /// The relay took it (any 2xx). That says nothing about whether a device exists behind the address.
        Taken,
        /// The address was refused, the relay couldn't be reached in time, or answered otherwise.
        NotTaken,
    }

    fn agent() -> &'static ureq::Agent {
        static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
        AGENT.get_or_init(|| {
            #[cfg(target_vendor = "apple")]
            let tls = TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier);
            #[cfg(not(target_vendor = "apple"))]
            let tls = TlsConfig::builder()
                .provider(TlsProvider::Rustls)
                .root_certs(RootCerts::WebPki);
            let config = ureq::Agent::config_builder()
                .timeout_global(Some(RING_TIMEOUT))
                .http_status_as_error(false)
                // A wake address never redirects; following one would let it point the mailbox anywhere.
                .max_redirects(0)
                .max_redirects_will_error(false)
                .proxy(None)
                .tls_config(tls.build())
                .build();
            ureq::Agent::new_with_config(config)
        })
    }

    /// Rings a wake address: [`check_wake_address`] against `relays`, then one `POST` with no body, given up
    /// after [`RING_TIMEOUT`], reading at most [`RING_RESPONSE_LIMIT`] bytes of the answer. Never fails and never
    /// panics: whatever happens, the caller carries on. Blocking; call it off any path a device is waiting on.
    pub fn ring(address: &str, relays: &[&str]) -> Rang {
        if check_wake_address(address, relays).is_err() {
            return Rang::NotTaken;
        }
        post_empty(agent(), address)
    }

    /// The POST itself, with no check of the address.
    pub(crate) fn post_empty(agent: &ureq::Agent, address: &str) -> Rang {
        match agent.post(address).send_empty() {
            Ok(mut res) => {
                let taken = res.status().is_success();
                // Read what little there is, and never more: a hostile relay can't make the mailbox hold much.
                let mut sink = Vec::new();
                let _ = res
                    .body_mut()
                    .as_reader()
                    .take(RING_RESPONSE_LIMIT)
                    .read_to_end(&mut sink);
                if taken {
                    Rang::Taken
                } else {
                    Rang::NotTaken
                }
            }
            Err(_) => Rang::NotTaken,
        }
    }

    #[cfg(test)]
    pub(crate) fn test_agent() -> &'static ureq::Agent {
        agent()
    }
}

#[cfg(feature = "client")]
pub use client::{ring, Rang, RING_RESPONSE_LIMIT, RING_TIMEOUT};

#[cfg(all(test, feature = "client"))]
mod ring_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn apns(token: &str, topic: &str) -> PushAddress {
        PushAddress::Apns {
            token: token.into(),
            environment: ApnsEnvironment::Production,
            topic: topic.into(),
        }
    }

    #[test]
    fn apns_tokens_are_lowercase_hex_of_32_to_100_bytes() {
        let topic = "org.homefellow.app";
        assert_eq!(apns(&"ab".repeat(32), topic).check(), Ok(()));
        assert_eq!(apns(&"0f".repeat(100), topic).check(), Ok(()));
        assert_eq!(apns(&"ab".repeat(31), topic).check(), Err(Problem::Token));
        assert_eq!(apns(&"ab".repeat(101), topic).check(), Err(Problem::Token));
        assert_eq!(
            apns(&format!("{}a", "ab".repeat(32)), topic).check(),
            Err(Problem::Token)
        );
        assert_eq!(apns(&"AB".repeat(32), topic).check(), Err(Problem::Token));
        assert_eq!(apns(&"zz".repeat(32), topic).check(), Err(Problem::Token));
        assert_eq!(apns("", topic).check(), Err(Problem::Token));
    }

    #[test]
    fn topics_are_bundle_ids() {
        let token = "ab".repeat(32);
        assert_eq!(apns(&token, "org.homefellow.app").check(), Ok(()));
        assert_eq!(apns(&token, &"a".repeat(155)).check(), Ok(()));
        for bad in ["", ".org", "org.", "org..app", "org/app", "org app", "orgé"] {
            assert_eq!(apns(&token, bad).check(), Err(Problem::Topic), "{bad:?}");
        }
        assert_eq!(apns(&token, &"a".repeat(156)).check(), Err(Problem::Topic));
    }

    #[test]
    fn fcm_tokens_are_bounded_on_both_sides() {
        let fcm = |t: &str| PushAddress::Fcm { token: t.into() };
        assert_eq!(fcm("dQw4w9WgXcQ:APA91bH-x_y.z").check(), Ok(()));
        assert_eq!(fcm(&"a".repeat(4096)).check(), Ok(()));
        assert_eq!(fcm("").check(), Err(Problem::Token));
        assert_eq!(fcm(&"a".repeat(4097)).check(), Err(Problem::Token));
        assert_eq!(fcm("a b").check(), Err(Problem::Token));
    }

    #[test]
    fn shapes_read_back_identical() {
        let request = RegisterRequest {
            push: apns(&"ab".repeat(32), "org.homefellow.app"),
            current: None,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(
            json,
            format!(
                r#"{{"push":{{"platform":"apns","token":"{}","environment":"production","topic":"org.homefellow.app"}}}}"#,
                "ab".repeat(32)
            )
        );
        assert_eq!(
            serde_json::from_str::<RegisterRequest>(&json).unwrap(),
            request
        );
        let renew = RegisterRequest {
            push: PushAddress::Fcm { token: "t".into() },
            current: Some("https://wake.example/w/x".into()),
        };
        assert_eq!(
            serde_json::from_str::<RegisterRequest>(&serde_json::to_string(&renew).unwrap())
                .unwrap(),
            renew
        );
        for refusal in [
            Refusal::BadRequest {
                problem: Problem::Token,
            },
            Refusal::TopicNotServed,
            Refusal::PlatformNotServed,
            Refusal::TooManyTries {
                retry_after_secs: 7,
            },
            Refusal::Full,
            Refusal::Unavailable,
        ] {
            let json = serde_json::to_string(&refusal).unwrap();
            assert_eq!(serde_json::from_str::<Refusal>(&json).unwrap(), refusal);
        }
        assert_eq!(
            serde_json::to_string(&Refusal::TooManyTries {
                retry_after_secs: 7
            })
            .unwrap(),
            r#"{"error":"too_many_tries","retry_after_secs":7}"#
        );
    }

    const RELAYS: &[&str] = &["https://wake.homefellow.org", "https://wake.example:8443/"];

    #[test]
    fn a_wake_address_from_a_listed_relay_is_kept() {
        let id = "ab".repeat(33);
        assert_eq!(
            check_wake_address(&format!("https://wake.homefellow.org/w/{id}"), RELAYS),
            Ok(())
        );
        assert_eq!(
            check_wake_address(&format!("HTTPS://Wake.HomeFellow.org:443/w/{id}"), RELAYS),
            Ok(())
        );
        assert_eq!(
            check_wake_address(&format!("https://wake.example:8443/w/{id}"), RELAYS),
            Ok(())
        );
        let long = format!(
            "https://wake.homefellow.org/w/{}",
            "a".repeat(MAX_WAKE_ADDRESS_LEN - 30)
        );
        assert_eq!(long.len(), MAX_WAKE_ADDRESS_LEN);
        assert_eq!(check_wake_address(&long, RELAYS), Ok(()));
        assert_eq!(
            check_wake_address(&format!("{long}a"), RELAYS),
            Err(WakeAddressError::Shape)
        );
    }

    #[test]
    fn only_https_is_rung() {
        for bad in [
            "http://wake.homefellow.org/w/ab",
            "HTTP://wake.homefellow.org/w/ab",
        ] {
            assert_eq!(
                check_wake_address(bad, RELAYS),
                Err(WakeAddressError::NotHttps),
                "{bad}"
            );
        }
        for bad in [
            "ftp://wake.homefellow.org/w/ab",
            "wake.homefellow.org/w/ab",
            "",
        ] {
            assert_eq!(
                check_wake_address(bad, RELAYS),
                Err(WakeAddressError::Shape),
                "{bad}"
            );
        }
    }

    #[test]
    fn only_listed_relays_are_rung() {
        for bad in [
            "https://evil.example/w/ab",
            "https://wake.homefellow.org.evil.example/w/ab",
            "https://wake.example/w/ab",
            "https://wake.example:8444/w/ab",
            "https://wake.homefellow.org:8443/w/ab",
        ] {
            assert_eq!(
                check_wake_address(bad, RELAYS),
                Err(WakeAddressError::OriginNotAllowed),
                "{bad}"
            );
        }
        assert_eq!(
            check_wake_address("https://wake.homefellow.org/w/ab", &[]),
            Err(WakeAddressError::OriginNotAllowed)
        );
        // A listed relay that is itself an http or private origin never matches.
        assert_eq!(
            check_wake_address(
                "https://wake.homefellow.org/w/ab",
                &["http://wake.homefellow.org"]
            ),
            Err(WakeAddressError::OriginNotAllowed)
        );
    }

    #[test]
    fn loopback_private_and_link_local_hosts_are_never_rung_even_if_listed() {
        for host in [
            "127.0.0.1",
            "127.8.9.10",
            "10.0.0.5",
            "172.16.4.4",
            "192.168.1.20",
            "169.254.169.254",
            "100.64.0.7",
            "0.0.0.0",
            "[::1]",
            "[::]",
            "[fc00::1]",
            "[fd12:3456::9]",
            "[fe80::1]",
            "[::ffff:192.168.1.1]",
            "localhost",
            "relay.localhost",
            "printer.local",
            "metadata.google.internal",
            "intranet",
        ] {
            let address = format!("https://{host}/w/ab");
            let listed = format!("https://{host}");
            assert_eq!(
                check_wake_address(&address, &[listed.as_str()]),
                Err(WakeAddressError::PrivateHost),
                "{host}"
            );
        }
        // A public address is fine if listed.
        assert_eq!(
            check_wake_address("https://192.0.2.10/w/ab", &["https://192.0.2.10"]),
            Ok(())
        );
    }

    #[test]
    fn anything_but_a_plain_wake_path_is_refused() {
        for bad in [
            "https://wake.homefellow.org/",
            "https://wake.homefellow.org",
            "https://wake.homefellow.org/w/",
            "https://wake.homefellow.org/x/ab",
            "https://wake.homefellow.org/w/ab/cd",
            "https://wake.homefellow.org/w/ab?x=1",
            "https://wake.homefellow.org/w/ab#f",
            "https://user@wake.homefellow.org/w/ab",
            "https://wake.homefellow.org:99999x/w/ab",
            "https:///w/ab",
            "https://wake.homefellow.org/w/a b",
            "https://wake.homefellow.org/w/\u{e9}",
        ] {
            assert_eq!(
                check_wake_address(bad, RELAYS),
                Err(WakeAddressError::Shape),
                "{bad}"
            );
        }
    }
}
