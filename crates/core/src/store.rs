//! Opening the store, the device's own state, and reading.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{
    params, Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior,
};

use homefellow_protocol::{
    Audience, Change, Clock, Column, DetailsKey, DeviceId, Entry, EntryId, Hlc, Kind, Line, Moment,
    RowId, Value, RULES_VERSION,
};

use crate::error::{CoreError, Result};
use crate::schema::{self, ColumnType};
use crate::sql::{from_sql, q, to_sql};

/// Where "now" comes from. Tests hand in a clock they control.
pub type Now = Arc<dyn Fn() -> Moment + Send + Sync>;

/// How to open a store.
#[derive(Clone)]
pub struct StoreOptions {
    /// The version of the rules this build knows. An entry needing more is held, not applied.
    pub rules_version: u32,
    /// The device's clock.
    pub now: Now,
}

impl Default for StoreOptions {
    fn default() -> Self {
        StoreOptions {
            rules_version: RULES_VERSION,
            now: Arc::new(Moment::now),
        }
    }
}

impl std::fmt::Debug for StoreOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoreOptions")
            .field("rules_version", &self.rules_version)
            .finish_non_exhaustive()
    }
}

/// How far a transaction has got, so a test can make it fail there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailAt {
    /// The entry and its changes are recorded; the tables aren't updated yet.
    AfterRecord,
    /// Everything is done; the transaction is about to commit.
    BeforeCommit,
}

/// A place a test makes a transaction fail, to show it leaves everything or nothing.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailPoint {
    Save(FailAt),
    Receive(FailAt),
}

#[cfg(test)]
pub(crate) fn check_fail(fail: Option<FailPoint>, here: FailPoint) -> Result<()> {
    if fail == Some(here) {
        Err(CoreError::Injected)
    } else {
        Ok(())
    }
}

/// The household's database on one device: one SQLite file in WAL mode.
pub struct Store {
    pub(crate) conn: Connection,
    pub(crate) expected_access: Option<crate::DeviceAccess>,
    /// A second connection, opened read-only, for the app's own queries.
    reader: Connection,
    pub(crate) path: PathBuf,
    pub(crate) now: Now,
    /// Set while a read is answered for someone outside the household (the hub's MCP server): private to-dos,
    /// notes and lists are left out, as on a family screen. See [`Store::lookup_without_private`].
    pub(crate) hide_private: std::cell::Cell<bool>,
    /// Set while committing an Ask-proposed change so `save_kind` stamps `actor: Some("ask")` alongside
    /// the confirming person's `by`, preserving both provenance and native `Store::undo_with`.
    pub(crate) ask_actor: std::cell::Cell<bool>,
    #[cfg(test)]
    pub(crate) fail: Option<FailPoint>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// What the device keeps about itself, in `device_state`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DeviceState {
    pub device: DeviceId,
    pub hlc: Hlc,
    pub count: u64,
    pub rules_version: u32,
}

pub(crate) fn load_state(conn: &Connection) -> Result<DeviceState> {
    let (device, time, counter, count, rules): (String, i64, i64, i64, i64) = conn.query_row(
        r#"SELECT "device", "clock_time", "clock_counter", "count", "rules_version" FROM "device_state""#,
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    let corrupt = || {
        CoreError::Protocol(homefellow_protocol::Error::Format(
            "device_state is damaged".into(),
        ))
    };
    Ok(DeviceState {
        device: DeviceId::parse(&device)?,
        hlc: Hlc::from_parts(
            u64::try_from(time).map_err(|_| corrupt())?,
            u16::try_from(counter).map_err(|_| corrupt())?,
        )?,
        count: u64::try_from(count).map_err(|_| corrupt())?,
        rules_version: u32::try_from(rules).map_err(|_| corrupt())?,
    })
}

pub(crate) fn save_state(conn: &Connection, s: &DeviceState) -> Result<()> {
    conn.execute(
        r#"UPDATE "device_state" SET "clock_time" = ?1, "clock_counter" = ?2, "count" = ?3, "rules_version" = ?4"#,
        // Clock times fit 48 bits and counts stay far below i64's range, so these never wrap.
        params![s.hlc.time() as i64, s.hlc.counter() as i64, s.count as i64, s.rules_version as i64],
    )?;
    Ok(())
}

/// One row of a shared table, as read.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Its id (for a detail table, its entity's).
    pub id: String,
    /// Every column but the id and `details`, a group's members each under its own name. Empty is `Null`.
    pub values: BTreeMap<String, Value>,
    /// Its `details` entries, for a table that has them.
    pub details: Vec<DetailEntry>,
}

impl Row {
    /// A column's value; `Null` if empty or not a column.
    pub fn get(&self, column: &str) -> &Value {
        self.values.get(column).unwrap_or(&Value::Null)
    }
    /// A `details` entry's value, by its key as written after `details/`.
    pub fn detail(&self, key: &str) -> Option<&Value> {
        self.details
            .iter()
            .find(|d| d.key.to_text() == key)
            .map(|d| &d.value)
    }
}

/// One entry in an entity's `details`.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailEntry {
    /// Its key.
    pub key: DetailsKey,
    /// What a typed entry is shown as; `None` for a free-form one (its name is the key) or one this version
    /// doesn't know.
    pub label: Option<&'static str>,
    /// Its value.
    pub value: Value,
    /// Whether it fits the entity's kind as it is now. One that doesn't is kept and not shown, and reappears if
    /// the kind is put back.
    pub fits: bool,
}

/// Where one change to a line stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It's the one shown.
    Winning,
    /// It stands, and a later or higher-ranked change wins.
    Lost,
    /// An undo that counts took its entry back.
    TakenBack,
    /// Its entry's clock didn't rise above its device's previous entry, so it can never win.
    Ignored,
    /// An earlier entry from its device hasn't arrived yet.
    Waiting,
}

/// One change in the history of a line.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryItem {
    /// The entry that made it.
    pub entry: EntryId,
    /// How it came about.
    pub kind: Kind,
    /// The person.
    pub by: Option<RowId>,
    /// What did it, when not a person directly.
    pub actor: Option<String>,
    /// Where it was made.
    pub device: DeviceId,
    /// When, by that device's clock.
    pub at: Moment,
    /// Its clock.
    pub clock: Clock,
    /// The value it set.
    pub value: Value,
    /// Where it stands.
    pub standing: Standing,
}

/// How far this device has the entries of another device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceProgress {
    /// Every entry from 1 to this one is here.
    pub in_order: u64,
    /// The highest number held. Above `in_order`, something is missing.
    pub highest: u64,
}

fn corrupt(what: &str) -> CoreError {
    CoreError::Protocol(homefellow_protocol::Error::Format(format!(
        "stored {what} is damaged"
    )))
}

pub(crate) fn opt_text<T>(
    s: Option<String>,
    parse: impl Fn(&str) -> Result<T, homefellow_protocol::Error>,
) -> Result<Option<T>> {
    s.map(|s| parse(&s)).transpose().map_err(CoreError::from)
}

/// Reads one entry back from `log` and `change`, exactly as it was made or received.
pub(crate) fn load_entry(conn: &Connection, id: &EntryId) -> Result<Option<Entry>> {
    type LogRow = (
        String,
        Option<String>,
        Option<String>,
        String,
        i64,
        String,
        String,
        Option<String>,
        i64,
        String,
        i64,
    );
    let row: Option<LogRow> = conn
        .query_row(
            r#"SELECT "kind", "by", "actor", "device", "number", "at", "clock", "undoes", "needs", "audience", "rank"
               FROM "log" WHERE "id" = ?1"#,
            [id.to_text()],
            |r| {
                Ok((
                    r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?,
                    r.get(9)?, r.get(10)?,
                ))
            },
        )
        .optional()?;
    let Some((kind, by, actor, device, number, at, clock, undoes, needs, audience, rank)) = row
    else {
        return Ok(None);
    };
    let mut stmt = conn.prepare_cached(
        r#"SELECT "table", "row", "column", "value" FROM "change" WHERE "log" = ?1 ORDER BY "seq""#,
    )?;
    let changes = stmt
        .query_map([id.to_text()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .map(|r| {
            let (t, row, col, value) = r?;
            let line = Line::new(&t, RowId::parse(&row)?, Column::parse(&col)?)?;
            Ok(Change {
                line,
                value: Value::parse(&value)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(Entry {
        id: *id,
        kind: Kind::from_word(&kind),
        by: opt_text(by, RowId::parse)?,
        actor,
        device: DeviceId::parse(&device)?,
        number: u64::try_from(number).map_err(|_| corrupt("number"))?,
        at: Moment::parse(&at)?,
        clock: Clock::parse(&clock)?,
        undoes: opt_text(undoes, EntryId::parse)?,
        needs: u32::try_from(needs).map_err(|_| corrupt("needs"))?,
        audience: Audience::from_word(&audience),
        rank,
        changes,
    }))
}

/// Configure the household and delivery databases alike, after the version
/// guard. Two first opens must not race the switch into WAL mode. This small
/// lock is only for a pragma, never for schema changes or running commands.
pub fn configure_local_database(conn: &mut Connection) -> rusqlite::Result<()> {
    static WAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    {
        let _opening = WAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        conn.pragma_update(None, "journal_mode", "WAL")?;
    }
    // A local commit must survive before its receipt or bundle can leave.
    conn.pragma_update(None, "synchronous", "FULL")?;
    // Request the writer before taking any snapshot a write depends on.
    // Upgrading a deferred snapshot after a competing commit bypasses
    // SQLite's busy timeout. Read snapshots request Deferred explicitly.
    conn.set_transaction_behavior(TransactionBehavior::Immediate);
    Ok(())
}

fn existing_wal(path: &Path) -> bool {
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    Path::new(&wal).try_exists().unwrap_or(true)
}

/// Check the household before opening a separate delivery journal. Even a
/// refused connection can checkpoint a previous writer's WAL when it closes.
/// The eventual writer must still check its own snapshot in `Store::open`.
pub fn check_existing_household(path: &Path, rules: u32) -> Result<()> {
    if matches!(path.try_exists(), Ok(false)) {
        return Ok(());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let probe = Connection::open_with_flags(path, flags)?;
    probe.pragma_update(None, "query_only", true)?;
    if existing_wal(path) {
        // A cold WAL can be inspected without rebuilding its shared index.
        // Never wait for exclusive access or use it on the actual writer.
        probe.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )?;
        probe.busy_timeout(std::time::Duration::ZERO)?;
        probe.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
        match crate::sql::check_stored_versions(&probe, rules) {
            Err(CoreError::Sql(e))
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {}
            result => return result.map(|_| ()),
        }
        drop(probe);
        // Another copy is already using the shared WAL. Join as a reader.
        let reader = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        return crate::sql::check_stored_versions(&reader, rules).map(|_| ());
    }
    crate::sql::check_stored_versions(&probe, rules).map(|_| ())
}

impl Store {
    // Pages, revisions and multi-pass copy exports must see one SQLite snapshot.
    // Nested reads reuse the outer scope.
    pub(crate) fn household_snapshot(&self) -> Result<Option<rusqlite::Transaction<'_>>> {
        Ok(if self.conn.is_autocommit() {
            Some(Transaction::new_unchecked(
                &self.conn,
                TransactionBehavior::Deferred,
            )?)
        } else {
            None
        })
    }

    /// Opens the store at `path`, making it and this device's id the first time. A build that knows newer rules
    /// than the store was last opened with applies whatever was held and is now understood.
    pub fn open(path: impl AsRef<Path>, options: StoreOptions) -> Result<Store> {
        let path = path.as_ref().to_path_buf();
        let mut conn = Connection::open(&path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // Recheck on this connection before making any changes. A writer
        // can commit a higher version between a preliminary check and open.
        let keep_wal = existing_wal(&path);
        let preserve = rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE;
        if keep_wal {
            conn.set_db_config(preserve, true)?;
        }
        crate::sql::check_stored_versions(&conn, options.rules_version)?;
        configure_local_database(&mut conn)?;
        crate::sql::ensure_schema(&conn, options.rules_version)?;
        if keep_wal {
            conn.set_db_config(preserve, false)?;
        }
        crate::sql::rework_rights(&conn)?;
        let has_state: bool =
            conn.query_row(r#"SELECT EXISTS (SELECT 1 FROM "device_state")"#, [], |r| {
                r.get(0)
            })?;
        if !has_state {
            conn.execute(
                r#"INSERT INTO "device_state" ("one", "device", "clock_time", "clock_counter", "count", "rules_version")
                   VALUES (1, ?1, 0, 0, 0, ?2) ON CONFLICT ("one") DO NOTHING"#,
                params![DeviceId::random().to_text(), options.rules_version as i64],
            )?;
        }
        let reader = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        reader.pragma_update(None, "query_only", true)?;
        let mut store = Store {
            conn,
            expected_access: None,
            reader,
            path,
            now: options.now,
            hide_private: std::cell::Cell::new(false),
            ask_actor: std::cell::Cell::new(false),
            #[cfg(test)]
            fail: None,
        };
        let stored = load_state(&store.conn)?.rules_version;
        if stored > options.rules_version {
            return Err(CoreError::RulesVersionLower {
                stored,
                build: options.rules_version,
            });
        }
        if stored < options.rules_version {
            store.upgrade(options.rules_version)?;
        }
        Ok(store)
    }

    /// This device's id, made the first time the store was opened.
    pub fn device_id(&self) -> Result<DeviceId> {
        Ok(load_state(&self.conn)?.device)
    }

    /// The version of the rules this store applies.
    pub fn rules_version(&self) -> Result<u32> {
        Ok(load_state(&self.conn)?.rules_version)
    }

    /// The clock's two numbers and how many entries this device has made.
    pub fn clock_state(&self) -> Result<(Hlc, u64)> {
        let s = load_state(&self.conn)?;
        Ok((s.hlc, s.count))
    }

    /// The same device clock used by saves, including a simulator's offset.
    pub fn now(&self) -> Moment {
        (self.now)()
    }

    /// The rows of a shared table that are there, leaving out gone ones unless `include_gone`.
    pub fn rows(&self, table: &str, include_gone: bool) -> Result<Vec<Row>> {
        let desc = schema::table(table).ok_or_else(|| CoreError::UnknownTable(table.into()))?;
        let filter = if include_gone || desc.gone_line().is_none() {
            ""
        } else {
            r#" WHERE "gone" IS NOT 1"#
        };
        let sql = format!(
            "SELECT * FROM {}{filter} ORDER BY {}",
            q(desc.name),
            q(desc.key())
        );
        self.read_rows(desc, &sql, &[])
    }

    /// One row by id, if it's there. A gone row can still be opened.
    pub fn row(&self, table: &str, id: &RowId) -> Result<Option<Row>> {
        let desc = schema::table(table).ok_or_else(|| CoreError::UnknownTable(table.into()))?;
        let sql = format!(
            "SELECT * FROM {} WHERE {} = ?1",
            q(desc.name),
            q(desc.key())
        );
        Ok(self.read_rows(desc, &sql, &[id.to_text()])?.pop())
    }

    fn read_rows(
        &self,
        desc: &'static schema::TableDesc,
        sql: &str,
        args: &[String],
    ) -> Result<Vec<Row>> {
        let mut stmt = self.conn.prepare(sql)?;
        let mut names: Option<Vec<String>> = None;
        let raw = stmt
            .query_map(rusqlite::params_from_iter(args), |r| {
                // Wait until SQLite has stepped the statement, just as in read_cells.
                let names = names
                    .get_or_insert_with(|| r.as_ref().column_names().map(str::to_owned).collect());
                let mut id = String::new();
                let mut values = BTreeMap::new();
                let mut details = None;
                for (i, name) in names.iter().enumerate() {
                    let cell = r.get_ref(i)?;
                    if name == desc.key() {
                        id = from_sql(None, cell)
                            .as_text()
                            .unwrap_or_default()
                            .to_owned();
                        continue;
                    }
                    let ty = desc.column(name).map(|c| c.ty);
                    if ty == Some(ColumnType::Details) {
                        details = from_sql(None, cell).as_text().map(str::to_owned);
                    } else {
                        values.insert(name.clone(), from_sql(ty, cell));
                    }
                }
                Ok((id, values, details))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        raw.into_iter()
            .map(|(id, values, details)| {
                let details = match details {
                    Some(doc) => self.details_of(&id, &doc)?,
                    None => Vec::new(),
                };
                Ok(Row {
                    id,
                    values,
                    details,
                })
            })
            .collect()
    }

    /// The named entries of a `details` document, with whether each fits the entity's kind now.
    fn details_of(&self, id: &str, doc: &str) -> Result<Vec<DetailEntry>> {
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(doc)
        else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for (key, value) in map {
            let (Ok(key), Ok(value)) = (DetailsKey::parse(&key), Value::parse(&value.to_string()))
            else {
                continue;
            };
            let (label, fits) = match &key {
                DetailsKey::Core(word) => match schema::detail(word.as_str()) {
                    Some(d) => (Some(d.label), self.kind_fits(id, d)?),
                    None => (None, true),
                },
                _ => (None, true),
            };
            out.push(DetailEntry {
                key,
                label,
                value,
                fits,
            });
        }
        Ok(out)
    }

    fn kind_fits(&self, id: &str, d: &schema::DetailDesc) -> Result<bool> {
        let kind: Option<Option<String>> = self
            .conn
            .query_row(
                &format!(
                    r#"SELECT {} FROM {} WHERE "entity" = ?1"#,
                    q(d.kind_column()),
                    q(d.table)
                ),
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let ty: Option<Option<String>> = self
            .conn
            .query_row(
                r#"SELECT "type" FROM "entity" WHERE "id" = ?1"#,
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let type_fits = ty.flatten().is_none_or(|t| t == d.table);
        // A kind nobody has said yet doesn't hide anything.
        let kind_fits = kind.flatten().is_none_or(|k| d.kinds.contains(&k.as_str()));
        Ok(type_fits && kind_fits)
    }

    /// Every change ever made to a line, oldest first by the clock they're compared by, with where each stands.
    /// Entries held because they need newer rules aren't read yet, so aren't here.
    pub fn history(&self, line: &Line) -> Result<Vec<HistoryItem>> {
        let winner: Option<String> = self
            .conn
            .query_row(
                r#"SELECT "log" FROM "winner" WHERE "table" = ?1 AND "row" = ?2 AND "column" = ?3"#,
                params![line.table(), line.row().to_text(), line.column().to_text()],
                |r| r.get(0),
            )
            .optional()?;
        let mut stmt = self.conn.prepare(
            r#"SELECT c."log", c."value", s."state", s."stamp", EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")
               FROM "change" c JOIN "entry_state" s ON s."log" = c."log"
               WHERE c."table" = ?1 AND c."row" = ?2 AND c."column" = ?3"#,
        )?;
        let rows = stmt
            .query_map(
                params![line.table(), line.row().to_text(), line.column().to_text()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, bool>(4)?,
                    ))
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut items = Vec::new();
        for (log, value, state, stamp, taken) in rows {
            let id = EntryId::parse(&log)?;
            let e = load_entry(&self.conn, &id)?.ok_or_else(|| corrupt("change"))?;
            let standing = match state.as_str() {
                "waiting" => Standing::Waiting,
                "ignored" => Standing::Ignored,
                _ if taken => Standing::TakenBack,
                _ if winner.as_deref() == Some(log.as_str()) => Standing::Winning,
                _ => Standing::Lost,
            };
            let stamp = stamp.map(Moment::from_millis).transpose()?;
            items.push((
                e.clock.effective(stamp),
                HistoryItem {
                    entry: id,
                    kind: e.kind,
                    by: e.by,
                    actor: e.actor,
                    device: e.device,
                    at: e.at,
                    clock: e.clock,
                    value: Value::parse(&value)?,
                    standing,
                },
            ));
        }
        items.sort_by_key(|i| i.0);
        Ok(items.into_iter().map(|(_, i)| i).collect())
    }

    /// One entry this device holds and understands, as it was made or received.
    pub fn entry(&self, id: &EntryId) -> Result<Option<Entry>> {
        load_entry(&self.conn, id)
    }

    /// A read-only SQL query for the app, run on a connection opened read-only. Only one statement, starting
    /// with `SELECT`, `WITH` or `VALUES`, that SQLite reports as read-only, is accepted; anything else (`BEGIN`,
    /// `ATTACH`, a `PRAGMA`, several statements) is refused. Values come back as JSON-like values.
    pub fn query(&self, sql: &str, args: &[Value]) -> Result<Vec<Vec<Value>>> {
        let first = first_word(sql).to_ascii_uppercase();
        if !matches!(first.as_str(), "SELECT" | "WITH" | "VALUES") {
            return Err(CoreError::NotReadOnly);
        }
        let mut stmt = match self.reader.prepare(sql) {
            Err(rusqlite::Error::MultipleStatement) => return Err(CoreError::NotOneStatement),
            other => other?,
        };
        if !stmt.readonly() {
            return Err(CoreError::NotReadOnly);
        }
        let rows = stmt
            .query_map(
                rusqlite::params_from_iter(args.iter().map(to_sql)),
                crate::sql::read_cells,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// A value kept on this device only, by name (the `setting` table). For package F's state between sessions.
    pub fn local_get(&self, name: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                r#"SELECT "value" FROM "setting" WHERE "name" = ?1"#,
                [name],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Keeps a value on this device only.
    pub fn local_set(&mut self, name: &str, value: &str) -> Result<()> {
        self.conn.execute(
            r#"INSERT INTO "setting" ("name", "value") VALUES (?1, ?2)
               ON CONFLICT ("name") DO UPDATE SET "value" = excluded."value""#,
            [name, value],
        )?;
        Ok(())
    }

    /// Forgets a value kept on this device only.
    pub fn local_remove(&mut self, name: &str) -> Result<()> {
        self.conn
            .execute(r#"DELETE FROM "setting" WHERE "name" = ?1"#, [name])?;
        Ok(())
    }
}

/// The first word of some SQL, after spaces and comments.
fn first_word(sql: &str) -> &str {
    let mut rest = sql;
    loop {
        rest = rest.trim_start();
        if let Some(r) = rest.strip_prefix("--") {
            rest = r.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(r) = rest.strip_prefix("/*") {
            rest = r.split_once("*/").map_or("", |(_, after)| after);
        } else {
            break;
        }
    }
    let end = rest
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    &rest[..end]
}
