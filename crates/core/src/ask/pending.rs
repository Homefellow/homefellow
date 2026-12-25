//! Identity and committed cards outlive a model call, a process and
//! the optional conversation cache. A turn is the original question row.
//! Closing a stale turn can append only a stopped marker with saved cards.
//! It never returns a prior owner's conversation to the new session.
use homefellow_protocol::RowId;
use rusqlite::{params, Connection, OptionalExtension};

use super::chat::insert_line;
use super::{ActionProposal, AskError, Ending, ProposalStatus, Speaker};
use crate::{DeviceAccess, Store};

impl Store {
    pub(super) fn check_question(
        &self,
        chat: &RowId,
        expected: Option<&RowId>,
    ) -> Result<(), AskError> {
        if let Some(id) = expected {
            if self.ask_turn(chat)? != Some(id.to_text()) {
                return Err(crate::CoreError::Refused(crate::Refusal::RecordChanged).into());
            }
        }
        Ok(())
    }

    /// The current question, checked inside each turn transaction.
    pub fn ask_turn(&self, chat: &RowId) -> Result<Option<String>, AskError> {
        let _snapshot = self.household_snapshot()?;
        self.need_chat(chat)?;
        Ok(self
            .conn
            .query_row(
                "SELECT question FROM chat_pending WHERE chat=?1 AND access=?2",
                params![chat.to_text(), self.device_access()?.revision()],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(super) fn applied_cards(&self, chat: &RowId) -> Result<Vec<ActionProposal>, AskError> {
        let text: Option<String> = self
            .conn
            .query_row(
                "SELECT applied FROM chat_pending WHERE chat=?1",
                [chat.to_text()],
                |r| r.get(0),
            )
            .optional()?;
        text.map_or_else(|| Ok(Vec::new()), |s| decode(&s))
    }

    /// Only a validated tool proposal can reach this operation. The native
    /// step already owns the edit group. In the browser, one tool is a step.
    #[cfg(any(feature = "agent", target_os = "ios", target_os = "wasi"))]
    pub(super) fn apply_automatic_addition(
        &mut self,
        chat: &RowId,
        by: &RowId,
        proposal: &mut ActionProposal,
        today: homefellow_protocol::FullDate,
    ) -> Result<(), AskError> {
        if self.conn.is_autocommit() {
            return crate::edit_group(self, |store| {
                store.apply_automatic_addition(chat, by, proposal, today)
            });
        }
        let turn = self.ask_turn(chat)?.ok_or(AskError::NothingAsked)?;
        self.check_chat_author(by)?;
        if !matches!(proposal.status, ProposalStatus::Pending)
            || !super::AskChangesPolicy::load(self)?.allows_auto_apply(
                proposal.domain.as_str(),
                proposal.is_additive,
                self.role()?,
            )
            || proposal.needs_target_check(self)?
        {
            return Ok(());
        }
        let mut saved = self.applied_cards(chat)?;
        if saved.iter().any(|p| p.id == proposal.id) {
            return Err(AskError::ProposalAlreadyHandled);
        }
        let opts = crate::SaveOptions {
            token: Some(format!("ask:{turn}:{}", proposal.id)),
            ..Default::default()
        };
        match super::proposals::commit_proposal(self, by, proposal, None, today, &opts) {
            Ok(done) => {
                proposal.status = ProposalStatus::Applied {
                    entry_id: done.entry.as_ref().map(|e| e.to_text()).unwrap_or_default(),
                    auto: true,
                };
                saved.push(proposal.clone());
                self.keep_applied(chat, &saved)
            }
            Err(e @ crate::CoreError::Sql(_)) => Err(e.into()),
            // Validation changed. Keep a reviewed card and let the
            // normal confirmation path explain the refusal.
            Err(_) => Ok(()),
        }
    }

    #[cfg(any(feature = "agent", target_os = "ios", target_os = "wasi"))]
    fn keep_applied(&self, chat: &RowId, cards: &[ActionProposal]) -> Result<(), AskError> {
        let saved: Vec<_> = cards
            .iter()
            .filter(|p| matches!(p.status, ProposalStatus::Applied { .. }))
            .collect();
        let text = serde_json::to_string(&saved).map_err(|_| AskError::ModelFailed)?;
        if text.len() > super::chat::MAX_STORED - 1024
            || self.conn.execute(
                "UPDATE chat_pending SET applied=?1 WHERE chat=?2 AND access=?3",
                params![text, chat.to_text(), self.device_access()?.revision()],
            )? != 1
        {
            return Err(AskError::ModelFailed);
        }
        Ok(())
    }

    /// Retire a reassigned turn, even across a round trip to the original
    /// owner. A browser reload also loses the worker which owned the turn.
    pub fn retire_stale_questions(&mut self) -> Result<(), AskError> {
        self.retire_questions(false)
    }

    #[cfg(target_os = "wasi")]
    pub fn retire_browser_questions(&mut self) -> Result<(), AskError> {
        self.retire_questions(true)
    }

    fn retire_questions(&mut self, reload: bool) -> Result<(), AskError> {
        let any: bool =
            self.conn
                .query_row("SELECT EXISTS (SELECT 1 FROM chat_pending)", [], |r| {
                    r.get(0)
                })?;
        if !any {
            return Ok(());
        }
        let at = self.now().to_text();
        let tx = crate::save::EntryWrite::begin(self)?;
        let access = DeviceAccess::current(&tx)?;
        let stale = reload || access.unavailable();
        let waiting = tx
            .prepare("SELECT chat,applied FROM chat_pending WHERE access<>?1 OR ?2")?
            .query_map(params![access.revision(), stale], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (id, cards) in waiting {
            let chat = RowId::parse(&id).map_err(|_| AskError::NoSuchChat)?;
            let applied = decode(&cards)?;
            insert_line(
                &tx,
                &chat,
                Speaker::Homefellow,
                "",
                &at,
                Some((&[], &applied, Ending::Stopped)),
                None,
            )?;
            tx.execute("DELETE FROM chat_pending WHERE chat=?1", [id])?;
        }
        tx.commit()?;
        Ok(())
    }
}

fn decode(text: &str) -> Result<Vec<ActionProposal>, AskError> {
    serde_json::from_str(text).map_err(|_| AskError::ModelFailed)
}

/// An earlier turn lacks a generation. Preserve any recorded applied
/// cards and end it rather than running an uncertain old action again.
pub(super) fn earlier_questions(conn: &Connection) -> crate::error::Result<()> {
    let with_state: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('chat_turn') WHERE name='state')",
        [],
        |r| r.get(0),
    )?;
    let waiting = conn.prepare(r#"SELECT m.chat, m.id FROM chat_message m JOIN chat_owner o ON o.chat=m.chat
        WHERE m."from"='person' AND m.rowid=(SELECT max(n.rowid) FROM chat_message n WHERE n.chat=m.chat)"#)?
        .query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for (chat, question) in waiting {
        let mut saved = Vec::new();
        if with_state {
            let state: Option<String> = conn
                .query_row("SELECT state FROM chat_turn WHERE chat=?1", [&chat], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(doc) =
                state.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            {
                if let Some(cards) = doc["proposals"].as_array() {
                    saved.extend(
                        cards
                            .iter()
                            .filter_map(|c| {
                                serde_json::from_value::<ActionProposal>(c.clone()).ok()
                            })
                            .filter(|p| matches!(p.status, ProposalStatus::Applied { .. })),
                    );
                }
            }
        }
        conn.execute(
            "INSERT OR IGNORE INTO chat_pending(chat,question,access,applied) VALUES (?1,?2,'',?3)",
            params![chat, question, serde_json::json!(saved).to_string()],
        )?;
    }
    Ok(())
}
