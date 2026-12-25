//! A chat can outlive a layout or an assignment. Its owner stays fixed.
//! Never infer the owner of earlier conversations from their content.
use homefellow_protocol::RowId;
use rusqlite::{params, Connection};

use crate::access::DeviceAccess;
use crate::error::Result;
use crate::store::Store;

use super::{setting, AskError};

pub(super) fn owner(conn: &Connection) -> Result<String> {
    let access = DeviceAccess::current(conn)?;
    if access.unavailable() {
        return Err(crate::CoreError::Refused(crate::Refusal::RecordChanged));
    }
    Ok(access.chat_owner())
}

pub(super) fn key(conn: &Connection, name: &str) -> Result<String> {
    Ok(format!("{name}.{}", owner(conn)?))
}

impl Store {
    pub(super) fn check_chat_author(&self, by: &RowId) -> Result<()> {
        let access = self.device_access()?;
        if access.unavailable() || access.actor().is_some_and(|person| person != by) {
            return Err(crate::CoreError::Refused(crate::Refusal::RecordChanged));
        }
        Ok(())
    }

    pub(super) fn need_chat(&self, chat: &RowId) -> std::result::Result<(), AskError> {
        let there: bool = self.conn.query_row(
            r#"SELECT EXISTS (SELECT 1 FROM chat c JOIN chat_owner o ON c.id=o.chat
               WHERE c.id=?1 AND o.owner=?2)"#,
            params![chat.to_text(), owner(&self.conn)?],
            |r| r.get(0),
        )?;
        there.then_some(()).ok_or(AskError::NoSuchChat)
    }
}

/// Runs once, inside the schema transaction. A new, empty store has no
/// device_state yet. Keep unowned rows intact and inaccessible when any
/// assignment is missing, ambiguous, undone or different. Never hand a
/// previous person's address or Auto Add choice to the next user.
pub(crate) fn upgrade(conn: &Connection) -> Result<()> {
    let existing: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM device_state)", [], |r| {
        r.get(0)
    })?;
    if !existing {
        return Ok(());
    }
    let access = DeviceAccess::current(conn)?;
    if !access.single_assignment(conn)? {
        return Ok(());
    }
    let owner = access.chat_owner();
    conn.execute(
        "INSERT OR IGNORE INTO chat_owner(chat, owner) SELECT id, ?1 FROM chat",
        [&owner],
    )?;
    super::pending::earlier_questions(conn)?;
    for name in [setting::SETTING, setting::CHANGES_SETTING] {
        conn.execute(
            "UPDATE setting SET name=?2 WHERE name=?1",
            params![name, format!("{name}.{owner}")],
        )?;
    }
    Ok(())
}
