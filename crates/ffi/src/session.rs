//! One device's session: its household (a core `Device`), its keys, its line to the mailbox and this layer's
//! journal. `run` takes one JSON command and gives one JSON reply, and never panics.
//!
//! The folder holds `household.sqlite` (the core's), `commands.sqlite` (this layer's settings and command
//! records) and, on simulators and the command-line device only, `keys/` (the core's file key store). On a phone
//! the keys are in the Keychain, which Swift hands to [`Session::open_with`].

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

#[cfg(feature = "file-keys")]
use homefellow_core::{CoreError, SyncError};
use homefellow_core::{Device, KeyStore, Status, StoreOptions};
use homefellow_protocol::{canonical, Moment, RULES_VERSION};
use serde_json::{json, Map, Value as Json};

use crate::args::Args;
use crate::error::{Code, Failure};
pub(crate) use crate::journal::hash;
use crate::journal::{command_id, Delivery, Journal};
use crate::keys::SharedKeys;
use crate::link::{connector, hub_link, Switch};
use crate::transport::Transport;
use homefellow_commands::{command_kind, role_word, CommandKind, Commands, FamilyFields};

/// The largest command taken, measured as JSON text: room for the largest field a command carries (a 1 MiB
/// contacts CSV, `homefellow_core::contacts_csv::MAX_CSV_BYTES`) with JSON's escapes around it, so a CSV just past
/// its own limit reaches the core and is refused as `too_long` rather than here.
pub const MAX_COMMAND_BYTES: usize = 2 * 1024 * 1024;

/// The names of this layer's settings.
pub(crate) mod setting {
    #[cfg(feature = "file-keys")]
    pub const OFFLINE: &str = "offline";
    #[cfg(feature = "file-keys")]
    pub const OFFSET_MS: &str = "clock_offset_ms";
    #[cfg(feature = "file-keys")]
    pub const RULES: &str = "rules_version";
    /// Set while a recovery hasn't been checked and finished: the core then still says "member", and only
    /// finishing (a sync that isn't refused) or `abandon_recovery` ends it.
    pub use homefellow_commands::RECOVERING;
}

/// Something to do once the reply is safely recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum After {
    /// The recovery words have been handed out: let the core forget them.
    RecoveryShown,
}

/// One device, driven by JSON commands.
pub struct Session {
    pub(crate) ops: Commands,
    pub(crate) asker: crate::ask::AskSession,
    #[cfg_attr(not(feature = "file-keys"), allow(dead_code))]
    pub(crate) keys: SharedKeys,
    pub(crate) link: Arc<Switch>,
    /// The app's release builds: a mailbox that isn't `https://` is refused.
    pub(crate) https_only: bool,
    pub(crate) offset_ms: Arc<AtomicI64>,
    db_path: PathBuf,
    /// Settings the running command changed, written with its reply.
    pub(crate) settings: Vec<(String, Option<String>)>,
    pub(crate) after: Option<After>,
    /// For the tests: stop after a command's effect and before its reply is recorded, as a killed app would.
    #[cfg(test)]
    pub(crate) crash_after_effect: bool,
    /// A second handle can change the actor after access checks, before reservation.
    #[cfg(test)]
    pub(crate) before_receive: Option<Box<dyn FnOnce() + Send>>,
    /// An independent handle can commit between journal admission and saving.
    #[cfg(test)]
    pub(crate) before_dispatch: Option<Box<dyn FnOnce() + Send>>,
}

impl AsMut<homefellow_core::Store> for Session {
    fn as_mut(&mut self) -> &mut homefellow_core::Store {
        self.ops.device.store_mut()
    }
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("db_path", &self.db_path)
            .finish_non_exhaustive()
    }
}

// A crash may leave the simulator's household ahead of its test setting.
// Only resume versions the simulator itself can set.
#[cfg(feature = "file-keys")]
const SUPPORTED_RULES: u32 = crate::commands::MAX_RULES_VERSION;
#[cfg(not(feature = "file-keys"))]
const SUPPORTED_RULES: u32 = RULES_VERSION;

#[cfg(feature = "file-keys")]
fn simulated_rules(journal: &Journal) -> Result<u32, Failure> {
    let Some(value) = journal.setting(setting::RULES)? else {
        return Ok(RULES_VERSION);
    };
    let stored = value
        .parse::<u32>()
        .ok()
        .filter(|version| *version > 0)
        .ok_or_else(|| Failure::new(Code::Storage, "invalid simulated rules version"))?;
    if !homefellow_protocol::rules_cover(SUPPORTED_RULES, stored) {
        return Err(CoreError::RulesVersionLower {
            stored,
            build: SUPPORTED_RULES,
        }
        .into());
    }
    Ok(stored.max(RULES_VERSION))
}

/// This device's clock: the real one, moved by the offset the tests set.
fn options(rules_version: u32, offset_ms: Arc<AtomicI64>) -> StoreOptions {
    StoreOptions {
        rules_version,
        now: Arc::new(move || {
            let now = Moment::now();
            Moment::from_millis(
                now.as_millis()
                    .saturating_add(offset_ms.load(Ordering::SeqCst)),
            )
            .unwrap_or(now)
        }),
    }
}

/// The reply as recorded: secrets (an invite's code, the recovery words) are left out of the journal.
fn without_secrets(reply: &Json) -> Json {
    let mut kept = reply.clone();
    if let Some(m) = kept.as_object_mut() {
        let had = m.remove("invite").is_some() | m.remove("words").is_some();
        if had {
            m.insert("secret_withheld".into(), Json::Bool(true));
        }
    }
    kept
}

/// Native services which keep this copy in step, complete a join, or stop
/// work in progress. Household actions and all user-facing reads go through
/// the same projection and authority checks as the browser.
fn device_service(name: &str) -> bool {
    use homefellow_commands::{native_policy, Access};
    native_policy(name).is_some_and(|policy| {
        policy.access == Access::Device
            || (cfg!(feature = "file-keys") && policy.access == Access::TestDevice)
    })
}

impl Session {
    /// Opens the device whose files are in `folder`, making the folder and its files the first time, with its
    /// keys in plain files in `folder/keys`. For simulators and the command-line device only.
    #[cfg(feature = "file-keys")]
    pub fn open(folder: &Path) -> Result<Session, Failure> {
        std::fs::create_dir_all(folder).map_err(|e| {
            Failure::new(
                Code::Storage,
                format!("can't make {}: {e}", folder.display()),
            )
        })?;
        let keys = homefellow_core::FileKeyStore::open(folder.join("keys"))?;
        Session::open_with(folder, Box::new(keys), None)
    }

    /// Opens the device whose files are in `folder` with its keys in `keys` (the phone's Keychain), reaching an
    /// `https://` mailbox through `transport`. A folder restored from a backup comes with no keys: the core
    /// then says the device needs to be invited again.
    pub fn open_with(
        folder: &Path,
        keys: Box<dyn KeyStore>,
        transport: Option<Arc<dyn Transport>>,
    ) -> Result<Session, Failure> {
        std::fs::create_dir_all(folder).map_err(|e| {
            Failure::new(
                Code::Storage,
                format!("can't make {}: {e}", folder.display()),
            )
        })?;
        let db_path = folder.join("household.sqlite");
        // An incompatible install must not create or checkpoint commands.sqlite.
        homefellow_core::check_existing_household(&db_path, SUPPORTED_RULES)
            .map_err(|error| Failure::opening(error.into()))?;
        let journal =
            Journal::open(&folder.join("commands.sqlite")).map_err(Failure::opening_sql)?;
        let keys = SharedKeys::new(keys);
        let link = Arc::new(Switch::default());
        #[cfg(feature = "file-keys")]
        link.set_offline(journal.setting(setting::OFFLINE)?.is_some());
        #[cfg(feature = "file-keys")]
        let offset = journal
            .setting(setting::OFFSET_MS)?
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0)
            .clamp(
                -crate::commands::MAX_OFFSET_MS,
                crate::commands::MAX_OFFSET_MS,
            );
        #[cfg(not(feature = "file-keys"))]
        let offset = 0i64;
        let offset_ms = Arc::new(AtomicI64::new(offset));
        #[cfg(feature = "file-keys")]
        let rules = simulated_rules(&journal)?;
        #[cfg(not(feature = "file-keys"))]
        let rules = RULES_VERSION;
        let mut device = Self::open_device(&db_path, rules, &offset_ms, &keys, &link, &transport)?;
        let mut journal = journal;
        // No household: replies recorded for one (a forgetting stopped part way) mustn't answer for the next.
        if device.household()?.is_none() {
            journal.forget_commands()?;
        }
        Ok(Session {
            asker: crate::ask::AskSession::open(&db_path, device.store_mut())?,
            ops: Commands::new(device, journal),
            keys,
            link: link.clone(),
            https_only: false,
            offset_ms,
            db_path,
            settings: Vec::new(),
            after: None,
            #[cfg(test)]
            crash_after_effect: false,
            #[cfg(test)]
            before_receive: None,
            #[cfg(test)]
            before_dispatch: None,
        })
    }

    /// Opens the core's device. If the store was last opened knowing newer rules (a setting lost in a crash
    /// between reopening and recording it), it opens with those.
    fn open_device(
        path: &Path,
        rules: u32,
        offset: &Arc<AtomicI64>,
        keys: &SharedKeys,
        link: &Arc<Switch>,
        transport: &Option<Arc<dyn Transport>>,
    ) -> Result<Device, Failure> {
        let open = |v: u32| {
            Device::open(
                path,
                options(v, offset.clone()),
                Box::new(keys.clone()),
                connector(link.clone(), transport.clone()),
            )
        };
        let result = open(rules);
        #[cfg(feature = "file-keys")]
        let result = match result {
            Err(SyncError::Core(CoreError::RulesVersionLower { stored, .. }))
                if homefellow_protocol::rules_cover(SUPPORTED_RULES, stored) =>
            {
                open(stored)
            }
            other => other,
        };
        let mut device = result.map_err(Failure::opening)?;
        device.set_hub_link(hub_link(link.clone()));
        Ok(device)
    }

    /// Refuses mailboxes that aren't `https://` from now on (the app's release builds).
    pub fn set_https_only(&mut self, on: bool) {
        self.https_only = on;
        self.link.set_https_only(on);
    }

    /// Runs one JSON command and returns one JSON reply. Never panics: every failure, a panic included, comes
    /// back as `{"ok": false, "error": <code>, "message": ...}`.
    pub fn run(&mut self, json: &str) -> String {
        let reply = catch_unwind(AssertUnwindSafe(|| self.run_inner(json)))
            .unwrap_or_else(|_| Failure::new(Code::Panicked, "the command panicked").to_json());
        #[cfg(test)]
        if let Ok(input @ Json::Object(_)) = serde_json::from_str::<Json>(json) {
            // The crash harness synthesizes an out-of-band marker in
            // place of the entire reply. It never reaches a client.
            if !self.crash_after_effect || reply["error"] != "crashed_for_the_test" {
                crate::wire_tests::check(&input, &reply);
            }
        }
        reply.to_string()
    }

    fn run_inner(&mut self, json: &str) -> Json {
        if json.len() > MAX_COMMAND_BYTES {
            return Failure::arg(format!("a command is at most {MAX_COMMAND_BYTES} bytes"))
                .to_json();
        }
        let mut map: Map<String, Json> = match serde_json::from_str::<Json>(json) {
            Ok(Json::Object(m)) => m,
            Ok(_) => {
                return Failure::new(
                    Code::NotACommand,
                    "a command is a JSON object with a \"do\"",
                )
                .to_json()
            }
            Err(e) => return Failure::new(Code::BadJson, format!("not JSON: {e}")).to_json(),
        };
        let Some(name) = map.get("do").and_then(Json::as_str).map(str::to_owned) else {
            return Failure::new(Code::NotACommand, "missing text field \"do\"").to_json();
        };
        // Capture before checking the client's condition, role, target or
        // delivery journal. A separate handle may reassign us during any
        // of these steps, even back to the same person.
        use homefellow_commands::{native_policy, Effect};
        let access = if native_policy(&name)
            .is_some_and(|p| matches!(p.effect, Effect::Household | Effect::Turn | Effect::Local))
            || matches!(name.as_str(), "set_device_person" | "service_delivery")
        {
            match self.ops.device.store().device_access() {
                Ok(access) => Some(access),
                Err(e) => return Failure::from(e).to_json(),
            }
        } else {
            None
        };
        // A delivery condition is outside the command payload. It must
        // neither consume an ID on refusal nor change an old retry digest.
        if let Some(expected) = map.remove("if_access") {
            if let Err(failure) = self.ops.check_access(&expected) {
                return failure.to_json();
            }
        }
        let id = match command_id(map.get("id")) {
            Ok(id) => id,
            Err(e) => return e.to_json(),
        };
        if command_kind(&name).is_none() {
            return Failure::new(Code::UnknownCommand, format!("unknown command {name:?}"))
                .to_json();
        }
        self.ops.current_id = id.map(str::to_owned);
        self.settings.clear();
        self.after = None;
        let args = Args(&map);
        let screen = match self.ops.on_family_screen() {
            Ok(active) => active,
            Err(e) => return e.to_json(),
        };
        // Joining this copy as a shared screen changes its authority
        // immediately. A delivery already begun may finish after a crash.
        // receive() below still requires an identical request.
        let joining = screen
            && name == "join"
            && map.get("shared") == Some(&Json::Bool(true))
            && id.is_some_and(|token| self.ops.journal.lookup(token).is_ok_and(|r| r.is_some()));
        let action = if screen && !device_service(&name) && !joining {
            match self.ops.check_tablet_action(&name, &args) {
                Ok(action) => action,
                Err(e) => return e.to_json(),
            }
        } else {
            None
        };
        if !screen {
            if let Err(failure) = self.ops.check_personal_app(&name, &args) {
                return failure.to_json();
            }
        }
        let personal_ask = name == "ask"
            || name.starts_with("ask_")
            || name.starts_with("test_ask_")
            || name.starts_with("set_ask_");
        if personal_ask {
            if let Err(e) = self.asker.refresh(self.ops.device.store()) {
                return e.to_json();
            }
        }
        let mut record_id = id;
        let mut resume = false;
        if let Some(id) = id {
            let mut request = map.clone();
            request.remove("id");
            #[cfg(test)]
            if let Some(barrier) = self.before_receive.take() {
                barrier();
            }
            let receive =
                |session: &mut Self| session.ops.receive(&name, id, &Json::Object(request));
            let delivery = match &access {
                Some(expected) => {
                    homefellow_core::with_device_access(self, expected.clone(), receive)
                }
                None => receive(self),
            };
            match delivery {
                Err(e) => return e.to_json(),
                // Rebuild projections on every copy. A cached view can
                // belong to an earlier person even on a personal device.
                // The digest still protects the original request ID.
                Ok(Delivery::Recorded(_))
                    if native_policy(&name).is_some_and(|p| p.effect == Effect::Projection)
                        || screen
                            && (command_kind(&name) == Some(CommandKind::Read)
                                || name == "check_screen_code") =>
                {
                    record_id = None
                }
                Ok(Delivery::Recorded(reply)) => {
                    if let Some(expected) = &access {
                        match self.ops.device.store().device_access() {
                            Ok(now) if &now == expected => {}
                            Ok(_) => {
                                return Failure::new(Code::RecordChanged, "Reopen this copy.")
                                    .to_json()
                            }
                            Err(error) => return Failure::from(error).to_json(),
                        }
                    }
                    return self.repeated(&name, reply);
                }
                // A start, join or recovery can check how far it got.
                // A household save already knows the token in its own transaction.
                Ok(Delivery::Resume) => resume = true,
                Ok(Delivery::New) => {}
            }
        }
        let result = if screen
            && matches!(
                name.as_str(),
                "home_lists" | "household" | "device_settings" | "entity_page"
            ) {
            self.ops
                .family_projection(&name, &args, FamilyFields::Tablet)
        } else if let Some(expected) = &access {
            homefellow_core::with_device_access(self, expected.clone(), |session| {
                session.dispatch(&name, &args, resume)
            })
        } else {
            self.dispatch(&name, &args, resume)
        };
        // A membership handoff can arrive through another handle while
        // a poll or a save is running. Never deliver private turn output
        // to that handle's new owner. Keep any household receipt intact.
        if matches!(command_kind(&name), Some(CommandKind::Identity))
            || native_policy(&name).is_some_and(|p| p.effect == Effect::Household)
            || personal_ask && access.is_some()
        {
            match self.asker.refresh(self.ops.device.store()) {
                Ok(true) => {
                    if let Err(e) = self.ops.device.store_mut().retire_stale_questions() {
                        return Failure::from(e).to_json();
                    }
                    if personal_ask {
                        return Failure::new(Code::RecordChanged, "Open the current chat.")
                            .to_json();
                    }
                }
                Ok(false) => {}
                Err(e) => return e.to_json(),
            }
        }
        let reply = match result {
            Ok(Json::Object(mut m)) => {
                m.insert("ok".into(), Json::Bool(true));
                Json::Object(m)
            }
            Ok(other) => json!({"ok": true, "result": other}),
            // The core sometimes reports a missing answer in its own words; with the switch off, that's why.
            Err(f) if f.code == Code::NoAnswer && self.link.offline() => {
                Failure::new(Code::Offline, f.message).to_json()
            }
            Err(f) => f.to_json(),
        };
        #[cfg(test)]
        if self.crash_after_effect {
            return json!({"ok": false, "error": "crashed_for_the_test"});
        }
        self.ops.record_screen_action(action, &reply);
        let recorded = without_secrets(&reply).to_string();
        let settings = std::mem::take(&mut self.settings);
        if let Err(e) = self.ops.journal.finish(record_id, &recorded, &settings) {
            return Failure::new(
                Code::Storage,
                format!("the command ran but its reply couldn't be recorded: {e}"),
            )
            .to_json();
        }
        match self.after.take() {
            // Forgetting can fail only in secure storage; the words were handed out, so it's only tidying.
            Some(After::RecoveryShown) => drop(self.ops.device.recovery_shown()),
            None => {}
        }
        reply
    }

    /// The recorded reply to a command delivered again, marked as such. Secrets weren't recorded; the
    /// recovery words come back only while the core still shows them.
    fn repeated(&mut self, name: &str, mut reply: Json) -> Json {
        if let Some(m) = reply.as_object_mut() {
            if name == "set_recovery" && m.contains_key("secret_withheld") {
                if let Ok(Some(words)) = self.ops.device.recovery_words() {
                    m.insert("words".into(), Json::String(words.to_string()));
                    m.remove("secret_withheld");
                }
            }
        }
        reply
    }

    /// Where the device stands, as JSON.
    pub(crate) fn status(&self) -> Result<Json, Failure> {
        let (state, household, adult) = match self.ops.device.status()? {
            Status::NotSetUp => ("not_set_up", None, None),
            Status::NeedsInvite => ("needs_invite", self.ops.device.household()?, None),
            Status::Member { household, adult } => ("member", Some(household), adult),
            Status::Removed { household } => ("removed", Some(household), None),
        };
        let recovering = self.ops.journal.setting(setting::RECOVERING)?.is_some();
        let state = if recovering && state == "member" {
            "recovering"
        } else {
            state
        };
        let list = self.ops.device.members()?;
        let store = self.ops.device.store();
        let copy_state = match self.ops.device.copy_state()? {
            homefellow_core::CopyState::Filled => ("filled", None, None),
            homefellow_core::CopyState::Waiting { since } => {
                ("waiting", Some(since.to_text()), None)
            }
            homefellow_core::CopyState::Gap { before, .. } => {
                ("gap", None, before.map(|b| b.to_text()))
            }
        };
        Ok(json!({
            "state": state,
            "belongs": state == "member",
            "access_revision": self.ops.access_revision()?,
            "recovering": recovering,
            // So the harness can tell an app that really restarted from one only brought to the front.
            "process": std::process::id(),
            "household": household.map(|h| h.to_text()),
            "adult": adult,
            "device": self.ops.device.device_id()?.to_text(),
            "person": self.ops.person_opt()?.map(|p| p.to_text()),
            // grown_up, child, shared (the household's, no person) or node (the household's always-on home hub):
            // what this device may do.
            "role": role_word(self.ops.device.role()?),
            // This device shows the family-screen layout (its own setting; on by default for a shared device).
            "family_screen": matches!(state, "member" | "recovering") && self.ops.device.store().this_device_settings()?.family_screen,
            // Joined or recovered, with whose it is still to say ("Which one are you?"). Never on a screen, which
            // belongs to no one.
            "person_needed": matches!(state, "member" | "recovering") && self.ops.person_opt()?.is_none() && self.ops.device.role()? != homefellow_core::limits::Role::Shared,
            // The recovery words set here are still waiting to be written down (not the words themselves).
            "recovery_waiting": self.ops.device.recovery_waiting()?,
            "has_recovery_code": self.ops.device.has_recovery_code()?,
            // Whether the recovery key kept here follows the person to their other devices; null if none is kept.
            "recovery_key_follows": self.ops.device.recovery_key_follows()?,
            // Too far behind and waiting for another device's copy ("Waiting for another device in your home").
            "waiting_for_copy": self.ops.device.waiting_for_copy()?,
            // filled, waiting (with waiting_since) or gap (with gap_before: "Some changes from before ... may be missing").
            "copy_state": copy_state.0,
            "waiting_since": copy_state.1,
            "gap_before": copy_state.2,
            "copies_refused": self.ops.device.copy_refusals()?,
            // Side by side: files still owed; don't offer to remove the old phone while any are.
            "files_owed": self.ops.device.files_owed()?.len(),
            // The household's copy is past the mailbox's cap: get it side by side or from a backup.
            "copy_too_large": self.ops.device.copy_too_large()?,
            // This device changed the recovery key: write a new backup now.
            "backup_wanted": self.ops.device.backup_wanted()?,
            // The words written down are old, until `recovery_change_seen`.
            "recovery_words_changed": self.ops.device.recovery_words_changed()?,
            // Why: a phone was removed (`removed` true, that `device` and its `name`), or someone chose new words.
            "recovery_words_change": self.ops.device.recovery_words_change()?.map(|c| json!({"removed": c.removed, "device": c.device.to_text(), "name": c.name})),
            // An adult's device waiting for the recovery key from another: "The recovery key will arrive from another phone".
            "recovery_key_pending": self.ops.device.recovery_key_pending()?,
            // Devices that have never said how far they've stored, and since when: they hold back the queue.
            "holding_back": self.ops.device.holding_back()?.iter().map(|h| json!({"device": h.device.to_text(), "since": h.since.to_text()})).collect::<Vec<_>>(),
            // How to wake this device: what it was given, and what the mailbox holds.
            "wake_address": self.ops.device.wake_address()?,
            "wake_held": self.ops.device.wake_held()?,
            "list_version": list.as_ref().map(|l| l.version),
            "key_number": list.as_ref().map(|l| l.key_number),
            "keys_held": self.ops.device.key_numbers()?,
            "unsent": store.unsent_count()?,
            "held": store.held_count()?,
            "mailbox": self.ops.device.mailbox_address()?.map(|a| a.as_str().to_owned()),
            "offline": self.link.offline(),
            "clock_offset_seconds": self.offset_ms.load(Ordering::SeqCst) / 1000,
            "rules_version": store.rules_version()?,
        }))
    }

    /// The record's own comparison form, with who belongs as this device worked it out (every device ever on
    /// the list with its adult flag and when it joined and was removed, the list's version and the key number),
    /// and the hash of both, so two devices compare by one string.
    pub(crate) fn snapshot(&self) -> Result<(String, Json, Json), Failure> {
        let snap = self.ops.device.store().snapshot()?;
        let tables = serde_json::to_value(&snap.tables)
            .map_err(|e| Failure::new(Code::Storage, e.to_string()))?;
        let members = match self.ops.device.members()? {
            None => Json::Null,
            Some(list) => {
                let mut devices: Vec<Json> = list
                    .members
                    .iter()
                    .map(|m| json!({"device": m.device.to_text(), "adult": m.adult, "joined_at": m.joined_at, "removed_at": m.removed_at}))
                    .collect();
                // The order members are listed in never matters (formats section 9).
                devices.sort_by(|a, b| a["device"].as_str().cmp(&b["device"].as_str()));
                json!({"devices": devices, "version": list.version, "key_number": list.key_number})
            }
        };
        let hash =
            hash(&canonical::sorted(&json!({"tables": tables, "members": members})).to_string());
        Ok((hash, tables, members))
    }
}
