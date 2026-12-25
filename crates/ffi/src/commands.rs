//! The commands. Each reads its fields, drives the core and answers with JSON. The list, with each command's
//! fields and reply, is in harness/README.md.

#[cfg(feature = "file-keys")]
use homefellow_core::keys;
use homefellow_core::{group, Person, Saved, Stop, Who, Write};
#[cfg(feature = "file-keys")]
use homefellow_protocol::Bundle;
use homefellow_protocol::{Kind, RowId, Value};
use serde_json::{json, Map, Value as Json};

use crate::args::{self, Args};
use crate::error::{Code, Failure};
use crate::session::{setting, After, Session};

/// How far the tests may set a device's clock off, either way: ten years, in milliseconds.
#[cfg(feature = "file-keys")]
pub const MAX_OFFSET_MS: i64 = 10 * 366 * 24 * 60 * 60 * 1000;
/// The highest rules version a test may claim.
#[cfg(feature = "file-keys")]
pub(crate) const MAX_RULES_VERSION: u32 = homefellow_protocol::RULES_VERSION + 1;
/// A to-do's timing members, all present in every timing written (formats section 3).
const TIMING: [&str; 8] = [
    "due",
    "before_event",
    "before_occurrence",
    "before_todo",
    "days_before",
    "repeats_every",
    "first_due",
    "appointment",
];

/// The reply to a save: its entry (null if nothing changed), the first row it added under `added` if asked,
/// and `repeated` when the core recognised the token and saved nothing again.
fn saved_reply(saved: &Saved, added: Option<&str>) -> Json {
    let mut out = json!({"entry": saved.entry.as_ref().map(|e| e.id.to_text())});
    if let Some(key) = added {
        out[key] = json!(saved.ids.first().map(RowId::to_text));
    }
    if saved.repeated {
        out["repeated"] = json!(true);
    }
    out
}

fn device_type(word: &str) -> Result<homefellow_core::DeviceType, Failure> {
    homefellow_core::DeviceType::from_word(word)
        .ok_or_else(|| Failure::arg("\"device_type\" is phone, tablet, computer, frame or unknown"))
}

impl Session {
    pub(crate) fn dispatch(&mut self, name: &str, a: &Args, resume: bool) -> Result<Json, Failure> {
        #[cfg(test)]
        if let Some(barrier) = self.before_dispatch.take() {
            barrier();
        }
        let result = match name {
            "ping" => Ok(json!({"pong": true})),
            "status" => self.status(),
            "snapshot" => {
                let (hash, tables, members) = self.snapshot()?;
                // The hash alone is enough to compare; the rest is for showing a difference.
                Ok(
                    if a.flag("tables", true)? && !self.ops.device.store().on_family_screen()? {
                        json!({"hash": hash, "tables": tables, "members": members})
                    } else {
                        json!({"hash": hash})
                    },
                )
            }
            "start" => self.start(a, resume),
            "invite" => {
                // A copy is left with the invite unless asked not to (an invite shown to scan side by side).
                // Adult or child is always said: no default (an adult's device is admitted to manage who belongs).
                let (invite, left) = self
                    .ops
                    .device
                    .invite_with_copy(a.required_flag("adult")?, a.flag("copy", true)?)?;
                Ok(
                    json!({"invite": invite.to_text().as_str(), "household": invite.household.to_text(), "copy_left": left}),
                )
            }
            "join" => self.join_or_recover(a, resume, false),
            "recover" => self.join_or_recover(a, resume, true),
            "abandon_recovery" => self.abandon_recovery(),
            "remove" => {
                let device = a.device("device")?;
                let me = self.ops.author()?;
                let report = self.ops.device.remove_device(device, Some(me))?;
                let mut out = self.status()?;
                out["removed"] = json!(device.to_text());
                out["events"] = report.events.iter().map(args::event).collect();
                Ok(out)
            }
            "set_recovery" => {
                // Reject a malformed request before changing the key that protects existing backups.
                let keep = a.flag("keep", false)?;
                let words = self.ops.device.set_recovery()?;
                // With `keep`, the words stay until `recovery_shown` ("I've kept them safe"); otherwise they're
                // forgotten once this reply is recorded.
                if !keep {
                    self.after = Some(After::RecoveryShown);
                }
                Ok(json!({"words": words.as_str()}))
            }
            "recovery_words" => Ok(
                json!({"words": self.ops.device.recovery_words()?.as_ref().map(|w| w.as_str().to_owned())}),
            ),
            "recovery_shown" => {
                self.ops.device.recovery_shown()?;
                Ok(json!({"shown": true}))
            }
            "set_device_type" => {
                self.ops
                    .device
                    .say_device_type(device_type(&a.text("device_type")?)?)?;
                Ok(json!({"device_type": self.ops.device.device_type()?.as_str()}))
            }
            "set_title" => self.set_todo(a, "title", None),
            "set_note" => self.set_todo(a, "note", None),
            #[cfg(feature = "file-keys")]
            "make_needing" => {
                let needs = a.int("needs", 1, i64::from(MAX_RULES_VERSION))? as u32;
                self.set_todo(a, "note", Some(needs))
            }
            "todos" => self.todos(),
            "add_person" => self.ops.add_person(a),
            "set_device_person" => {
                let mut reply = self.ops.set_device_person(a)?;
                reply["status"] = self.status()?;
                Ok(reply)
            }
            "forget_household" => {
                self.ops.forget_household(a)?;
                self.status()
            }
            "set_timing" if !matches!(a.raw("timing"), Some(Json::Object(m)) if m.contains_key("way")) => {
                self.set_raw_timing(a.row("todo")?, a)
            }
            "sync" => {
                let include_hash =
                    a.raw("include_hash").is_none() || a.required_flag("include_hash")?;
                self.sync(include_hash)
            }
            "watch_auth" => {
                let (url, headers) = self.ops.device.watch_auth(self.link.https_only())?;
                let mut map = Map::new();
                for (k, v) in headers {
                    map.insert(k, Json::String(v));
                }
                Ok(json!({ "url": url, "headers": Json::Object(map) }))
            }
            #[cfg(feature = "file-keys")]
            "set_offline" => {
                let offline = a.flag("offline", true)?;
                self.link.set_offline(offline);
                self.settings
                    .push((setting::OFFLINE.into(), offline.then(|| "1".into())));
                Ok(json!({"offline": offline}))
            }
            #[cfg(feature = "file-keys")]
            "set_clock_offset" => {
                let seconds = a.int("seconds", -MAX_OFFSET_MS / 1000, MAX_OFFSET_MS / 1000)?;
                let ms = seconds * 1000;
                self.offset_ms
                    .store(ms, std::sync::atomic::Ordering::SeqCst);
                self.settings
                    .push((setting::OFFSET_MS.into(), Some(ms.to_string())));
                Ok(json!({"clock_offset_seconds": seconds}))
            }
            #[cfg(feature = "file-keys")]
            "set_rules_version" => {
                let version = a.int("version", 1, i64::from(MAX_RULES_VERSION))? as u32;
                // On the open device: what was held for want of these rules is applied now. Lower is refused.
                self.ops.device.upgrade(version)?;
                self.settings
                    .push((setting::RULES.into(), Some(version.to_string())));
                Ok(json!({"rules_version": version, "held": self.ops.device.store().held_count()?}))
            }
            #[cfg(feature = "file-keys")]
            "try_open_bundle" => {
                let raw = a
                    .raw("bundle")
                    .ok_or_else(|| Failure::arg("missing field \"bundle\""))?;
                let bundle: Bundle = serde_json::from_value(raw.clone())
                    .map_err(|e| Failure::arg(format!("not a bundle: {e}")))?;
                let ring = keys::key_ring(&self.keys)?;
                Ok(match bundle.open(&ring) {
                    Ok(_) => json!({"opened": true, "key_number": bundle.key_number}),
                    Err(e) => {
                        json!({"opened": false, "key_number": bundle.key_number, "why": e.to_string()})
                    }
                })
            }
            other => {
                let found = self
                    .ops
                    .dispatch(other, a)
                    .or_else(|| self.ops.file_command(other, a))
                    .or_else(|| self.copy_command(other, a))
                    .or_else(|| self.ask_command(other, a))
                    .or_else(|| self.voice_command(other, a))
                    .or_else(|| self.hub_command(other, a));
                found.unwrap_or_else(|| {
                    Err(Failure::new(
                        Code::UnknownCommand,
                        format!("unknown command {other:?}"),
                    ))
                })
            }
        };
        debug_assert!(
            matches!(&result, Err(f) if f.code == Code::UnknownCommand)
                || crate::command_kind(name).is_some(),
            "command {name:?} is dispatched by Session but missing from COMMAND_META"
        );
        result
    }

    /// Sets a to-do's timing from the thin app's form: the group's members given, the rest empty.
    pub(crate) fn set_raw_timing(&mut self, todo: RowId, a: &Args) -> Result<Json, Failure> {
        let timing = timing(a.raw("timing"))?;
        let (who, opts) = (Who::person(self.ops.author()?), self.ops.save_options());
        let saved = self.ops.device.store_mut().save_with(
            who,
            Kind::Edit,
            vec![Write::set("todo", todo, [("timing", timing)])],
            &opts,
        )?;
        Ok(saved_reply(&saved, None))
    }

    /// Sets one plain line of a to-do, optionally as an entry needing newer rules.
    fn set_todo(&mut self, a: &Args, column: &str, needs: Option<u32>) -> Result<Json, Failure> {
        let todo = a.row("todo")?;
        let text = Value::text(&a.text(column)?);
        let (who, opts) = (Who::person(self.ops.author()?), self.ops.save_options());
        let writes = vec![Write::set("todo", todo, [(column, text)])];
        let saved = match needs {
            None => self
                .ops
                .device
                .store_mut()
                .save_with(who, Kind::Edit, writes, &opts)?,
            Some(n) => {
                self.ops
                    .device
                    .store_mut()
                    .save_needing_with(who, Kind::Edit, writes, n, &opts)?
            }
        };
        Ok(saved_reply(&saved, None))
    }

    /// Optional on legacy start, join and recovery. This must never edit a current device.
    pub(crate) fn setup_device_type(&mut self, a: &Args) -> Result<(), Failure> {
        if let Some(word) = a.opt_text("device_type")? {
            self.ops.device.setup_device_type(device_type(&word)?)?;
        }
        Ok(())
    }

    /// The person a start, join or recover names: an existing one (`person`, their id) or a new one (`name`).
    /// The person, or `Person::Later` when neither is given: for flows that ask "Which one are you?" afterwards
    /// (joining side by side, recovering with the kept key).
    pub(crate) fn person_or_later(a: &Args) -> Result<(Person, Option<String>), Failure> {
        if a.opt_row("person")?.is_none() && a.opt_text("name")?.is_none() {
            return Ok((Person::Later, None));
        }
        Self::person_arg(a)
    }

    pub(crate) fn person_arg(a: &Args) -> Result<(Person, Option<String>), Failure> {
        let name = a.opt_text("name")?;
        // Joining or recovering first, and saying who later (`set_device_person`), as the design asks.
        if a.flag("person_later", false)? {
            return Ok((Person::Later, name));
        }
        match (a.opt_row("person")?, name.clone()) {
            (Some(id), _) => Ok((Person::Existing(id), name)),
            // Asked again after a lost answer, a new id; the person is recorded once, with the membership.
            (None, Some(n)) => Ok((
                Person::New {
                    id: RowId::random(),
                    name: n,
                },
                name,
            )),
            (None, None) => Err(Failure::arg(
                "give \"person\" (an existing person's id) or \"name\" (a new person)",
            )),
        }
    }

    /// Starts a household, with this device's person.
    fn start(&mut self, a: &Args, resume: bool) -> Result<Json, Failure> {
        let mailbox = a.mailbox()?;
        let household = a.text("household")?;
        let name = a.text("name")?;
        let device_name = a
            .opt_text("device_name")?
            .unwrap_or_else(|| format!("{name}'s device"));
        // Delivered again after it succeeded but before its reply was recorded: it's done; don't start again.
        let done = resume
            && matches!(
                self.ops.device.status()?,
                homefellow_core::Status::Member { .. }
            );
        let zone = a.opt_text("time_zone")?;
        let week_starts = a.opt_text("week_starts")?;
        if zone.is_none() && a.raw("setup_children").is_some() {
            return Err(Failure::arg("setup_children goes with time_zone"));
        }
        let person = Person::New {
            id: RowId::random(),
            name,
        };
        match (done, zone, week_starts) {
            (true, _, _) => {}
            // The app gives the phone's zone and first day of the week, so notifications can be planned at once.
            (false, Some(z), w) => {
                let setup = a.household_setup(&z, w.as_deref().unwrap_or("monday"))?;
                self.setup_device_type(a)?;
                self.ops.device.start_with_setup(
                    &mailbox,
                    &household,
                    &device_name,
                    person,
                    setup,
                )?;
            }
            (false, None, None) => {
                self.setup_device_type(a)?;
                self.ops
                    .device
                    .start_household(&mailbox, &household, &device_name, person)?;
            }
            (false, None, Some(_)) => {
                return Err(Failure::arg("\"week_starts\" goes with \"time_zone\""))
            }
        }
        self.set_up()
    }

    /// Joins with the invite's text (which carries the mailbox's address), or recovers with the words.
    fn join_or_recover(
        &mut self,
        a: &Args,
        resume: bool,
        recovering: bool,
    ) -> Result<Json, Failure> {
        self.setup_device_type(a)?;
        // The household's, shared, joining by an invite's text: no person.
        if !recovering && a.flag("shared", false)? {
            let invite = a.text("invite")?;
            let device_name = a
                .opt_text("device_name")?
                .unwrap_or_else(|| "Shared device".to_owned());
            if !(resume
                && matches!(
                    self.ops.device.status()?,
                    homefellow_core::Status::Member { .. }
                ))
            {
                self.ops.device.join_as_shared(&invite, &device_name)?;
            }
            return self.status();
        }
        let mailbox = if recovering { Some(a.mailbox()?) } else { None };
        // Recovering with no words uses the recovery key kept in this device's secure storage.
        let secret = if recovering {
            a.opt_text("words")?
        } else {
            Some(a.text("invite")?)
        };
        // Recovering with the kept key asks "Which one are you?" afterwards when neither is given.
        let (person, name) = if recovering && a.opt_text("words")?.is_none() {
            Self::person_or_later(a)?
        } else {
            Self::person_arg(a)?
        };
        let device_name = a
            .opt_text("device_name")?
            .unwrap_or_else(|| format!("{}'s device", name.as_deref().unwrap_or("someone")));
        let unfinished = |stop: &Stop| Failure {
            code: Code::Stopped,
            message: "recovering stopped before it finished; sync carries it on".into(),
            detail: Some(args::stop(stop)),
        };
        let mut events = Vec::new();
        if resume
            && matches!(
                self.ops.device.status()?,
                homefellow_core::Status::Member { .. }
            )
        {
            // Delivered again after the core admitted this device: a recovery may still be unchecked, and
            // being a member then doesn't mean it finished. A sync tries the check again.
            if self.ops.journal.setting(setting::RECOVERING)?.is_some() {
                let report = self.ops.device.sync()?;
                events = report.events.iter().map(args::event).collect();
                match &report.stopped {
                    Some(Stop::RecoveryRefused) => return Err(refused(&report)),
                    Some(stop) => return Err(unfinished(stop)),
                    None => {}
                }
            }
        } else {
            if recovering {
                self.ops.journal.finish(
                    None,
                    "",
                    &[(setting::RECOVERING.into(), Some("1".into()))],
                )?;
            }
            let result = match &mailbox {
                Some(m) => match &secret {
                    Some(words) => self.ops.device.recover(m, words, &device_name, person),
                    // The app asked which household and who they are first (formats section 9).
                    None => {
                        let household =
                            homefellow_protocol::HouseholdId::parse(&a.text("household")?)
                                .map_err(|_| {
                                    Failure::arg("\"household\" isn't a household's id")
                                })?;
                        // The person's own answer to "Is this phone a grown-up's?": required.
                        let adults = a.required_flag("adults_device")?;
                        self.ops.device.recover_with_kept_key(
                            m,
                            household,
                            &device_name,
                            person,
                            adults,
                        )
                    }
                },
                None => self.ops.device.join(
                    secret.as_deref().unwrap_or_default(),
                    &device_name,
                    person,
                ),
            };
            let report = match result {
                Ok(r) => r,
                Err(e) => {
                    // Refused before anything was taken on: no recovery to finish or abandon.
                    if recovering && self.ops.device.household()?.is_none() {
                        self.ops
                            .journal
                            .finish(None, "", &[(setting::RECOVERING.into(), None)])?;
                    }
                    return Err(e.into());
                }
            };
            events = report.events.iter().map(args::event).collect();
            match &report.stopped {
                Some(Stop::RecoveryRefused) => return Err(refused(&report)),
                // Admitted but not yet checked and finished: the recovery stays open, and a sync carries it on.
                // Checked and admitted, and waiting for a copy: the recovery itself is done.
                Some(stop) if recovering && *stop != Stop::WaitingForCopy => {
                    return Err(unfinished(stop))
                }
                _ => {}
            }
        }
        if recovering {
            // Finished: cleared now, so the status in this reply says so.
            self.ops
                .journal
                .finish(None, "", &[(setting::RECOVERING.into(), None)])?;
        }
        let mut out = self.set_up()?;
        out["events"] = Json::Array(events);
        Ok(out)
    }

    /// Gives up a refused recovery: the device is as new, and may recover with other words or join.
    fn abandon_recovery(&mut self) -> Result<Json, Failure> {
        let abandoned = self.ops.device.abandon_recovery()?;
        self.ops
            .journal
            .finish(None, "", &[(setting::RECOVERING.into(), None)])?;
        let mut out = self.status()?;
        out["abandoned_household"] = json!(abandoned.household.to_text());
        // Still on the household's list as an adult's device, until the family removes it.
        out["still_listed"] = json!(abandoned.still_listed.to_text());
        Ok(out)
    }

    /// After starting, joining or recovering: sends what's unsent, and says where the device stands.
    fn set_up(&mut self) -> Result<Json, Failure> {
        // A courtesy; with no signal it goes on the next sync.
        let sync = match self.ops.device.sync() {
            Ok(r) => r.stopped.as_ref().map(args::stop),
            Err(e) => Some(Failure::from(e).to_json()),
        };
        let mut out = self.status()?;
        out["sync_stopped"] = sync.unwrap_or(Json::Null);
        Ok(out)
    }

    /// Sends and collects, or says it didn't because the device is offline.
    fn sync(&mut self, include_hash: bool) -> Result<Json, Failure> {
        let mut reply = if self.link.offline() {
            json!({"offline": true, "sent": [], "received": [], "events": [], "stopped": {"reason": "offline"}})
        } else {
            let report = self.ops.device.sync()?;
            let checked = matches!(report.stopped, None | Some(Stop::WaitingForCopy));
            if checked && self.ops.journal.setting(setting::RECOVERING)?.is_some() {
                // The recovery checked out and finished.
                self.settings.push((setting::RECOVERING.into(), None));
            }
            json!({
                "offline": false,
                "sent": report.sent.iter().map(|e| e.to_text()).collect::<Vec<_>>(),
                "received": report.received.iter().map(|e| e.to_text()).collect::<Vec<_>>(),
                "events": report.events.iter().map(args::event).collect::<Vec<_>>(),
                "stopped": report.stopped.as_ref().map(args::stop),
            })
        };
        // Older callers use the authoritative snapshot as a convergence check.
        if include_hash {
            reply["hash"] = self.snapshot()?.0.into();
        }
        Ok(reply)
    }

    /// The to-dos that are there, each with its ticks that stand, in the order of their ids.
    fn todos(&self) -> Result<Json, Failure> {
        let store = self.ops.device.store();
        let on_screen = store.on_family_screen()?;
        let mut ticks = store.rows("todo_done", false)?;
        ticks.sort_by(|a, b| a.id.cmp(&b.id));
        let mut todos = store.rows("todo", false)?;
        todos.sort_by(|a, b| a.id.cmp(&b.id));
        let list: Vec<Json> = todos
            .iter()
            .filter_map(|t| {
                let private = matches!(t.get("private"), Value::Bool(true) | Value::Number(1));
                if on_screen && private {
                    return None;
                }
                let mine: Vec<Json> = ticks
                    .iter()
                    .filter(|k| k.get("todo").as_text() == Some(t.id.as_str()))
                    .map(|k| json!({"id": k.id, "on": k.get("on"), "by": k.get("by"), "skipped": k.get("skipped")}))
                    .collect();
                let timing: Map<String, Json> = TIMING
                    .iter()
                    .filter(|m| !t.get(m).is_null())
                    .map(|m| ((*m).to_owned(), serde_json::to_value(t.get(m)).unwrap_or(Json::Null)))
                    .collect();
                let repeats = !t.get("repeats_every").is_null();
                Some(json!({
                    "id": t.id,
                    "title": t.get("title"),
                    "note": t.get("note"),
                    "status": t.get("status"),
                    "private": private,
                    "timing": timing,
                    // A repeating to-do is never done; each tick moves it on (formats section 13).
                    "done": !repeats && !mine.is_empty(),
                    "ticks": mine,
                }))
            })
            .collect();
        Ok(json!({"todos": list}))
    }
}

/// A recovery refused: what the mailbox handed over doesn't check out with the words.
fn refused(report: &homefellow_core::SyncReport) -> Failure {
    Failure {
        code: Code::RecoveryRefused,
        message: "what the mailbox handed over doesn't check out with the words; sync tries again, abandon_recovery gives up".into(),
        detail: Some(report.events.iter().map(args::event).collect()),
    }
}

/// A whole timing from the command's `timing` object: the members given, every other one empty. `null` or
/// absent clears it.
fn timing(raw: Option<&Json>) -> Result<Value, Failure> {
    let given = match raw {
        None | Some(Json::Null) => Map::new(),
        Some(Json::Object(m)) => m.clone(),
        Some(_) => return Err(Failure::arg("\"timing\" must be an object or null")),
    };
    if let Some(k) = given.keys().find(|k| !TIMING.contains(&k.as_str())) {
        return Err(Failure::arg(format!("{k:?} isn't part of a timing")));
    }
    let mut members = Vec::with_capacity(TIMING.len());
    for m in TIMING {
        members.push((
            m,
            given
                .get(m)
                .map(|v| args::value(m, v))
                .transpose()?
                .unwrap_or(Value::Null),
        ));
    }
    Ok(group(members))
}
