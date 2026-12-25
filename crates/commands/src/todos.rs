//! The to-dos' commands: add one, change it, say what it's about, set its timing, tie a repeating one to its
//! appointment, tick, skip, take a tick back, end it, reopen it, remove one added by mistake, and read one
//! whole for its sheet. Each saving command passes its command id to the core as the save's token. The list,
//! with each command's fields and reply, is in docs/ffi.md.

use homefellow_core::notify::ReminderAction;
use homefellow_core::{Done, Row, Timing};
use homefellow_protocol::{Column, EventStart, Line, RowId};
use serde_json::{json, Value as Json};

use crate::args::{done, to_json, Args};
use crate::catalog::{
    AddTodo, AddedTodo, ChangeTodo, CompletedTodo, RemoveTodo, SkipTodo, TickTodo,
};
use crate::error::{Code, Failure};
use crate::Commands;

/// The most entities a to-do can be about, given at once (the core's own bound on one save).
const MAX_ABOUT: usize = 50;

/// Whether a yes/no column says yes, however SQLite handed it back.
fn yes(v: &homefellow_protocol::Value) -> bool {
    matches!(
        v,
        homefellow_protocol::Value::Bool(true) | homefellow_protocol::Value::Number(1)
    )
}

/// A to-do row's timing as the typed form (`{"way": ...}`), from the members its row holds.
fn typed_timing(t: &Row) -> Json {
    let get = |m: &str| serde_json::to_value(t.get(m)).unwrap_or(Json::Null);
    let set = |m: &str| !t.get(m).is_null();
    if set("repeats_every") {
        json!({"way": "repeats", "every": get("repeats_every"), "first_due": get("first_due")})
    } else if set("before_event") {
        json!({"way": "before_event", "event": get("before_event"), "occurrence": get("before_occurrence"), "days_before": get("days_before")})
    } else if set("before_todo") {
        json!({"way": "before_todo", "todo": get("before_todo"), "days_before": get("days_before")})
    } else if set("due") {
        json!({"way": "on", "due": get("due")})
    } else {
        json!({"way": "none"})
    }
}

impl Commands {
    /// Runs one of the to-dos' commands, or says it isn't one.
    pub(crate) fn todo_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            AddTodo::NAME => AddTodo::handle(self, a),
            ChangeTodo::NAME => ChangeTodo::handle(self, a),
            "set_todo_about" => self.set_todo_about(a),
            "set_timing" => self.set_timing(a),
            "tie_appointment" => self.tie_appointment(a),
            TickTodo::NAME => TickTodo::handle(self, a),
            SkipTodo::NAME => SkipTodo::handle(self, a),
            "take_back_tick" => self.on_row(a, "tick", |s, by, id, o| {
                s.device.store_mut().take_back_tick(by, id, o)
            }),
            "not_needed" => self.on_row(a, "todo", |s, by, id, o| {
                s.device.store_mut().not_needed(by, id, o)
            }),
            "reopen" => self.on_row(a, "todo", |s, by, id, o| {
                s.device.store_mut().reopen(by, id, o)
            }),
            RemoveTodo::NAME => RemoveTodo::handle(self, a),
            "todo" => self.todo(a),
            _ => return None,
        })
    }

    fn on_row(
        &mut self,
        a: &Args,
        field: &str,
        f: impl FnOnce(
            &mut Commands,
            &RowId,
            &RowId,
            &homefellow_core::SaveOptions,
        ) -> homefellow_core::Result<homefellow_core::Done>,
    ) -> Result<Json, Failure> {
        let id = a.row(field)?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&f(self, &by, &id, &opts)?))
    }

    fn set_todo_about(&mut self, a: &Args) -> Result<Json, Failure> {
        let id = a.row("todo")?;
        let about = a.rows("about", MAX_ABOUT)?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(
            &self
                .device
                .store_mut()
                .set_todo_about(&by, &id, &about, &opts)?,
        ))
    }

    /// Sets the core's typed `Timing`. The native adapter handles the harness's older form.
    fn set_timing(&mut self, a: &Args) -> Result<Json, Failure> {
        let todo = a.row("todo")?;
        let typed = matches!(a.raw("timing"), Some(Json::Object(m)) if m.contains_key("way"));
        if !typed {
            return Err(Failure::arg("Use typed timing"));
        }
        let timing: Timing = a.typed("timing")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(
            &self
                .device
                .store_mut()
                .set_timing(&by, &todo, &timing, &opts)?,
        ))
    }

    fn tie_appointment(&mut self, a: &Args) -> Result<Json, Failure> {
        let todo = a.row("todo")?;
        let event = a.opt_row("event")?;
        let revision = a.revision("revision")?;
        let starts = if a.raw("starts").is_some() {
            if event.is_none() || revision.is_none() {
                return Err(Failure::arg(
                    "a reviewed appointment needs an event and revision",
                ));
            }
            let text = a.text("starts")?;
            Some(
                EventStart::parse(&text)
                    .ok()
                    .filter(|start| start.to_text() == text)
                    .ok_or_else(|| Failure::arg("invalid appointment start"))?,
            )
        } else {
            None
        };
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&self.device.store_mut().tie_appointment_at(
            &by,
            &todo,
            event.as_ref(),
            revision.as_deref(),
            starts,
            &opts,
        )?))
    }

    /// One to-do whole, for its sheet: its row, its typed timing, where it stands on `today`, who added it, and
    /// its ticks and skips, latest first.
    fn todo(&self, a: &Args) -> Result<Json, Failure> {
        let id = a.row("todo")?;
        let today = a.date("today")?;
        let store = self.device.store();
        if let Some(target) = a.reminder("reminder")? {
            store.check_reminder(&self.author()?, &id, today, &target)?;
        }
        let on_screen = store.on_family_screen()?;
        let id_text = id.to_text();
        let row = store
            .row("todo", &id)?
            .ok_or_else(|| Failure::new(Code::RowNotThere, format!("no to-do {}", id.to_text())))?;
        let private = yes(row.get("private"));
        if on_screen && private {
            return Err(Failure::new(
                Code::NotThere,
                format!("no to-do {}", id.to_text()),
            ));
        }
        let due = self.device.due_on(today)?.remove(&id);
        let about: Vec<Json> = store
            .rows("todo_about", false)?
            .iter()
            .filter(|r| r.get("todo").as_text() == Some(id_text.as_str()))
            .map(|r| serde_json::to_value(r.get("entity")).unwrap_or(Json::Null))
            .collect();
        let ticks = store.todo_ticks(&id)?;
        let added_by = if on_screen {
            None
        } else {
            let title_line = Line::new(
                "todo",
                id.clone(),
                Column::parse("title").map_err(|e| Failure::new(Code::Protocol, e.to_string()))?,
            )
            .map_err(|e| Failure::new(Code::Protocol, e.to_string()))?;
            store
                .history(&title_line)?
                .first()
                .and_then(|h| h.by.as_ref().map(RowId::to_text))
        };
        let v = |m: &str| serde_json::to_value(row.get(m)).unwrap_or(Json::Null);
        Ok(json!({"todo": {
            "id": id.to_text(),
            "edit_revision": store.todo_revision(&id)?,
            "title": v("title"),
            "note": v("note"),
            "who": v("who"),
            "status": v("status"),
            "shows_before": v("shows_before"),
            "private": private,
            "gone": yes(row.get("gone")),
            "timing": typed_timing(&row),
            "appointment": v("appointment"),
            "about": about,
            "added_by": added_by,
            "due": due.as_ref().map(to_json).transpose()?,
            "ticks": ticks,
        }}))
    }
}

impl AddTodo {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<AddedTodo, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(AddedTodo(session.device.store_mut().add_todo(
            &by,
            &self.draft,
            &opts,
        )?))
    }
}

impl ChangeTodo {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .change_todo(&by, &self.todo, &self.change, &opts)?)
    }
}

impl RemoveTodo {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        let store = session.device.store_mut();
        Ok(match self.revision {
            Some(r) => store.remove_todo_if(&by, &self.todo, &r, &opts)?,
            None => store.remove_todo(&by, &self.todo, &opts)?,
        })
    }
}

impl TickTodo {
    /// On the household day, by this phone's person unless another is named.
    pub(crate) fn execute(self, session: &mut Commands) -> Result<CompletedTodo, Failure> {
        let on = match self.on {
            Some(d) => d,
            None if self.reminder.is_some() => {
                return Err(Failure::arg("a reminder needs the household day"))
            }
            None => {
                homefellow_protocol::FullDate::parse(&session.device.store().now().to_text()[..10])
                    .map_err(|e| Failure::new(Code::Protocol, e.to_string()))?
            }
        };
        // A family screen belongs to no one: the tick is by whoever it says did it.
        let by = match (session.device.role()?, &self.done_by) {
            (homefellow_core::limits::Role::Shared, Some(p)) => p.clone(),
            (homefellow_core::limits::Role::Shared, None) => {
                return Err(Failure::arg(
                    "on a shared device, say who did it: \"done_by\"",
                ))
            }
            _ => session.author()?,
        };
        let opts = session.save_options();
        let saved = if let Some(target) = &self.reminder {
            if self.done_by.is_some() {
                return Err(Failure::arg("a reminder is for this person"));
            }
            session.device.store_mut().answer_reminder(
                &by,
                &self.todo,
                on,
                target,
                ReminderAction::Done,
                &opts,
            )?
        } else {
            session
                .device
                .store_mut()
                .tick(&by, &self.todo, on, self.done_by.as_ref(), &opts)?
        };
        let next = session.device.due_on(on)?.remove(&self.todo);
        Ok(CompletedTodo {
            saved,
            next,
            skipped: false,
        })
    }
}

impl SkipTodo {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<CompletedTodo, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        let saved = if let Some(target) = &self.reminder {
            session.device.store_mut().answer_reminder(
                &by,
                &self.todo,
                self.on,
                target,
                ReminderAction::Skip,
                &opts,
            )?
        } else {
            session
                .device
                .store_mut()
                .skip(&by, &self.todo, self.on, &opts)?
        };
        let next = session.device.due_on(self.on)?.remove(&self.todo);
        Ok(CompletedTodo {
            saved,
            next,
            skipped: true,
        })
    }
}
