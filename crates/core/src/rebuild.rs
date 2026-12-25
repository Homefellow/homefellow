//! Rebuilding every table from the record alone, and snapshots to compare two stores. A test and repair tool,
//! not how the store runs: the store applies each change in place.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{params, Connection};

use homefellow_protocol::{clocks_not_rising, undo_counts, Clock, DeviceId, EntryId};

use crate::apply;
use crate::error::{CoreError, Result};
use crate::schema::TABLES;
use crate::sql::{q, read_cells};
use crate::store::{load_entry, Store, StoreOptions};

/// Every shared table, the record, and the local tables that decide what's shown, as text, to compare stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Each table's rows in key order, each row as a JSON array.
    pub tables: BTreeMap<String, Vec<String>>,
}

impl Snapshot {
    /// The tables that differ between two snapshots, to say what went wrong.
    pub fn differences(&self, other: &Snapshot) -> Vec<String> {
        let names: BTreeSet<&String> = self.tables.keys().chain(other.tables.keys()).collect();
        names
            .into_iter()
            .filter(|n| self.tables.get(*n) != other.tables.get(*n))
            .cloned()
            .collect()
    }
}

impl Store {
    /// A snapshot of every shared table, `log`, `change`, `winner`, `taken_back`, each entry's place in its
    /// device's order and stamp, and what's held.
    pub fn snapshot(&self) -> Result<Snapshot> {
        let mut queries: Vec<(String, String)> = TABLES
            .iter()
            // The columns named in the description's order: a store whose columns were added later (by
            // `sql::add_new_columns`) holds them in another order, and compares the same.
            .map(|t| {
                let cols: Vec<String> = std::iter::once(q(t.key()))
                    .chain(t.columns.iter().map(|c| q(c.name)))
                    .collect();
                (
                    t.name.to_owned(),
                    format!(
                        "SELECT {} FROM {} ORDER BY {}",
                        cols.join(", "),
                        q(t.name),
                        q(t.key())
                    ),
                )
            })
            .collect();
        for (name, sql) in [
            ("log", r#"SELECT * FROM "log" ORDER BY "id""#),
            ("change", r#"SELECT * FROM "change" ORDER BY "log", "seq""#),
            (
                "winner",
                r#"SELECT * FROM "winner" ORDER BY "table", "row", "column""#,
            ),
            ("taken_back", r#"SELECT * FROM "taken_back" ORDER BY "log""#),
            (
                "entry_state",
                r#"SELECT "log", "device", "number", "clock", "needs", "stamp", "mailbox", "state", "held" FROM "entry_state" ORDER BY "log""#,
            ),
            (
                "device_seq",
                r#"SELECT * FROM "device_seq" ORDER BY "device""#,
            ),
            ("held", r#"SELECT * FROM "held" ORDER BY "log""#),
        ] {
            queries.push((name.to_owned(), sql.to_owned()));
        }
        let mut tables = BTreeMap::new();
        for (name, sql) in queries {
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt
                .query_map([], |r| {
                    let cells = read_cells(r)?;
                    Ok(serde_json::to_string(&cells).unwrap_or_default())
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            tables.insert(name, rows);
        }
        Ok(Snapshot { tables })
    }

    /// Rebuilds every table into a fresh store at `into`, from `log` and `change` (with each entry's stamp, and
    /// the clocks of held entries, which decide its device's order), working each line out from all its changes
    /// at once rather than one change at a time.
    pub fn rebuild(&self, into: impl AsRef<Path>) -> Result<Store> {
        let mut fresh = Store::open(
            into,
            StoreOptions {
                rules_version: self.rules_version()?,
                now: self.now.clone(),
            },
        )?;
        let src = self.path.to_str().ok_or_else(|| {
            CoreError::Protocol(homefellow_protocol::Error::Format("path".into()))
        })?;
        fresh.conn.execute("ATTACH DATABASE ?1 AS src", [src])?;
        let copied = (|| -> Result<()> {
            let tx = fresh.conn.transaction()?;
            tx.execute_batch(
                r#"DELETE FROM "device_state";
                   INSERT INTO "device_state" SELECT * FROM src."device_state";
                   INSERT INTO "log" SELECT * FROM src."log";
                   INSERT INTO "change" SELECT * FROM src."change";
                   INSERT INTO "held" SELECT * FROM src."held";
                   INSERT INTO "unsent" SELECT * FROM src."unsent";
                   INSERT OR REPLACE INTO "setting" ("name", "value")
                     SELECT "name", "value" FROM src."setting" WHERE "name" LIKE 'sync.restart.%';
                   INSERT INTO "entry_state" ("log", "device", "number", "clock", "needs", "stamp", "mailbox", "state", "held")
                     SELECT "log", "device", "number", "clock", "needs", "stamp", "mailbox", 'waiting', "held" FROM src."entry_state";"#,
            )?;
            tx.commit()?;
            Ok(())
        })();
        fresh.conn.execute("DETACH DATABASE src", [])?;
        copied?;
        let tx = fresh.conn.transaction()?;
        derive(&tx)?;
        tx.commit()?;
        Ok(fresh)
    }
}

/// Works out each device's order, what's taken back, every line's winner and every row, from scratch.
pub(crate) fn derive(conn: &Connection) -> Result<()> {
    let devices: Vec<String> = conn
        .prepare(r#"SELECT DISTINCT "device" FROM "entry_state""#)?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for d in devices {
        let all: Vec<(String, i64, String, Option<i64>)> = conn
            .prepare(r#"SELECT "log", "number", "clock", "mailbox" FROM "entry_state" WHERE "device" = ?1 ORDER BY "number""#)?
            .query_map([&d], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        // One entry for each number: the lowest bundle number (none comes last), then the lower id.
        let mut chosen: BTreeMap<i64, &(String, i64, String, Option<i64>)> = BTreeMap::new();
        for e in &all {
            let better = |c: &&(String, i64, String, Option<i64>)| {
                (e.3.unwrap_or(i64::MAX), &e.0) < (c.3.unwrap_or(i64::MAX), &c.0)
            };
            match chosen.get(&e.1) {
                Some(c) if !better(c) => {}
                _ => {
                    chosen.insert(e.1, e);
                }
            }
        }
        for e in &all {
            if chosen.get(&e.1).is_none_or(|c| c.0 != e.0) {
                conn.execute(
                    r#"UPDATE "entry_state" SET "state" = 'displaced' WHERE "log" = ?1"#,
                    [&e.0],
                )?;
            }
        }
        // Only the run from 1 with no gap is taken in order; the rest waits. Past a hole that won't fill, the run
        // goes on from the first entry held at or after where the device restarts (formats section 5).
        let restart = apply::restart_of(conn, &DeviceId::parse(&d)?)?.unwrap_or(0) as i64;
        let mut run: Vec<&(String, i64, String, Option<i64>)> = Vec::new();
        let mut expected = 1i64;
        for e in chosen.values() {
            if e.1 == expected || (e.1 > expected && expected < restart && e.1 >= restart) {
                run.push(e);
                expected = e.1 + 1;
            } else {
                break;
            }
        }
        let clocks = run
            .iter()
            .map(|e| Clock::parse(&e.2))
            .collect::<Result<Vec<_>, _>>()?;
        let ignored: BTreeSet<usize> = clocks_not_rising(None, clocks.iter().copied())
            .into_iter()
            .collect();
        let mut last_kept = None;
        for (i, e) in run.iter().enumerate() {
            let state = if ignored.contains(&i) {
                "ignored"
            } else {
                "kept"
            };
            if !ignored.contains(&i) {
                last_kept = Some(clocks[i]);
            }
            conn.execute(
                r#"UPDATE "entry_state" SET "state" = ?2 WHERE "log" = ?1"#,
                params![e.0, state],
            )?;
        }
        DeviceId::parse(&d)?;
        // A device none of whose entries has been taken in order yet has no place in `device_seq`.
        if let Some(last) = run.last() {
            conn.execute(
                r#"INSERT INTO "device_seq" ("device", "next", "last_kept") VALUES (?1, ?2, ?3)"#,
                params![d, last.1 + 1, last_kept.map(|c| c.to_text())],
            )?;
        }
    }
    let undos: Vec<(String, String)> = conn
        .prepare(
            r#"SELECT l."id", l."undoes" FROM "log" l JOIN "entry_state" s ON s."log" = l."id"
               WHERE l."undoes" IS NOT NULL AND s."state" = 'kept' AND s."held" = 0"#,
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (u, t) in undos {
        let t = EntryId::parse(&t)?;
        if !apply::is_applied(conn, &t)? {
            continue;
        }
        let (Some(u), Some(t)) = (
            load_entry(conn, &EntryId::parse(&u)?)?,
            load_entry(conn, &t)?,
        ) else {
            continue;
        };
        if undo_counts(u.as_ref(), t.as_ref()) {
            conn.execute(
                r#"INSERT OR IGNORE INTO "taken_back" ("log") VALUES (?1)"#,
                [t.id.to_text()],
            )?;
        }
    }
    let lines: Vec<apply::LineKey> = conn
        .prepare(r#"SELECT DISTINCT "table", "row", "column" FROM "change""#)?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut rows = BTreeSet::new();
    // The lines `rights` governs depend on other lines' winners, so they're worked out after them, in order.
    let mut lines = lines;
    lines.sort_by_key(crate::rights::rebuild_rank);
    for key in lines {
        apply::set_winner(conn, &key, apply::line_winner(conn, &key)?.as_deref())?;
        rows.insert((key.0, key.1));
    }
    apply::materialize_all(conn, rows)
}
