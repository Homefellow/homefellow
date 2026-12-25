//! A device's V1 operations. Each adapter owns a set for each session, with
//! its own journal and pending notification plan. No transport callbacks.
use homefellow_core::{Device, SaveOptions, Standing};
use homefellow_protocol::{Column, Line, RowId, Value};
use serde_json::{json, Value as Json};

use crate::args::Args;
use crate::error::{Code, Failure};
use crate::journal::{Delivery, Journal, Owner};

/// A recovery is open until a sync checks the new membership or the user abandons it.
pub const RECOVERING: &str = "recovering";

pub struct Commands {
    pub device: Device,
    pub journal: Journal,
    /// The adapter sets this to the validated command or grouped step id before dispatch.
    pub current_id: Option<String>,
    pub(crate) last_plan: Option<crate::today::PendingPlan>,
    pub(crate) screen_edits: crate::family_screen::ScreenEdits,
    node_actor: Option<&'static str>,
}

impl Commands {
    pub fn new(device: Device, journal: Journal) -> Self {
        Self {
            device,
            journal,
            current_id: None,
            last_plan: None,
            screen_edits: Default::default(),
            node_actor: None,
        }
    }

    /// Name the in-process browser hub for attribution. This never grants
    /// the node role or any writes. Both come from the household.
    pub fn with_node_actor(mut self, actor: &'static str) -> Self {
        self.node_actor = Some(actor);
        self
    }

    /// Commands available through both transports. The caller owns identity
    /// changes, device-specific status and file access.
    pub fn dispatch(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        match name {
            "devices" => Some(self.devices()),
            "history" => Some(self.history(a)),
            _ => self
                .home_command(name, a)
                .or_else(|| self.todo_command(name, a))
                .or_else(|| self.today_command(name, a))
                .or_else(|| self.calendar_command(name, a))
                .or_else(|| self.screen_command(name, a))
                .or_else(|| self.family_command(name, a))
                .or_else(|| self.contacts_command(name, a))
                .or_else(|| self.photos_command(name, a)),
        }
    }

    /// Both transports bind the command before replay. The access hash
    /// includes household, device, person, role and presentation revisions.
    pub fn receive(&mut self, name: &str, id: &str, request: &Json) -> Result<Delivery, Failure> {
        if (name == "notification_plan" && request.get("versioned").is_some())
            || (name == "notifications_scheduled" && request.get("plan_version").is_some())
        {
            return Err(Failure::arg(
                "Use the plan version instead of a delivery ID.",
            ));
        }
        if matches!(name, "service_delivery" | "acknowledge_service") {
            return Err(Failure::arg(
                "Check pending visits without a new delivery ID.",
            ));
        }
        let mut normalized = None;
        let household = crate::native_policy(name)
            .or_else(|| crate::browser_only(name))
            .is_some_and(|p| p.effect == crate::Effect::Household);
        let personal_turn = matches!(
            name,
            "ask"
                | "ask_step"
                | "ask_stop"
                | "ask_delete_chat"
                | "ask_dismiss_proposal"
                | "set_ask_model"
                | "set_ask_changes_policy"
        );
        let owner = if household || personal_turn {
            use homefellow_core::Status;
            match self.device.status()? {
                Status::Removed { .. } => {
                    return Err(Failure::new(Code::DeviceRemoved, "Device removed."))
                }
                Status::NeedsInvite => {
                    return Err(Failure::new(Code::DeviceNeedsInvite, "Join again."))
                }
                Status::NotSetUp if personal_turn => {}
                Status::NotSetUp => {
                    return Err(Failure::new(Code::NotSetUp, "Open a household first."))
                }
                Status::Member { .. } => {}
            }
            let store = self.device.store();
            let context = store.admitted_access()?;
            let visit = if name == "save_service" {
                crate::delivery::Visit::read(request, &mut normalized)?
            } else {
                None
            };
            // V1 list additions can be acknowledged on a visible tablet
            // list across layout changes. The current actor must match,
            // and current clients also check if_access before this step.
            let access = if name == "add_list_items" {
                context.list_actor_revision()
            } else {
                context.revision()
            };
            let prior = match context.actor() {
                Some(actor) if name == "apply_edits" => store.saved_group_by(id, actor)?,
                Some(actor) => store.saved_by(id, actor)?,
                None => None,
            };
            Some(Owner {
                require_admission: visit.is_some()
                    && prior.is_none()
                    && !store.single_assignment()?,
                access,
                visit,
                prior,
                personal_turn,
            })
        } else {
            None
        };
        let mut delivery =
            self.journal
                .receive_for(id, normalized.as_ref().unwrap_or(request), owner)?;
        if let Delivery::Recorded(reply) = &mut delivery {
            if matches!(name, "save_service" | "remove_service") {
                self.check_service_receipt(name, id, request, reply)?;
            }
            reply["repeated"] = Json::Bool(true);
        }
        Ok(delivery)
    }

    /// The save options for the running command: its id as the core's token, so delivering it again, however
    /// often it was cut off, saves nothing and gets back the first save.
    pub fn save_options(&self) -> SaveOptions {
        SaveOptions {
            token: self.current_id.clone(),
            local: None,
        }
    }

    /// This device's person: the one its own row in `device` names, recorded with its membership.
    pub fn person(&self) -> Result<RowId, Failure> {
        match self.person_opt()? {
            Some(p) => Ok(p),
            // Joined or recovered, and not yet said whose it is: `set_device_person`.
            None if self.device.household()?.is_some() => Err(Failure::new(
                Code::NoPerson,
                "this device hasn't said whose it is yet",
            )),
            None => Err(Failure::new(
                Code::NotSetUp,
                "this device has no person yet",
            )),
        }
    }

    /// This device's person, as the author of a change. A phone removed from the household, or restored from a
    /// backup without its keys, is refused by the core's door itself (`device_removed`, `device_needs_invite`).
    pub fn author(&self) -> Result<RowId, Failure> {
        // A shared device has no person: a change that needs one is a person's to make.
        if self.device.role()? == homefellow_core::limits::Role::Shared {
            return Err(Failure::new(
                Code::NotOnAScreen,
                "a shared device can't do that; it needs a person's",
            ));
        }
        self.person()
    }

    pub fn person_opt(&self) -> Result<Option<RowId>, Failure> {
        let me = RowId::from_bytes(*self.device.device_id()?.as_bytes());
        let Some(row) = self.device.store().row("device", &me)? else {
            return Ok(None);
        };
        Ok(row
            .get("person")
            .as_text()
            .and_then(|p| RowId::parse(p).ok()))
    }

    /// Who makes a change on this device: its person; on a family screen, no one, or the person a tap names
    /// (`by`: the child whose chore it is, or who did a to-do).
    pub fn who(&self, a: &crate::args::Args) -> Result<homefellow_core::Who, Failure> {
        self.author_of(|| a.opt_row("by"))
    }

    pub(crate) fn author_of(
        &self,
        by: impl FnOnce() -> Result<Option<RowId>, Failure>,
    ) -> Result<homefellow_core::Who, Failure> {
        if self.device.role()? == homefellow_core::limits::Role::Shared {
            return Ok(homefellow_core::Who {
                by: by()?,
                actor: Some("screen".into()),
            });
        }
        if let Some(actor) = self.node_actor {
            if self.device.role()? == homefellow_core::limits::Role::Node {
                return Ok(homefellow_core::Who::actor(actor));
            }
        }
        Ok(homefellow_core::Who::person(self.author()?))
    }

    /// Every device ever on the household's list, as this device knows it: its name and person from the
    /// household's `device` table, whether it's an adult's, when it joined and was removed, when its latest
    /// entry here was made, and which is this one.
    fn devices(&self) -> Result<Json, Failure> {
        let me = self.device.device_id()?.to_text();
        let store = self.device.store();
        let Some(list) = self.device.members()? else {
            return Ok(json!({"devices": []}));
        };
        let mut out = Vec::with_capacity(list.members.len());
        for m in &list.members {
            let id = m.device.to_text();
            let row = RowId::parse(&id)
                .ok()
                .map(|r| store.row("device", &r))
                .transpose()?
                .flatten();
            let last = store.query(
                r#"SELECT max("at") FROM "log" WHERE "device" = ?1"#,
                &[Value::text(&id)],
            )?;
            let last = last
                .first()
                .and_then(|r| r.first())
                .and_then(Value::as_text)
                .map(str::to_owned);
            let node = RowId::parse(&id)
                .ok()
                .map(|r| store.node_settings(&r))
                .transpose()?;
            out.push(json!({
                "device": id,
                "this_device": id == me,
                // A shared device by the name the household gave it ("The kitchen screen").
                "name": match RowId::parse(&id).ok().map(|r| store.device_settings(&r)).transpose()? {
                    Some(s) if s.shared => Some(s.name),
                    _ => row.as_ref().and_then(|r| r.get("name").as_text().map(str::to_owned)),
                },
                "person": row.as_ref().and_then(|r| r.get("person").as_text().map(str::to_owned)),
                "adult": m.adult,
                // What kind of device it said it is: phone, tablet, computer, frame, or unknown (one that never said).
                "device_type": RowId::parse(&id).ok().map(|r| store.device_type(&r)).transpose()?.unwrap_or_default().as_str(),
                // The household's, shared (no person), or a person's; and whether it shows the family-screen layout.
                "shared": RowId::parse(&id).ok().map(|r| store.device_is_shared(&r)).transpose()?.unwrap_or(false),
                "family_screen": RowId::parse(&id).ok().map(|r| store.device_settings(&r)).transpose()?.map(|s| s.family_screen).unwrap_or(false),
                // The household's always-on home hub ("Home hub"), and what a grown-up lets it write.
                "node": node.as_ref().is_some_and(|n| n.node),
                "node_writes": node.map(|n| n.node_writes).unwrap_or_default(),
                "joined_at": m.joined_at,
                "removed_at": m.removed_at,
                "last_entry_at": last,
            }));
        }
        // The order members are listed in never matters (formats section 9); show them as they joined.
        // By the number at which each joined (as a number: 10 after 9), then by id.
        out.sort_by(|x, y| {
            x["joined_at"]
                .as_u64()
                .cmp(&y["joined_at"].as_u64())
                .then_with(|| x["device"].as_str().cmp(&y["device"].as_str()))
        });
        Ok(json!({"devices": out}))
    }

    /// Every change to one line, oldest first, with where each stands.
    fn history(&self, a: &Args) -> Result<Json, Failure> {
        let table = a.opt_text("table")?.unwrap_or_else(|| "todo".into());
        let row = a.row("row")?;
        let column = Column::parse(&a.text("column")?)
            .map_err(|e| Failure::arg(format!("not a column: {e}")))?;
        let line =
            Line::new(&table, row, column).map_err(|e| Failure::arg(format!("not a line: {e}")))?;
        let items: Vec<Json> = self
            .device
            .store()
            .history(&line)?
            .iter()
            .map(|h| {
                json!({
                    "entry": h.entry.to_text(),
                    "kind": h.kind.as_str(),
                    "by": h.by.as_ref().map(RowId::to_text),
                    "device": h.device.to_text(),
                    "at": h.at.to_text(),
                    "value": h.value,
                    "standing": standing(h.standing),
                })
            })
            .collect();
        Ok(json!({"history": items}))
    }
}

fn standing(s: Standing) -> &'static str {
    match s {
        Standing::Winning => "winning",
        Standing::Lost => "lost",
        Standing::TakenBack => "taken_back",
        Standing::Ignored => "ignored",
        Standing::Waiting => "waiting",
    }
}

/// A role as the JSON contract writes it.
pub fn role_word(r: homefellow_core::limits::Role) -> &'static str {
    r.as_str()
}
