//! A blocking HTTP client for the mailbox, implementing the protocol crate's `Mailbox` trait, and for a
//! household's home hub, implementing its `HubLink` trait ([`HttpHub`]). No async runtime, so it builds for an
//! iPhone. With the `iroh` feature, a hub away from home is reached through its tunnel too (`IrohHub`, `iroh://`
//! addresses, on a small runtime of its own), and [`HubClient`] takes a hub at either kind of address. An `https://` address is reached over TLS: through Apple's Security framework and the system's trust
//! store on Apple's systems, through rustls and Mozilla's roots elsewhere. Every call has a timeout, every answer
//! a size limit, and redirects are never followed. A refusal comes back as the protocol's typed `MailboxError`;
//! anything unreadable, or no answer at all, is `Transport`.
#![forbid(unsafe_code)]

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use ureq::tls::{Certificate, RootCerts, TlsConfig, TlsProvider};

#[cfg(feature = "iroh")]
mod iroh_hub;
#[cfg(feature = "iroh")]
pub use iroh_hub::{IrohHub, TUNNEL_CONNECT_TIMEOUT};
#[cfg(feature = "watch")]
pub mod watch;

use homefellow_protocol::mailbox::{
    parse_http_error, parse_retry_after, Acknowledge, Authed, CancelInvite, CollectAfter,
    CollectKeys, Collected, CollectedKeys, CopyPart, CopyWanted, Done, GetFile, GetInviteCopy,
    GetWantedCopy, JoinRequest, JoinResponse, LeaveInvite, LookupRecovery, PutFile, PutInviteCopy,
    PutWantedCopy, ReadMembers, ReadMembership, ReadWanted, Receipt, RecoveryLookup,
    RecoveryResponse, RemoveRequest, Request, RequestAuth, SealedFile, SendBundle,
    SetRecoveryRequest, SetWake, StartRequest, UseRecoveryRequest, WantCopy, WantFile, Wanted,
    HEADER_APP, HEADER_PROTOCOL, PROTOCOL_VERSION,
};
use homefellow_protocol::{Mailbox, MailboxError, MemberList};

/// How long a call may take before it gives up, unless set otherwise.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// The largest answer read, unless set otherwise: well above the mailbox's page of collected items.
pub const DEFAULT_RESPONSE_LIMIT: u64 = 32 * 1024 * 1024;

/// Headers added to every request, worked out afresh for each one.
pub type ExtraHeaders = Arc<dyn Fn() -> Vec<(String, String)> + Send + Sync>;

/// A mailbox reached over HTTP or HTTPS.
#[derive(Clone)]
pub struct HttpMailbox {
    base: String,
    agent: ureq::Agent,
    timeout: Duration,
    response_limit: u64,
    extra_headers: Option<ExtraHeaders>,
}

impl fmt::Debug for HttpMailbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpMailbox")
            .field("base", &self.base)
            .field("response_limit", &self.response_limit)
            .finish_non_exhaustive()
    }
}

/// A root certificate that doesn't read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadCertificate;

impl fmt::Display for BadCertificate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a PEM certificate")
    }
}

impl std::error::Error for BadCertificate {}

fn agent(timeout: Duration, roots: Option<RootCerts>) -> ureq::Agent {
    agent_with(timeout, None, roots)
}

fn agent_with(
    timeout: Duration,
    connect: Option<Duration>,
    roots: Option<RootCerts>,
) -> ureq::Agent {
    #[cfg(target_vendor = "apple")]
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(roots.unwrap_or(RootCerts::PlatformVerifier));
    #[cfg(not(target_vendor = "apple"))]
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(roots.unwrap_or(RootCerts::WebPki));
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .timeout_connect(connect)
        .http_status_as_error(false)
        // The mailbox never redirects; following one would send a signed request somewhere else.
        .max_redirects(0)
        .max_redirects_will_error(false)
        // Never a proxy from the environment: a signed request goes only to the address the device was given.
        .proxy(None)
        .tls_config(tls.build())
        .build();
    ureq::Agent::new_with_config(config)
}

fn transport(message: impl Into<String>) -> MailboxError {
    MailboxError::Transport {
        message: message.into(),
    }
}

impl HttpMailbox {
    /// A client for the mailbox at `base_url` (such as `http://192.0.2.10:8080` or `https://mailbox.example`),
    /// with a timeout on every call.
    pub fn new(base_url: &str, timeout: Duration) -> Self {
        HttpMailbox {
            base: base_url.trim_end_matches('/').to_owned(),
            agent: agent(timeout, None),
            timeout,
            response_limit: DEFAULT_RESPONSE_LIMIT,
            extra_headers: None,
        }
    }

    /// Trusts only the certificates in `pem` for `https` addresses, instead of the usual roots: for a mailbox
    /// with a certificate of its own, such as a family's server or a local test mailbox.
    pub fn with_root_certificates(mut self, pem: &[u8]) -> Result<Self, BadCertificate> {
        let certs: Vec<Certificate<'static>> = ureq::tls::parse_pem(pem)
            .filter_map(|item| match item {
                Ok(ureq::tls::PemItem::Certificate(c)) => Some(Ok(c)),
                Ok(_) => None,
                Err(_) => Some(Err(BadCertificate)),
            })
            .collect::<Result<_, _>>()?;
        if certs.is_empty() {
            return Err(BadCertificate);
        }
        self.agent = agent(self.timeout, Some(RootCerts::new_with_certs(&certs)));
        Ok(self)
    }

    /// Adds the headers `headers` gives to every request, asked afresh each time: how a test drives a test
    /// build of the mailbox (its clock, for one). Never needed to talk to a real mailbox.
    pub fn with_extra_headers(mut self, headers: ExtraHeaders) -> Self {
        self.extra_headers = Some(headers);
        self
    }

    /// Sets the largest answer this client reads.
    pub fn with_response_limit(mut self, bytes: u64) -> Self {
        self.response_limit = bytes;
        self
    }

    fn call<R: Request>(
        &self,
        request: &R,
        auth: Option<&RequestAuth>,
    ) -> Result<R::Response, MailboxError> {
        let body = request.body()?;
        let mut call = self
            .agent
            .post(format!("{}{}", self.base, R::PATH))
            .header("Content-Type", "application/json")
            .header(HEADER_PROTOCOL, PROTOCOL_VERSION.to_string())
            .header(HEADER_APP, env!("CARGO_PKG_VERSION"));
        if let Some(extra) = &self.extra_headers {
            for (name, value) in extra() {
                call = call.header(name, value);
            }
        }
        if let Some(auth) = auth {
            for (name, value) in auth.to_headers() {
                call = call.header(name, value);
            }
        }
        let response = call.send(&body[..]).map_err(|e| transport(e.to_string()))?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(parse_retry_after);
        let bytes = response
            .into_body()
            .with_config()
            .limit(self.response_limit)
            .read_to_vec()
            .map_err(|e| transport(e.to_string()))?;
        if (200..300).contains(&status) {
            serde_json::from_slice(&bytes).map_err(|e| MailboxError::UnreadableResponse {
                message: format!("unreadable answer: {e}"),
            })
        } else {
            Err(parse_http_error(status, R::PATH, &bytes, retry_after))
        }
    }

    fn authed<R: Request>(&self, request: &Authed<R>) -> Result<R::Response, MailboxError> {
        self.call(&request.request, Some(&request.auth))
    }
}

impl Mailbox for HttpMailbox {
    fn start(&self, request: &StartRequest) -> Result<MemberList, MailboxError> {
        self.call(request, None)
    }
    fn join(&self, request: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        self.call(request, None)
    }
    fn leave_invite(&self, request: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn remove_device(&self, request: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        self.authed(request)
    }
    fn read_members(&self, request: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        self.authed(request)
    }
    fn collect_keys(&self, request: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        self.authed(request)
    }
    fn send_bundle(&self, request: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        self.authed(request)
    }
    fn collect(&self, request: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        self.authed(request)
    }
    fn put_file(&self, request: &Authed<PutFile>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn get_file(&self, request: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        self.authed(request)
    }
    fn set_wake(&self, request: &Authed<SetWake>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn set_recovery(&self, request: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn lookup_recovery(&self, request: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        self.call(request, None)
    }
    fn use_recovery(&self, request: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        self.call(request, None)
    }
    fn acknowledge(&self, request: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn read_membership(&self, request: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        self.authed(request)
    }
    fn put_invite_copy(&self, request: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn get_invite_copy(&self, request: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        self.authed(request)
    }
    fn want_copy(&self, request: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        self.authed(request)
    }
    fn read_wanted(&self, request: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        self.authed(request)
    }
    fn put_wanted_copy(&self, request: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn get_wanted_copy(&self, request: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        self.authed(request)
    }
    fn want_file(&self, request: &Authed<WantFile>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
    fn cancel_invite(&self, request: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        self.authed(request)
    }
}

/// The largest answer read from a home hub, unless set otherwise: a print-size original, sealed.
pub const DEFAULT_HUB_RESPONSE_LIMIT: u64 = 256 * 1024 * 1024;
/// How long a call to a home hub may take, unless set otherwise: long enough for a print-size original on Wi-Fi.
pub const DEFAULT_HUB_TIMEOUT: Duration = Duration::from_secs(60);
/// How long reaching a home hub may take: it's on the LAN, so one that's unplugged is said quickly.
pub const HUB_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// A household's home hub reached over HTTP (or HTTPS), implementing the protocol crate's `HubLink`: one request
/// at a time (a `GET`, or a `POST` with a sealed body), with the same agent as the mailbox client's (a timeout on every call, no redirects followed, no
/// proxy from the environment) and a bound on what's read. What a hub answers is sealed under the household's
/// key (`homefellow_protocol::hub`), so plain `http://` on the LAN stays private.
#[derive(Clone)]
pub struct HttpHub {
    agent: ureq::Agent,
    response_limit: u64,
}

impl fmt::Debug for HttpHub {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpHub")
            .field("response_limit", &self.response_limit)
            .finish_non_exhaustive()
    }
}

impl Default for HttpHub {
    fn default() -> Self {
        HttpHub::new(DEFAULT_HUB_TIMEOUT)
    }
}

impl HttpHub {
    /// A client with a timeout on every call (and [`HUB_CONNECT_TIMEOUT`], or less, to reach the hub).
    pub fn new(timeout: Duration) -> Self {
        HttpHub {
            agent: agent_with(timeout, Some(timeout.min(HUB_CONNECT_TIMEOUT)), None),
            response_limit: DEFAULT_HUB_RESPONSE_LIMIT,
        }
    }

    /// Sets the largest answer this client reads.
    pub fn with_response_limit(mut self, bytes: u64) -> Self {
        self.response_limit = bytes;
        self
    }
}

impl homefellow_protocol::hub::HubLink for HttpHub {
    fn send(
        &self,
        call: &homefellow_protocol::hub::HubCall<'_>,
    ) -> Result<homefellow_protocol::hub::HubAnswer, homefellow_protocol::hub::NoAnswer> {
        use homefellow_protocol::hub::{HubAnswer, NoAnswer};
        if !(call.hub_url.starts_with("http://") || call.hub_url.starts_with("https://")) {
            return Err(NoAnswer("not an http:// or https:// address".into()));
        }
        let url = format!("{}{}", call.hub_url, call.target);
        let response = match call.method {
            "GET" => {
                let mut req = self.agent.get(&url);
                for (name, value) in call.headers {
                    req = req.header(*name, value);
                }
                req.call()
            }
            "POST" => {
                let mut req = self.agent.post(&url);
                for (name, value) in call.headers {
                    req = req.header(*name, value);
                }
                req.send(call.body)
            }
            other => return Err(NoAnswer(format!("{other} isn't asked of a hub"))),
        }
        .map_err(|e| NoAnswer(e.to_string()))?;
        let status = response.status().as_u16();
        let kept: Vec<(String, String)> = response
            .headers()
            .iter()
            .filter_map(|(n, v)| {
                Some((n.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_owned()))
            })
            .collect();
        let body = response
            .into_body()
            .with_config()
            .limit(self.response_limit)
            .read_to_vec()
            .map_err(|e| NoAnswer(e.to_string()))?;
        Ok(HubAnswer {
            status,
            headers: kept,
            body,
        })
    }
}

/// A household's home hub at whatever address it was given: `http://` or `https://` through [`HttpHub`] (the LAN,
/// Tailscale), `iroh://` through its tunnel (`IrohHub`, feature `iroh`; without it, such an address is no answer).
#[derive(Debug, Clone, Default)]
pub struct HubClient {
    http: HttpHub,
    #[cfg(feature = "iroh")]
    iroh: IrohHub,
}

impl HubClient {
    /// A client with a timeout on every call, over either.
    pub fn new(timeout: Duration) -> Self {
        HubClient {
            http: HttpHub::new(timeout),
            #[cfg(feature = "iroh")]
            iroh: IrohHub::new(timeout),
        }
    }
}

impl homefellow_protocol::hub::HubLink for HubClient {
    fn send(
        &self,
        call: &homefellow_protocol::hub::HubCall<'_>,
    ) -> Result<homefellow_protocol::hub::HubAnswer, homefellow_protocol::hub::NoAnswer> {
        if call
            .hub_url
            .starts_with(homefellow_protocol::hub::IROH_SCHEME)
        {
            #[cfg(feature = "iroh")]
            return self.iroh.send(call);
            #[cfg(not(feature = "iroh"))]
            return Err(homefellow_protocol::hub::NoAnswer(
                "this build can't reach a home hub through its tunnel (iroh://)".into(),
            ));
        }
        self.http.send(call)
    }
}
