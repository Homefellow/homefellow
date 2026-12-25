//! This layer's own small database beside the household's: its settings (the test switches, and whether a
//! recovery is open) and every command id with its reply, so a command delivered again is answered from the
//! record. Saves don't depend on it: the command id goes to the core as the save's token, recorded in the
//! save's own transaction.

use std::path::Path;

use homefellow_protocol::canonical;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};

use crate::error::{Code, Failure};

/// The hash of some text, as hex.
pub fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A command id becomes a file name in the app, so only plain characters are allowed.
fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn command_id(value: Option<&Json>) -> Result<Option<&str>, Failure> {
    match value {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(s)) if safe_id(s) => Ok(Some(s)),
        _ => Err(Failure::new(
            Code::BadCommandId,
            r#""id" must be 1 to 64 letters, digits, - or _"#,
        )),
    }
}

/// Whether to start a command, finish an interrupted command or deliver a saved answer.
pub enum Delivery {
    New,
    Resume,
    Recorded(Json),
}

/// How many answered commands are kept. The harness never reuses an id and redelivers within seconds, so this
/// is far more than needed, and it keeps the table from growing for ever.
const KEPT_COMMANDS: i64 = 1000;

/// What is known about one command id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// A hash of the command without its id, to notice an id used for a different command.
    pub request: String,
    /// The reply, once there is one.
    pub reply: Option<String>,
}

/// A proof for the original caller. Older rows can prove the author of
/// a committed entry, but have no stored access generation.
pub(crate) struct Owner {
    pub access: String,
    pub prior: Option<bool>,
    pub personal_turn: bool,
    pub visit: Option<crate::delivery::Visit>,
    pub require_admission: bool,
}

// Earlier writers could bind an unresolved draft to a later actor.
// Keep proof of admission with the reservation, outside the reply cache.
fn admission(id: &str) -> String {
    format!("visit.admitted.{id}")
}

fn admitted(conn: &Connection, id: &str, access: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM setting WHERE name=?1 AND value=?2)",
        params![admission(id), access],
        |row| row.get(0),
    )
}

/// The settings and the command records.
pub struct Journal {
    conn: Connection,
}

impl Journal {
    /// Opens (making if needed) the journal at `path`.
    pub fn open(path: &Path) -> rusqlite::Result<Journal> {
        let mut conn = Connection::open(path)?;
        homefellow_core::configure_local_database(&mut conn)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS setting (name TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS command (
                 seq INTEGER PRIMARY KEY AUTOINCREMENT,
                 id TEXT NOT NULL UNIQUE,
                 request TEXT NOT NULL,
                 reply TEXT
             );
             CREATE TABLE IF NOT EXISTS command_owner (
                 id TEXT PRIMARY KEY,
                 request TEXT NOT NULL,
                 access TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS pending_visit (
                 access TEXT NOT NULL,
                 entity TEXT NOT NULL,
                 id TEXT NOT NULL UNIQUE,
                 draft TEXT NOT NULL,
                 PRIMARY KEY(access,entity)
             );",
        )?;
        Ok(Journal { conn })
    }

    /// A setting, if set.
    pub fn setting(&self, name: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row("SELECT value FROM setting WHERE name = ?1", [name], |r| {
                r.get(0)
            })
            .optional()
    }

    /// Check the request before using a token, independent of object key order.
    /// Keep the V1 request hash unchanged so old retries remain readable.
    pub fn receive(&mut self, id: &str, request: &Json) -> Result<Delivery, Failure> {
        self.receive_for(id, request, None)
    }

    pub(crate) fn receive_for(
        &mut self,
        id: &str,
        request: &Json,
        owner: Option<Owner>,
    ) -> Result<Delivery, Failure> {
        let digest = hash(&canonical::sorted(request).to_string());
        let reused = || {
            Failure::new(
                Code::IdReused,
                "Use a new ID for a different action or person.",
            )
        };
        // Insert and check under the same lock. Two handles must not both
        // conclude an unused key belongs to their different commands.
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let previous = Self::record(&tx, id)?;
        if previous.as_ref().is_some_and(|r| r.request != digest) {
            return Err(reused());
        }
        let bound: Option<(String, String)> = tx
            .query_row(
                "SELECT request, access FROM command_owner WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some(owner) = &owner {
            if let Some(visit) = &owner.visit {
                if owner.prior == Some(false)
                    || owner.require_admission
                        && (previous.is_some() || bound.is_some())
                        && !admitted(&tx, id, &owner.access)?
                {
                    return Err(reused());
                }
                let current: Option<String> = tx
                    .query_row(
                        "SELECT id FROM pending_visit WHERE access=?1 AND entity=?2",
                        params![owner.access, visit.entity.to_text()],
                        |r| r.get(0),
                    )
                    .optional()?;
                if current.as_deref().is_some_and(|key| key != id) {
                    return Err(Failure::new(
                        Code::RecordChanged,
                        "Check the previous visit before starting another.",
                    ));
                }
                // Replaying after acknowledgement never resurrects an editor.
                if current.is_none() && bound.is_none() && previous.is_none() {
                    tx.execute(
                        "INSERT INTO pending_visit(access,entity,id,draft) VALUES (?1,?2,?3,?4)",
                        params![
                            owner.access,
                            visit.entity.to_text(),
                            id,
                            visit.draft.to_string()
                        ],
                    )?;
                    tx.execute(
                        "INSERT INTO setting(name,value) VALUES (?1,?2)",
                        params![admission(id), owner.access],
                    )?;
                }
            }
        }
        match (bound, owner) {
            (Some((key, access)), Some(owner)) if key == digest && access == owner.access => {}
            (Some(_), _) => return Err(reused()),
            (None, Some(owner)) => {
                // A legacy save whose digest was already evicted cannot
                // establish the same input. Never vouch for another author.
                if owner.prior == Some(false)
                    || owner.prior.is_some() && previous.is_none()
                    || owner.personal_turn && previous.is_some()
                {
                    return Err(reused());
                }
                tx.execute(
                    "INSERT INTO command_owner(id,request,access) VALUES (?1,?2,?3)",
                    params![id, digest, owner.access],
                )?;
            }
            (None, None) => {}
        }
        let result = match previous {
            Some(Record {
                reply: Some(reply), ..
            }) => {
                let invalid = || Failure::new(Code::Storage, "Couldn’t verify the previous reply.");
                let value: Json = serde_json::from_str(&reply).map_err(|_| invalid())?;
                if !value.is_object() || value.get("repeated").is_some_and(|v| !v.is_boolean()) {
                    return Err(invalid());
                }
                Delivery::Recorded(value)
            }
            Some(_) => Delivery::Resume,
            None => {
                tx.execute(
                    "INSERT INTO command(id,request) VALUES (?1,?2)",
                    params![id, digest],
                )?;
                Delivery::New
            }
        };
        tx.commit()?;
        Ok(result)
    }

    pub(crate) fn pending_visit(
        &self,
        access: &str,
        entity: &str,
    ) -> Result<Option<(String, String, Option<String>)>, Failure> {
        Ok(self
            .conn
            .query_row(
                "SELECT p.id,p.draft,c.reply FROM pending_visit p LEFT JOIN command c ON p.id=c.id
             WHERE p.access=?1 AND p.entity=?2",
                params![access, entity],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?)
    }

    pub(crate) fn admitted_visit(&self, id: &str, access: &str) -> Result<bool, Failure> {
        Ok(admitted(&self.conn, id, access)?)
    }

    pub(crate) fn verify_visit(
        &self,
        id: &str,
        access: &str,
        request: &Json,
    ) -> Result<(), Failure> {
        let digest = hash(&canonical::sorted(request).to_string());
        let matches: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM command_owner WHERE id=?1 AND access=?2 AND request=?3)",
            params![id, access, digest],
            |row| row.get(0),
        )?;
        if !matches {
            return Err(Failure::new(Code::Storage, "The pending visit changed."));
        }
        Ok(())
    }

    pub(crate) fn acknowledge_visit(
        &mut self,
        access: &str,
        entity: &str,
        id: &str,
    ) -> Result<(), Failure> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "DELETE FROM pending_visit WHERE access=?1 AND entity=?2 AND id=?3",
            params![access, entity, id],
        )?;
        if changed != 1 {
            return Err(Failure::new(
                Code::RecordChanged,
                "Reopen the visit to check the save.",
            ));
        }
        tx.execute("DELETE FROM setting WHERE name=?1", [admission(id)])?;
        tx.commit()?;
        Ok(())
    }

    /// What is recorded for a command id.
    pub fn lookup(&self, id: &str) -> rusqlite::Result<Option<Record>> {
        Self::record(&self.conn, id)
    }

    fn record(conn: &Connection, id: &str) -> rusqlite::Result<Option<Record>> {
        conn.query_row(
            "SELECT request, reply FROM command WHERE id = ?1",
            [id],
            |r| {
                Ok(Record {
                    request: r.get(0)?,
                    reply: r.get(1)?,
                })
            },
        )
        .optional()
    }

    /// Notes that a command has started, before it does anything. Delivered again, the note stays as it was.
    pub fn begin(&mut self, id: &str, request: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO command (id, request) VALUES (?1, ?2) ON CONFLICT (id) DO NOTHING",
            params![id, request],
        )?;
        Ok(())
    }

    /// Forgets every command and its reply, as when the household is forgotten, leaving nothing of them in the
    /// file.
    pub fn forget_commands(&mut self) -> rusqlite::Result<()> {
        let any: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM command) OR EXISTS (SELECT 1 FROM command_owner) OR EXISTS (SELECT 1 FROM pending_visit)",
            [],
            |r| r.get(0),
        )?;
        if !any {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM command", [])?;
        tx.execute("DELETE FROM command_owner", [])?;
        tx.execute("DELETE FROM pending_visit", [])?;
        tx.execute("DELETE FROM setting WHERE name GLOB 'visit.admitted.*'", [])?;
        tx.commit()?;
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        self.conn.execute_batch("VACUUM")?;
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// Records the reply (if the command had an id) and writes the settings the command changed, in one
    /// transaction, so a setting and the reply saying it was set are on disk together or not at all.
    pub fn finish(
        &mut self,
        id: Option<&str>,
        reply: &str,
        settings: &[(String, Option<String>)],
    ) -> rusqlite::Result<()> {
        if id.is_none() && settings.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        for (name, value) in settings {
            match value {
                Some(v) => tx.execute(
                    "INSERT INTO setting (name, value) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value = excluded.value",
                    params![name, v],
                )?,
                None => tx.execute("DELETE FROM setting WHERE name = ?1", [name])?,
            };
        }
        if let Some(id) = id {
            tx.execute(
                "UPDATE command SET reply = ?2 WHERE id = ?1 AND
                 (id NOT IN (SELECT id FROM pending_visit) OR
                  (reply IS NULL AND coalesce(json_extract(?2,'$.error'),'') NOT IN ('storage','panicked')))",
                params![id, reply],
            )?;
            tx.execute(
                "DELETE FROM command WHERE seq <= (SELECT max(seq) FROM command) - ?1 AND id NOT IN (SELECT id FROM pending_visit)",
                [KEPT_COMMANDS],
            )?;
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_claims_of_an_id_with_different_inputs_have_one_winner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("journal.sqlite");
        let a = Journal::open(&path).unwrap();
        let b = Journal::open(&path).unwrap();
        let start = std::sync::Barrier::new(2);
        let attempt = |mut journal: Journal, input: i32| {
            start.wait();
            journal.receive("shared", &Json::from(input))
        };
        let (a, b) = std::thread::scope(|s| {
            let first = s.spawn(|| attempt(a, 1));
            let second = s.spawn(|| attempt(b, 2));
            (first.join().unwrap(), second.join().unwrap())
        });
        assert!(matches!(
            (a, b),
            (
                Ok(Delivery::New),
                Err(Failure {
                    code: Code::IdReused,
                    ..
                })
            ) | (
                Err(Failure {
                    code: Code::IdReused,
                    ..
                }),
                Ok(Delivery::New)
            )
        ));
    }

    #[test]
    fn a_reply_and_its_settings_are_kept_together_and_old_records_go() {
        // A thousand fully synced commits: in memory where the machine has it.
        let shm = std::path::Path::new("/dev/shm");
        let dir = if shm.is_dir() {
            tempfile::tempdir_in(shm).unwrap()
        } else {
            tempfile::tempdir().unwrap()
        };
        let mut j = Journal::open(&dir.path().join("j.sqlite")).unwrap();
        j.begin("a", "h").unwrap();
        assert_eq!(
            j.lookup("a").unwrap(),
            Some(Record {
                request: "h".into(),
                reply: None
            })
        );
        j.finish(Some("a"), "{}", &[("offline".into(), Some("1".into()))])
            .unwrap();
        assert_eq!(j.lookup("a").unwrap().unwrap().reply.as_deref(), Some("{}"));
        assert_eq!(j.setting("offline").unwrap().as_deref(), Some("1"));
        j.finish(None, "{}", &[("offline".into(), None)]).unwrap();
        assert_eq!(j.setting("offline").unwrap(), None);
        for i in 0..(KEPT_COMMANDS + 5) {
            let id = format!("c{i}");
            j.begin(&id, "h").unwrap();
            j.finish(Some(&id), "{}", &[]).unwrap();
        }
        assert!(
            j.lookup("a").unwrap().is_none(),
            "the oldest records are let go"
        );
        assert!(j
            .lookup(&format!("c{}", KEPT_COMMANDS + 4))
            .unwrap()
            .is_some());
    }
}
