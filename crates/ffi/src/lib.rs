//! The thin layer that lets Swift call the core. Its whole surface is: open a device's folder, and run one JSON
//! `command` against it. The same [`Session`] drives the command-line device, so every command is written once.
//!
//! The app opens with [`open_with_keychain`]: its keys in the Keychain (a [`Keychain`] Swift implements) and
//! `https://` mailboxes reached through the phone's own [`Transport`]. It is built with
//! `--no-default-features`, so the file key store is not in it. [`open`], with keys in plain files in the
//! folder, exists only with the `file-keys` feature (on by default), for the thin build's simulators and the
//! command-line device.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use homefellow_commands::{args, journal};
mod ask;
mod commands;
mod copies;
#[cfg(test)]
#[path = "../tests/common/contract.rs"]
mod wire_tests;
pub use homefellow_commands::{
    command_kind, command_names, error, is_identity, CommandKind, COMMAND_META,
};
mod hub;
pub mod keys;
pub mod link;
pub mod near;
mod session;
pub mod transport;
mod voice;
pub mod voice_runtime;
mod writer;

pub use error::{Code, Failure};
pub use keys::{Keychain, KeychainError, KeychainStore, SharedKeys};
pub use session::{Session, MAX_COMMAND_BYTES};
pub use transport::{Header, Response, Transport, TransportError};
pub use voice_runtime::{
    VoiceEngine, VoicePcmSink, VoiceRuntimeError, VoiceRuntimeStatus, VoiceVadDecision,
};

uniffi::setup_scaffolding!();

/// Why `open` failed. The only error that crosses the boundary as a Swift `throw`.
#[derive(Debug, uniffi::Error)]
pub enum OpenError {
    /// The folder, a database or the key store could not be opened.
    Failed { code: String, reason: String },
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Failed { code, reason } => write!(f, "{code}: {reason}"),
        }
    }
}

impl std::error::Error for OpenError {}

/// Opens the same device, keys, access checks and delivery journal.
type Opener = Box<dyn Fn() -> Result<Session, Failure> + Send + Sync>;

/// An open device. Swift holds it and passes it back with every command.
///
/// One persistent writer and a separate reader on the same folder. During
/// a transfer a local edit can use a short-lived connection. All three
/// use the same commit path and the same device journal.
#[derive(uniffi::Object)]
pub struct Handle {
    writer: Arc<writer::Writer>,
    session: Mutex<Session>,
    reader: Mutex<Reader>,
    open_session: Opener,
}

// A failed refresh must discard the old authority, but cannot turn a
// committed identity change into an apparent failure. Report the original
// error to the next reader and let a later read try opening again.
enum Reader {
    Ready(Box<Session>),
    Reopen(Option<Failure>),
}

impl Reader {
    fn replace(open: &Opener) -> Self {
        match open() {
            Ok(session) => Self::Ready(Box::new(session)),
            Err(failure) => Self::Reopen(Some(failure)),
        }
    }

    fn read(
        &mut self,
        open: &Opener,
        project: impl FnOnce(&mut Session) -> String,
    ) -> Result<String, Failure> {
        let reader = match self {
            Self::Ready(reader) => reader,
            Self::Reopen(error) => {
                if let Some(failure) = error.take() {
                    return Err(failure);
                }
                *self = Self::Ready(Box::new(open()?));
                return self.read(open, project);
            }
        };
        // The writer, including another handle on this folder, can
        // reassign this device while a projection is being built.
        let access = reader.ops.access_revision()?;
        let reply = project(reader);
        if access != reader.ops.access_revision()? {
            return Err(Failure::new(
                Code::RecordChanged,
                "This device changed. Open the latest view.",
            ));
        }
        Ok(reply)
    }
}

/// Every refusal code a command can answer with, so the app's own list can be checked against it.
#[uniffi::export]
pub fn refusal_codes() -> Vec<String> {
    Code::ALL.iter().map(|c| c.as_str().to_owned()).collect()
}

/// Whether a command only reads, so the app may run it alongside a change or a sync.
#[uniffi::export]
pub fn is_read(name: String) -> bool {
    matches!(command_kind(&name), Some(CommandKind::Read))
}

/// A mailbox round that can allow local edits during its network waits.
/// Clients must dispatch these independently for the writer to see those edits.
#[uniffi::export]
pub fn is_transfer(name: String) -> bool {
    writer::transfer(&name)
}

/// Resolve a local, unsaved inventory with the same projection as home_lists.
/// This pure function has no device handle, persistence or authority. A visible
/// record still needs its normal device read before opening or editing.
#[uniffi::export]
pub fn household_guide(inventory: String) -> Option<String> {
    if inventory.len() > MAX_COMMAND_BYTES {
        return None;
    }
    let facts: homefellow_core::home::AreaInventory = serde_json::from_str(&inventory).ok()?;
    serde_json::to_string(&facts.guide()).ok()
}

fn opened(open: Opener) -> Result<Arc<Handle>, OpenError> {
    let failed = |f: Failure| OpenError::Failed {
        code: f.code.as_str().into(),
        reason: f.message,
    };
    let mut session = open().map_err(failed)?;
    let reader = open().map_err(failed)?;
    let writer = session.link.writer.clone();
    session
        .ops
        .device
        .set_receive_checkpoint(move |store| writer.between_entries(store));
    Ok(Arc::new(Handle {
        writer: session.link.writer.clone(),
        session: Mutex::new(session),
        reader: Mutex::new(Reader::Ready(Box::new(reader))),
        open_session: open,
    }))
}

/// Opens (making if needed) the device whose files are kept in `folder`, with its keys in plain files there.
/// Simulators and the command-line device only.
#[cfg(feature = "file-keys")]
#[uniffi::export]
pub fn open(folder: String) -> Result<Arc<Handle>, OpenError> {
    opened(Box::new(move || Session::open(Path::new(&folder))))
}

/// Opens (making if needed) the device whose files are kept in `folder`, with its keys in the phone's Keychain
/// and `https://` mailboxes reached through `transport`. With `https_only` (the app's release builds) a mailbox
/// that isn't `https://` is refused, so nothing goes in the clear past the phone's transport.
#[uniffi::export]
pub fn open_with_keychain(
    folder: String,
    keychain: Arc<dyn Keychain>,
    transport: Arc<dyn Transport>,
    https_only: bool,
) -> Result<Arc<Handle>, OpenError> {
    opened(Box::new(move || {
        let mut s = Session::open_with(
            Path::new(&folder),
            Box::new(KeychainStore(keychain.clone())),
            Some(transport.clone()),
        )?;
        s.set_https_only(https_only);
        Ok(s)
    }))
}

/// The command's name, if the JSON has one.
fn name_of(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("do")?.as_str().map(str::to_owned)
}

/// Runs one JSON command and returns one JSON reply. Never panics across the boundary. A read runs on the read
/// session, alongside whatever change or sync is under way.
#[uniffi::export]
pub fn command(handle: Arc<Handle>, json: String) -> String {
    let name = if json.len() <= MAX_COMMAND_BYTES {
        name_of(&json)
    } else {
        None
    };
    if name
        .as_deref()
        .is_some_and(|n| matches!(command_kind(n), Some(CommandKind::Read)))
    {
        // A panic inside a command is caught there; the lock can't stay poisoned by one, but take it anyway.
        return handle
            .reader
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .read(&handle.open_session, |reader| reader.run(&json))
            .unwrap_or_else(|failure| failure.to_json().to_string());
    }
    handle.writer.run(
        name.as_deref(),
        || primary(&handle, name.as_deref(), &json),
        || match (handle.open_session)() {
            Ok(mut edit) => edit.run(&json),
            Err(failure) => failure.to_json().to_string(),
        },
    )
}

fn primary(handle: &Handle, name: Option<&str>, json: &str) -> String {
    let mut session = handle
        .session
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let reply = session.run(json);
    // The read session's device sees the database afresh: a new identity, a new rules version, new keys; and the
    // test switch, which its home hub reads (`hub_photo_*`) go through.
    if name.is_some_and(|n| is_identity(n) || n == "set_offline") {
        let mut reader = handle.reader.lock().unwrap_or_else(PoisonError::into_inner);
        *reader = Reader::replace(&handle.open_session);
    }
    reply
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod command_meta_tests {
    use std::collections::BTreeSet;

    use serde_json::{json, Value as Json};

    use super::*;

    #[test]
    fn previously_missed_read_commands_are_non_blocking() {
        for name in [
            "lists",
            "list",
            "chores",
            "device_settings",
            "colours",
            "kept_households",
            "recovery_made",
        ] {
            assert!(
                is_read(name.to_owned()),
                "{name} should be classified as a read"
            );
            assert_eq!(
                command_kind(name),
                Some(CommandKind::Read),
                "{name} should have CommandKind::Read"
            );
            assert!(
                !is_identity(name),
                "{name} should not be an identity command"
            );
        }
    }

    #[test]
    fn command_meta_has_no_duplicates_and_helpers_agree() {
        let mut seen = BTreeSet::new();
        for &(name, kind) in COMMAND_META {
            assert!(
                seen.insert(name),
                "duplicate command name in COMMAND_META: {name}"
            );
            assert_eq!(command_kind(name), Some(kind));
            assert_eq!(is_read(name.to_owned()), kind == CommandKind::Read);
            assert_eq!(is_identity(name), kind == CommandKind::Identity);
        }
        assert_eq!(command_names().count(), COMMAND_META.len());
        assert_eq!(command_kind("definitely_not_a_command"), None);
        assert!(!is_read("definitely_not_a_command".into()));
        assert!(!is_identity("definitely_not_a_command"));
    }

    #[test]
    fn every_command_in_command_meta_is_dispatched_by_session() {
        let dir = tempfile::tempdir().unwrap();
        let mut session = Session::open_with(
            &dir.path().join("dev"),
            Box::new(homefellow_core::MemoryKeyStore::new()),
            None,
        )
        .unwrap();
        // Keep offline so commands that might otherwise try to reach a mailbox fail cleanly without touching the network.
        let r: Json = serde_json::from_str(
            &session.run(&json!({"do": "set_offline", "offline": true}).to_string()),
        )
        .unwrap();
        assert_eq!(r["ok"], true);
        for name in command_names() {
            let reply: Json =
                serde_json::from_str(&session.run(&json!({"do": name}).to_string())).unwrap();
            assert_ne!(
                reply["error"], "unknown_command",
                "COMMAND_META lists {name:?}, which Session::dispatch did not recognise: {reply}"
            );
        }
    }
}
