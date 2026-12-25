//! Keep a pending change tied to what the person reviewed. Match the tool's
//! structured selector again, never the question or the model's prose.

use super::{str_arg, unique_match, ActionProposal, ProposalDomain};
use crate::contacts::{Contact, ContactsFilter};
use crate::due::{Occurrence, Occurrences, TodoFacts};
use crate::edits::{Done, Refusal};
use crate::error::{CoreError, Result};
use crate::occurrences::CalendarEvents;
use crate::save::SaveOptions;
use crate::store::Store;
use homefellow_protocol::{FullDate, RowId};
use serde_json::{json, Value as Json};

pub(super) fn todo(store: &Store, title: &str) -> Result<Option<TodoFacts>> {
    let open = store
        .todo_facts()?
        .into_values()
        .filter(|t| t.open && !t.about_gone);
    Ok(unique_match(open, title, |t| &t.title))
}

pub(super) fn contact(store: &Store, label: &str) -> Result<Option<Contact>> {
    let all = store.contacts_list(&ContactsFilter::default())?;
    Ok(unique_match(all, label, |c| &c.label))
}

pub(super) fn on_day<'a>(
    events: &'a [Occurrence],
    day: FullDate,
    title: &str,
) -> Option<&'a Occurrence> {
    unique_match(events.iter().filter(|o| o.day == day), title, |o| {
        o.title.as_deref().unwrap_or_default()
    })
}

fn changed() -> CoreError {
    CoreError::Refused(Refusal::RecordChanged)
}

impl ActionProposal {
    fn reviewed_row(&self) -> Result<Option<(&'static str, RowId)>> {
        use ProposalDomain::*;
        let (table, key) = match (self.domain, self.op.as_str()) {
            (Calendar, "update" | "remove") => ("event", "event_id"),
            (Contact, "update" | "remove" | "mark_card") => ("contacts_household", "contact_id"),
            (Todo, "skip" | "update" | "remove") if self.payload["kind"] == "todo" => {
                ("todo", "todo_id")
            }
            _ => return Ok(None),
        };
        let id = self.payload[key].as_str().ok_or_else(changed)?;
        Ok(Some((table, RowId::parse(id).map_err(|_| changed())?)))
    }

    pub(super) fn remember_selection(&mut self, store: &Store, args: &Json) -> Result<()> {
        let Some((table, id)) = self.reviewed_row()? else {
            return Ok(());
        };
        let subject = match self.domain {
            ProposalDomain::Calendar => str_arg(args, &["title", "event", "name"]),
            ProposalDomain::Contact => str_arg(args, &["label", "name"]),
            _ => str_arg(args, &["title", "todo", "chore", "name"]),
        };
        self.payload["edit_subject"] = json!(subject);
        self.payload["edit_revision"] = json!(store.row_revision(table, &id)?);
        Ok(())
    }

    pub(super) fn check_selection(
        &self,
        store: &Store,
        opts: &SaveOptions,
    ) -> Result<Option<Done>> {
        let Some((table, id)) = self.reviewed_row()? else {
            return Ok(None);
        };
        if let Some(saved) = store.repeated(opts)? {
            let result = if self.op == "skip" {
                saved.ids.first().cloned().ok_or_else(changed)?
            } else {
                id
            };
            return Ok(Some(Done::from_saved(result, &saved)));
        }
        if self.payload["edit_revision"] != store.row_revision(table, &id)? {
            return Err(changed());
        }
        let subject = self.payload["edit_subject"].as_str().ok_or_else(changed)?;
        let same = match self.domain {
            ProposalDomain::Calendar => {
                let date = self.payload["edit_day"].as_str().ok_or_else(changed)?;
                let day = FullDate::parse(date).map_err(|_| changed())?;
                let events = CalendarEvents(store).between(day, day)?;
                on_day(&events, day, subject).is_some_and(|o| o.event == id)
            }
            ProposalDomain::Contact => contact(store, subject)?.is_some_and(|c| c.id == id),
            ProposalDomain::Todo => todo(store, subject)?.is_some_and(|t| t.id == id),
            _ => false,
        };
        if !same {
            return Err(changed());
        }
        Ok(None)
    }
}
