use crate::{
    args::Args,
    error::{Code, Failure},
    journal::{Delivery, Journal},
};
use homefellow_commands::{role_word, Commands, FamilyFields};
use homefellow_core::{Connector, Device, KeyItem, KeyStore, KeyStoreError, Status, StoreOptions};
use serde_json::{json, Value as Json};
use std::{fs, path::Path};
use zeroize::Zeroizing;

// Demo only. Keys live in the current browser profile, never in the server,
// URLs or the household database. This is not secure hardware storage.
pub(crate) struct DemoKeys(pub(crate) usize);

/// The same public id as in status, for removing local preferences and
/// tablet pictures. An old saved image has no separate index of device ids.
/// Use the surviving half of that copy only. Never guess from another one.
pub(crate) fn failed_device_id(i: usize, code: Code) -> Option<String> {
    let id = match code {
        Code::DamagedStore => {
            homefellow_core::keys::device_signing_key(&DemoKeys(i))
                .ok()??
                .0
        }
        Code::DamagedKeys => {
            homefellow_core::Store::open(format!("/tmp/device-{i}.sqlite"), StoreOptions::default())
                .ok()?
                .device_id()
                .ok()?
        }
        _ => return None,
    };
    Some(id.to_text())
}

impl DemoKeys {
    fn path(&self, item: KeyItem) -> String {
        format!("/tmp/key-{}-{}", self.0, item.name())
    }
}
impl KeyStore for DemoKeys {
    fn get(&self, item: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        match fs::read(self.path(item)) {
            Ok(v) => Ok(Some(Zeroizing::new(v))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn put(&mut self, item: KeyItem, b: &[u8]) -> Result<(), KeyStoreError> {
        Ok(fs::write(self.path(item), b)?)
    }
    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError> {
        match fs::remove_file(self.path(item)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}
pub struct Session {
    pub ops: Commands,
    pub turn: crate::ask::Turn,
}

impl Session {
    pub fn open(i: usize, connector: Connector) -> Result<Self, Failure> {
        let mut device = Device::open(
            format!("/tmp/device-{i}.sqlite"),
            StoreOptions::default(),
            Box::new(DemoKeys(i)),
            connector,
        )
        .map_err(Failure::opening)?;
        device.store_mut().retire_browser_questions()?;
        let journal = Journal::open(Path::new(&format!("/tmp/journal-{i}.sqlite")))
            .map_err(Failure::opening_sql)?;
        Ok(Self {
            ops: Commands::new(device, journal).with_node_actor("Home hub example"),
            turn: Default::default(),
        })
    }
    pub fn run(&mut self, name: &str, a: &Args, token: Option<&str>) -> Result<Json, Failure> {
        // The synchronous WASI call owns the device until it returns.
        // Carry one admission through the group, including every savepoint.
        if token.is_some()
            || matches!(
                name,
                "service_delivery" | "acknowledge_service" | "save_service" | "remove_service"
            )
        {
            let access = self.ops.device.store().device_access()?;
            return homefellow_core::with_device_access(self, access, |session| {
                session.run_step(name, a, token, None)
            });
        }
        self.run_step(name, a, token, None)
    }

    pub(super) fn run_step(
        &mut self,
        name: &str,
        a: &Args,
        token: Option<&str>,
        step: Option<String>,
    ) -> Result<Json, Failure> {
        self.ops.current_id = step;
        let screen = self.ops.on_family_screen()?;
        // The optional sample hub is a separate, headless member. A local
        // list delivery goes through the real store's node-write limit.
        let role = self.ops.device.role()?;
        if role == homefellow_core::limits::Role::Node {
            return match name {
                "status" => self.status(),
                "add_list_items" => self.ops.dispatch(name, a).expect("list delivery"),
                _ => Err(Failure::new(Code::ChildsDevice, "Use a personal device.")),
            };
        }
        let choosing = !screen && self.ops.person_opt()?.is_none();
        // With no initial copy, the roster is empty. Claiming "Sam" then
        // would create a duplicate before the real Sam's page arrives.
        if name == "set_device_person" && choosing && self.ops.device.waiting_for_copy()? {
            return Err(Failure::new(
                Code::NoPerson,
                "Wait for the household copy before choosing your name.",
            ));
        }
        if choosing
            && !matches!(
                name,
                "status"
                    | "devices"
                    | "household"
                    | "home_lists"
                    | "device_settings"
                    | "set_device_person"
            )
        {
            return Err(Failure::new(
                Code::NoPerson,
                "Choose whose device this is first.",
            ));
        }
        let screen_edit = if screen {
            self.ops.check_screen_action(name, a)?
        } else {
            self.ops.check_personal_app(name, a)?;
            None
        };
        if (screen || choosing) && matches!(name, "home_lists" | "household")
            || screen && name == "device_settings"
        {
            return self.ops.family_projection(name, a, FamilyFields::Basic);
        }
        // Preserve the demo's early refusal, even for a malformed value.
        // The core checks the same rule again when saving or undoing.
        if name == "set_household" && role == homefellow_core::limits::Role::Child {
            let change = a
                .raw("change")
                .and_then(Json::as_object)
                .ok_or_else(|| Failure::arg("Choose the fields to change."))?;
            if change
                .keys()
                .any(|key| !homefellow_core::limits::child_can_set_household_field(key))
            {
                return Err(Failure::new(
                    Code::ChildsDevice,
                    "A grown-up can change the household settings.",
                ));
            }
        }
        // Recheck membership, person and screen mode before using the journal.
        if let Some(id) = token {
            // Screen additions need the ordinary screen receipt and undo window. Keep their
            // one-use code out of personal editor delivery state.
            if screen && matches!(name, "add_event" | "tick" | "skip") {
                return Err(Failure::new(
                    Code::NotOnAScreen,
                    "Use the shared editor for this change.",
                ));
            }
            let mut request = json!({"op":name,"args":a.0});
            let group = (name == "apply_edits")
                .then(|| crate::edits::Step::read(self, a, &mut request))
                .transpose()?;
            if let Delivery::Recorded(reply) = self.ops.receive(name, id, &request)? {
                return Ok(reply);
            }
            self.ops.current_id = Some(id.to_owned());
            let result = match group {
                Some(steps) => crate::edits::apply(self, steps, id),
                None => self
                    .ops
                    .dispatch(name, a)
                    .ok_or_else(|| Failure::new(Code::UnknownCommand, name))
                    .and_then(|r| r),
            };
            self.ops.current_id = None;
            let reply = match &result {
                Ok(value) => value.to_string(),
                Err(error) => error.to_json().to_string(),
            };
            self.ops.journal.finish(Some(id), &reply, &[])?;
            if let Ok(fresh) = &result {
                self.ops.record_screen_action(screen_edit, fresh);
            }
            return result;
        }
        // The app can hand the native photo commands a single short-lived
        // sample. Never accept a path to another device, keys or a database.
        if (name == "set_photo" || (name == "add_photo_pick" && a.raw("path").is_some()))
            && a.text("path")? != "/tmp/picked.jpg"
        {
            return Err(Failure::arg("Choose a sample from this device."));
        }
        let mut reply = match name {
            "status" => self.status(),
            "set_photo" => self.ops.file_command(name, a).expect("set_photo"),
            "remove" => {
                let me = self.ops.author()?;
                self.ops
                    .device
                    .remove_device(a.device("device")?, Some(me))?;
                self.status()
            }
            "notification_plan" => self.ops.notification_preview(a),
            "forget_household" | "notifications_scheduled" => {
                Err(Failure::arg("Unavailable in this browser"))
            }
            name if name.starts_with("ask_") => self.ask(name, a),
            "set_device_person" => {
                let mut reply = self.ops.set_device_person(a)?;
                reply["status"] = self.status()?;
                Ok(reply)
            }
            _ => self
                .ops
                .dispatch(name, a)
                .unwrap_or_else(|| Err(Failure::new(Code::UnknownCommand, name))),
        }?;
        // App toggles are separate rows. While carrying on without
        // the first household row a personal member can still see the
        // apps they enabled locally. Setup and shared reads return above.
        if name == "household" && reply["household"].is_null() {
            let store = self.ops.device.store();
            let access = store.app_access()?;
            reply["apps"] = json!(store.household_apps()?);
            reply["app_access"] = json!(access.app_access);
            reply["can_manage_apps"] = json!(access.can_manage_apps);
        }
        self.ops.record_screen_action(screen_edit, &reply);
        Ok(reply)
    }

    /// A removed personal phone can still display its own last Home pages.
    /// Never dispatch arbitrary commands or allow a screen to enter this view.
    pub fn after_removal(&mut self, index: usize, name: &str, a: &Args) -> Result<Json, Failure> {
        if name == "forget_removed" && a.flag("confirmed", false)? {
            self.turn = Default::default();
            self.ops.forget_household(a)?;
            let result = self.status()?;
            // Native keeps the person's roaming key in their own keychain.
            // This browser has no roaming account. Forget the local copy too.
            DemoKeys(index)
                .delete(KeyItem::RecoveryKey)
                .map_err(|e| Failure::new(Code::Storage, e.to_string()))?;
            return Ok(result);
        }
        if self.personal_view()? {
            match name {
                "removed_index" => return self.ops.dispatch("home_lists", a).expect("Home index"),
                "removed_page" => return self.ops.dispatch("entity_page", a).expect("Home page"),
                _ => {}
            }
        }
        Err(Failure::new(
            Code::DeviceRemoved,
            "This device was removed.",
        ))
    }
    fn personal_view(&self) -> Result<bool, Failure> {
        Ok(
            self.ops.device.role()? != homefellow_core::limits::Role::Shared
                && self.ops.person_opt()?.is_some()
                && !self.ops.device.store().on_family_screen()?,
        )
    }

    pub fn status(&self) -> Result<Json, Failure> {
        let state = match self.ops.device.status()? {
            Status::Member { .. } => "member",
            Status::Removed { .. } => "removed",
            Status::NeedsInvite => "needs_invite",
            Status::NotSetUp => "not_set_up",
        };
        let role = self.ops.device.role()?;
        let person = self.ops.person_opt()?;
        let (copy_state, waiting_since, gap_before) = match self.ops.device.copy_state()? {
            homefellow_core::CopyState::Filled => ("filled", None, None),
            homefellow_core::CopyState::Waiting { since } => {
                ("waiting", Some(since.to_text()), None)
            }
            homefellow_core::CopyState::Gap { before, .. } => {
                ("gap", None, before.map(|at| at.to_text()))
            }
        };
        Ok(json!({
            "state":state,
            "access_revision":self.ops.access_revision()?,
            "can_browse":state=="removed" && self.personal_view()?,
            "role":role_word(role),
            "person_needed":state=="member" && person.is_none() && matches!(role,homefellow_core::limits::Role::GrownUp | homefellow_core::limits::Role::Child),
            "person":person.map(|p|p.to_text()),
            "device":self.ops.device.device_id()?.to_text(),
            "unsent":self.ops.device.store().unsent_count()?,
            "files_owed":if state=="member" && role==homefellow_core::limits::Role::GrownUp && self.personal_view()? {self.ops.device.files_owed()?.len()} else {0},
            "waiting":copy_state=="waiting",
            "copy_state":copy_state,
            "waiting_since":waiting_since,
            "copy_too_large":copy_state=="waiting" && self.ops.device.copy_too_large()?,
            "copies_refused":if copy_state=="waiting" {self.ops.device.copy_refusals()?} else {0},
            "gap_before":gap_before,
        }))
    }
}
