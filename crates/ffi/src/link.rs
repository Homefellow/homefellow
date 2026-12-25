//! How the device reaches its mailbox. The core keeps the mailbox's address and asks this layer's `Connector`
//! for a client; every client it hands out goes through one switch the harness turns to play "offline". While
//! the switch is off, every request fails as if the mailbox didn't answer, which the core handles everywhere.
//!
//! An `http://` address (the test mailbox on the private network) is reached by the HTTP client in Rust. An
//! `https://` one (the hosted mailbox) goes through the phone's own [`Transport`] when the app supplies one (the
//! phone's networking and trust settings), else through the Rust client's own TLS (the command-line device). A
//! household's home hub ([`hub_link`]) is reached by the Rust client, behind the same switch: over HTTP at an
//! `http://` or `https://` address, through its tunnel over iroh at an `iroh://` one.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(test)]
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use homefellow_core::{Connector, MailboxAddress, SharedHubLink, SharedMailbox, SyncError};
use homefellow_mailbox_client::{HttpMailbox, HubClient};
use homefellow_protocol::hub::{HubAnswer, HubCall, HubLink, NoAnswer};
use homefellow_protocol::mailbox::*;
use homefellow_protocol::{Mailbox, MailboxError, MemberList};

use crate::transport::{ForeignMailbox, Transport};

/// How long one request to the mailbox may take.
const TIMEOUT: Duration = Duration::from_secs(20);

/// What the transport error says when the switch is off, so a reply can tell offline from no answer.
pub use homefellow_commands::error::OFFLINE_MESSAGE;

/// The offline switch, shared by every client the connector makes.
#[derive(Debug, Default)]
pub struct Switch {
    pub(crate) writer: Arc<crate::writer::Writer>,
    offline: AtomicBool,
    /// Refuse `http://` (the app's release builds).
    https_only: AtomicBool,
    /// For the tests: how many more requests get through before the line drops.
    #[cfg(test)]
    pub(crate) budget: Mutex<Option<usize>>,
}

impl Switch {
    /// Cuts the line, or restores it.
    pub fn set_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::SeqCst);
    }

    /// Refuses `http://` mailboxes from now on, or allows them again.
    pub fn set_https_only(&self, on: bool) {
        self.https_only.store(on, Ordering::SeqCst);
    }

    /// Whether plain `http://` mailboxes are refused.
    pub fn https_only(&self) -> bool {
        self.https_only.load(Ordering::SeqCst)
    }

    /// Whether the line is cut.
    pub fn offline(&self) -> bool {
        self.offline.load(Ordering::SeqCst)
    }

    fn pass(&self) -> Result<(), MailboxError> {
        if self.offline() {
            return Err(MailboxError::Transport {
                message: OFFLINE_MESSAGE.into(),
            });
        }
        #[cfg(test)]
        {
            let mut budget = self.budget.lock().unwrap_or_else(PoisonError::into_inner);
            match budget.as_mut() {
                Some(0) => {
                    return Err(MailboxError::Transport {
                        message: "the test cut the line".into(),
                    })
                }
                Some(n) => *n -= 1,
                None => {}
            }
        }
        Ok(())
    }
}

/// A connector making a client for each address, each behind `switch`: the phone's transport for `https://`
/// when there is one, else the Rust client.
pub fn connector(switch: Arc<Switch>, transport: Option<Arc<dyn Transport>>) -> Connector {
    Arc::new(move |address: &MailboxAddress| {
        let a = address.as_str();
        if switch.https_only.load(Ordering::SeqCst) && !a.starts_with("https://") {
            return Err(SyncError::BadAddress);
        }
        let inner: Box<dyn Mailbox + Send + Sync> =
            match (a.starts_with("https://"), transport.as_ref()) {
                (true, Some(t)) => Box::new(ForeignMailbox::new(a, t.clone())),
                _ if a.starts_with("https://") || a.starts_with("http://") => {
                    Box::new(HttpMailbox::new(a, TIMEOUT))
                }
                _ => return Err(SyncError::BadAddress),
            };
        Ok(Arc::new(Gate {
            inner,
            switch: switch.clone(),
        }) as SharedMailbox)
    })
}

/// How the device reaches a household's home hub: the Rust client (HTTP, or the hub's tunnel over iroh), behind
/// the same switch. A hub's requests' bodies and answers are sealed under the household's key, so a plain `http://`
/// hub is reached even when mailboxes must be `https://`.
pub fn hub_link(switch: Arc<Switch>) -> SharedHubLink {
    Arc::new(HubGate {
        inner: HubClient::default(),
        switch,
    })
}

/// The hub client behind the switch.
struct HubGate {
    inner: HubClient,
    switch: Arc<Switch>,
}

impl HubLink for HubGate {
    fn send(&self, call: &HubCall<'_>) -> Result<HubAnswer, NoAnswer> {
        if self.switch.offline() {
            return Err(NoAnswer(OFFLINE_MESSAGE.into()));
        }
        self.inner.send(call)
    }
}

/// One mailbox client behind the switch.
struct Gate {
    inner: Box<dyn Mailbox + Send + Sync>,
    switch: Arc<Switch>,
}

impl Gate {
    fn go<T>(
        &self,
        f: impl FnOnce(&dyn Mailbox) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        self.switch.pass()?;
        self.switch.writer.exchange(|| f(self.inner.as_ref()))
    }
}

impl Mailbox for Gate {
    fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
        self.go(|m| m.start(r))
    }
    fn join(&self, r: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        self.go(|m| m.join(r))
    }
    fn leave_invite(&self, r: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        self.go(|m| m.leave_invite(r))
    }
    fn remove_device(&self, r: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        self.go(|m| m.remove_device(r))
    }
    fn read_members(&self, r: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        self.go(|m| m.read_members(r))
    }
    fn collect_keys(&self, r: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        self.go(|m| m.collect_keys(r))
    }
    fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        self.go(|m| m.send_bundle(r))
    }
    fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        self.go(|m| m.collect(r))
    }
    fn put_file(&self, r: &Authed<PutFile>) -> Result<Done, MailboxError> {
        self.go(|m| m.put_file(r))
    }
    fn get_file(&self, r: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        self.go(|m| m.get_file(r))
    }
    fn set_wake(&self, r: &Authed<SetWake>) -> Result<Done, MailboxError> {
        self.go(|m| m.set_wake(r))
    }
    fn set_recovery(&self, r: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        self.go(|m| m.set_recovery(r))
    }
    fn lookup_recovery(&self, r: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        self.go(|m| m.lookup_recovery(r))
    }
    fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        self.go(|m| m.use_recovery(r))
    }
    fn acknowledge(&self, r: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        self.go(|m| m.acknowledge(r))
    }
    fn read_membership(&self, r: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        self.go(|m| m.read_membership(r))
    }
    fn put_invite_copy(&self, r: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        self.go(|m| m.put_invite_copy(r))
    }
    fn get_invite_copy(&self, r: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        self.go(|m| m.get_invite_copy(r))
    }
    fn want_copy(&self, r: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        self.go(|m| m.want_copy(r))
    }
    fn read_wanted(&self, r: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        self.go(|m| m.read_wanted(r))
    }
    fn put_wanted_copy(&self, r: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        self.go(|m| m.put_wanted_copy(r))
    }
    fn get_wanted_copy(&self, r: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        self.go(|m| m.get_wanted_copy(r))
    }
    fn want_file(&self, r: &Authed<WantFile>) -> Result<Done, MailboxError> {
        self.go(|m| m.want_file(r))
    }
    fn cancel_invite(&self, r: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        self.go(|m| m.cancel_invite(r))
    }
}
