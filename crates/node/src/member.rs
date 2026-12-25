//! The hub as a member of the household: its device (`homefellow_core::Device`) opened over its data folder,
//! joining with an invite as the household's always-on home hub (`Device::join_as_node`, `limits::Role::Node`),
//! and the one rule the hub adds: **it is never a grown-up's device.**
//!
//! As a hub, its own door reads everything and writes only what a grown-up has let it from their phone
//! (`device_settings.node_write_*`), on top of the hub's own `[writes]`. A hub that joined before hubs joined as
//! such (as a device that isn't a grown-up's, or as the household's, shared) takes the role when it starts
//! ([`adopt_node_role`]).
//!
//! A device that isn't a grown-up's can't invite, admit or remove anyone, or change the recovery code: the
//! member list every device checks says so, so even a hub whose computer is taken over can't do any of that.
//! The invite's text doesn't say whose device it's for; the member list does, once joined. So the hub joins,
//! looks, and if it was let in as a grown-up's it deletes its keys and its copy at once and says so (a grown-up
//! then removes it in Settings, then Devices). Wherever else it finds itself a grown-up's device — starting,
//! a tick, a backup — it does the same ([`refuse_grown_ups`]): no grown-up's keys stay on a hub.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use homefellow_core::limits::Role;
use homefellow_core::{
    Connector, Device, KeyStore, MailboxAddress, SharedMailbox, Status, StoreOptions, SyncError,
    SyncReport, SyncResult,
};
use homefellow_protocol::mailbox::*;
use homefellow_protocol::{Mailbox, MailboxError, MemberList, RowId, Value};

use crate::{NodeError, NodeResult};

/// The household's database in the data folder. Its files are kept beside it, in `household.files`.
pub const STORE_FILE: &str = "household.sqlite";
/// The sealed keys' folder in the data folder.
pub const KEYS_DIR: &str = "keys";
/// The lock file that lets one `homefellow-node` at a time open the data folder.
pub const LOCK_FILE: &str = "node.lock";
/// How long one request to the mailbox may take.
pub const MAILBOX_TIMEOUT: Duration = Duration::from_secs(30);

/// The household's database for a data folder.
pub fn store_path(data_dir: &Path) -> PathBuf {
    data_dir.join(STORE_FILE)
}

/// The sealed keys' folder for a data folder.
pub fn keys_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(KEYS_DIR)
}

/// What the hub did for other devices at the mailbox, counted as it happens.
#[derive(Debug, Default)]
pub struct MailboxCounters {
    files_stored: AtomicU64,
    copy_parts: AtomicU64,
}

impl MailboxCounters {
    /// Files stored at the mailbox again because another device asked for them (the hub adds no files of its
    /// own, so every file it stores is one healed).
    pub fn files_stored(&self) -> u64 {
        self.files_stored.load(Ordering::Relaxed)
    }
    /// Parts of copies left for other devices.
    pub fn copy_parts(&self) -> u64 {
        self.copy_parts.load(Ordering::Relaxed)
    }
}

/// A mailbox that counts what the hub does for other devices, and otherwise passes every request through.
pub struct CountingMailbox {
    inner: SharedMailbox,
    counters: Arc<MailboxCounters>,
}

impl CountingMailbox {
    /// Wraps `inner`.
    pub fn new(inner: SharedMailbox, counters: Arc<MailboxCounters>) -> CountingMailbox {
        CountingMailbox { inner, counters }
    }
}

impl Mailbox for CountingMailbox {
    fn start(&self, r: &StartRequest) -> Result<MemberList, MailboxError> {
        self.inner.start(r)
    }
    fn join(&self, r: &JoinRequest) -> Result<JoinResponse, MailboxError> {
        self.inner.join(r)
    }
    fn leave_invite(&self, r: &Authed<LeaveInvite>) -> Result<Done, MailboxError> {
        self.inner.leave_invite(r)
    }
    fn remove_device(&self, r: &Authed<RemoveRequest>) -> Result<MemberList, MailboxError> {
        self.inner.remove_device(r)
    }
    fn read_members(&self, r: &Authed<ReadMembers>) -> Result<MemberList, MailboxError> {
        self.inner.read_members(r)
    }
    fn collect_keys(&self, r: &Authed<CollectKeys>) -> Result<CollectedKeys, MailboxError> {
        self.inner.collect_keys(r)
    }
    fn send_bundle(&self, r: &Authed<SendBundle>) -> Result<Receipt, MailboxError> {
        self.inner.send_bundle(r)
    }
    fn collect(&self, r: &Authed<CollectAfter>) -> Result<Collected, MailboxError> {
        self.inner.collect(r)
    }
    fn put_file(&self, r: &Authed<PutFile>) -> Result<Done, MailboxError> {
        let done = self.inner.put_file(r)?;
        self.counters.files_stored.fetch_add(1, Ordering::Relaxed);
        Ok(done)
    }
    fn get_file(&self, r: &Authed<GetFile>) -> Result<SealedFile, MailboxError> {
        self.inner.get_file(r)
    }
    fn set_wake(&self, r: &Authed<SetWake>) -> Result<Done, MailboxError> {
        self.inner.set_wake(r)
    }
    fn set_recovery(&self, r: &Authed<SetRecoveryRequest>) -> Result<Done, MailboxError> {
        self.inner.set_recovery(r)
    }
    fn lookup_recovery(&self, r: &LookupRecovery) -> Result<RecoveryLookup, MailboxError> {
        self.inner.lookup_recovery(r)
    }
    fn use_recovery(&self, r: &UseRecoveryRequest) -> Result<RecoveryResponse, MailboxError> {
        self.inner.use_recovery(r)
    }
    fn acknowledge(&self, r: &Authed<Acknowledge>) -> Result<Done, MailboxError> {
        self.inner.acknowledge(r)
    }
    fn read_membership(&self, r: &Authed<ReadMembership>) -> Result<Collected, MailboxError> {
        self.inner.read_membership(r)
    }
    fn put_invite_copy(&self, r: &Authed<PutInviteCopy>) -> Result<Done, MailboxError> {
        self.inner.put_invite_copy(r)
    }
    fn get_invite_copy(&self, r: &Authed<GetInviteCopy>) -> Result<CopyPart, MailboxError> {
        self.inner.get_invite_copy(r)
    }
    fn want_copy(&self, r: &Authed<WantCopy>) -> Result<CopyWanted, MailboxError> {
        self.inner.want_copy(r)
    }
    fn read_wanted(&self, r: &Authed<ReadWanted>) -> Result<Wanted, MailboxError> {
        self.inner.read_wanted(r)
    }
    fn put_wanted_copy(&self, r: &Authed<PutWantedCopy>) -> Result<Done, MailboxError> {
        let done = self.inner.put_wanted_copy(r)?;
        self.counters.copy_parts.fetch_add(1, Ordering::Relaxed);
        Ok(done)
    }
    fn get_wanted_copy(&self, r: &Authed<GetWantedCopy>) -> Result<CopyPart, MailboxError> {
        self.inner.get_wanted_copy(r)
    }
    fn want_file(&self, r: &Authed<WantFile>) -> Result<Done, MailboxError> {
        self.inner.want_file(r)
    }
    fn cancel_invite(&self, r: &Authed<CancelInvite>) -> Result<Done, MailboxError> {
        self.inner.cancel_invite(r)
    }
}

/// A connector whose every mailbox is counted.
pub fn counting_connector(inner: Connector, counters: Arc<MailboxCounters>) -> Connector {
    Arc::new(move |a: &MailboxAddress| -> SyncResult<SharedMailbox> {
        let m = inner.connect(a)?;
        Ok(Arc::new(CountingMailbox::new(m, counters.clone())))
    })
}

/// The hub's connector: HTTP(S) to the address the invite named, counted.
pub fn http_connector(counters: Arc<MailboxCounters>) -> Connector {
    let http: Connector = Arc::new(|a: &MailboxAddress| -> SyncResult<SharedMailbox> {
        Ok(Arc::new(homefellow_mailbox_client::HttpMailbox::new(
            a.as_str(),
            MAILBOX_TIMEOUT,
        )))
    });
    counting_connector(http, counters)
}

/// Opens the hub's device over its data folder (made if needed, readable only by this user).
pub fn open_device(
    data_dir: &Path,
    keys: Box<dyn KeyStore>,
    connector: Connector,
    options: StoreOptions,
) -> NodeResult<Device> {
    crate::keystore::make_private_dir(data_dir)?;
    Ok(Device::open(
        store_path(data_dir),
        options,
        keys,
        connector,
    )?)
}

/// The invite's text inside whatever was pasted: the code alone (`hf1-…`) or a link holding it
/// (`homefellow://join?invite=hf1-…`).
pub fn invite_text(pasted: &str) -> NodeResult<String> {
    let lower = pasted.trim().to_ascii_lowercase();
    let start = lower.find("hf1-").ok_or(NodeError::BadInvite)?;
    let code: String = lower[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    homefellow_core::Invite::parse(&code).map_err(|_| NodeError::BadInvite)?;
    Ok(code)
}

/// Where the hub stands, as the console says it.
pub fn standing(device: &Device) -> NodeResult<Status> {
    Ok(device.status()?)
}

/// Whether the device is a grown-up's, as its member list has it (`None` until it has collected its own
/// admission).
pub fn is_grown_ups(device: &Device) -> NodeResult<Option<bool>> {
    Ok(match device.status()? {
        Status::Member { adult, .. } => adult,
        _ => None,
    })
}

/// If the hub is a grown-up's device (let in by a grown-up's invite or admission), deletes everything it holds
/// for the household (its keys first among them) so no grown-up's keys stay on this computer, and refuses.
/// After joining, on starting, on every tick and before every backup.
pub fn refuse_grown_ups(device: &mut Device) -> NodeResult<()> {
    if is_grown_ups(device)? == Some(true) {
        log_line!(
            "error",
            "let in as a grown-up's device: deleting this hub's keys and copy of the household"
        );
        device.forget_household(true)?;
        return Err(NodeError::GrownUpsDevice);
    }
    Ok(())
}

/// Joins with an invite for a device that isn't a grown-up's, as the household's always-on home hub (no person):
/// the code alone or a link holding it. An invite for a grown-up's phone is refused after joining, and its keys
/// deleted ([`refuse_grown_ups`]) — even when joining stopped part way after the mailbox let it in.
pub fn join_with_invite(
    device: &mut Device,
    pasted: &str,
    device_name: &str,
) -> NodeResult<SyncReport> {
    let invite = invite_text(pasted)?;
    let joined = device.join_as_node(&invite, device_name);
    refuse_grown_ups(device)?;
    match joined {
        Err(SyncError::GrownUpsDevice) => {
            log_line!(
                "error",
                "let in as a grown-up's device: deleted this hub's keys and copy of the household"
            );
            Err(NodeError::GrownUpsDevice)
        }
        other => Ok(other?),
    }
}

/// A hub that joined before hubs joined as such (a device that isn't a grown-up's, or the household's, shared)
/// takes the home hub's role, as joining now gives it. Nothing for a hub that isn't in a household, already is
/// one, or that a grown-up's phone has said isn't one. Returns whether it took it.
pub fn adopt_node_role(device: &mut Device) -> NodeResult<bool> {
    if !matches!(device.status()?, Status::Member { adult, .. } if adult != Some(true)) {
        return Ok(false);
    }
    if device.role()? == Role::Node {
        return Ok(false);
    }
    let me = RowId::from_bytes(*device.device_id()?.as_bytes());
    let said: Option<bool> = device
        .store()
        .row("device_settings", &me)
        .map_err(|e| NodeError::Sync(e.into()))?
        .and_then(|r| match r.get("node") {
            Value::Bool(b) => Some(*b),
            Value::Number(n) => Some(*n == 1),
            _ => None,
        });
    if said == Some(false) {
        return Ok(false);
    }
    device.become_node()?;
    log_line!(
        "info",
        "this hub is now the household's home hub: it writes only what a grown-up lets it"
    );
    Ok(true)
}

/// Holds the data folder for one `homefellow-node` at a time: the core sweeps temporary files when it opens,
/// which would cut short a copy another process is leaving. Released when dropped (or the process ends).
#[derive(Debug)]
pub struct DataDirLock {
    _file: File,
    path: PathBuf,
}

impl DataDirLock {
    /// Takes the lock, or says another hub has it. Refuses a data folder that belongs to another user
    /// ([`check_owner`]).
    pub fn acquire(data_dir: &Path) -> NodeResult<DataDirLock> {
        if data_dir.exists() {
            check_owner(data_dir)?;
        }
        crate::keystore::make_private_dir(data_dir)?;
        let path = data_dir.join(LOCK_FILE);
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| NodeError::io(format!("opening {}", path.display()), e))?;
        match file.try_lock() {
            Ok(()) => Ok(DataDirLock { _file: file, path }),
            Err(TryLockError::WouldBlock) => Err(NodeError::AlreadyRunning(data_dir.to_path_buf())),
            Err(TryLockError::Error(e)) => {
                Err(NodeError::io(format!("locking {}", path.display()), e))
            }
        }
    }

    /// Whether another process holds the lock, without taking it and without making or changing any file (so
    /// any user that can read the folder may ask).
    pub fn held_elsewhere(data_dir: &Path) -> bool {
        let Ok(file) = File::open(data_dir.join(LOCK_FILE)) else {
            return false;
        };
        matches!(file.try_lock(), Err(TryLockError::WouldBlock))
    }

    /// The lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Refuses a data folder that belongs to another user (Linux): the database and files made now would be this
/// user's, and the hub's own user couldn't write them any more. Run as the hub's user, or use its console.
pub fn check_owner(data_dir: &Path) -> NodeResult<()> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        // `/proc/self` belongs to this process's user.
        let (Ok(me), Ok(dir)) = (std::fs::metadata("/proc/self"), std::fs::metadata(data_dir))
        else {
            return Ok(());
        };
        if me.uid() != dir.uid() {
            return Err(NodeError::Config(format!(
                "{} belongs to another user (uid {}); run homefellow-node as that user, or use the hub's \
                 console",
                data_dir.display(),
                dir.uid()
            )));
        }
    }
    let _ = data_dir;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invite_is_found_in_a_link_or_alone() {
        let code = "hf1-0123456789abcdef0123456789abcdef-abcdefghijklmnopqrstuvwxyz234567-687474703a2f2f6d61696c626f78";
        assert_eq!(invite_text(code).unwrap(), code);
        assert_eq!(
            invite_text(&format!("  {}\n", code.to_uppercase())).unwrap(),
            code
        );
        assert_eq!(
            invite_text(&format!("homefellow://join?invite={code}")).unwrap(),
            code
        );
        assert_eq!(
            invite_text(&format!("homefellow://join?invite={code}&from=sam")).unwrap(),
            code
        );
        for bad in ["", "hello", "hf1-xyz", "https://homefellow.org/join"] {
            assert!(
                matches!(invite_text(bad), Err(NodeError::BadInvite)),
                "{bad}"
            );
        }
    }

    #[test]
    fn one_hub_at_a_time_per_data_folder() {
        let dir = tempfile::tempdir().unwrap();
        let held = DataDirLock::acquire(dir.path()).unwrap();
        assert!(held.path().ends_with(LOCK_FILE));
        assert!(matches!(
            DataDirLock::acquire(dir.path()),
            Err(NodeError::AlreadyRunning(_))
        ));
        assert!(DataDirLock::held_elsewhere(dir.path()));
        drop(held);
        assert!(!DataDirLock::held_elsewhere(dir.path()));
        DataDirLock::acquire(dir.path()).unwrap();
        // Asking makes nothing in a folder with no hub.
        let empty = tempfile::tempdir().unwrap();
        assert!(!DataDirLock::held_elsewhere(empty.path()));
        assert!(!empty.path().join(LOCK_FILE).exists());
        check_owner(dir.path()).unwrap();
    }
}
