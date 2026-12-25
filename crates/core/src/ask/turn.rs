//! The tools for one question. Inference adapters own transports, pacing
//! and message formats. Only this state carries unresolved searches, lookup
//! receipts and validated cards between structured calls in the turn.

use std::collections::BTreeSet;

use homefellow_protocol::{FullDate, RowId};
use serde_json::{json, Value as Json};

use super::{proposals, tools, ActionProposal, AskError, LookedUp, ProposalStatus};
use crate::{lookups::LOOKUPS, Store};

#[derive(Debug, Default, Clone)]
#[cfg_attr(
    any(feature = "agent", target_os = "ios"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub struct TurnTools {
    #[cfg(target_os = "wasi")]
    calls: usize,
    pub(super) looked_up: Vec<LookedUp>,
    // A new question clears this set. Another model call cannot settle a tie.
    #[cfg_attr(any(feature = "agent", target_os = "ios"), serde(default))]
    unresolved: BTreeSet<RowId>,
    #[cfg_attr(any(feature = "agent", target_os = "ios"), serde(default))]
    unresolved_lists: BTreeSet<RowId>,
    #[cfg_attr(any(feature = "agent", target_os = "ios"), serde(default))]
    pub(super) proposals: Vec<ActionProposal>,
}

/// The model supplies a name and arguments. The adapter supplies the date
/// and card identity, preserving each engine's existing id convention.
pub(super) struct WriteCall<'a> {
    pub name: &'a str,
    pub args: &'a Json,
    pub today: FullDate,
    pub id: String,
}

pub(super) enum WriteReply {
    Draft(String),
    Applied(String),
    Note(String),
}

impl TurnTools {
    pub(super) fn lookup(
        &mut self,
        store: &Store,
        name: &str,
        args: &Json,
        today: FullDate,
    ) -> crate::Result<String> {
        let unresolved = if name == "lists" {
            &mut self.unresolved_lists
        } else {
            &mut self.unresolved
        };
        let (text, looked) = tools::run_for_turn(store, name, args, today, unresolved)?;
        // The native adapter can receive a malformed or obsolete tool name.
        // It gets a note for the model without adding a lookup to chat.
        if LOOKUPS.iter().any(|l| l.name == name) {
            self.looked_up.push(looked);
        }
        Ok(text)
    }

    pub(super) fn propose(
        &mut self,
        store: &mut Store,
        chat: &RowId,
        by: Option<&RowId>,
        call: WriteCall<'_>,
    ) -> Result<WriteReply, AskError> {
        let mut proposal = match proposals::propose_for_turn(
            store,
            call.name,
            call.args,
            call.today,
            call.id,
            &self.proposals,
            &mut self.unresolved_lists,
        ) {
            Ok(Ok(p)) if p.unresolved_list(&self.unresolved_lists) => {
                return Ok(WriteReply::Note("Several lists matched earlier. Choose the intended list in Lists. No draft was created.".into()));
            }
            Ok(Ok(p)) if p.unresolved_page(&self.unresolved) => {
                return Ok(WriteReply::Note("Several pages matched earlier in this turn. Ask which one and wait for the person's reply. No draft was created.".into()));
            }
            Ok(Ok(p)) => p,
            Ok(Err(note)) => return Ok(WriteReply::Note(note)),
            Err(err) => {
                return Ok(WriteReply::Note(format!(
                    "Not allowed on this device: {err}"
                )))
            }
        };
        if self.proposals.iter().any(|p| {
            p.domain == proposal.domain && p.op == proposal.op && p.payload == proposal.payload
        }) {
            return Ok(WriteReply::Note(
                "(already drafted that exact action card in this turn)".into(),
            ));
        }
        if let Some(by) = by {
            store.apply_automatic_addition(chat, by, &mut proposal, call.today)?;
        }
        let reply = match &proposal.status {
            ProposalStatus::Applied { .. } => WriteReply::Applied(json!({
                "status": "applied_auto",
                "proposal_id": proposal.id,
                "title": proposal.title,
                "note": "Applied immediately (an Undo button is shown in chat). Confirm concisely."
            }).to_string()),
            _ => WriteReply::Draft(json!({
                "status": "draft_ready",
                "proposal_id": proposal.id,
                "confirm_label": proposal.confirm_label,
                "title": proposal.title,
                "note": "Draft action card ready for the user to confirm or edit. Tell them briefly."
            }).to_string()),
        };
        self.proposals.push(proposal);
        Ok(reply)
    }
}

/// Replies to the local browser worker. A caller cannot supply lookup
/// receipts or construct the list of cards to keep with the answer.
#[cfg(target_os = "wasi")]
pub enum LocalTool<'a> {
    Lookup(String, &'a LookedUp),
    Card { text: String, applied: bool },
    Note(String),
    Unknown,
    Limit,
}

#[cfg(target_os = "wasi")]
impl TurnTools {
    pub fn call(
        &mut self,
        store: &mut Store,
        chat: &RowId,
        by: &RowId,
        today: FullDate,
        name: &str,
        args: &Json,
    ) -> Result<LocalTool<'_>, AskError> {
        if self.calls >= super::MAX_LOOKUPS {
            return Ok(LocalTool::Limit);
        }
        self.calls += 1;
        store.check_chat_author(by)?;
        if store.hides_private()? || store.ask_turn(chat)?.is_none() {
            return Err(AskError::NothingAsked);
        }
        if LOOKUPS.iter().any(|t| t.name == name) {
            let text = self.lookup(store, name, args, today)?;
            let receipt = self.looked_up.last().ok_or(AskError::ModelFailed)?;
            return Ok(LocalTool::Lookup(text, receipt));
        }
        if !proposals::is_write_tool(name) {
            return Ok(LocalTool::Unknown);
        }
        let call = WriteCall {
            name,
            args,
            today,
            id: RowId::random().to_text(),
        };
        Ok(match self.propose(store, chat, Some(by), call)? {
            WriteReply::Applied(text) => LocalTool::Card {
                text,
                applied: true,
            },
            WriteReply::Draft(text) => LocalTool::Card {
                text,
                applied: false,
            },
            WriteReply::Note(text) => LocalTool::Note(text),
        })
    }
}
