//! The SQLite side: creating the tables from their descriptions, and values in and out of cells.

use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::Connection;

use homefellow_protocol::Value;

use crate::schema::{ColumnType, TABLES};

/// Monotonic local SQLite schema version stored in `PRAGMA user_version`.
///
/// Bump whenever a release adds a column or shared table (or changes materialization) such that an older
/// binary's `INSERT OR REPLACE` into known columns only would silently NULL out newer columns on downgrade.
/// Older builds check `user_version > SCHEMA_VERSION` before touching the file and refuse with `SchemaTooNew`.
/// 2 added `device.type`.
/// 3 added `device_settings.today_board`.
/// 4 added the service history table.
/// 5 binds personal chats and model choices. Older readers would show
/// the entire conversation history to a reassigned device.
pub const SCHEMA_VERSION: i64 = 5;

/// An identifier, quoted, so columns called `on`, `for` or `by` and the table `change` are safe.
pub(crate) fn q(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// The record and the tables only this device has.
const FIXED: &str = r#"
CREATE TABLE IF NOT EXISTS "log" (
    "id" TEXT PRIMARY KEY, "kind" TEXT NOT NULL, "by" TEXT, "actor" TEXT, "device" TEXT NOT NULL,
    "number" INTEGER NOT NULL, "at" TEXT NOT NULL, "clock" TEXT NOT NULL, "undoes" TEXT, "needs" INTEGER NOT NULL,
    "audience" TEXT NOT NULL, "rank" INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS "log_undoes" ON "log" ("undoes");
CREATE TABLE IF NOT EXISTS "change" (
    "log" TEXT NOT NULL, "seq" INTEGER NOT NULL, "table" TEXT NOT NULL, "row" TEXT NOT NULL,
    "column" TEXT NOT NULL, "value" TEXT NOT NULL, PRIMARY KEY ("log", "seq"));
CREATE INDEX IF NOT EXISTS "change_line" ON "change" ("table", "row", "column");

CREATE TABLE IF NOT EXISTS "device_state" (
    "one" INTEGER PRIMARY KEY CHECK ("one" = 1), "device" TEXT NOT NULL, "clock_time" INTEGER NOT NULL,
    "clock_counter" INTEGER NOT NULL, "count" INTEGER NOT NULL, "rules_version" INTEGER NOT NULL);
-- Every entry this device holds, understood or not: where it stands in its device's order, its stamp and
-- bundle number, and whether it waits (an earlier number is missing), was kept, was ignored (its clock didn't
-- rise), or is displaced (another entry claims its number from a lower-numbered bundle).
CREATE TABLE IF NOT EXISTS "entry_state" (
    "log" TEXT PRIMARY KEY, "device" TEXT NOT NULL, "number" INTEGER NOT NULL, "clock" TEXT NOT NULL,
    "needs" INTEGER NOT NULL, "stamp" INTEGER, "mailbox" INTEGER, "state" TEXT NOT NULL,
    "held" INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS "entry_state_number" ON "entry_state" ("device", "number");
CREATE INDEX IF NOT EXISTS "entry_state_held" ON "entry_state" ("held");
-- Entries needing newer rules, kept as they came until the app understands them. Design question: formats
-- section 7 says held entries are stored in `log` and `change`, but this build can't promise to read their
-- fields, so they wait here and move into `log` and `change` on `upgrade`.
CREATE TABLE IF NOT EXISTS "held" ("log" TEXT PRIMARY KEY, "json" TEXT NOT NULL);
-- For each device: the next number to take in order, and the clock of the last entry kept from it.
CREATE TABLE IF NOT EXISTS "device_seq" ("device" TEXT PRIMARY KEY, "next" INTEGER NOT NULL, "last_kept" TEXT);
CREATE TABLE IF NOT EXISTS "winner" (
    "table" TEXT NOT NULL, "row" TEXT NOT NULL, "column" TEXT NOT NULL, "log" TEXT NOT NULL,
    PRIMARY KEY ("table", "row", "column"));
CREATE TABLE IF NOT EXISTS "taken_back" ("log" TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS "unsent" ("log" TEXT PRIMARY KEY);

CREATE TABLE IF NOT EXISTS "setting" ("name" TEXT PRIMARY KEY, "value" TEXT NOT NULL);
-- A caller's token for each save it made, so the same command delivered again saves nothing more: the entry it
-- made (none if it changed nothing) and the ids of the rows it added, as JSON.
CREATE TABLE IF NOT EXISTS "save_token" ("token" TEXT PRIMARY KEY, "log" TEXT, "ids" TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS "chat" ("id" TEXT PRIMARY KEY, "title" TEXT, "started_at" TEXT);
CREATE TABLE IF NOT EXISTS "chat_owner" (
    "chat" TEXT PRIMARY KEY, "owner" TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS "chat_pending" (
    "chat" TEXT PRIMARY KEY, "question" TEXT NOT NULL, "access" TEXT NOT NULL, "applied" TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS "chat_message" (
    "id" TEXT PRIMARY KEY, "chat" TEXT, "from" TEXT, "text" TEXT, "at" TEXT, "looked_up" TEXT);
-- Beyond schema.md's three columns: the link the event carried (one link, one event, across this device's
-- calendars) and its exact start and end in milliseconds (whether it's inside a later reading's range).
CREATE TABLE IF NOT EXISTS "calendar_read" (
    "calendar" TEXT NOT NULL, "source_id" TEXT NOT NULL, "changed_at" TEXT, "link" TEXT, "starts_at" INTEGER,
    "ends_at" INTEGER, PRIMARY KEY ("calendar", "source_id"));
CREATE INDEX IF NOT EXISTS "calendar_read_link" ON "calendar_read" ("link");
CREATE TABLE IF NOT EXISTS "calendar_write" ("event" TEXT PRIMARY KEY, "state" TEXT NOT NULL, "source_id" TEXT);
CREATE TABLE IF NOT EXISTS "notification" ("id" TEXT PRIMARY KEY, "todo" TEXT, "fires_at" TEXT);
"#;

/// What the agenda looks up quickly: the events near a range, the repeating ones, and who each is for and its
/// changed occurrences (a month with a few thousand events among tens of thousands takes a scan of the table
/// for each event without them); and, for a calendar another device took over, its `event_source` rows by
/// their calendar and by their event. Item histories are looked up by their owning entity.
const PAGE_INDEXES: &str = r#"
CREATE INDEX IF NOT EXISTS "service_entity" ON "service" ("entity", "id");
CREATE INDEX IF NOT EXISTS "event_starts" ON "event" ("starts");
CREATE INDEX IF NOT EXISTS "event_repeats" ON "event" ("repeats");
CREATE INDEX IF NOT EXISTS "event_for_event" ON "event_for" ("event");
CREATE INDEX IF NOT EXISTS "event_change_event" ON "event_change" ("event");
CREATE INDEX IF NOT EXISTS "event_source_event" ON "event_source" ("event");
CREATE INDEX IF NOT EXISTS "change_source_calendar" ON "change" ("value") WHERE "table" = 'event_source' AND "column" = 'calendar';
"#;

/// Checks that an existing store on disk was not written by a newer schema or rules version, BEFORE any DDL,
/// backfill, or rights migration writes a single byte to the database.
pub(crate) fn check_stored_versions(
    conn: &Connection,
    rules_version: u32,
) -> crate::error::Result<i64> {
    let stored_schema: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if stored_schema > SCHEMA_VERSION {
        return Err(crate::error::CoreError::SchemaTooNew {
            stored: stored_schema,
            build: SCHEMA_VERSION,
        });
    }
    let has_state_table: bool = conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "sqlite_master" WHERE "type" = 'table' AND "name" = 'device_state')"#,
        [],
        |r| r.get(0),
    )?;
    if has_state_table {
        let stored_rules: Option<i64> = conn
            .query_row(
                r#"SELECT "rules_version" FROM "device_state" WHERE "one" = 1"#,
                [],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| {
                if e == rusqlite::Error::QueryReturnedNoRows {
                    Ok(None)
                } else {
                    Err(e)
                }
            })?;
        if let Some(stored) = stored_rules {
            let stored = u32::try_from(stored).unwrap_or(u32::MAX);
            if !homefellow_protocol::rules_cover(rules_version, stored) {
                return Err(crate::error::CoreError::RulesVersionLower {
                    stored,
                    build: rules_version,
                });
            }
        }
    }
    Ok(stored_schema)
}

/// Atomically creates any missing tables, backfills newly added shared tables from `change`, and stamps
/// `PRAGMA user_version = SCHEMA_VERSION` inside one SQLite transaction so a crash mid-upgrade can never leave
/// newly added tables permanently empty.
pub(crate) fn ensure_schema(conn: &Connection, rules: u32) -> crate::error::Result<()> {
    upgrade(conn, rules, |_| {})
}

fn upgrade(conn: &Connection, rules: u32, checkpoint: impl Fn(&str)) -> crate::error::Result<()> {
    let tx = conn.unchecked_transaction()?;
    // Another process could have upgraded between our initial check and
    // acquiring the write lock. Check the snapshot we are about to change.
    let previous = check_stored_versions(&tx, rules)?;
    let made = missing_tables(&tx)?;
    create_tables(&tx)?;
    checkpoint("tables");
    // An existing projection may predate the column used by an index.
    add_new_columns(&tx)?;
    checkpoint("columns");
    tx.execute_batch(PAGE_INDEXES)?;
    checkpoint("indexes");
    fill_new_tables(&tx, &made)?;
    checkpoint("backfill");
    if previous < 5 {
        crate::ask::ownership::upgrade(&tx)?;
    }
    checkpoint("personal");
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    checkpoint("version");
    tx.commit()?;
    Ok(())
}

/// Creates every table, shared and local, if it isn't there yet.
pub(crate) fn create_tables(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(FIXED)?;
    for t in TABLES {
        // Columns carry no SQLite type, so a value from elsewhere is kept exactly as it came (no affinity).
        let mut cols = vec![format!("{} TEXT PRIMARY KEY", q(t.key()))];
        cols.extend(t.columns.iter().map(|c| q(c.name)));
        conn.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {} ({});",
            q(t.name),
            cols.join(", ")
        ))?;
    }
    Ok(())
}

/// A store made by an earlier build lacks the columns added since (the calendar's notes on `event`): each is
/// added, and every row with a line for one is worked out again from the record, which kept those lines all
/// along (`apply::materialize`: lines without a column stay in `winner` and `change`). The winner is worked
/// out afresh too, since this build's rules for a line it now knows may differ (a calendar line).
fn add_new_columns(conn: &rusqlite::Transaction<'_>) -> crate::error::Result<()> {
    for t in TABLES {
        let have: Vec<String> = conn
            .prepare(&format!("PRAGMA table_info({})", q(t.name)))?
            .query_map([], |r| r.get(1))?
            .collect::<rusqlite::Result<_>>()?;
        let added: Vec<&str> = t
            .columns
            .iter()
            .map(|c| c.name)
            .filter(|n| !have.iter().any(|h| h == n))
            .collect();
        if added.is_empty() {
            continue;
        }
        for n in &added {
            conn.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {};", q(t.name), q(n)))?;
        }
        let mut rows: Vec<String> = Vec::new();
        for n in &added {
            let mut stmt = conn.prepare(
                r#"SELECT DISTINCT "row" FROM "change" WHERE "table" = ?1 AND "column" = ?2"#,
            )?;
            let found: Vec<String> = stmt
                .query_map([t.name, n], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for row in found {
                let key = (t.name.to_owned(), row.clone(), (*n).to_owned());
                crate::apply::recompute_line(conn, &key)?;
                rows.push(row);
            }
        }
        rows.sort();
        rows.dedup();
        for row in rows {
            crate::apply::materialize(conn, t.name, &row)?;
        }
    }
    Ok(())
}

/// The shared tables this store doesn't have yet: an earlier build's lacks those added since (lists, chores and
/// family screens). Asked before the tables are made.
pub(crate) fn missing_tables(conn: &Connection) -> rusqlite::Result<Vec<&'static str>> {
    let mut out = Vec::new();
    for t in TABLES {
        let have: bool = conn.query_row(r#"SELECT EXISTS (SELECT 1 FROM "sqlite_master" WHERE "type" = 'table' AND "name" = ?1)"#, [t.name], |r| r.get(0))?;
        if !have {
            out.push(t.name);
        }
    }
    Ok(out)
}

/// Fills tables just made in a store an earlier build wrote: that build kept their lines in its record (`winner`
/// and `change`) with nowhere to show them, so each row with a line is worked out again from it. Runs inside the
/// caller's transaction (`ensure_schema`).
pub(crate) fn fill_new_tables(
    conn: &Connection,
    made: &[&'static str],
) -> crate::error::Result<()> {
    // A store being made for the first time has no record yet, and nothing to fill.
    let any: bool = conn.query_row(r#"SELECT EXISTS (SELECT 1 FROM "change")"#, [], |r| {
        r.get(0)
    })?;
    if made.is_empty() || !any {
        return Ok(());
    }
    let mut rows = std::collections::BTreeSet::new();
    for t in made {
        let lines: Vec<(String, String)> = conn
            .prepare(r#"SELECT DISTINCT "row", "column" FROM "change" WHERE "table" = ?1"#)?
            .query_map([t], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (row, column) in lines {
            crate::apply::recompute_line(conn, &((*t).to_owned(), row.clone(), column))?;
            rows.insert(((*t).to_owned(), row));
        }
    }
    crate::apply::materialize_all(conn, rows)?;
    Ok(())
}

/// The local setting saying which version of the rules for who may set what (`rights`) this store's winners were
/// worked out under.
const RIGHTS_SETTING: &str = "core.rights_version";
/// This build's: 2 added `shown_as`, `event_change` rows and `device` rows to what `rights` governs; 3 and 4 a
/// device's `kind`, governed and then dropped (whether a device is shared is in `device_settings`); 5 a device's
/// `type`, set only by the device itself.
const RIGHTS_VERSION: &str = "5";

/// A store whose winners were worked out under earlier rules for who may set what has those lines worked out
/// again from its record, so it holds what a rebuild of its record by this build would.
pub(crate) fn rework_rights(conn: &Connection) -> crate::error::Result<()> {
    let have: Option<String> = conn
        .query_row(
            r#"SELECT "value" FROM "setting" WHERE "name" = ?1"#,
            [RIGHTS_SETTING],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| {
            if e == rusqlite::Error::QueryReturnedNoRows {
                Ok(None)
            } else {
                Err(e)
            }
        })?;
    if have.as_deref() == Some(RIGHTS_VERSION) {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    let lines: Vec<(String, String, String)> = tx
        .prepare(
            r#"SELECT DISTINCT "table", "row", "column" FROM "change"
               WHERE ("table" = 'calendar' AND "column" = 'shown_as') OR "table" IN ('event_change', 'device')"#,
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut rows = std::collections::BTreeSet::new();
    for (t, r, c) in lines {
        crate::apply::recompute_line(&tx, &(t.clone(), r.clone(), c))?;
        rows.insert((t, r));
    }
    crate::apply::materialize_all(&tx, rows)?;
    tx.execute(
        r#"INSERT OR REPLACE INTO "setting" ("name", "value") VALUES (?1, ?2)"#,
        [RIGHTS_SETTING, RIGHTS_VERSION],
    )?;
    tx.commit()?;
    Ok(())
}

/// A value as it goes into a cell.
pub(crate) fn to_sql(v: &Value) -> SqlValue {
    match v {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
        Value::Number(n) => SqlValue::Integer(*n),
        Value::Text(s) => SqlValue::Text(s.clone()),
        // Groups are split into their members before they reach a cell; this keeps any other object whole.
        Value::Group(_) => SqlValue::Text(serde_json::to_string(v).unwrap_or_default()),
    }
}

/// SQLite may reprepare a statement on its first step after another
/// connection changes a projection. Only the stepped row knows its shape.
pub(crate) fn read_cells(row: &rusqlite::Row<'_>) -> rusqlite::Result<Vec<Value>> {
    (0..row.as_ref().column_count())
        .map(|i| Ok(from_sql(None, row.get_ref(i)?)))
        .collect()
}

/// A cell read back as a value, using the column's type to tell yes/no from a number.
pub(crate) fn from_sql(ty: Option<ColumnType>, v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) if ty == Some(ColumnType::YesNo) && (i == 0 || i == 1) => {
            Value::Bool(i == 1)
        }
        ValueRef::Integer(i) => Value::Number(i),
        ValueRef::Real(r) => Value::Text(r.to_string()),
        ValueRef::Text(t) => Value::Text(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Value::Text(String::from_utf8_lossy(b).into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_readers_follow_the_result_shape_after_sqlite_reprepares() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("riveras.sqlite");
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/v1.0-baseline.sqlite"
            ),
            &path,
        )
        .unwrap();
        let store = crate::Store::open(&path, Default::default()).unwrap();
        let other = Connection::open(&path).unwrap();
        const READ: &str = "SELECT * FROM todo ORDER BY id";
        let before = store.query(READ, &[]).unwrap();
        assert_eq!(store.query_rows(READ, &[]).unwrap(), before);
        let tasks = store.rows("todo", false).unwrap();
        assert!(!tasks.is_empty());
        // Reprepare SELECT * on both connections without touching a
        // single saved cell. Check the very first read after each change.
        other
            .execute_batch("ALTER TABLE todo ADD COLUMN extra AS ('present') VIRTUAL")
            .unwrap();
        let extended = store.query(READ, &[]).unwrap();
        assert_eq!(extended[0].last(), Some(&Value::text("present")));
        let with_names = store.rows("todo", false).unwrap();
        assert_eq!(with_names[0].get("extra"), &Value::text("present"));
        assert_eq!(store.query_rows(READ, &[]).unwrap(), extended);
        other
            .execute_batch("ALTER TABLE todo DROP COLUMN extra")
            .unwrap();
        assert_eq!(store.query(READ, &[]).unwrap(), before);
        assert_eq!(store.rows("todo", false).unwrap(), tasks);
        assert_eq!(store.query_rows(READ, &[]).unwrap(), before);
    }

    #[test]
    fn a_peer_upgrading_before_our_write_lock_cannot_be_downgraded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("riveras.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let rules = homefellow_protocol::RULES_VERSION;
        check_stored_versions(&conn, rules).unwrap();
        crate::configure_local_database(&mut conn).unwrap();

        let peer = Connection::open(&path).unwrap();
        let future = SCHEMA_VERSION + 1;
        peer.pragma_update(None, "user_version", future).unwrap();
        assert!(matches!(
            ensure_schema(&conn, rules),
            Err(crate::CoreError::SchemaTooNew { stored, .. }) if stored == future
        ));
        assert_eq!(
            peer.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                .unwrap(),
            future
        );
        assert!(!conn.table_exists(None, "device_state").unwrap());
    }

    #[test]
    fn upgrade_survives_process_exit_at_each_boundary() {
        const CHILD: &str = "HF_TEST_MIGRATION_STOP";
        if let Ok(stop) = std::env::var(CHILD) {
            let conn = Connection::open("trial.sqlite").unwrap();
            upgrade(&conn, homefellow_protocol::RULES_VERSION, |stage| {
                if stop == stage {
                    // Skip drop and SQLite connection cleanup.
                    std::process::exit(88);
                }
            })
            .unwrap();
            panic!("missed checkpoint");
        }
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/v1.0-baseline.sqlite"
        );
        for stage in [
            "tables", "columns", "indexes", "backfill", "personal", "version",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("trial.sqlite");
            std::fs::copy(fixture, &path).unwrap();
            Connection::open(&path).unwrap().execute_batch(
                "PRAGMA journal_mode=WAL; DROP TABLE list_item; ALTER TABLE todo DROP COLUMN title;"
            ).unwrap();
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "sql::tests::upgrade_survives_process_exit_at_each_boundary",
                ])
                .current_dir(dir.path())
                .env(CHILD, stage)
                .status()
                .unwrap();
            assert_eq!(child.code(), Some(88), "{stage}");
            let conn = Connection::open(&path).unwrap();
            assert_eq!(
                conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
                    .unwrap(),
                1
            );
            assert!(!conn.table_exists(None, "list_item").unwrap());
            for _ in 0..2 {
                ensure_schema(&conn, homefellow_protocol::RULES_VERSION).unwrap();
                let rows: i64 = conn
                    .query_row("SELECT count(*) FROM list_item", [], |r| r.get(0))
                    .unwrap();
                let task: String = conn
                    .query_row("SELECT title FROM todo", [], |r| r.get(0))
                    .unwrap();
                assert_eq!(rows, 2);
                assert_eq!(task, "Renew library card");
            }
        }
    }
}
