//! Device context for a reviewed action. This is a comparison key, never a
//! substitute for permissions at the door or for checking a selected row.
use homefellow_protocol::{DeviceId, RowId};
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::device::setting;
use crate::edits::{refuse, Refusal};
use crate::error::Result;
use crate::limits::Role;
use crate::store::Store;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceAccess {
    device: DeviceId,
    household: Option<String>,
    role: Role,
    person: Option<RowId>,
    revisions: [Option<String>; 3],
    removed: bool,
    needs_invite: bool,
}

impl DeviceAccess {
    pub(crate) fn current(conn: &Connection) -> Result<Self> {
        let device = crate::store::load_state(conn)?.device;
        let me = RowId::from_bytes(*device.as_bytes()).to_text();
        let local = |name: &str| {
            conn.query_row("SELECT value FROM setting WHERE name=?1", [name], |r| {
                r.get(0)
            })
            .optional()
        };
        let person: Option<String> = conn
            .query_row(
                r#"SELECT "person" FROM "device" WHERE "id"=?1"#,
                [&me],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok(Self {
            device,
            household: local(setting::HOUSEHOLD)?,
            role: crate::limits::role(conn)?,
            person: person.as_deref().and_then(|p| RowId::parse(p).ok()),
            revisions: revisions(conn, &me)?,
            removed: local(setting::REMOVED)?.is_some(),
            needs_invite: local(setting::NEEDS_INVITE)?.is_some(),
        })
    }

    /// A connector may act only for a joined hub. Joining again and
    /// removal can leave a node setting in the old household database.
    pub fn active_node(&self) -> bool {
        self.role == Role::Node && self.household.is_some() && !self.removed && !self.needs_invite
    }

    /// The existing V1 UI and replay key. Availability is checked separately.
    pub fn revision(&self) -> String {
        let key = serde_json::json!([
            self.household,
            self.device.to_text(),
            self.role.as_str(),
            self.person.as_ref().map(RowId::to_text),
            self.revisions,
        ]);
        hex::encode(Sha256::digest(key.to_string().as_bytes()))
    }

    /// Local conversations belong to this person, not to one layout.
    /// Returning to an account may open its history. A running question
    /// and a queued action still require the full revision.
    pub(crate) fn chat_owner(&self) -> String {
        let mut owner = self.clone();
        owner.revisions.fill(None);
        owner.revision()
    }

    /// The selected person in this snapshot. This alone grants no access.
    pub fn actor(&self) -> Option<&RowId> {
        self.person.as_ref()
    }

    /// Older private state lacks an admission proof. A single standing
    /// assignment can establish its owner, even before schema migration.
    pub(crate) fn single_assignment(&self, conn: &Connection) -> Result<bool> {
        let Some(person) = self.actor() else {
            return Ok(false);
        };
        let single: bool = conn.query_row(
            r#"SELECT count(*)=1 AND max(c."value"=?2 AND t."log" IS NULL)
           FROM "change" c LEFT JOIN taken_back t ON t."log"=c."log"
           WHERE c."table"='device' AND c."row"=?1 AND c."column"='person'"#,
            rusqlite::params![
                self.device.to_text(),
                serde_json::json!(person.to_text()).to_string()
            ],
            |r| r.get(0),
        )?;
        Ok(single)
    }

    pub(crate) fn unavailable(&self) -> bool {
        self.needs_invite || self.removed || self.household.is_some() && self.person.is_none()
    }

    /// A V1 tablet may retrieve a visible list-add receipt after changing
    /// layout. Keep the household, device, role and complete person history
    /// in its key. A target check and the original Undo window still apply.
    pub fn list_actor_revision(&self) -> String {
        let mut actor = self.clone();
        actor.revisions[1..].fill(None);
        actor.revision()
    }

    pub(crate) fn check(&self, conn: &Connection) -> Result<()> {
        if &Self::current(conn)? == self {
            Ok(())
        } else {
            refuse(Refusal::RecordChanged)
        }
    }
}

impl Store {
    /// The three original revision inputs used by V1 adapters.
    pub fn device_access_revisions(&self) -> Result<[Option<String>; 3]> {
        revisions(&self.conn, &crate::limits::me(&self.conn)?.to_text())
    }

    /// Use the original actor for a delivery even when the journal lives
    /// outside the write transaction. A fresh read can only veto that actor.
    pub fn admitted_access(&self) -> Result<&DeviceAccess> {
        let Some(expected) = &self.expected_access else {
            return refuse(Refusal::RecordChanged);
        };
        let _snapshot = self.household_snapshot()?;
        expected.check(&self.conn)?;
        Ok(expected)
    }

    /// The same conservative check used for earlier conversations.
    pub fn single_assignment(&self) -> Result<bool> {
        let _snapshot = self.household_snapshot()?;
        self.admitted_access()?.single_assignment(&self.conn)
    }

    pub fn device_access(&self) -> Result<DeviceAccess> {
        let _snapshot = self.household_snapshot()?;
        DeviceAccess::current(&self.conn)
    }
}

/// Carry the dispatcher's original access through validation and file work.
/// Only the short transaction needs the writer. Restore the previous scope
/// on refusal and unwinding as well as success.
pub fn with_device_access<C: AsMut<Store>, T>(
    owner: &mut C,
    expected: DeviceAccess,
    action: impl FnOnce(&mut C) -> T,
) -> T {
    struct Restore<'a, C: AsMut<Store>>(&'a mut C, Option<DeviceAccess>);
    impl<C: AsMut<Store>> Drop for Restore<'_, C> {
        fn drop(&mut self) {
            self.0.as_mut().expected_access = self.1.take();
        }
    }
    let previous = owner.as_mut().expected_access.replace(expected);
    let guard = Restore(owner, previous);
    action(guard.0)
}

/// Revisions of the fields that select this copy's actor and display.
/// Undo restores the previous winner, even when both changes arrive in
/// one sync. Include the taken-back entries for just these fields so old
/// actions stay retired. Sort by entry ID for a stable key after rebuild.
fn revisions(conn: &Connection, me: &str) -> Result<[Option<String>; 3]> {
    let mut stmt = conn.prepare_cached(
        r#"SELECT group_concat(revision) FROM (
            SELECT "log" AS revision FROM "winner"
             WHERE "table" = ?1 AND "row" = ?2 AND "column" = ?3
            UNION ALL
            SELECT 'undo:' || c."log" FROM "change" c JOIN "taken_back" t ON t."log" = c."log"
             WHERE c."table" = ?1 AND c."row" = ?2 AND c."column" = ?3
            ORDER BY revision
        )"#,
    )?;
    let mut revision =
        |table: &str, column: &str| stmt.query_row([table, me, column], |r| r.get(0));
    Ok([
        revision("device", "person")?,
        revision("device_settings", "shared")?,
        revision("device_settings", "family_screen")?,
    ])
}
