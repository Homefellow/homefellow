//! The same choices drive the editor and validate what it submits. A stored
//! card only supplies the original operation. Recompute its editable fields
//! when returning it, including for chats saved by older versions.

use super::{
    friendly_date, friendly_event_start, lists, ActionProposal, ProposalDomain, ProposalStatus,
};
use crate::edits::Refusal;
use crate::error::{CoreError, Result};
use homefellow_protocol::{EventStart, FullDate};
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use serde_json::{json, Value as Json};

#[derive(Serialize)]
struct Input {
    key: &'static str,
    label: &'static str,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_day: Option<String>,
}

const fn input(key: &'static str, label: &'static str, kind: &'static str) -> Input {
    Input {
        key,
        label,
        kind,
        last_day: None,
    }
}

const TITLE: Input = input("title", "Title", "text");
const NOTES: Input = input("notes", "Notes", "multiline");

impl ActionProposal {
    fn fields(&self) -> Vec<Input> {
        use ProposalDomain::*;
        if !matches!(self.status, ProposalStatus::Pending) {
            return vec![];
        }
        match (self.domain, self.op.as_str()) {
            (Calendar, "add" | "update") => {
                let mut end = input("ends", "Ends", "event_time");
                if let Some((first, until)) = self.all_day_bounds() {
                    end.last_day = super::last_day(first, until).map(|day| day.to_text());
                }
                vec![
                    TITLE,
                    input("starts", "Starts", "event_time"),
                    end,
                    input("place", "Place", "text"),
                    NOTES,
                ]
            }
            (Todo, "add") if self.payload["kind"] == "chore" => vec![TITLE],
            (Todo, "add" | "update") => vec![TITLE, input("due", "Due", "day"), NOTES],
            (List, "add_items" | "create_list") => vec![input("items", "Items", "items")],
            (Home, "add_entity") => vec![input("name", "Name", "text")],
            (Home, "add_note" | "update_note") => vec![input("text", "Note", "multiline")],
            (Contact, "add" | "update") => vec![
                input("label", "Name", "text"),
                input("street1", "Street", "text"),
                input("phone", "Phone", "phone"),
                input("email", "Email", "email"),
            ],
            _ => vec![],
        }
    }

    pub(super) fn apply_review(&mut self, edits: Option<&Json>) -> Result<()> {
        let Some(edits) = edits.filter(|v| !v.is_null()) else {
            return Ok(());
        };
        let fields = edits.as_object().ok_or_else(invalid)?;
        if fields.is_empty() {
            return Ok(());
        }
        if !self.payload.is_object() {
            return Err(invalid());
        }
        // Earlier native editors also sent a matching title for a new
        // household record, or new_title for an event or task update.
        let inputs = self.fields();
        for (key, value) in fields {
            // Older editors send the exclusive end directly. Never guess
            // which convention a request used or accept both at once.
            if key == "last_day"
                && !fields.contains_key("ends")
                && inputs.iter().any(|i| i.key == "ends")
            {
                continue;
            }
            let legacy_title = match (self.domain, self.op.as_str(), key.as_str()) {
                (ProposalDomain::Home, "add_entity", "title") => fields.get("name") == Some(value),
                (ProposalDomain::Calendar | ProposalDomain::Todo, "update", "new_title") => {
                    fields.get("title") == Some(value)
                }
                _ => false,
            };
            if !legacy_title && !inputs.iter().any(|i| i.key == key) {
                return Err(invalid());
            }
        }
        if self.domain == ProposalDomain::List {
            return lists::apply_edit(self, edits);
        }
        for input in inputs {
            // Apply the reviewed start before interpreting an inclusive end.
            if input.key == "ends" && !fields.contains_key("ends") {
                let bad = || CoreError::Refused(Refusal::BadEventTime);
                // An unchanged last day stays visible when just the start
                // moves, even if the original one-day bounds were equal.
                let last = match fields.get("last_day") {
                    Some(value) => Some(value.as_str().ok_or_else(bad)?),
                    None if fields.contains_key("starts") => input.last_day.as_deref(),
                    None => None,
                };
                if let Some(day) = last {
                    let last = FullDate::parse(day.trim()).map_err(|_| bad())?;
                    let first = self.payload["starts"]
                        .as_str()
                        .and_then(|s| FullDate::parse(s).ok())
                        .ok_or_else(bad)?;
                    if last < first {
                        return Err(bad());
                    }
                    let until = if last == first {
                        first
                    } else {
                        crate::rounds::add_days(last, 1).ok_or_else(bad)?
                    };
                    self.payload["ends"] = json!(until.to_text());
                    continue;
                }
            }
            if let Some(value) = fields.get(input.key) {
                let text = value
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(invalid)?;
                self.change_value(input.key, text)?;
            }
        }
        Ok(())
    }

    fn change_value(&mut self, key: &str, value: &str) -> Result<()> {
        let updating = self.op == "update";
        let mut normalized = value.to_owned();
        match key {
            "title" | "name" | "label" => {
                if updating && key == "title" {
                    self.payload["new_title"] = json!(value);
                    self.set_detail("New title", value);
                }
                if updating && key == "label" && self.payload[key] != value {
                    self.payload["new_label"] = json!(value);
                }
                self.title = value.to_owned();
            }
            "place" => self.set_detail("Place", value),
            "notes" => self.set_detail("Notes", value),
            "text" => self.set_detail(
                if self.op == "update_note" {
                    "Updated"
                } else {
                    "Note"
                },
                value,
            ),
            "phone" => self.set_detail("Phone", value),
            "email" => self.set_detail("Email", value),
            "street1" => {
                let mut address = vec![value];
                address.extend(
                    ["city", "region", "postal_code"]
                        .iter()
                        .filter_map(|k| self.payload[*k].as_str()),
                );
                self.set_detail("Address", &address.join(", "));
            }
            "due" => {
                let day = FullDate::parse(value).map_err(|_| invalid())?;
                self.set_detail(
                    if updating { "New due date" } else { "Due" },
                    &friendly_date(day),
                );
            }
            "starts" | "ends" => {
                let time = EventStart::parse(&value.replacen(' ', "T", 1))
                    .map_err(|_| CoreError::Refused(Refusal::BadEventTime))?;
                normalized = time.to_text();
                // The last displayed day depends on both ends. Refresh it
                // from the validated range when applying the reviewed card.
                if key == "starts" {
                    self.payload["all_day"] = json!(matches!(time, EventStart::Day(_)));
                    let label = if updating { "New time" } else { "When" };
                    self.set_detail(label, &friendly_event_start(&time));
                }
            }
            _ => return Err(invalid()),
        }
        self.payload[key] = json!(normalized);
        Ok(())
    }

    fn set_detail(&mut self, label: &str, text: &str) {
        super::set_detail(&mut self.details, label, text.to_owned());
    }
}

fn invalid() -> CoreError {
    CoreError::Refused(Refusal::OutOfRange { field: "card edit" })
}

// Only the reply needs the editor schema. Deserialize ignores any saved
// copy and fields() uses the current rules for every confirmation.
impl Serialize for ActionProposal {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("ActionProposal", 10)?;
        s.serialize_field("id", &self.id)?;
        s.serialize_field("domain", &self.domain)?;
        s.serialize_field("op", &self.op)?;
        s.serialize_field("is_additive", &self.is_additive)?;
        s.serialize_field("confirm_label", &self.confirm_label)?;
        s.serialize_field("title", &self.title)?;
        s.serialize_field("details", &self.details)?;
        s.serialize_field("payload", &self.payload)?;
        s.serialize_field("status", &self.status)?;
        s.serialize_field("edit_fields", &self.fields())?;
        s.end()
    }
}
