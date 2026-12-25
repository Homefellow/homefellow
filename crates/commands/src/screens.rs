//! What the screens read in one call each, and saying whose a phone is after joining: one event as its sheet
//! shows it, the to-dos tied to an event, the reasons offered for leaving, who set a line, this device's person,
//! and forgetting a household on a phone that no longer belongs.

use homefellow_core::{labels, CoreError, EntityType, Person, SyncError};
use homefellow_protocol::{EventStart, RowId};
use serde_json::{json, Value as Json};

use crate::args::{to_json, Args};
use crate::error::Failure;
use crate::{Commands, RECOVERING};

/// An occurrence's original start, as the agenda's `occurrence` gives it, if there.
fn occurrence(a: &Args) -> Result<Option<EventStart>, Failure> {
    let Some(text) = a.opt_text("occurrence")? else {
        return Ok(None);
    };
    EventStart::parse(&text)
        .ok()
        .filter(|s| s.to_text() == text)
        .map(Some)
        .ok_or_else(|| Failure::arg("\"occurrence\" isn't YYYY-MM-DD or YYYY-MM-DDTHH:MM"))
}

impl Commands {
    /// Runs one of these commands, or says it isn't one.
    pub(crate) fn screen_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "event" => self.event(a),
            "event_todos" => self.event_todos(a),
            "gone_reasons" => Self::gone_reasons(a),
            "who_set" => self.who_set(a),
            _ => return None,
        })
    }

    /// One event as its sheet shows it: `event`, and for a repeating one `occurrence`.
    fn event(&self, a: &Args) -> Result<Json, Failure> {
        let event = a.row("event")?;
        Ok(json!({"event": to_json(&self.device.event_view(&event, occurrence(a)?)?)?}))
    }

    /// The to-dos tied to an event or one occurrence, where each stands on `today`, in the due list's order.
    fn event_todos(&self, a: &Args) -> Result<Json, Failure> {
        let event = a.row("event")?;
        let today = a.date("today")?;
        Ok(json!({"todos": to_json(&self.device.todos_for_event(&event, occurrence(a)?, today)?)?}))
    }

    /// The reasons offered for an entity of a `type` leaving.
    fn gone_reasons(a: &Args) -> Result<Json, Failure> {
        let word = a.text("type")?;
        let t = EntityType::from_word(&word)
            .ok_or_else(|| Failure::arg(format!("{word:?} isn't a type of entity")))?;
        Ok(json!({"choices": to_json(&labels::gone_reasons(t))?}))
    }

    /// Who set one line (`table`, `row`, `column`) as it stands now; `set_by` null when nobody has.
    fn who_set(&self, a: &Args) -> Result<Json, Failure> {
        let (table, row, column) = (a.text("table")?, a.row("row")?, a.text("column")?);
        let set = match self.device.who_set(&table, &row, &column) {
            // A line that isn't one is the caller's argument, not a write this layer built.
            Err(SyncError::Core(
                e @ (CoreError::UnknownTable(_) | CoreError::UnknownColumn { .. }),
            )) => return Err(Failure::arg(e.to_string())),
            other => other?,
        };
        Ok(json!({"set_by": to_json(&set)?}))
    }

    /// Says whose this phone is after joining or recovering: `person` (someone already here) or `name` (someone
    /// new). The adapter appends its status to this change (`id` is the person).
    pub fn set_device_person(&mut self, a: &Args) -> Result<Json, Failure> {
        let person =
            match (a.opt_row("person")?, a.opt_text("name")?) {
                (Some(id), None) => Person::Existing(id),
                // A new id each time; the command id makes a repeat answer from the record, and the core adds no
                // second person of the same name.
                (None, Some(name)) => Person::New {
                    id: RowId::random(),
                    name,
                },
                _ => return Err(Failure::arg(
                    "give \"person\" (someone already here) or \"name\" (someone new), not both",
                )),
            };
        // A different person than the phone has needs `change` ("That's not me"); a child's phone stays a child.
        let change = a.flag("change", false)?;
        // What kind of device it is, for its name ("Jo's iPhone"): the app knows, the core doesn't.
        let kind = a
            .opt_text("device_kind")?
            .unwrap_or_else(|| "device".to_owned());
        let opts = self.save_options();
        let d = self
            .device
            .set_device_person(person, change, &kind, &opts)?;
        let mut out = json!({"id": d.id.to_text(), "entry": d.entry.map(|e| e.to_text()), "existing": d.existing});
        if d.repeated {
            out["repeated"] = json!(true);
        }
        Ok(out)
    }

    /// Forgets this phone's copy of the household: for a phone that was removed or gave up a recovery; one that
    /// still belongs needs `asked`. The adapter then returns its status (`not_set_up`).
    pub fn forget_household(&mut self, a: &Args) -> Result<(), Failure> {
        let asked = a.flag("asked", false)?;
        self.device.check_forget(asked)?;
        // This layer's own record of the household goes first (earlier replies, an open recovery), then the
        // core's files, keys and record: a stop anywhere leaves a phone that can be asked again, and opening
        // with no household clears whatever was left.
        self.journal.forget_commands()?;
        self.journal
            .finish(None, "", &[(RECOVERING.into(), None)])?;
        self.device.forget_household(asked)?;
        self.last_plan = None;
        Ok(())
    }
}
