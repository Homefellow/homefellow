//! Ask's local conversation is driven by different inference engines. A person
//! reviewing one of its cards uses the same household command on both paths.

use crate::args::{to_json, Args, MAX_TEXT};
use crate::error::Failure;
use crate::Commands;
use homefellow_core::{ask::ActionProposal, Done};
use serde::Serialize;
use serde_json::Value as Json;

#[derive(Serialize)]
struct Review {
    proposal: ActionProposal,
    #[serde(skip_serializing_if = "Option::is_none")]
    done: Option<Done>,
    #[serde(skip_serializing_if = "Option::is_none")]
    undoes: Option<String>,
}

enum Decision {
    Confirm,
    Dismiss,
    Undo,
}

// Keep the V1 envelope names. A client sends only changed form values, so
// silently ignoring an edit supplied under the other key would save the wrong card.
fn form<'a>(a: &'a Args) -> Result<Option<&'a Json>, Failure> {
    let (field, other) = if cfg!(target_os = "wasi") {
        ("edit", "payload")
    } else {
        ("payload", "edit")
    };
    if a.raw(other).is_some() {
        return Err(Failure::arg(format!("Use {field} for card edits.")));
    }
    let Some(edits) = a.raw(field) else {
        return Ok(None);
    };
    if edits.is_null() && field == "payload" {
        return Ok(None);
    }
    let fields = edits
        .as_object()
        .ok_or_else(|| Failure::arg("Invalid card edit."))?;
    let valid = |v: &Json| {
        v.as_str()
            .is_some_and(|s| !s.trim().is_empty() && s.len() <= MAX_TEXT)
    };
    for (key, value) in fields {
        let ok = if key == "items" {
            value
                .as_array()
                .is_some_and(|items| !items.is_empty() && items.iter().all(valid))
        } else {
            valid(value)
        };
        if !ok {
            return Err(Failure::arg("Invalid card field."));
        }
    }
    Ok(Some(edits))
}

impl Commands {
    pub fn ask_card(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        let decision = match name {
            "ask_confirm_proposal" => Decision::Confirm,
            "ask_dismiss_proposal" => Decision::Dismiss,
            "ask_undo_proposal" => Decision::Undo,
            _ => return None,
        };
        Some(self.review(a, decision).and_then(|reply| to_json(&reply)))
    }

    fn review(&mut self, a: &Args, decision: Decision) -> Result<Review, Failure> {
        let chat = a.row("chat")?;
        let message = a.text("message")?;
        let id = a.text("proposal")?;
        let opts = self.save_options();
        let mut done = None;
        let mut undoes = None;
        let proposal = match decision {
            Decision::Confirm => {
                let by = self.author()?;
                let (proposal, saved) = self.device.store_mut().confirm_ask_proposal(
                    &by,
                    &chat,
                    &message,
                    &id,
                    form(a)?,
                    a.date("today")?,
                    &opts,
                )?;
                done = Some(saved);
                proposal
            }
            Decision::Dismiss => self
                .device
                .store_mut()
                .dismiss_ask_proposal(&chat, &message, &id)?,
            Decision::Undo => {
                let by = self.author()?;
                let (proposal, entry) = self
                    .device
                    .store_mut()
                    .undo_ask_proposal(&by, &chat, &message, &id, &opts)?;
                undoes = Some(entry.to_text());
                proposal
            }
        };
        Ok(Review {
            proposal,
            done,
            undoes,
        })
    }
}
