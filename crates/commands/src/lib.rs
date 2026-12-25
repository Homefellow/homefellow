//! V1 JSON command vocabulary, checked arguments, error codes and delivery.
//! This layer has no dependency on UniFFI, a network transport or an inference runtime.

mod apps;
pub mod args;
mod ask;
pub mod backup;
mod calendar;
mod contacts;
mod delivery;
pub mod error;
mod family;
mod family_screen;
pub use family_screen::{FamilyFields, ScreenAction};
mod files;
mod home;
pub mod journal;
mod photos;
mod screens;
mod session;
mod today;
mod todos;

pub use session::{role_word, Commands, RECOVERING};

/// How a command is routed across the two sessions on an open device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    /// Runs on the read session, never waiting behind a write or an in-flight network sync.
    /// A routing decision only. Consult the effect before assuming an immutable read.
    Read,
    /// Runs on the main session and modifies only local device state (or checks local state).
    LocalWrite,
    /// Runs on the main session and modifies household state or contacts the mailbox.
    Write,
    /// Changes who this device is or what it knows itself by; reopens the read session afterwards.
    Identity,
}

mod policy;
pub use policy::{browser_only, Access, AppGate, Effect, Policy, BROWSER_ONLY};

mod catalog;
pub use catalog::{browser_retry, native_policy, COMMAND_META, SIGNATURES};

/// A native and WASI signature, emitted from the declaration used by Rust.
pub struct Signature {
    pub name: &'static str,
    pub input: &'static str,
    /// Key, Rust member type and fallible argument reader.
    pub fields: &'static [(&'static str, &'static str, &'static str)],
    pub reply: &'static str,
    pub delivery: &'static str,
}

/// Looks up the routing kind of a command by name.
pub fn command_kind(name: &str) -> Option<CommandKind> {
    COMMAND_META
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, k)| *k)
}

/// Every command name known to the FFI layer.
pub fn command_names() -> impl Iterator<Item = &'static str> {
    COMMAND_META.iter().map(|(n, _)| *n)
}

/// Whether running `name` changes who this device is or what it knows itself by, so the read session must reopen.
pub fn is_identity(name: &str) -> bool {
    matches!(command_kind(name), Some(CommandKind::Identity))
}
