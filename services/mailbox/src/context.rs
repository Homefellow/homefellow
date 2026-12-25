//! A request's context: the mailbox's time and limits for it. In a deployed build the front Worker and every
//! object each read their own clock (`Date.now()`) and their own configuration (`MAILBOX_CONFIG`), and nothing
//! about either travels between them. Only the test build (`test-hooks`) lets a test set the time, the
//! limits, the source a request counts as (which is also a namespace for the global objects), and writes or
//! uploads to fail on purpose; those reach the objects in one header from the front Worker. None of that is
//! compiled into a deployed build.

use homefellow_mailbox::{wire, Config};
use homefellow_protocol::mailbox::PutFile;
use homefellow_protocol::mailbox::Request as _;
use homefellow_protocol::{MailboxError, Moment};
#[cfg(feature = "test-hooks")]
use serde::{Deserialize, Serialize};
use worker::{Env, Request};

use crate::budget;

/// The variable holding the mailbox's limits as JSON (any left out take their defaults).
pub const CONFIG_VAR: &str = "MAILBOX_CONFIG";

/// One request's context.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "test-hooks", derive(Serialize, Deserialize))]
pub struct Context {
    /// The mailbox's time for this request, in ms.
    pub now: i64,
    /// The mailbox's limits.
    pub config: Config,
    /// What a test asked for. Only in the test build.
    #[cfg(feature = "test-hooks")]
    pub test: test_hooks::Asked,
}

fn transport(message: impl Into<String>) -> MailboxError {
    MailboxError::Transport {
        message: message.into(),
    }
}

/// The platform's clock. In a Worker it moves on only between inputs and outputs, which is all a request needs.
pub fn platform_now() -> i64 {
    js_sys::Date::now() as i64
}

/// An alarm's time, `ms` since 1970 by the platform's clock (an `i64` alone would be taken as an offset).
pub fn alarm_at(ms: i64) -> worker::ScheduledTime {
    worker::ScheduledTime::new(js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(
        ms as f64,
    )))
}

/// The configured limits, refused if a file's request couldn't be held within the memory budget.
/// Unknown JSON keys are ignored (rollback-safe) and logged as a warning so typos stand out in logs.
fn configured(env: &Env) -> Result<Config, MailboxError> {
    let config: Config = match env.var(CONFIG_VAR) {
        Ok(v) => {
            let (cfg, unknown) = Config::parse_json(&v.to_string())
                .map_err(|_| transport("the mailbox's configuration doesn't read"))?;
            if !unknown.is_empty() {
                worker::console_warn!(
                    "mailbox config: ignoring unknown key(s): {}",
                    unknown.join(", ")
                );
            }
            cfg
        }
        Err(_) => Config::default(),
    };
    checked(config)
}

fn checked(config: Config) -> Result<Config, MailboxError> {
    if budget::cost(
        budget::OBJECT_FACTOR,
        wire::body_limit(PutFile::PATH, &config),
    ) > budget::BUDGET
    {
        return Err(transport(
            "the configured file size is more than a request may hold in memory",
        ));
    }
    Ok(config)
}

impl Context {
    /// The context for a request arriving at the front Worker, and the source it counts as for the rate
    /// limits.
    pub fn for_request(req: &Request, env: &Env) -> Result<(Context, String), MailboxError> {
        let context = Context {
            now: platform_now(),
            config: configured(env)?,
            #[cfg(feature = "test-hooks")]
            test: test_hooks::Asked::default(),
        };
        let source = source(req);
        #[cfg(feature = "test-hooks")]
        return test_hooks::apply(req, context, source);
        #[cfg(not(feature = "test-hooks"))]
        Ok((context, source))
    }

    /// The context for an object's alarm: its own clock and configuration, in every build.
    pub fn for_alarm(env: &Env) -> Result<Context, MailboxError> {
        Ok(Context {
            now: platform_now(),
            config: configured(env)?,
            #[cfg(feature = "test-hooks")]
            test: test_hooks::Asked::default(),
        })
    }

    /// The context for a request arriving at an object from the front Worker: its own clock and configuration
    /// (in the test build, what the front Worker passed on).
    pub fn for_object(req: &Request, env: &Env) -> Result<Context, MailboxError> {
        #[cfg(feature = "test-hooks")]
        {
            let _ = env;
            test_hooks::from_header(req)
        }
        #[cfg(not(feature = "test-hooks"))]
        {
            let _ = req;
            Ok(Context {
                now: platform_now(),
                config: configured(env)?,
            })
        }
    }

    /// The headers the front Worker passes to an object with a request: none in a deployed build.
    pub fn headers(&self) -> Result<Vec<(&'static str, String)>, MailboxError> {
        #[cfg(feature = "test-hooks")]
        return Ok(vec![(
            test_hooks::CONTEXT_HEADER,
            serde_json::to_string(self).map_err(|_| transport("couldn't write the context"))?,
        )]);
        #[cfg(not(feature = "test-hooks"))]
        Ok(Vec::new())
    }

    /// The time as a moment.
    pub fn moment(&self) -> Result<Moment, MailboxError> {
        Moment::from_millis(self.now)
            .map_err(|_| transport("the mailbox's clock is outside the moments allowed"))
    }

    /// What goes before the names of the global objects: always nothing in a deployed build.
    pub fn namespace(&self) -> &str {
        #[cfg(feature = "test-hooks")]
        return &self.test.namespace;
        #[cfg(not(feature = "test-hooks"))]
        ""
    }

    /// The write to fail on purpose, counting from 1: never, in a deployed build.
    pub fn fail_write(&self) -> Option<u32> {
        #[cfg(feature = "test-hooks")]
        return self.test.fail_write;
        #[cfg(not(feature = "test-hooks"))]
        None
    }

    /// Whether to stop as if the object were reset right after a file's bytes went to R2. Test build only.
    #[cfg(feature = "test-hooks")]
    pub fn abandon_upload(&self) -> bool {
        self.test.abandon_upload
    }

    /// Whether to do what the object's alarm does before the request. Test build only.
    #[cfg(feature = "test-hooks")]
    pub fn alarm_now(&self) -> bool {
        self.test.alarm
    }

    /// Whether to clear the object's in-memory caches before the request, simulating hibernation/eviction.
    /// Test build only.
    #[cfg(feature = "test-hooks")]
    pub fn reset_mem(&self) -> bool {
        self.test.reset_mem
    }

    /// How old a file's pending upload must be before it's swept, and whether to sweep before this request.
    /// An hour, at the object's alarm, in a deployed build.
    pub fn sweep_now(&self) -> Option<i64> {
        #[cfg(feature = "test-hooks")]
        return self.test.sweep_age_ms;
        #[cfg(not(feature = "test-hooks"))]
        None
    }
}

/// Where a request came from, for the rate limits: the caller's address as Cloudflare saw it. An IPv6 address
/// counts by its /48: that's the most an ordinary customer is handed for one site (RFC 6177), so they can't
/// multiply their allowance by choosing addresses within it, as they could within a /64 or a /56.
fn source(req: &Request) -> String {
    let ip = req
        .headers()
        .get("CF-Connecting-IP")
        .ok()
        .flatten()
        .unwrap_or_default();
    source_of(&ip)
}

fn source_of(ip: &str) -> String {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => {
                let s = v6.segments();
                format!("{:x}:{:x}:{:x}::/48", s[0], s[1], s[2])
            }
        },
        Ok(v4) => v4.to_string(),
        Err(_) => "unknown".to_owned(),
    }
}

#[cfg(feature = "test-hooks")]
mod test_hooks {
    //! Compiled only into the build `wrangler.local.toml` runs for check.sh. Every test header is read here.

    use super::*;

    /// The header the front Worker passes the context to an object in. Test build only.
    pub(super) const CONTEXT_HEADER: &str = "hf-context";
    /// The mailbox's time, in ms.
    const NOW: &str = "homefellow-test-now";
    /// The limits, as JSON.
    const CONFIG: &str = "homefellow-test-config";
    /// The source the request counts as; also the namespace of the global pieces, so each test has its own
    /// household cap, rate limits and recovery tickets.
    const SOURCE: &str = "homefellow-test-source";
    /// The write to fail, counting from 1.
    const FAIL_WRITE: &str = "homefellow-test-fail-write";
    /// Stop right after a file's bytes go to R2, as an object reset then would.
    const ABANDON_UPLOAD: &str = "homefellow-test-abandon-upload";
    /// Sweep pending uploads at least this old (ms) before the request.
    const SWEEP_AGE: &str = "homefellow-test-sweep-age";
    /// Do what the object's alarm does (tidy, then sweep) before the request, with the request's clock.
    const ALARM: &str = "homefellow-test-alarm";
    /// Clear in-memory caches before the request, simulating hibernation/eviction.
    const RESET_MEM: &str = "homefellow-test-reset-mem";

    /// What a test asked for.
    #[derive(Debug, Clone, Default, Serialize, Deserialize)]
    pub struct Asked {
        /// Put before the names of the global objects.
        pub namespace: String,
        /// The write to fail on purpose, counting from 1.
        pub fail_write: Option<u32>,
        /// Stop right after a file's bytes go to R2.
        pub abandon_upload: bool,
        /// Sweep pending uploads at least this old before the request.
        pub sweep_age_ms: Option<i64>,
        /// Do what the alarm does before the request.
        #[serde(default)]
        pub alarm: bool,
        /// Clear in-memory caches before the request.
        #[serde(default)]
        pub reset_mem: bool,
    }

    pub(super) fn apply(
        req: &Request,
        mut context: Context,
        mut source: String,
    ) -> Result<(Context, String), MailboxError> {
        let header = |name: &str| req.headers().get(name).ok().flatten();
        let bad = |what: &str| MailboxError::BadRequest {
            message: format!("test header {what}"),
        };
        if let Some(now) = header(NOW) {
            context.now = now.parse().map_err(|_| bad(NOW))?;
        }
        if let Some(config) = header(CONFIG) {
            context.config = checked(serde_json::from_str(&config).map_err(|_| bad(CONFIG))?)?;
        }
        if let Some(s) = header(SOURCE) {
            context.test.namespace = format!("{s}/");
            source = s;
        }
        if let Some(n) = header(FAIL_WRITE) {
            context.test.fail_write = Some(n.parse().map_err(|_| bad(FAIL_WRITE))?);
        }
        context.test.abandon_upload = header(ABANDON_UPLOAD).is_some();
        context.test.alarm = header(ALARM).is_some();
        context.test.reset_mem = header(RESET_MEM).is_some();
        if let Some(n) = header(SWEEP_AGE) {
            context.test.sweep_age_ms = Some(n.parse().map_err(|_| bad(SWEEP_AGE))?);
        }
        Ok((context, source))
    }

    pub(super) fn from_header(req: &Request) -> Result<Context, MailboxError> {
        let text = req
            .headers()
            .get(CONTEXT_HEADER)
            .ok()
            .flatten()
            .ok_or_else(|| transport("no context"))?;
        serde_json::from_str(&text).map_err(|_| transport("the context doesn't read"))
    }
}

#[cfg(test)]
mod tests {
    use super::source_of;

    #[test]
    fn sources_group_ipv6_by_its_48_and_keep_ipv4_whole() {
        assert_eq!(source_of("192.0.2.7"), "192.0.2.7");
        assert_eq!(source_of("2001:db8:1234:5678::1"), "2001:db8:1234::/48");
        assert_eq!(
            source_of("2001:db8:1234:ffff:ffff::9"),
            "2001:db8:1234::/48"
        );
        assert_eq!(source_of("::ffff:192.0.2.7"), "192.0.2.7");
        assert_eq!(source_of(""), "unknown");
        assert_eq!(source_of("not an address"), "unknown");
    }
}
