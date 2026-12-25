//! Our own record of each chat, in the tables kept on this device only (schema.md `chat` and `chat_message`), and
//! the library's conversation for the turn in progress, kept beside it as a cache (`chat_turn`) that can be
//! thrown away: a turn whose cache is missing, damaged or from another version of the library starts again from
//! its question.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use unicode_normalization::UnicodeNormalization;

use homefellow_protocol::RowId;

use super::proposals::{commit_proposal, undo_applied_proposal, ActionProposal, ProposalStatus};
use super::AskError;
use crate::edits::Done;
use crate::save::SaveOptions;
use crate::store::Store;

/// The longest question taken, in bytes.
pub const MAX_QUESTION: usize = 2000;
/// The most chats listed.
const MAX_CHATS: usize = 200;
/// In a chat's summary: the most questions given for searching, each cut to so many characters; and the most who and
/// what it was about.
const MAX_QUESTIONS_LISTED: usize = 10;
const MAX_QUESTION_LISTED: usize = 160;
const MAX_ABOUT: usize = 3;
/// The most lines of one chat read back: its latest.
const MAX_LINES: usize = 400;
/// The longest a chat's title is, in characters.
const MAX_TITLE: usize = 60;
/// The longest stored answer read back, in bytes; anything longer was not written by this module.
pub(super) const MAX_STORED: usize = 64 * 1024;

/// The cache for a turn in progress: the library's conversation, tagged with its version, and our own state for the
/// turn (what it looked at, the model calls it has made) as a document.
const TURN_TABLE: &str = r#"CREATE TABLE IF NOT EXISTS "chat_turn" (
    "chat" TEXT PRIMARY KEY, "library" TEXT NOT NULL, "conversation" TEXT NOT NULL, "state" TEXT NOT NULL)"#;

/// Who said a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    /// The person asking.
    Person,
    /// Ask's answer.
    Homefellow,
}

impl Speaker {
    fn as_str(self) -> &'static str {
        match self {
            Speaker::Person => "person",
            Speaker::Homefellow => "homefellow",
        }
    }
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// The model answered.
    Answered,
    /// The person stopped it, or asked something else before it finished.
    Stopped,
    /// It used every model call or lookup a turn may have without answering.
    GaveUp,
    /// Its answer ran past the longest an answer may be, twice, or repeated itself without end.
    CutOff,
    /// It took longer than a question may.
    TimedOut,
}

/// One lookup an answer came from, for "What it looked at": which lookup, what it was asked, what that was taken
/// to mean, and what a chip opens (an entity's page, or a span of days).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookedUp {
    /// The lookup's name: `entity_page`.
    pub lookup: String,
    /// What it was asked, as the model gave it: "Biscuit".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<String>,
    /// What the lookup took that to mean: "grooming Biscuit → Take Biscuit to the groomer".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched: Option<String>,
    /// The entity it was about, if one was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
    /// That entity's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// For events, the first day looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// For events, the last day looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Whether it found anything.
    pub found: bool,
    /// For "Show Ask's working": the arguments as the model gave them (JSON, cut short), how long the lookup took, and
    /// how many rows came back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
}

/// One line of a chat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatLine {
    /// Its id.
    pub id: String,
    /// Who said it.
    pub speaker: Speaker,
    /// What was said. An answer that was stopped holds what had been written.
    pub text: String,
    /// When, as a moment.
    pub at: String,
    /// For an answer, what it looked at.
    pub looked_up: Vec<LookedUp>,
    /// For an answer, any write proposals (Draft Action Cards) emitted during the turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proposals: Vec<ActionProposal>,
    /// For an answer, how its turn ended.
    pub ending: Option<Ending>,
    /// For an answer, where the time went, in a line (counts and timings only), for "Show Ask's timings".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timings: Option<String>,
}

/// One chat in the list of this device's chats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatSummary {
    /// Its id.
    pub id: String,
    /// Its first question, cut short.
    pub title: String,
    /// When it was started.
    pub started_at: String,
    /// When its latest line was said.
    pub last_at: String,
    /// Who and what it was about, from what its lookups found (each once, at most three): for the faces in the list.
    pub about: Vec<ChatAbout>,
    /// Whether it looked at days on the calendar.
    pub days: bool,
    /// Its questions, cut short, for searching the list.
    pub questions: Vec<String>,
}

/// One of who or what a chat was about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatAbout {
    pub entity: String,
    pub name: String,
}

/// The library's conversation for a turn in progress, and our own state for it, as JSON.
#[cfg_attr(not(any(feature = "agent", target_os = "ios")), allow(dead_code))]
pub(super) struct TurnCache {
    pub conversation: String,
    pub state: String,
}

/// A question that is blank once trimmed is refused, and one longer than [`MAX_QUESTION`] bytes is refused as too
/// long; the rest is kept in composed form.
pub(super) fn checked_question(q: &str) -> Result<String, AskError> {
    let q: String = q.trim().nfc().collect();
    if q.is_empty() {
        return Err(AskError::BadQuestion);
    }
    if q.len() > MAX_QUESTION {
        return Err(AskError::QuestionTooLong);
    }
    Ok(q)
}

fn line_from_row(
    id: String,
    from: String,
    text: String,
    at: String,
    doc: Option<String>,
) -> Option<ChatLine> {
    let speaker = match from.as_str() {
        "person" => Speaker::Person,
        "homefellow" => Speaker::Homefellow,
        _ => return None,
    };
    let (looked_up, proposals, ending, timings) = match doc
        .filter(|d| d.len() <= MAX_STORED)
        .and_then(|d| serde_json::from_str::<Json>(&d).ok())
    {
        Some(d) => (
            d.get("lookups")
                .and_then(|l| serde_json::from_value::<Vec<LookedUp>>(l.clone()).ok())
                .unwrap_or_default(),
            d.get("proposals")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .filter_map(|p| serde_json::from_value::<ActionProposal>(p.clone()).ok())
                .map(ActionProposal::for_display)
                .collect(),
            d.get("ending")
                .and_then(|e| serde_json::from_value::<Ending>(e.clone()).ok()),
            d.get("timings").and_then(Json::as_str).map(str::to_owned),
        ),
        None => (Vec::new(), Vec::new(), None, None),
    };
    let ending = ending.or((speaker == Speaker::Homefellow).then_some(Ending::Answered));
    Some(ChatLine {
        id,
        speaker,
        text,
        at,
        looked_up,
        proposals,
        ending,
        timings,
    })
}

impl Store {
    fn ensure_turn_table(&self) -> Result<(), AskError> {
        // It's a cache: a table of an older shape is dropped and made again.
        let has_state: bool = self
            .conn
            .query_row(
                r#"SELECT count(*) FROM pragma_table_info('chat_turn') WHERE "name" = 'state'"#,
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)?;
        let exists: bool = self
            .conn
            .query_row(
                r#"SELECT count(*) FROM pragma_table_info('chat_turn')"#,
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)?;
        if exists && !has_state {
            self.conn.execute_batch(r#"DROP TABLE "chat_turn""#)?;
        }
        self.conn.execute_batch(TURN_TABLE)?;
        Ok(())
    }

    /// This person’s chats on this device, newest first (at most 200).
    pub fn chats(&self) -> Result<Vec<ChatSummary>, AskError> {
        let _snapshot = self.household_snapshot()?;
        let mut stmt = self.conn.prepare(
            r#"SELECT c."id", c."title", c."started_at", COALESCE(MAX(m."at"), c."started_at") AS "last"
               FROM "chat" c JOIN chat_owner o ON c.id=o.chat AND o.owner=?2
               LEFT JOIN "chat_message" m ON m."chat" = c."id"
               GROUP BY c."id" ORDER BY "last" DESC, c."id" LIMIT ?1"#,
        )?;
        let rows = stmt.query_map(
            params![MAX_CHATS as i64, super::ownership::owner(&self.conn)?],
            |r| {
                Ok(ChatSummary {
                    id: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    started_at: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    last_at: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    about: Vec::new(),
                    days: false,
                    questions: Vec::new(),
                })
            },
        )?;
        let mut chats = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut lines = self.conn.prepare(r#"SELECT "from", "text", "looked_up" FROM "chat_message" WHERE "chat" = ?1 ORDER BY rowid"#)?;
        for c in &mut chats {
            let found = lines.query_map([&c.id], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(2)?,
                ))
            })?;
            for row in found {
                let (from, text, doc) = row?;
                if from == "person" && c.questions.len() < MAX_QUESTIONS_LISTED {
                    c.questions
                        .push(text.chars().take(MAX_QUESTION_LISTED).collect());
                }
                let looked: Vec<LookedUp> = doc
                    .filter(|d| d.len() <= MAX_STORED)
                    .and_then(|d| serde_json::from_str::<Json>(&d).ok())
                    .and_then(|v| v.get("lookups").cloned())
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or_default();
                for l in looked {
                    if !l.found {
                        continue;
                    }
                    if l.from.is_some() {
                        c.days = true;
                    }
                    if let (Some(entity), Some(name)) = (l.entity, l.name) {
                        if c.about.len() < MAX_ABOUT && !c.about.iter().any(|a| a.entity == entity)
                        {
                            c.about.push(ChatAbout { entity, name });
                        }
                    }
                }
            }
        }
        Ok(chats)
    }

    /// One chat's lines, oldest first (its latest 400).
    pub fn chat_lines(&self, chat: &RowId) -> Result<Vec<ChatLine>, AskError> {
        let _snapshot = self.household_snapshot()?;
        self.need_chat(chat)?;
        let mut stmt = self.conn.prepare(
            r#"SELECT "id", "from", "text", "at", "looked_up" FROM "chat_message" WHERE "chat" = ?1
               ORDER BY rowid DESC LIMIT ?2"#,
        )?;
        let rows = stmt.query_map(params![chat.to_text(), MAX_LINES as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                r.get::<_, Option<String>>(4)?,
            ))
        })?;
        let mut lines: Vec<ChatLine> = rows
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter_map(|(id, from, text, at, doc)| line_from_row(id, from, text, at, doc))
            .collect();
        lines.reverse();
        Ok(lines)
    }

    /// Removes a chat and everything in it from this device.
    pub fn delete_chat(&mut self, chat: &RowId) -> Result<(), AskError> {
        self.need_chat(chat)?;
        self.ensure_turn_table()?;
        let id = chat.to_text();
        let tx = crate::save::EntryWrite::begin(self)?;
        tx.execute(r#"DELETE FROM "chat_message" WHERE "chat" = ?1"#, [&id])?;
        tx.execute(r#"DELETE FROM "chat_turn" WHERE "chat" = ?1"#, [&id])?;
        tx.execute("DELETE FROM chat_pending WHERE chat=?1", [&id])?;
        tx.execute("DELETE FROM chat_owner WHERE chat=?1", [&id])?;
        tx.execute(r#"DELETE FROM "chat" WHERE "id" = ?1"#, [&id])?;
        tx.commit()?;
        Ok(())
    }

    /// Starts a chat titled by its first question.
    pub(super) fn new_chat(&mut self, question: &str) -> Result<RowId, AskError> {
        let id = RowId::random();
        let title = super::guidance::cut(question, MAX_TITLE);
        let at = self.now().to_text();
        let tx = crate::save::EntryWrite::begin(self)?;
        let owner = super::ownership::owner(&tx)?;
        tx.execute(
            r#"INSERT INTO "chat" ("id", "title", "started_at") VALUES (?1, ?2, ?3)"#,
            params![id.to_text(), title, at],
        )?;
        tx.execute(
            "INSERT INTO chat_owner(chat,owner) VALUES (?1,?2)",
            params![id.to_text(), owner],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Adds a line. An answer carries what it looked at and how it ended.
    pub(super) fn add_line(
        &mut self,
        chat: &RowId,
        speaker: Speaker,
        text: &str,
        answer: Option<(&[LookedUp], Ending)>,
    ) -> Result<ChatLine, AskError> {
        self.need_chat(chat)?;
        let at = self.now().to_text();
        let tx = crate::save::EntryWrite::begin(self)?;
        let line = insert_line(
            &tx,
            chat,
            speaker,
            text,
            &at,
            answer.map(|(l, e)| (l, &[][..], e)),
            None,
        )?;
        if speaker == Speaker::Person {
            let access = crate::DeviceAccess::current(&tx)?.revision();
            tx.execute("INSERT OR REPLACE INTO chat_pending(chat,question,access,applied) VALUES (?1,?2,?3,'[]')",
                params![chat.to_text(),line.id,access])?;
        }
        tx.commit()?;
        Ok(line)
    }

    /// The question waiting for an answer: the chat's latest line, if it's the person's.
    pub(super) fn open_question(&self, chat: &RowId) -> Result<Option<String>, AskError> {
        self.need_chat(chat)?;
        let last: Option<(String, String)> = self
            .conn
            .query_row(
                r#"SELECT "from", "text" FROM "chat_message" WHERE "chat" = ?1 ORDER BY rowid DESC LIMIT 1"#,
                [chat.to_text()],
                |r| Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get::<_, Option<String>>(1)?.unwrap_or_default())),
            )
            .optional()?;
        Ok(last
            .filter(|(from, _)| from == "person")
            .map(|(_, text)| text))
    }

    #[cfg_attr(not(any(feature = "agent", target_os = "ios")), allow(dead_code))]
    /// Every finished turn before the open question, as (question, answer), oldest first; only answered ones.
    pub(super) fn earlier_turns(&self, chat: &RowId) -> Result<Vec<(String, String)>, AskError> {
        let lines = self.chat_lines(chat)?;
        let mut out = Vec::new();
        let mut question: Option<&str> = None;
        for l in &lines {
            match l.speaker {
                Speaker::Person => question = Some(&l.text),
                Speaker::Homefellow => {
                    if let (Some(q), Some(Ending::Answered)) = (question.take(), l.ending) {
                        if !l.text.trim().is_empty() {
                            out.push((q.to_owned(), l.text.clone()));
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    #[cfg_attr(not(any(feature = "agent", target_os = "ios")), allow(dead_code))]
    /// The cached turn in progress, if it was written by this version of the library and reads back.
    pub(super) fn turn_cache(
        &self,
        chat: &RowId,
        library: &str,
    ) -> Result<Option<TurnCache>, AskError> {
        self.ensure_turn_table()?;
        let row: Option<(String, String, String)> = self
            .conn
            .query_row(
                r#"SELECT "library", "conversation", "state" FROM "chat_turn" WHERE "chat" = ?1"#,
                [chat.to_text()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        Ok(row
            .filter(|(lib, _, _)| lib == library)
            .map(|(_, conversation, state)| TurnCache {
                conversation,
                state,
            }))
    }

    #[cfg_attr(not(any(feature = "agent", target_os = "ios")), allow(dead_code))]
    pub(super) fn set_turn_cache(
        &mut self,
        chat: &RowId,
        library: &str,
        cache: &TurnCache,
    ) -> Result<(), AskError> {
        self.ensure_turn_table()?;
        self.conn.execute(
            r#"INSERT INTO "chat_turn" ("chat", "library", "conversation", "state") VALUES (?1, ?2, ?3, ?4)
               ON CONFLICT ("chat") DO UPDATE SET "library" = excluded."library",
               "conversation" = excluded."conversation", "state" = excluded."state""#,
            params![chat.to_text(), library, cache.conversation, cache.state],
        )?;
        Ok(())
    }

    pub(super) fn clear_turn_cache(&mut self, chat: &RowId) -> Result<(), AskError> {
        self.ensure_turn_table()?;
        self.conn.execute(
            r#"DELETE FROM "chat_turn" WHERE "chat" = ?1"#,
            [chat.to_text()],
        )?;
        Ok(())
    }

    /// Ends a turn: its answer recorded and its cache dropped, together or not at all.
    #[cfg(all(test, any(feature = "agent", target_os = "ios")))]
    pub(super) fn finish_turn(
        &mut self,
        chat: &RowId,
        text: &str,
        looked_up: &[LookedUp],
        ending: Ending,
    ) -> Result<ChatLine, AskError> {
        self.finish_turn_full(chat, text, looked_up, &[], ending, None)
    }

    /// As `finish_turn`, with timings and write proposals kept beside the answer.
    pub(super) fn finish_turn_full(
        &mut self,
        chat: &RowId,
        text: &str,
        looked_up: &[LookedUp],
        proposals: &[ActionProposal],
        ending: Ending,
        timings: Option<&str>,
    ) -> Result<ChatLine, AskError> {
        // Never more than an answer can be: what a model writes is capped long before this.
        let mut cut = text.len().min(super::MAX_PARTIAL);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let text = &text[..cut];
        self.need_chat(chat)?;
        self.ensure_turn_table()?;
        let at = self.now().to_text();
        let tx = crate::save::EntryWrite::begin(self)?;
        let line = insert_line(
            &tx,
            chat,
            Speaker::Homefellow,
            text,
            &at,
            Some((looked_up, proposals, ending)),
            timings,
        )?;
        tx.execute("DELETE FROM chat_pending WHERE chat=?1", [chat.to_text()])?;
        tx.execute(
            r#"DELETE FROM "chat_turn" WHERE "chat" = ?1"#,
            [chat.to_text()],
        )?;
        tx.commit()?;
        Ok(line)
    }

    /// Confirms a pending Ask proposal on a chat message, committing through `Store::save` with
    /// `Who { by: Some(by), actor: Some("ask") }` and updating the card's status in place.
    #[allow(clippy::too_many_arguments)]
    pub fn confirm_ask_proposal(
        &mut self,
        by: &RowId,
        chat: &RowId,
        message_id: &str,
        proposal_id: &str,
        edited_payload: Option<&Json>,
        today: homefellow_protocol::FullDate,
        opts: &SaveOptions,
    ) -> Result<(ActionProposal, Done), AskError> {
        self.change_card(chat, message_id, proposal_id, |store, card| {
            store.check_chat_author(by)?;
            if !matches!(card.status, ProposalStatus::Pending) {
                return Err(AskError::ProposalAlreadyHandled);
            }
            let done = commit_proposal(store, by, card, edited_payload, today, opts)?;
            card.status = ProposalStatus::Applied {
                entry_id: done.entry.as_ref().map(|e| e.to_text()).unwrap_or_default(),
                auto: false,
            };
            Ok(done)
        })
    }

    /// Dismisses a pending Ask proposal on a chat message (local-only, never touches household data).
    pub fn dismiss_ask_proposal(
        &mut self,
        chat: &RowId,
        message_id: &str,
        proposal_id: &str,
    ) -> Result<ActionProposal, AskError> {
        self.change_card(chat, message_id, proposal_id, |_, card| {
            if !matches!(card.status, ProposalStatus::Pending) {
                return Err(AskError::ProposalAlreadyHandled);
            }
            card.status = ProposalStatus::Dismissed;
            Ok(())
        })
        .map(|(card, ())| card)
    }

    /// Undoes a previously applied Ask proposal via Homefellow's native `Store::undo_with`.
    pub fn undo_ask_proposal(
        &mut self,
        by: &RowId,
        chat: &RowId,
        message_id: &str,
        proposal_id: &str,
        opts: &SaveOptions,
    ) -> Result<(ActionProposal, homefellow_protocol::EntryId), AskError> {
        self.change_card(chat, message_id, proposal_id, |store, card| {
            store.check_chat_author(by)?;
            let entry = match &card.status {
                ProposalStatus::Applied { entry_id, .. } if !entry_id.is_empty() => entry_id,
                _ => return Err(AskError::ProposalAlreadyHandled),
            };
            let undo = undo_applied_proposal(store, by, entry, opts)?;
            card.status = ProposalStatus::Undone;
            Ok(undo)
        })
    }

    // The chat stays local. A failed card update must roll back the household
    // entry (or its undo) and the retry token along with it.
    fn change_card<T>(
        &mut self,
        chat: &RowId,
        message_id: &str,
        proposal_id: &str,
        change: impl FnOnce(&mut Store, &mut ActionProposal) -> Result<T, AskError>,
    ) -> Result<(ActionProposal, T), AskError> {
        crate::edit_group(self, |store| {
            store.refuse_on_screen()?;
            if store.hides_private()? {
                return Err(crate::CoreError::Refused(crate::edits::Refusal::NotOnAScreen).into());
            }
            store.need_chat(chat)?;
            let key = chat.to_text();
            let raw: Option<String> = store
                .conn
                .query_row(
                    r#"SELECT "looked_up" FROM "chat_message" WHERE "id" = ?1 AND "chat" = ?2"#,
                    params![message_id, key],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            let mut doc = raw
                .filter(|s| s.len() <= MAX_STORED)
                .and_then(|s| serde_json::from_str::<Json>(&s).ok())
                .ok_or(AskError::NoSuchProposal)?;
            // Update only the selected card. Preserve unknown fields and other
            // cards, including ones introduced in a newer app version.
            let cards = doc
                .get_mut("proposals")
                .and_then(Json::as_array_mut)
                .ok_or(AskError::NoSuchProposal)?;
            let mut matching = cards.iter_mut().filter(|card| card["id"] == proposal_id);
            let record = matching.next().ok_or(AskError::NoSuchProposal)?;
            if matching.next().is_some() {
                return Err(AskError::NoSuchProposal);
            }
            let mut card: ActionProposal =
                serde_json::from_value(record.clone()).map_err(|_| AskError::NoSuchProposal)?;
            let result = change(store, &mut card)?;
            record["title"] = json!(card.title);
            record["confirm_label"] = json!(card.confirm_label);
            record["details"] = json!(card.details);
            record["payload"] = card.payload.clone();
            record["status"] = json!(card.status);
            let updated_doc = doc.to_string();
            if updated_doc.len() > MAX_STORED {
                return Err(
                    crate::CoreError::Refused(crate::edits::Refusal::OutOfRange {
                        field: "card edit",
                    })
                    .into(),
                );
            }
            let updated = store.conn.execute(
                r#"UPDATE "chat_message" SET "looked_up" = ?1 WHERE "id" = ?2 AND "chat" = ?3"#,
                params![updated_doc, message_id, key],
            )?;
            if updated != 1 {
                return Err(AskError::NoSuchProposal);
            }
            Ok((card, result))
        })
    }
}

pub(super) fn insert_line(
    conn: &rusqlite::Connection,
    chat: &RowId,
    speaker: Speaker,
    text: &str,
    at: &str,
    answer: Option<(&[LookedUp], &[ActionProposal], Ending)>,
    timings: Option<&str>,
) -> Result<ChatLine, AskError> {
    let id = RowId::random().to_text();
    let doc = answer.map(|(l, p, e)| {
        let mut d = json!({ "lookups": l, "ending": e });
        if !p.is_empty() {
            d["proposals"] = serde_json::to_value(p).unwrap_or_else(|_| json!([]));
        }
        if let Some(t) = timings.filter(|t| !t.is_empty()) {
            d["timings"] = json!(t);
        }
        d.to_string()
    });
    conn.execute(
        r#"INSERT INTO "chat_message" ("id", "chat", "from", "text", "at", "looked_up") VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
        params![id, chat.to_text(), speaker.as_str(), text, at, doc],
    )?;
    let (looked_up, proposals, ending) = answer
        .map_or((Vec::new(), Vec::new(), None), |(l, p, e)| {
            (l.to_vec(), p.to_vec(), Some(e))
        });
    Ok(ChatLine {
        id,
        speaker,
        text: text.to_owned(),
        at: at.to_owned(),
        looked_up,
        proposals,
        ending,
        timings: timings.filter(|t| !t.is_empty()).map(str::to_owned),
    })
}

#[cfg(test)]
mod question_tests {
    use super::*;

    #[test]
    fn a_question_too_long_has_its_own_refusal() {
        assert!(matches!(
            checked_question("  \n "),
            Err(AskError::BadQuestion)
        ));
        let longest = "x".repeat(MAX_QUESTION);
        assert_eq!(checked_question(&format!(" {longest} ")).unwrap(), longest);
        let err = checked_question(&"x".repeat(MAX_QUESTION + 1)).unwrap_err();
        assert!(matches!(err, AskError::QuestionTooLong));
        assert_eq!(err.code(), "ask_question_too_long");
    }
}
