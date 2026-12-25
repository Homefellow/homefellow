//! The mailbox's requests as they arrive over HTTP: which paths exist, how a body and its headers are read into
//! a typed request, how an answer or a refusal is written, and each refusal's status. The plain server and the
//! Cloudflare Worker both use this, so the two can't read or answer a request differently.

use homefellow_protocol::mailbox::{
    body_digest, Acknowledge, Authed, CancelInvite, CollectAfter, CollectKeys, GetFile,
    GetInviteCopy, GetWantedCopy, JoinRequest, LeaveInvite, LookupRecovery, PutFile, PutInviteCopy,
    PutWantedCopy, ReadMembers, ReadMembership, ReadWanted, RemoveRequest, Request, RequestAuth,
    SendBundle, SetRecoveryRequest, SetWake, StartRequest, UseRecoveryRequest, WantCopy, WantFile,
    HEADER_AT, HEADER_DEVICE, HEADER_NONCE, HEADER_SIGNATURE, MAX_COPY_PART,
};
use homefellow_protocol::{HouseholdId, MailboxError};
use serde::Serialize;

use crate::rules::ForHousehold;
use crate::Config;

/// Every path the mailbox answers, each taking a `POST`.
pub const PATHS: [&str; 24] = [
    StartRequest::PATH,
    JoinRequest::PATH,
    LeaveInvite::PATH,
    RemoveRequest::PATH,
    ReadMembers::PATH,
    CollectKeys::PATH,
    SendBundle::PATH,
    CollectAfter::PATH,
    PutFile::PATH,
    GetFile::PATH,
    SetWake::PATH,
    SetRecoveryRequest::PATH,
    LookupRecovery::PATH,
    UseRecoveryRequest::PATH,
    Acknowledge::PATH,
    ReadMembership::PATH,
    PutInviteCopy::PATH,
    GetInviteCopy::PATH,
    WantCopy::PATH,
    ReadWanted::PATH,
    PutWantedCopy::PATH,
    GetWantedCopy::PATH,
    WantFile::PATH,
    CancelInvite::PATH,
];

/// The path as one of [`PATHS`], if it is one.
pub fn known_path(path: &str) -> Option<&'static str> {
    PATHS.iter().copied().find(|p| *p == path)
}

/// The refusal for a path the mailbox doesn't know (formats section 11): `unknown_request`, naming the path, cut
/// to 256 bytes so a long one isn't echoed back whole.
pub fn unknown(path: &str) -> MailboxError {
    let mut end = path.len().min(256);
    while !path.is_char_boundary(end) {
        end -= 1;
    }
    MailboxError::UnknownRequest {
        path: path[..end].to_owned(),
    }
}

/// Room around a body's largest part for the rest of its JSON.
const BODY_SLACK: u64 = 64 * 1024;

/// The largest body a request to `path` may carry. Storing a file is the largest, then a part of a copy (1 MB);
/// every other request holds at most a bundle, a welcome package or a wake address, plus signatures and sealed
/// keys, and is small.
pub fn body_limit(path: &str, config: &Config) -> u64 {
    let base64 = |n: u64| n.saturating_add(2) / 3 * 4;
    let small = config
        .bundle_limit()
        .max(base64(config.max_welcome_bytes))
        .max(config.max_wake_bytes as u64);
    let largest = match path {
        p if p == PutFile::PATH => base64(config.max_file_bytes).max(small),
        p if p == PutInviteCopy::PATH || p == PutWantedCopy::PATH => {
            base64(MAX_COPY_PART as u64).max(small)
        }
        _ => small,
    };
    largest.saturating_add(BODY_SLACK)
}

/// The HTTP status for a refusal. The body always says exactly which one.
pub fn status_of(e: &MailboxError) -> u16 {
    match e {
        MailboxError::BadRequest { .. } => 400,
        MailboxError::BadSignature => 401,
        MailboxError::NotAMember | MailboxError::ChildDevice => 403,
        MailboxError::UnknownHousehold | MailboxError::UnknownTicket | MailboxError::NotFound => {
            404
        }
        // Not a credential problem: the request's time was off, or it was seen before.
        MailboxError::StaleRequest { .. } => 409,
        MailboxError::StaleKey { .. }
        | MailboxError::StaleList { .. }
        | MailboxError::AlreadyExists => 409,
        MailboxError::NumbersDontCarryOn { .. } | MailboxError::DifferentBundle => 409,
        MailboxError::TicketUsed | MailboxError::Expired => 410,
        MailboxError::TooLarge { .. } => 413,
        MailboxError::Full => 507,
        MailboxError::TooManyTries { .. } => 429,
        MailboxError::Transport { .. } => 503,
        MailboxError::TooFarBehind { .. } => 410,
        MailboxError::UnknownRequest { .. } => 404,
        MailboxError::UpgradeRequired { .. } => 426,
        MailboxError::Maintenance { .. } => 503,
        MailboxError::HouseholdGone => 410,
        MailboxError::UnreadableResponse { .. } => 502,
        MailboxError::Unknown { status, .. } => {
            if *status >= 400 {
                *status
            } else {
                500
            }
        }
    }
}

/// The reason phrase for a status the mailbox sends.
pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        410 => "Gone",
        413 => "Content Too Large",
        426 => "Upgrade Required",
        429 => "Too Many Requests",
        502 => "Bad Gateway",
        507 => "Insufficient Storage",
        _ => "Service Unavailable",
    }
}

/// A refusal for a request that doesn't follow the format.
pub fn bad(message: impl Into<String>) -> MailboxError {
    MailboxError::BadRequest {
        message: message.into(),
    }
}

/// The status and body for an answer or a refusal.
pub fn encode<T: Serialize>(r: Result<T, MailboxError>) -> (u16, Vec<u8>) {
    let written = r.and_then(|t| {
        serde_json::to_vec(&t).map_err(|_| MailboxError::Transport {
            message: "couldn't write the answer".into(),
        })
    });
    match written {
        Ok(body) => (200, body),
        Err(e) => (status_of(&e), serde_json::to_vec(&e).unwrap_or_default()),
    }
}

/// One request, read and typed.
#[derive(Debug, Clone)]
pub enum Call {
    /// Start a household.
    Start(StartRequest),
    /// Join with a ticket.
    Join(JoinRequest),
    /// Which household a recovery ticket is for.
    LookupRecovery(LookupRecovery),
    /// Use recovery.
    UseRecovery(UseRecoveryRequest),
    /// Leave an invite.
    LeaveInvite(Authed<LeaveInvite>),
    /// Remove a device.
    Remove(Authed<RemoveRequest>),
    /// Read the member list.
    ReadMembers(Authed<ReadMembers>),
    /// Collect my sealed keys.
    CollectKeys(Authed<CollectKeys>),
    /// Send a bundle.
    Send(Authed<SendBundle>),
    /// Collect after a number.
    Collect(Authed<CollectAfter>),
    /// Store a file.
    PutFile(Authed<PutFile>),
    /// Fetch a file.
    GetFile(Authed<GetFile>),
    /// Set how to wake me.
    SetWake(Authed<SetWake>),
    /// Set or change recovery (boxed: it's by far the largest).
    SetRecovery(Box<Authed<SetRecoveryRequest>>),
    /// Say how far I've stored.
    Acknowledge(Authed<Acknowledge>),
    /// Read who belongs after a number.
    ReadMembership(Authed<ReadMembership>),
    /// Leave a part of an invite's copy.
    PutInviteCopy(Authed<PutInviteCopy>),
    /// Fetch a part of my invite's copy.
    GetInviteCopy(Authed<GetInviteCopy>),
    /// Say a copy is wanted.
    WantCopy(Authed<WantCopy>),
    /// What's wanted.
    ReadWanted(Authed<ReadWanted>),
    /// Leave a part of a wanted copy.
    PutWantedCopy(Authed<PutWantedCopy>),
    /// Fetch a part of the answer.
    GetWantedCopy(Authed<GetWantedCopy>),
    /// Say a file is wanted.
    WantFile(Authed<WantFile>),
    /// Cancel an invite.
    CancelInvite(Authed<CancelInvite>),
}

fn parse<R: Request>(body: &[u8]) -> Result<R, MailboxError> {
    serde_json::from_slice(body).map_err(|e| bad(format!("body: {e}")))
}

fn auth(header: &dyn Fn(&str) -> Option<String>) -> Result<RequestAuth, MailboxError> {
    let get = |name: &str| header(name).ok_or_else(|| bad(format!("missing header {name}")));
    RequestAuth::from_headers(
        &get(HEADER_DEVICE)?,
        &get(HEADER_AT)?,
        &get(HEADER_NONCE)?,
        &get(HEADER_SIGNATURE)?,
    )
    .map_err(|e| bad(format!("headers: {e}")))
}

impl Call {
    /// Reads the request at `path` from its body and, for a signed one, its headers (`header` looks one up by
    /// name, ignoring case). The body is read before the headers, so a bad body is the refusal given.
    pub fn parse(
        path: &str,
        header: &dyn Fn(&str) -> Option<String>,
        body: &[u8],
    ) -> Result<Call, MailboxError> {
        macro_rules! authed {
            ($variant:ident) => {{
                let request = parse(body)?;
                Call::$variant(Authed::with_digest(
                    request,
                    auth(header)?,
                    body_digest(body),
                ))
            }};
        }
        Ok(match path {
            p if p == StartRequest::PATH => Call::Start(parse(body)?),
            p if p == JoinRequest::PATH => Call::Join(parse(body)?),
            p if p == LookupRecovery::PATH => Call::LookupRecovery(parse(body)?),
            p if p == UseRecoveryRequest::PATH => Call::UseRecovery(parse(body)?),
            p if p == LeaveInvite::PATH => authed!(LeaveInvite),
            p if p == RemoveRequest::PATH => authed!(Remove),
            p if p == ReadMembers::PATH => authed!(ReadMembers),
            p if p == CollectKeys::PATH => authed!(CollectKeys),
            p if p == SendBundle::PATH => authed!(Send),
            p if p == CollectAfter::PATH => authed!(Collect),
            p if p == PutFile::PATH => authed!(PutFile),
            p if p == GetFile::PATH => authed!(GetFile),
            p if p == SetWake::PATH => authed!(SetWake),
            p if p == Acknowledge::PATH => authed!(Acknowledge),
            p if p == ReadMembership::PATH => authed!(ReadMembership),
            p if p == PutInviteCopy::PATH => authed!(PutInviteCopy),
            p if p == GetInviteCopy::PATH => authed!(GetInviteCopy),
            p if p == WantCopy::PATH => authed!(WantCopy),
            p if p == ReadWanted::PATH => authed!(ReadWanted),
            p if p == PutWantedCopy::PATH => authed!(PutWantedCopy),
            p if p == GetWantedCopy::PATH => authed!(GetWantedCopy),
            p if p == WantFile::PATH => authed!(WantFile),
            p if p == CancelInvite::PATH => authed!(CancelInvite),
            p if p == SetRecoveryRequest::PATH => {
                let request = parse(body)?;
                Call::SetRecovery(Box::new(Authed::with_digest(
                    request,
                    auth(header)?,
                    body_digest(body),
                )))
            }
            other => return Err(unknown(other)),
        })
    }

    /// The household the request names, or `None` for a recovery lookup, which names none.
    pub fn household(&self) -> Option<HouseholdId> {
        Some(match self {
            Call::Start(r) => r.body.household,
            Call::Join(r) => r.body.household,
            Call::LookupRecovery(_) => return None,
            Call::UseRecovery(r) => r.body.household,
            Call::LeaveInvite(r) => r.request.household(),
            Call::Remove(r) => r.request.household(),
            Call::ReadMembers(r) => r.request.household(),
            Call::CollectKeys(r) => r.request.household(),
            Call::Send(r) => r.request.household(),
            Call::Collect(r) => r.request.household(),
            Call::PutFile(r) => r.request.household(),
            Call::GetFile(r) => r.request.household(),
            Call::SetWake(r) => r.request.household(),
            Call::SetRecovery(r) => r.request.household(),
            Call::Acknowledge(r) => r.request.household(),
            Call::ReadMembership(r) => r.request.household(),
            Call::PutInviteCopy(r) => r.request.household(),
            Call::GetInviteCopy(r) => r.request.household(),
            Call::WantCopy(r) => r.request.household(),
            Call::ReadWanted(r) => r.request.household(),
            Call::PutWantedCopy(r) => r.request.household(),
            Call::GetWantedCopy(r) => r.request.household(),
            Call::WantFile(r) => r.request.household(),
            Call::CancelInvite(r) => r.request.household(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_may_be_large() {
        let config = Config::default();
        let file = body_limit(PutFile::PATH, &config);
        assert!(file >= config.max_file_bytes * 4 / 3);
        let copies = [PutInviteCopy::PATH, PutWantedCopy::PATH];
        for path in &copies {
            assert!(body_limit(path, &config) >= MAX_COPY_PART as u64 * 4 / 3);
            assert!(body_limit(path, &config) < file);
        }
        for path in PATHS
            .iter()
            .filter(|p| **p != PutFile::PATH && !copies.contains(p))
        {
            let small = body_limit(path, &config);
            assert!(small < 512 * 1024, "{path}: {small}");
            assert!(small >= config.bundle_limit() && small >= config.max_welcome_bytes * 4 / 3);
        }
        assert_eq!(config.max_body_bytes(), file);
        // A small file limit doesn't make the file path smaller than the rest.
        let tiny = Config {
            max_file_bytes: 10,
            ..Config::default()
        };
        assert_eq!(
            body_limit(PutFile::PATH, &tiny),
            body_limit(SendBundle::PATH, &tiny)
        );
    }
}
