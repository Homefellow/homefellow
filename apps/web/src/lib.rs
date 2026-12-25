//! A browser owns an isolated WASI filesystem. Each device gets a database and
//! keys of its own. Only the in-process mailbox is shared between them.
use args::Args;
use error::Failure;
use homefellow_core::{fixed_mailbox, Connector, DeviceType, Person, SaveOptions};
use homefellow_mailbox::{Config, MailboxService, SystemClock};
use homefellow_protocol::{hub_auth, RowId};
use serde_json::{json, Value as Json};
use session::Session;
use std::{cell::RefCell, path::Path, sync::Arc};

use homefellow_commands::{args, error, journal};
mod ask;
mod edits;
mod hub;
mod hub_ask;
mod invitations;
mod nearby;
mod recovery;
mod session;

const ADDRESS: &str = "https://mailbox.example";
struct House {
    connector: Connector,
    devices: Vec<Session>,
    near: Option<nearby::Nearby>,
    hub_nonces: Arc<hub_auth::NonceCache>,
    hub_jobs: Arc<hub_ask::Jobs>,
}

// The preview can resize or rotate a device after setup. Only choose its
// underlying type when creating a new copy of the household.
fn personal_kind(a: &Args) -> Result<DeviceType, Failure> {
    match (a.flag("computer", false)?, a.flag("tablet", false)?) {
        (true, false) => Ok(DeviceType::Computer),
        (false, true) => Ok(DeviceType::Tablet),
        (false, false) => Ok(DeviceType::Phone),
        (true, true) => Err(Failure::arg("Choose one device type.")),
    }
}

// The file protocol has its own bounded send/fetch rounds. Keep going
// while a full batch succeeds. Never spin on missing files or a stale key.
fn transfer_pictures(
    device: &mut homefellow_core::Device,
    index: usize,
    send: bool,
) -> Option<Json> {
    let direction = if send { "send" } else { "fetch" };
    loop {
        let result = if send {
            device.send_files().map(|r| (r.sent, r.waiting, r.failed))
        } else {
            device
                .fetch_files()
                .map(|r| (r.fetched, r.waiting, r.failed))
        };
        match result {
            Ok((_, waiting, failed)) if waiting.is_empty() && failed.is_empty() => return None,
            Ok((moved, _, failed)) if !moved.is_empty() && failed.is_empty() => continue,
            Ok((_, waiting, failed)) => {
                let problem = failed
                    .first()
                    .map(|(_, p)| error::file_problem_code(p).as_str());
                return Some(
                    json!({"index":index,"files":direction,"waiting":waiting.len(),"problem":problem}),
                );
            }
            Err(e) => {
                return Some(
                    json!({"index":index,"files":direction,"failure":Failure::from(e).to_json()}),
                )
            }
        }
    }
}

impl House {
    fn open(count: usize) -> Result<Self, Failure> {
        // Same SQLite backend as a server. Its file stays in this WASI
        // filesystem alongside the device databases across reloads.
        let storage = homefellow_mailbox::SqliteStorage::open(Path::new("/tmp/mail.sqlite"))
            .map_err(|e| Failure::new(error::Code::Storage, e.to_string()))?;
        let service = MailboxService::new(storage, Arc::new(SystemClock), Config::default());
        let mut h = Self {
            connector: fixed_mailbox(Arc::new(service)),
            devices: vec![],
            near: None,
            hub_nonces: Arc::default(),
            hub_jobs: Arc::default(),
        };
        for index in 0..count {
            // One profile can contain several devices. Identify exactly which
            // copy failed without exposing a key, a filename or a household id.
            // Mailbox failures above never identify a device to clear.
            let d = h.next().map_err(|mut failure| {
                let device = session::failed_device_id(index, failure.code);
                failure.detail = Some(json!({"device_index":index, "device":device}));
                failure
            })?;
            h.devices.push(d);
        }
        Ok(h)
    }
    fn next(&self) -> Result<Session, Failure> {
        Session::open(self.devices.len(), self.connector.clone())
    }
    fn sync(&mut self, writer: usize, after_edit: bool) -> Result<Json, Failure> {
        use homefellow_core::{Status, Stop};

        let mut changes = vec![];
        let mut stopped = vec![];
        // sync() discards files whose last reference was removed. A person
        // can both add and remove a picture while offline. Seal waiting
        // files first so Undo can still fetch them after that cleanup.
        let mut deferred = vec![];
        for (index, s) in self.devices.iter_mut().enumerate() {
            let device = &mut s.ops.device;
            if device.files_dir().is_dir()
                && matches!(device.status()?, Status::Member { .. })
                && !device.waiting_for_copy()?
                && transfer_pictures(device, index, true).is_some()
            {
                deferred.push(index);
            }
        }
        // Start with the writer. Usually everyone else only needs to collect.
        // Membership changes, additional senders and explicit sync need a
        // second sweep for receipts and deliveries to earlier devices.
        let mut again = !after_edit;
        for _ in 0..2 {
            stopped.clear();
            for n in 0..self.devices.len() {
                let index = (writer + n) % self.devices.len();
                let device = &mut self.devices[index].ops.device;
                if !matches!(device.status()?, Status::Member { .. }) {
                    continue;
                }
                let report = match device.sync() {
                    Ok(report) => report,
                    Err(error) => {
                        // An unavailable mailbox doesn't undo a saved edit or
                        // prevent the other devices from handling revocation.
                        let failure = Failure::from(error).to_json();
                        stopped.push(json!({"index":index,"failure":failure}));
                        again = true;
                        continue;
                    }
                };
                again |= (n != 0 && !report.sent.is_empty())
                    || !report.events.is_empty()
                    || report.stopped.is_some();
                changes.extend(report.events.iter().map(args::event));
                // Removal ends that device's participation normally. Report
                // every other outstanding stop so the UI can offer a retry.
                if let Some(stop) = report.stopped.filter(|stop| *stop != Stop::Removed) {
                    stopped.push(json!({"index":index, "stop":args::stop(&stop)}));
                }
            }
            if !again {
                break;
            }
        }
        // Recheck membership after collection. A key change can unblock
        // a sender. Every member can then collect from the last writer.
        for index in deferred {
            let device = &mut self.devices[index].ops.device;
            if matches!(device.status()?, Status::Member { .. }) {
                stopped.extend(transfer_pictures(device, index, true));
            }
        }
        for (index, s) in self.devices.iter_mut().enumerate() {
            let device = &mut s.ops.device;
            if matches!(device.status()?, Status::Member { .. }) && !device.waiting_for_copy()? {
                stopped.extend(transfer_pictures(device, index, false));
            }
        }
        for device in &mut self.devices {
            device.interrupt_private_turn()?;
        }
        Ok(json!({"events":changes, "stopped":stopped}))
    }

    fn run(
        &mut self,
        i: usize,
        name: &str,
        a: &Args,
        token: Option<&str>,
    ) -> Result<Json, Failure> {
        if name == "sync" {
            return self.sync(i, a.flag("after_edit", false)?);
        }
        if name != "status" {
            let local = self
                .devices
                .get_mut(i)
                .ok_or_else(|| Failure::arg("No such device"))?;
            match local.ops.device.status()? {
                homefellow_core::Status::Member { .. } => {}
                homefellow_core::Status::NotSetUp if name == "start" && i == 0 => {}
                homefellow_core::Status::Removed { .. } => return local.after_removal(i, name, a),
                homefellow_core::Status::NeedsInvite if name == "forget_removed" => {
                    return local.after_removal(i, name, a)
                }
                _ => {
                    return Err(Failure::new(
                        error::Code::DeviceRemoved,
                        "This copy needs an invitation.",
                    ))
                }
            }
        }
        if matches!(
            name,
            "hub_library_demo" | "hub_asset_demo" | "hub_ask_demo" | "hub_frame_demo"
        ) {
            return self.hub(i, name, a);
        }
        if matches!(
            name,
            "near_start_demo"
                | "near_scan_demo"
                | "near_confirm_demo"
                | "near_cancel_demo"
                | "near_refill_start_demo"
                | "near_refill_confirm_demo"
        ) {
            return self.nearby(i, name, a);
        }
        if matches!(name, "pair" | "recover_demo" | "accept_invite_demo") {
            self.near = None;
        }
        if matches!(
            name,
            "issue_invite_demo" | "scan_invite_demo" | "inspect_invite_demo" | "accept_invite_demo"
        ) {
            return self.invitation(i, name, a);
        }
        if name == "pair" || name == "recover_demo" {
            if self.devices.len() >= 32 {
                return Err(Failure::arg("This local demo supports up to 32 devices."));
            }
            let mut joining = self.next()?;
            let source = self
                .devices
                .get_mut(i)
                .ok_or_else(|| Failure::arg("No such device"))?;
            let shared = a.flag("shared", false)?;
            let hub = a.flag("hub", false)?;
            if hub
                && (name != "pair"
                    || shared
                    || a.flag("adult", false)?
                    || a.flag("tablet", false)?)
            {
                return Err(Failure::arg(
                    "The home hub joins separately, without a person.",
                ));
            }
            if source.ops.device.role()? != homefellow_core::limits::Role::GrownUp
                || source.ops.device.store().on_family_screen()?
            {
                return Err(Failure::new(
                    error::Code::NotOnAScreen,
                    "Add a device from a grown-up’s phone.",
                ));
            }
            source.ops.author()?;
            let kind = if hub {
                DeviceType::Computer
            } else if shared {
                DeviceType::Frame
            } else {
                personal_kind(a)?
            };
            joining.ops.device.setup_device_type(kind)?;
            let label = a.text("name")?;
            // A pasted invitation or a recovered copy asks "Which one are you?"
            // after admission. Direct pairing from Settings can name the person now.
            let person = if shared || hub || a.flag("person_later", false)? {
                Person::Later
            } else {
                Person::Existing(a.row("person")?)
            };
            let attach_backup = name == "recover_demo" && a.flag("attach_backup", false)?;
            if name == "recover_demo" {
                if shared || !a.flag("adult", false)? {
                    return Err(Failure::arg("Recover on a grown-up’s personal device."));
                }
                if attach_backup {
                    source.check_attachment()?;
                }
                let words = source.ops.device.recovery_words()?.ok_or_else(|| {
                    Failure::arg("This device has no current local recovery key.")
                })?;
                joining
                    .ops
                    .device
                    .recover(ADDRESS, &words, &label, person)?;
            } else {
                // The waiting-for-copy example uses a one-use invitation
                // without an attached snapshot. If older bundles have aged
                // out, a member must answer the new device's copy request.
                let attach = !a.flag("without_copy", false)?;
                if !attach && (hub || shared || !matches!(person, Person::Later)) {
                    return Err(Failure::arg(
                        "Use a personal invitation before choosing a name.",
                    ));
                }
                let invite = source
                    .ops
                    .device
                    .invite_with_copy(!shared && a.flag("adult", false)?, attach)?
                    .0
                    .to_text();
                if hub {
                    joining.ops.device.join_as_node(&invite, &label)?;
                    // join_as_node marks the member locally. Only a grown-up
                    // may identify it to other copies. Grant no writes here.
                    let who = homefellow_core::Who::person(source.ops.author()?);
                    let id = RowId::from_bytes(*joining.ops.device.device_id()?.as_bytes());
                    source.ops.device.store_mut().set_node_settings(
                        &who,
                        &id,
                        &homefellow_core::family_screen::NodeSettingsChange {
                            node: Some(true),
                            ..Default::default()
                        },
                        &SaveOptions::default(),
                    )?;
                } else if shared {
                    joining.ops.device.join_as_shared(&invite, &label)?;
                    let who = homefellow_core::Who::person(source.ops.author()?);
                    let id = RowId::from_bytes(*joining.ops.device.device_id()?.as_bytes());
                    source.ops.device.store_mut().set_device_settings(
                        &who,
                        &id,
                        &homefellow_core::family_screen::DeviceSettingsChange {
                            shared: Some(true),
                            ..Default::default()
                        },
                        &SaveOptions::default(),
                    )?;
                } else {
                    joining.ops.device.join(&invite, &label, person)?;
                }
            }
            if !matches!(
                joining.ops.device.status()?,
                homefellow_core::Status::Member { .. }
            ) {
                return Err(Failure::arg(
                    "This local device could not join. Try a new invitation.",
                ));
            }
            let mut status = joining.status()?;
            if attach_backup {
                // Once admitted, keep this device even if the optional file fails.
                status["backup_loaded"] = Json::Bool(
                    joining
                        .ops
                        .device
                        .load_backup(Path::new(recovery::ATTACHED), None)
                        .is_ok(),
                );
            }
            self.devices.push(joining);
            return Ok(status);
        }
        let s = self
            .devices
            .get_mut(i)
            .ok_or_else(|| Failure::arg("No such device"))?;
        // For a copy that has fallen behind, only this device visits the
        // in-browser mailbox. No peer is woken to answer its request yet.
        if name == "sync_local" {
            let report = s.ops.device.sync()?;
            s.interrupt_private_turn()?;
            return Ok(json!({
                "events":report.events.iter().map(args::event).collect::<Vec<_>>(),
                "stop":report.stopped.as_ref().map(args::stop)
            }));
        }
        if matches!(
            name,
            "recovery_info"
                | "backup_demo"
                | "backup_daily_demo"
                | "export_backup_demo"
                | "preview_backup_demo"
                | "load_demo"
                | "load_daily_demo"
                | "load_file_demo"
                | "carry_on_without_copy"
                | "new_recovery_demo"
                | "recovery_shown_demo"
                | "recovery_change_seen_demo"
        ) {
            return s.recovery(name);
        }
        if name == "start" {
            let zone = a.text("zone")?;
            let week = a.text("week")?;
            let setup = a.household_setup(&zone, &week)?;
            let household = a.text("household")?;
            let label = a.text("label")?;
            let me = Person::New {
                id: RowId::random(),
                name: a.text("name")?,
            };
            s.ops.device.setup_device_type(personal_kind(a)?)?;
            s.ops
                .device
                .start_with_setup(ADDRESS, &household, &label, me, setup)?;
            return s.status();
        }
        let reply = s.run(name, a, token)?;
        if matches!(
            name,
            "set_device_settings" | "set_device_person" | "merge_people" | "undo"
        ) {
            s.interrupt_private_turn()?;
        }
        Ok(reply)
    }
}

thread_local! {
 static HOUSE:RefCell<Option<House>>=const{RefCell::new(None)};
 static INPUT:RefCell<Vec<u8>>=const{RefCell::new(vec![])};
 static OUTPUT:RefCell<Vec<u8>>=const{RefCell::new(vec![])};
}
fn dispatch(input: Json) -> Result<Json, Failure> {
    let name = input["op"]
        .as_str()
        .ok_or_else(|| Failure::arg("Missing operation"))?;
    let token = journal::command_id(input.get("id"))?;
    if homefellow_commands::native_policy(name).is_none()
        && homefellow_commands::browser_only(name).is_none()
    {
        return Err(Failure::new(error::Code::UnknownCommand, name));
    }
    if name == "apply_edits" && token.is_none() {
        return Err(Failure::arg("A group of edits needs a delivery id."));
    }
    if token.is_some() && name != "apply_edits" && !homefellow_commands::browser_retry(name) {
        return Err(Failure::arg(
            "This operation does not accept a retry token.",
        ));
    }
    let index = match input.get("index") {
        None => 0,
        Some(value) => value
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .ok_or_else(|| Failure::arg("Invalid device index"))?,
    };
    let a = Args(
        input["args"]
            .as_object()
            .ok_or_else(|| Failure::arg("Missing fields"))?,
    );
    HOUSE.with_borrow_mut(|slot| {
        if let Some(expected) = input.get("if_access") {
            if name == "open" {
                return Err(Failure::arg("Open has no current device."));
            }
            slot.as_ref()
                .and_then(|house| house.devices.get(index))
                .ok_or_else(|| Failure::arg("No such device"))?
                .ops
                .check_access(expected)?;
        }
        if name == "open" {
            *slot = Some(House::open(a.int("count", 1, 32)? as usize)?);
            return Ok(json!({}));
        }
        slot.as_mut()
            .ok_or_else(|| Failure::arg("Open a household first"))?
            .run(index, name, &a, token)
    })
}
#[no_mangle]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|buf| {
        buf.resize(len, 0);
        buf.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn execute() -> *const u8 {
    let response = INPUT
        .with_borrow(|buf| serde_json::from_slice(buf).map_err(|e| Failure::arg(e.to_string())))
        .and_then(dispatch)
        .unwrap_or_else(|e| e.to_json());
    OUTPUT.with_borrow_mut(|buf| {
        buf.clear();
        serde_json::to_writer(&mut *buf, &response).unwrap();
        buf.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn result_len() -> usize {
    OUTPUT.with_borrow(Vec::len)
}
