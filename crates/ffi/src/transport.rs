//! The phone's own HTTPS. The mailbox client in Rust speaks plain HTTP only (no TLS library, so it builds for
//! an iPhone with nothing from the system); a hosted mailbox is `https://`. For those addresses Swift supplies a
//! [`Transport`] over `URLSession`, and [`ForeignMailbox`] sends each request through it exactly as the HTTP
//! client would: a `POST` of the request's canonical body to its path, with its authentication headers.

use std::sync::Arc;

use homefellow_protocol::mailbox::*;
use homefellow_protocol::{Mailbox, MailboxError, MemberList};

/// The largest answer taken from the transport: the same bound as the HTTP client's.
pub const MAX_RESPONSE_BYTES: usize = 32 * 1024 * 1024;

/// One request header.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Header {
    /// Its name.
    pub name: String,
    /// Its value.
    pub value: String,
}

/// What came back: the status and the body.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Response {
    /// The HTTP status.
    pub status: u16,
    /// The body, at most [`MAX_RESPONSE_BYTES`].
    pub body: Vec<u8>,
}

/// Why nothing came back: no connection, a timeout, a certificate that didn't check out.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum TransportError {
    /// No answer, with the system's words for why.
    NoAnswer { reason: String },
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportError::NoAnswer { reason } => write!(f, "no answer: {reason}"),
        }
    }
}

impl std::error::Error for TransportError {}

impl From<uniffi::UnexpectedUniFFICallbackError> for TransportError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        TransportError::NoAnswer { reason: e.reason }
    }
}

/// An HTTPS `POST`, made by the phone. Called on the core's own thread, never the main one; it may block until
/// the answer comes or its timeout passes. It must not follow redirects.
#[uniffi::export(with_foreign)]
pub trait Transport: Send + Sync {
    /// Posts `body` to `url` with these headers and returns the status and body.
    fn post(
        &self,
        url: String,
        headers: Vec<Header>,
        body: Vec<u8>,
    ) -> Result<Response, TransportError>;
}

/// A mailbox reached through a [`Transport`].
pub struct ForeignMailbox {
    base: String,
    transport: Arc<dyn Transport>,
}

fn no_answer(message: impl Into<String>) -> MailboxError {
    MailboxError::Transport {
        message: message.into(),
    }
}

impl ForeignMailbox {
    /// A mailbox at `base` (an `https://` address), through `transport`.
    pub fn new(base: &str, transport: Arc<dyn Transport>) -> ForeignMailbox {
        ForeignMailbox {
            base: base.trim_end_matches('/').to_owned(),
            transport,
        }
    }

    fn call<R: Request>(
        &self,
        request: &R,
        auth: Option<&RequestAuth>,
    ) -> Result<R::Response, MailboxError> {
        let body = request.body()?;
        let mut headers = vec![
            Header {
                name: "Content-Type".into(),
                value: "application/json".into(),
            },
            Header {
                name: HEADER_PROTOCOL.into(),
                value: PROTOCOL_VERSION.to_string(),
            },
            Header {
                name: HEADER_APP.into(),
                value: env!("CARGO_PKG_VERSION").into(),
            },
        ];
        if let Some(auth) = auth {
            headers.extend(auth.to_headers().into_iter().map(|(name, value)| Header {
                name: name.into(),
                value,
            }));
        }
        let response = self
            .transport
            .post(format!("{}{}", self.base, R::PATH), headers, body)
            .map_err(|e| no_answer(e.to_string()))?;
        if response.body.len() > MAX_RESPONSE_BYTES {
            return Err(no_answer("the answer is too large"));
        }
        if (200..300).contains(&response.status) {
            serde_json::from_slice(&response.body).map_err(|e| MailboxError::UnreadableResponse {
                message: format!("unreadable answer: {e}"),
            })
        } else {
            Err(parse_http_error(
                response.status,
                R::PATH,
                &response.body,
                None,
            ))
        }
    }

    fn authed<R: Request>(&self, request: &Authed<R>) -> Result<R::Response, MailboxError> {
        self.call(&request.request, Some(&request.auth))
    }
}

impl Mailbox for ForeignMailbox {
    fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
        self.call(r, None)
    }
    fn join(&self, r: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        self.call(r, None)
    }
    fn leave_invite(&self, r: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn remove_device(&self, r: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        self.authed(r)
    }
    fn read_members(&self, r: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        self.authed(r)
    }
    fn collect_keys(&self, r: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        self.authed(r)
    }
    fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        self.authed(r)
    }
    fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        self.authed(r)
    }
    fn put_file(&self, r: &Authed<PutFile>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn get_file(&self, r: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        self.authed(r)
    }
    fn set_wake(&self, r: &Authed<SetWake>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn set_recovery(&self, r: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn lookup_recovery(&self, r: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        self.call(r, None)
    }
    fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        self.call(r, None)
    }
    fn acknowledge(&self, r: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn read_membership(&self, r: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        self.authed(r)
    }
    fn put_invite_copy(&self, r: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn get_invite_copy(&self, r: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        self.authed(r)
    }
    fn want_copy(&self, r: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        self.authed(r)
    }
    fn read_wanted(&self, r: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        self.authed(r)
    }
    fn put_wanted_copy(&self, r: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn get_wanted_copy(&self, r: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        self.authed(r)
    }
    fn want_file(&self, r: &Authed<WantFile>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
    fn cancel_invite(&self, r: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        self.authed(r)
    }
}
