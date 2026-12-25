//! The mailbox's storage over one household's Durable Object: its SQLite database for everything but files'
//! bytes, which are in R2. The rules in crates/mailbox run over [`DoTx`] exactly as they run over SQLite on the
//! plain server, inside [`transact`], which is the Durable Object's own `transactionSync`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};

use homefellow_mailbox::{
    FileMeta, HouseholdState, ItemHead, NonceState, Page, QueueState, StorageError, StoreResult,
    StoredBundle, StoredCopy, StoredInvite, StoredItem, Tx,
};
use homefellow_protocol::keys::{FileAddress, SealedHouseholdKey, TicketHash};
use homefellow_protocol::mailbox::{Delivery, DeliveryItem, SealedFile};
use homefellow_protocol::{DeviceId, HouseholdId, MailboxError, Moment};
use js_sys::{Function, Reflect};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wasm_bindgen::closure::ScopedClosure;
use wasm_bindgen::{JsCast, JsValue};
use worker::{SqlStorage, SqlStorageValue, State};

/// One household's tables as they were first made, before the queue. Like the plain server's, without a household
/// column: the object is the household. They're made only in the transaction of a start that succeeds, so a
/// request for a household that doesn't exist leaves nothing behind; [`MIGRATIONS`] then bring them up to date.
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS household (id TEXT PRIMARY KEY, state TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS item (
    number INTEGER PRIMARY KEY,
    size INTEGER NOT NULL,
    device TEXT,
    first INTEGER,
    fingerprint TEXT,
    delivery TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS item_bundle ON item (device, first);
CREATE TABLE IF NOT EXISTS invite (ticket TEXT PRIMARY KEY, invite TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sealed_key (seq INTEGER PRIMARY KEY AUTOINCREMENT, device TEXT NOT NULL, key TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS sealed_key_device ON sealed_key (device);
CREATE TABLE IF NOT EXISTS file (
    address TEXT PRIMARY KEY,
    key_number INTEGER NOT NULL,
    size INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    object TEXT NOT NULL
);
-- A file's bytes put in R2 under this name and not yet recorded, since when (ms, the platform's clock).
CREATE TABLE IF NOT EXISTS pending (object TEXT PRIMARY KEY, since INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS wake (device TEXT PRIMARY KEY, address TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS nonce (device TEXT PRIMARY KEY, state TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS counter (name TEXT PRIMARY KEY, value INTEGER NOT NULL);
";

/// Each step after [`SCHEMA`], in order; the `meta` table's `schema` row says how many a household's database has
/// had. A step runs in one transaction with that row's change.
pub const MIGRATIONS: [&str; 2] = [
    // The queue (formats sections 14 to 18). A file from before has no arrival or holders, which the rules read
    // as received when they first look at it and held by nobody.
    "
ALTER TABLE file ADD COLUMN received INTEGER;
ALTER TABLE file ADD COLUMN holders TEXT NOT NULL DEFAULT '[]';
ALTER TABLE file ADD COLUMN all_since INTEGER;
ALTER TABLE file ADD COLUMN clock INTEGER;
CREATE TABLE IF NOT EXISTS queue (id INTEGER PRIMARY KEY CHECK (id = 1), state TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS copy (id TEXT PRIMARY KEY, state TEXT NOT NULL);
-- A copy's parts, base64: a part of 1 MB stays well within a row's 2 MB.
CREATE TABLE IF NOT EXISTS copy_part (id TEXT NOT NULL, idx INTEGER NOT NULL, part TEXT NOT NULL, PRIMARY KEY (id, idx));
CREATE INDEX IF NOT EXISTS item_bundles ON item (number) WHERE device IS NOT NULL;
CREATE INDEX IF NOT EXISTS item_membership ON item (number) WHERE device IS NULL;
",
    // Drop the redundant partial index on `item (number)` (already the integer primary key): avoids maintaining
    // an extra B-tree on every bundle insert and delete. Rollback-safe with v1 code.
    "
DROP INDEX IF EXISTS item_bundles;
",
];

/// Brings a household's tables up to date (inside a transaction), one step at a time. Safe to call on tables
/// already up to date: it reads one row.
pub fn migrate(sql: &SqlStorage) -> StoreResult<()> {
    sql.exec(
        "CREATE TABLE IF NOT EXISTS meta (name TEXT PRIMARY KEY, value INTEGER NOT NULL)",
        None,
    )
    .map_err(db)?;
    #[derive(Deserialize)]
    struct Row {
        value: i64,
    }
    // Expand-and-contract rollback safety: routine additive migrations leave `version > MIGRATIONS.len()`
    // working on older code. Only a future breaking migration writes `min_code_schema` so rolled-back
    // code refuses cleanly instead of corrupting state.
    let min_rows: Vec<Row> = sql
        .exec(
            "SELECT value FROM meta WHERE name = 'min_code_schema'",
            None,
        )
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    if let Some(min_code) = min_rows.first().map(|r| r.value) {
        if min_code > MIGRATIONS.len() as i64 {
            return Err(StorageError(format!(
                "household schema requires code schema >= {min_code} (this build has {})",
                MIGRATIONS.len()
            )));
        }
    }
    let rows: Vec<Row> = sql
        .exec("SELECT value FROM meta WHERE name = 'schema'", None)
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    let mut version = rows.first().map_or(0, |r| r.value);
    while let Some(step) = usize::try_from(version)
        .ok()
        .and_then(|v| MIGRATIONS.get(v))
    {
        sql.exec(step, None).map_err(db)?;
        version += 1;
        sql.exec(
            "INSERT INTO meta (name, value) VALUES ('schema', ?) ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            vec![SqlStorageValue::Integer(version)],
        )
        .map_err(db)?;
    }
    Ok(())
}

fn transport(message: impl Into<String>) -> MailboxError {
    MailboxError::Transport {
        message: message.into(),
    }
}

/// Runs `f` inside the Durable Object's `transactionSync`: if `f` fails, or the commit does, nothing it wrote is
/// kept. `f` is synchronous, as the rules are; nothing else runs in the object meanwhile.
pub fn transact<T>(
    state: &State,
    f: &mut dyn FnMut() -> Result<T, MailboxError>,
) -> Result<T, MailboxError> {
    let storage = Reflect::get(state.as_raw(), &JsValue::from_str("storage"))
        .map_err(|_| transport("no storage"))?;
    let run: Function = Reflect::get(&storage, &JsValue::from_str("transactionSync"))
        .ok()
        .and_then(|f| f.dyn_into().ok())
        .ok_or_else(|| transport("no transactionSync"))?;
    let mut out: Option<Result<T, MailboxError>> = None;
    let mut body = || -> Result<JsValue, JsValue> {
        let r = f();
        let refused = r.is_err();
        out = Some(r);
        // Throwing is how transactionSync is told to roll back.
        if refused {
            Err(JsValue::from_str("rolled back"))
        } else {
            Ok(JsValue::UNDEFINED)
        }
    };
    let closure = ScopedClosure::<dyn FnMut() -> Result<JsValue, JsValue>>::borrow_mut(&mut body);
    let called = run.call1(&storage, closure.as_ref());
    drop(closure);
    match (out, called) {
        (Some(Ok(t)), Ok(_)) => Ok(t),
        (Some(Err(e)), _) => Err(e),
        (Some(Ok(_)), Err(_)) => Err(transport("the transaction didn't commit")),
        (None, _) => Err(transport("the transaction didn't run")),
    }
}

/// Runs `f` inside `transactionSync` and always rolls back, returning what `f` returned: the rules' verdict on
/// a request before anything slow (an upload to R2) is done for it.
pub fn dry_run<T>(
    state: &State,
    f: &mut dyn FnMut() -> Result<T, MailboxError>,
) -> Result<T, MailboxError> {
    let mut verdict: Option<Result<T, MailboxError>> = None;
    let rolled = transact::<()>(state, &mut || {
        verdict = Some(f());
        Err(transport("dry run"))
    });
    match (verdict, rolled) {
        (Some(v), Err(MailboxError::Transport { message })) if message == "dry run" => v,
        (_, Err(e)) => Err(e),
        (_, Ok(())) => Err(transport("the dry run was kept")),
    }
}

fn db(e: worker::Error) -> StorageError {
    StorageError(format!("database: {e}"))
}

fn json<T: Serialize>(t: &T) -> StoreResult<String> {
    serde_json::to_string(t).map_err(|e| StorageError(format!("writing a record: {e}")))
}

fn parse<T: DeserializeOwned>(s: &str) -> StoreResult<T> {
    serde_json::from_str(s).map_err(|e| StorageError(format!("reading a record: {e}")))
}

/// A whole number as SQLite takes it from JavaScript, refused beyond 2^53, which JavaScript can't hold exactly.
fn int(n: u64) -> StoreResult<SqlStorageValue> {
    i64::try_from(n)
        .ok()
        .and_then(|n| SqlStorageValue::try_from_i64(n).ok())
        .ok_or_else(|| StorageError("a number too large to store".into()))
}

fn text(s: impl Into<String>) -> SqlStorageValue {
    SqlStorageValue::String(s.into())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

/// A ticket hash as the text a table or an object's name holds.
pub fn ticket_text(t: &TicketHash) -> String {
    hex(&t.0)
}

/// What the file table says about one file.
#[derive(Debug, Clone, Deserialize)]
pub struct FileRow {
    /// Which household key sealed it.
    pub key_number: u32,
    /// Its sealed size.
    pub size: u64,
    /// The SHA-256 of its sealed bytes, hex.
    pub sha256: String,
    /// Its object's name in R2.
    pub object: String,
}

/// Reads one row's text column, or nothing.
fn one_text(
    sql: &SqlStorage,
    query: &str,
    bindings: Vec<SqlStorageValue>,
) -> StoreResult<Option<String>> {
    #[derive(Deserialize)]
    struct Row {
        v: String,
    }
    let rows: Vec<Row> = sql
        .exec(query, bindings)
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    Ok(rows.into_iter().next().map(|r| r.v))
}

/// The file table's row for `address`, outside any transaction (a read that doesn't change anything).
pub fn file_row(sql: &SqlStorage, address: &FileAddress) -> StoreResult<Option<FileRow>> {
    let rows: Vec<FileRow> = sql
        .exec(
            "SELECT key_number, size, sha256, object FROM file WHERE address = ?",
            vec![text(address.to_text())],
        )
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    Ok(rows.into_iter().next())
}

/// Makes the household's tables, up to date (inside the transaction of the start that needs them).
pub fn make_tables(sql: &SqlStorage) -> StoreResult<()> {
    sql.exec(SCHEMA, None).map_err(db)?;
    migrate(sql)
}

/// Whether the household has been started here: whether its tables exist. Only reads.
pub fn has_household(sql: &SqlStorage) -> StoreResult<bool> {
    Ok(one_text(
        sql,
        "SELECT name AS v FROM sqlite_master WHERE type = 'table' AND name = 'household'",
        vec![],
    )?
    .is_some())
}

/// The household this object holds, if it has been started. Only reads.
pub fn household_id(sql: &SqlStorage) -> StoreResult<Option<HouseholdId>> {
    if !has_household(sql)? {
        return Ok(None);
    }
    one_text(sql, "SELECT id AS v FROM household LIMIT 1", vec![])?
        .map(|id| {
            HouseholdId::parse(&id).map_err(|e| StorageError(format!("reading a record: {e}")))
        })
        .transpose()
}

/// Checks whether `household` exists here and `device` is a current member on its member list,
/// without reading any request body. Returns `None` if the household does not exist, `Some(false)` if
/// `device` is not a current member, and `Some(true)` if it is.
pub fn is_current_member(
    sql: &SqlStorage,
    household: &HouseholdId,
    device: &DeviceId,
) -> StoreResult<Option<bool>> {
    if !has_household(sql)? {
        return Ok(None);
    }
    let Some(state) = one_text(
        sql,
        "SELECT state AS v FROM household WHERE id = ?",
        vec![text(household.to_text())],
    )?
    .map(|s| parse::<HouseholdState>(&s))
    .transpose()?
    else {
        return Ok(None);
    };
    Ok(Some(state.list.current_member(device).is_ok()))
}

/// Reads an integer value from the household's `meta` table, if present. Only reads.
pub fn read_meta(sql: &SqlStorage, name: &str) -> StoreResult<Option<i64>> {
    #[derive(Deserialize)]
    struct Row {
        value: i64,
    }
    let rows: Vec<Row> = sql
        .exec("SELECT value FROM meta WHERE name = ?", vec![text(name)])
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    Ok(rows.first().map(|r| r.value))
}

/// Upserts an integer value in the household's `meta` table (1 row written).
pub fn write_meta(sql: &SqlStorage, name: &str, value: i64) -> StoreResult<()> {
    sql.exec(
        "INSERT INTO meta (name, value) VALUES (?, ?) ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        vec![text(name), SqlStorageValue::Integer(value)],
    )
    .map_err(db)?;
    Ok(())
}

/// Returns the `received` timestamp (ms) of item #1 (`Started`), kept forever for every household.
pub fn started_at_ms(sql: &SqlStorage) -> StoreResult<Option<i64>> {
    let Some(raw) = one_text(
        sql,
        "SELECT delivery AS v FROM item WHERE number = 1",
        vec![],
    )?
    else {
        return Ok(None);
    };
    let delivery: Delivery = parse(&raw)?;
    Ok(Some(delivery.received.as_millis()))
}

/// Reads a non-identifying summary of the household for anonymous aggregate metrics. Only reads.
pub fn household_snapshot(
    sql: &SqlStorage,
    household: &HouseholdId,
    cohort_month: String,
) -> StoreResult<Option<crate::metrics::HouseholdSnapshot>> {
    let Some(state) = one_text(
        sql,
        "SELECT state AS v FROM household WHERE id = ?",
        vec![text(household.to_text())],
    )?
    .map(|s| parse::<HouseholdState>(&s))
    .transpose()?
    else {
        return Ok(None);
    };
    let mut active_devices = 0usize;
    let mut non_adult_devices = 0usize;
    for m in &state.list.members {
        if m.removed_at.is_none() {
            active_devices += 1;
            if !m.adult {
                non_adult_devices += 1;
            }
        }
    }
    Ok(Some(crate::metrics::HouseholdSnapshot {
        active_devices,
        non_adult_devices,
        has_recovery: state.recovery.is_some(),
        used_bytes: state.used_bytes,
        cohort_month,
    }))
}

/// Records rings instead of making them: the test build only, so a test can see who was rung.
#[cfg(feature = "test-hooks")]
pub fn record_rings(sql: &SqlStorage, addresses: &[String]) -> StoreResult<()> {
    sql.exec("CREATE TABLE IF NOT EXISTS rang (seq INTEGER PRIMARY KEY AUTOINCREMENT, address TEXT NOT NULL)", None).map_err(db)?;
    for a in addresses {
        sql.exec(
            "INSERT INTO rang (address) VALUES (?)",
            vec![text(a.clone())],
        )
        .map_err(db)?;
    }
    Ok(())
}

/// The SHA-256 of `bytes`, hex.
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest;
    hex(&sha2::Sha256::digest(bytes))
}

/// Records that a file's bytes are about to go to R2 under `object` (one write, inside a transaction).
pub fn add_pending(sql: &SqlStorage, object: &str, since: i64) -> StoreResult<()> {
    sql.exec(
        "INSERT INTO pending (object, since) VALUES (?, ?)",
        vec![text(object), SqlStorageValue::Integer(since)],
    )
    .map_err(db)?;
    Ok(())
}

/// Forgets a pending upload: it was recorded, or its object deleted.
pub fn clear_pending(sql: &SqlStorage, object: &str) -> StoreResult<()> {
    sql.exec("DELETE FROM pending WHERE object = ?", vec![text(object)])
        .map_err(db)?;
    Ok(())
}

/// Pending uploads since before `cutoff`, at most `limit` of them, and when the oldest left after them began.
pub fn pending_before(sql: &SqlStorage, cutoff: i64, limit: u32) -> StoreResult<Vec<String>> {
    #[derive(Deserialize)]
    struct Row {
        object: String,
    }
    let rows: Vec<Row> = sql
        .exec(
            "SELECT object FROM pending WHERE since < ? ORDER BY since LIMIT ?",
            vec![
                SqlStorageValue::Integer(cutoff),
                SqlStorageValue::Integer(i64::from(limit)),
            ],
        )
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    Ok(rows.into_iter().map(|r| r.object).collect())
}

/// When the oldest pending upload began, if there is one.
pub fn oldest_pending(sql: &SqlStorage) -> StoreResult<Option<i64>> {
    #[derive(Deserialize)]
    struct Row {
        since: i64,
    }
    let rows: Vec<Row> = sql
        .exec("SELECT since FROM pending ORDER BY since LIMIT 1", None)
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    Ok(rows.first().map(|r| r.since))
}

/// Takes the next number from a named counter (one write, to be made inside a transaction).
pub fn next_counter(sql: &SqlStorage, name: &str) -> StoreResult<u64> {
    #[derive(Deserialize)]
    struct Row {
        value: i64,
    }
    let rows: Vec<Row> = sql
        .exec(
            "INSERT INTO counter (name, value) VALUES (?, 1) ON CONFLICT (name) DO UPDATE SET value = value + 1 RETURNING value",
            vec![text(name)],
        )
        .map_err(db)?
        .to_array()
        .map_err(db)?;
    rows.first()
        .and_then(|r| u64::try_from(r.value).ok())
        .ok_or_else(|| StorageError("a counter didn't count".into()))
}

/// One transaction's view of the household, as the rules see it. What lives outside the object (the global
/// count of households, which household a recovery ticket is for, files' bytes) is fetched before the
/// transaction and handed in; changes to recovery tickets are recorded here and made after it commits.
pub struct DoTx<'a> {
    sql: &'a SqlStorage,
    household: HouseholdId,
    writes: &'a Cell<u32>,
    mem_nonces: &'a RefCell<HashMap<DeviceId, NonceState>>,
    mem_only_nonces: bool,
    /// Nonce states updated during this transaction; applied to `mem_nonces` only after the transaction commits.
    pub pending_mem_nonces: Vec<(DeviceId, NonceState)>,
    #[cfg(feature = "test-hooks")]
    fail_write: Option<u32>,
    #[cfg(feature = "test-hooks")]
    sql_rows_written: &'a Cell<u64>,
    /// How many households the mailbox holds, as the global registry said; `None` if it wasn't asked.
    pub household_count: Option<u64>,
    /// Which household each recovery ticket asked about is for, as the ticket's index said.
    pub owners: BTreeMap<TicketHash, Option<HouseholdId>>,
    /// Changes to recovery tickets the rules made, to be made in the index after the commit.
    pub owner_changes: Vec<(TicketHash, Option<HouseholdId>)>,
    /// A file's bytes, fetched from R2 for this transaction.
    pub fetched: Option<(FileAddress, SealedFile)>,
    /// The file a request is storing: if its address is taken already, the rules only ask whether it is, and
    /// are handed this rather than the stored bytes being read back from R2.
    pub putting: Option<(FileAddress, SealedFile)>,
    /// A file's bytes already put in R2 under this object name, for the rules to record.
    pub staged: Option<(FileAddress, String)>,
}

impl<'a> DoTx<'a> {
    /// A transaction's view of `household`, failing the `fail_write`th write counted in `writes`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sql: &'a SqlStorage,
        household: HouseholdId,
        writes: &'a Cell<u32>,
        mem_nonces: &'a RefCell<HashMap<DeviceId, NonceState>>,
        mem_only_nonces: bool,
        fail_write: Option<u32>,
        #[cfg(feature = "test-hooks")] sql_rows_written: &'a Cell<u64>,
    ) -> Self {
        #[cfg(not(feature = "test-hooks"))]
        let _ = fail_write;
        DoTx {
            sql,
            household,
            writes,
            mem_nonces,
            mem_only_nonces,
            pending_mem_nonces: Vec::new(),
            #[cfg(feature = "test-hooks")]
            fail_write,
            #[cfg(feature = "test-hooks")]
            sql_rows_written,
            household_count: None,
            owners: BTreeMap::new(),
            owner_changes: Vec::new(),
            fetched: None,
            putting: None,
            staged: None,
        }
    }

    fn exec(&self, query: &str, bindings: Vec<SqlStorageValue>) -> StoreResult<()> {
        let cursor = self.sql.exec(query, bindings).map_err(db)?;
        #[cfg(feature = "test-hooks")]
        {
            let n = cursor.rows_written() as u64;
            self.sql_rows_written
                .set(self.sql_rows_written.get().saturating_add(n));
        }
        #[cfg(not(feature = "test-hooks"))]
        let _ = cursor;
        Ok(())
    }

    /// Counts a write, and fails the one a test asked to fail.
    fn write(&self) -> StoreResult<()> {
        let n = self.writes.get().saturating_add(1);
        self.writes.set(n);
        #[cfg(feature = "test-hooks")]
        if self.fail_write == Some(n) {
            return Err(StorageError("a write failed on purpose".into()));
        }
        Ok(())
    }

    fn mine(&self, household: &HouseholdId) -> StoreResult<()> {
        if *household != self.household {
            return Err(StorageError(
                "another household's record, asked of this one's object".into(),
            ));
        }
        Ok(())
    }
}

impl Tx for DoTx<'_> {
    fn household(&mut self, id: &HouseholdId) -> StoreResult<Option<HouseholdState>> {
        if *id != self.household {
            return Ok(None);
        }
        one_text(
            self.sql,
            "SELECT state AS v FROM household WHERE id = ?",
            vec![text(id.to_text())],
        )?
        .map(|s| parse(&s))
        .transpose()
    }
    fn put_household(&mut self, state: &HouseholdState) -> StoreResult<()> {
        self.mine(&state.list.household)?;
        self.write()?;
        self.exec(
            "INSERT INTO household (id, state) VALUES (?, ?) ON CONFLICT (id) DO UPDATE SET state = excluded.state",
            vec![text(state.list.household.to_text()), text(json(state)?)],
        )
    }
    fn household_count(&mut self) -> StoreResult<u64> {
        self.household_count
            .ok_or_else(|| StorageError("the count of households wasn't fetched".into()))
    }
    fn append(&mut self, household: &HouseholdId, item: &StoredItem) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        let (device, first) = match &item.delivery.item {
            DeliveryItem::Bundle { bundle } => (text(bundle.device.to_text()), int(bundle.first)?),
            _ => (SqlStorageValue::Null, SqlStorageValue::Null),
        };
        let fingerprint = item
            .fingerprint
            .map_or(SqlStorageValue::Null, |f| text(hex(&f)));
        self.exec(
            "INSERT INTO item (number, size, device, first, fingerprint, delivery) VALUES (?, ?, ?, ?, ?, ?)",
            vec![int(item.delivery.number)?, int(item.size)?, device, first, fingerprint, text(json(&item.delivery)?)],
        )
    }
    fn items_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        if *household != self.household {
            return Ok(Page::default());
        }
        let Ok(after) = int(after) else {
            return Ok(Page::default());
        };
        // One more than a page, so `Page::take` can tell whether more follow; never more than that is read.
        let limit = int(u64::try_from(max_items.max(1))
            .unwrap_or(u64::MAX)
            .saturating_add(1)
            .min(1 << 20))?;
        #[derive(Deserialize)]
        struct Row {
            delivery: String,
            size: i64,
        }
        // Read a row at a time, so a page stops at its byte limit without the rows after it ever being read.
        let cursor = self
            .sql
            .exec(
                "SELECT delivery, size FROM item WHERE number > ? ORDER BY number LIMIT ?",
                vec![after, limit],
            )
            .map_err(db)?;
        let items = cursor.next::<Row>().map(|r| {
            let r = r.map_err(db)?;
            let delivery: Delivery = parse(&r.delivery)?;
            Ok(StoredItem {
                delivery,
                size: u64::try_from(r.size).unwrap_or(0),
                fingerprint: None,
            })
        });
        Page::take(items, max_items, max_bytes)
    }
    fn bundle_by_first(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        first: u64,
    ) -> StoreResult<Option<StoredBundle>> {
        if *household != self.household {
            return Ok(None);
        }
        let Ok(first) = int(first) else {
            return Ok(None);
        };
        #[derive(Deserialize)]
        struct Row {
            delivery: String,
            fingerprint: Option<String>,
        }
        let rows: Vec<Row> = self
            .sql
            .exec(
                "SELECT delivery, fingerprint FROM item WHERE device = ? AND first = ?",
                vec![text(device.to_text()), first],
            )
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        let Some(row) = rows.into_iter().next() else {
            return Ok(None);
        };
        let delivery: Delivery = parse(&row.delivery)?;
        let fingerprint = row
            .fingerprint
            .as_deref()
            .and_then(unhex32)
            .ok_or_else(|| StorageError("a bundle row without its fingerprint".into()))?;
        match delivery.item {
            DeliveryItem::Bundle { bundle } => Ok(Some(StoredBundle {
                number: delivery.number,
                received: delivery.received,
                last: bundle.last,
                fingerprint,
            })),
            _ => Err(StorageError("a bundle row holds something else".into())),
        }
    }
    fn put_invite(&mut self, ticket: &TicketHash, invite: &StoredInvite) -> StoreResult<()> {
        self.mine(&invite.household)?;
        self.write()?;
        self.exec(
            "INSERT INTO invite (ticket, invite) VALUES (?, ?) ON CONFLICT (ticket) DO UPDATE SET invite = excluded.invite",
            vec![text(ticket_text(ticket)), text(json(invite)?)],
        )
    }
    fn invite(&mut self, ticket: &TicketHash) -> StoreResult<Option<StoredInvite>> {
        one_text(
            self.sql,
            "SELECT invite AS v FROM invite WHERE ticket = ?",
            vec![text(ticket_text(ticket))],
        )?
        .map(|s| parse(&s))
        .transpose()
    }
    fn invites_of(&mut self, household: &HouseholdId) -> StoreResult<Vec<TicketHash>> {
        if *household != self.household {
            return Ok(Vec::new());
        }
        #[derive(Deserialize)]
        struct Row {
            invite: String,
        }
        // Bounded: the rules keep at most the configured number of waiting invites, plus used ones until they
        // expire.
        let rows: Vec<Row> = self
            .sql
            .exec("SELECT invite FROM invite ORDER BY ticket", None)
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                let invite: StoredInvite = parse(&r.invite)?;
                Ok(invite.invite.authorisation.body.ticket_hash)
            })
            .collect()
    }
    fn delete_invite(&mut self, ticket: &TicketHash) -> StoreResult<()> {
        self.write()?;
        self.exec(
            "DELETE FROM invite WHERE ticket = ?",
            vec![text(ticket_text(ticket))],
        )
    }
    fn add_sealed_key(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        key: &SealedHouseholdKey,
    ) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec(
            "INSERT INTO sealed_key (device, key) VALUES (?, ?)",
            vec![text(device.to_text()), text(json(key)?)],
        )
    }
    fn sealed_keys(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
    ) -> StoreResult<Vec<SealedHouseholdKey>> {
        if *household != self.household {
            return Ok(Vec::new());
        }
        #[derive(Deserialize)]
        struct Row {
            key: String,
        }
        let rows: Vec<Row> = self
            .sql
            .exec(
                "SELECT key FROM sealed_key WHERE device = ? ORDER BY seq",
                vec![text(device.to_text())],
            )
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        rows.into_iter().map(|r| parse(&r.key)).collect()
    }
    fn put_file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        file: &SealedFile,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        // The bytes went to R2 before this transaction; here the file is recorded, in the same transaction that
        // counts its size against the household's limit.
        let object = match &self.staged {
            Some((a, object)) if a == address => object.clone(),
            _ => {
                return Err(StorageError(
                    "a file's bytes weren't put in R2 first".into(),
                ))
            }
        };
        self.exec(
            "INSERT INTO file (address, key_number, size, sha256, object, received, holders, all_since, clock) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (address) DO UPDATE SET key_number = excluded.key_number, size = excluded.size, sha256 = excluded.sha256, object = excluded.object, received = excluded.received, holders = excluded.holders, all_since = excluded.all_since, clock = excluded.clock",
            vec![
                text(address.to_text()),
                int(u64::from(file.key_number))?,
                int(file.sealed.len() as u64)?,
                text(sha256(&file.sealed)),
                text(object.clone()),
                ms(meta.received),
                text(json(&meta.holders)?),
                ms(meta.all_since),
                ms(meta.clock),
            ],
        )?;
        // Recorded now, so no longer pending: in the same transaction.
        clear_pending(self.sql, &object)
    }
    fn file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<SealedFile>> {
        if *household != self.household {
            return Ok(None);
        }
        if file_row(self.sql, address)?.is_none() {
            return Ok(None);
        }
        if let Some((a, file)) = &self.fetched {
            if a == address {
                return Ok(Some(file.clone()));
            }
        }
        match self.putting.take() {
            Some((a, file)) if a == *address => Ok(Some(file)),
            _ => Err(StorageError(
                "a file's bytes weren't fetched from R2".into(),
            )),
        }
    }
    fn set_wake(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        address: &str,
    ) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec(
            "INSERT INTO wake (device, address) VALUES (?, ?) ON CONFLICT (device) DO UPDATE SET address = excluded.address",
            vec![text(device.to_text()), text(address)],
        )
    }
    fn recovery_owner(&mut self, ticket: &TicketHash) -> StoreResult<Option<HouseholdId>> {
        self.owners
            .get(ticket)
            .copied()
            .ok_or_else(|| StorageError("a recovery ticket's household wasn't fetched".into()))
    }
    fn set_recovery_owner(
        &mut self,
        ticket: &TicketHash,
        household: Option<&HouseholdId>,
    ) -> StoreResult<()> {
        self.write()?;
        if let Some(h) = household {
            self.mine(h)?;
        }
        self.owners.insert(*ticket, household.copied());
        self.owner_changes.push((*ticket, household.copied()));
        Ok(())
    }
    fn nonces(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<NonceState> {
        if *household != self.household {
            return Ok(NonceState::default());
        }
        if let Some((_, s)) = self
            .pending_mem_nonces
            .iter()
            .rev()
            .find(|(d, _)| d == device)
        {
            return Ok(s.clone());
        }
        if let Some(s) = self.mem_nonces.borrow().get(device) {
            return Ok(s.clone());
        }
        Ok(one_text(
            self.sql,
            "SELECT state AS v FROM nonce WHERE device = ?",
            vec![text(device.to_text())],
        )?
        .map(|s| parse(&s))
        .transpose()?
        .unwrap_or_default())
    }
    fn put_nonces(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        state: &NonceState,
    ) -> StoreResult<()> {
        self.mine(household)?;
        self.pending_mem_nonces.push((*device, state.clone()));
        if self.mem_only_nonces {
            return Ok(());
        }
        self.write()?;
        self.exec(
            "INSERT INTO nonce (device, state) VALUES (?, ?) ON CONFLICT (device) DO UPDATE SET state = excluded.state",
            vec![text(device.to_text()), text(json(state)?)],
        )
    }

    fn queue(&mut self, household: &HouseholdId) -> StoreResult<Option<QueueState>> {
        if *household != self.household {
            return Ok(None);
        }
        one_text(
            self.sql,
            "SELECT state AS v FROM queue WHERE id = 1",
            vec![],
        )?
        .map(|s| parse(&s))
        .transpose()
    }
    fn put_queue(&mut self, household: &HouseholdId, queue: &QueueState) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec(
            "INSERT INTO queue (id, state) VALUES (1, ?) ON CONFLICT (id) DO UPDATE SET state = excluded.state",
            vec![text(json(queue)?)],
        )
    }
    fn bundle_heads(
        &mut self,
        household: &HouseholdId,
        after: u64,
        limit: usize,
    ) -> StoreResult<Vec<ItemHead>> {
        if *household != self.household {
            return Ok(Vec::new());
        }
        let Ok(after) = int(after) else {
            return Ok(Vec::new());
        };
        let limit = int(u64::try_from(limit).unwrap_or(u64::MAX).min(1 << 20))?;
        #[derive(Deserialize)]
        struct Row {
            number: i64,
            size: i64,
            delivery: String,
        }
        // `NOT INDEXED` pins primary-key (number) scan order after migration v2 drops `item_bundles`, so
        // SQLite never picks `item_bundle (device, first)` with a temp sort.
        let rows: Vec<Row> = self
            .sql
            .exec("SELECT number, size, delivery FROM item NOT INDEXED WHERE number > ? AND device IS NOT NULL ORDER BY number LIMIT ?", vec![after, limit])
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                let received: Received = parse(&r.delivery)?;
                Ok(ItemHead {
                    number: u64::try_from(r.number).unwrap_or(0),
                    received: received.received,
                    size: u64::try_from(r.size).unwrap_or(0),
                })
            })
            .collect()
    }
    fn drop_item(&mut self, household: &HouseholdId, number: u64) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec("DELETE FROM item WHERE number = ?", vec![int(number)?])
    }
    fn membership_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        if *household != self.household {
            return Ok(Page::default());
        }
        let Ok(after) = int(after) else {
            return Ok(Page::default());
        };
        let limit = int(u64::try_from(max_items.max(1))
            .unwrap_or(u64::MAX)
            .saturating_add(1)
            .min(1 << 20))?;
        #[derive(Deserialize)]
        struct Row {
            delivery: String,
            size: i64,
        }
        let cursor = self
            .sql
            .exec("SELECT delivery, size FROM item WHERE number > ? AND device IS NULL ORDER BY number LIMIT ?", vec![after, limit])
            .map_err(db)?;
        let items = cursor.next::<Row>().map(|r| {
            let r = r.map_err(db)?;
            Ok(StoredItem {
                delivery: parse(&r.delivery)?,
                size: u64::try_from(r.size).unwrap_or(0),
                fingerprint: None,
            })
        });
        Page::take(items, max_items, max_bytes)
    }
    fn file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<FileMeta>> {
        if *household != self.household {
            return Ok(None);
        }
        let rows: Vec<MetaRow> = self
            .sql
            .exec("SELECT address, size, received, holders, all_since, clock FROM file WHERE address = ?", vec![text(address.to_text())])
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        rows.into_iter().next().map(|r| r.meta()).transpose()
    }
    fn put_file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec(
            "UPDATE file SET received = ?, holders = ?, all_since = ?, clock = ? WHERE address = ?",
            vec![
                ms(meta.received),
                text(json(&meta.holders)?),
                ms(meta.all_since),
                ms(meta.clock),
                text(address.to_text()),
            ],
        )
    }
    fn files_after(
        &mut self,
        household: &HouseholdId,
        after: Option<&FileAddress>,
        limit: usize,
    ) -> StoreResult<Vec<(FileAddress, FileMeta)>> {
        if *household != self.household {
            return Ok(Vec::new());
        }
        let after = after.map(|a| a.to_text()).unwrap_or_default();
        let limit = int(u64::try_from(limit).unwrap_or(u64::MAX).min(1 << 20))?;
        let rows: Vec<MetaRow> = self
            .sql
            .exec("SELECT address, size, received, holders, all_since, clock FROM file WHERE address > ? ORDER BY address LIMIT ?", vec![text(after), limit])
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                let address = FileAddress::parse(&r.address)
                    .map_err(|e| StorageError(format!("reading a record: {e}")))?;
                Ok((address, r.meta()?))
            })
            .collect()
    }
    fn drop_file(&mut self, household: &HouseholdId, address: &FileAddress) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        // The row goes now, so nothing serves the file again; its bytes in R2 are handed to the sweep, as pending
        // since the beginning of time, so the next sweep deletes them.
        if let Some(row) = file_row(self.sql, address)? {
            self.exec(
                "INSERT INTO pending (object, since) VALUES (?, 0) ON CONFLICT (object) DO UPDATE SET since = excluded.since",
                vec![text(row.object)],
            )?;
        }
        self.exec(
            "DELETE FROM file WHERE address = ?",
            vec![text(address.to_text())],
        )
    }
    fn copies(&mut self, household: &HouseholdId) -> StoreResult<Vec<(String, StoredCopy)>> {
        if *household != self.household {
            return Ok(Vec::new());
        }
        #[derive(Deserialize)]
        struct Row {
            id: String,
            state: String,
        }
        // Bounded: the rules keep at most `max_waiting_copies`.
        let rows: Vec<Row> = self
            .sql
            .exec("SELECT id, state FROM copy ORDER BY id", None)
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        rows.into_iter()
            .map(|r| Ok((r.id, parse(&r.state)?)))
            .collect()
    }
    fn put_copy(
        &mut self,
        household: &HouseholdId,
        id: &str,
        copy: &StoredCopy,
    ) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec(
            "INSERT INTO copy (id, state) VALUES (?, ?) ON CONFLICT (id) DO UPDATE SET state = excluded.state",
            vec![text(id), text(json(copy)?)],
        )
    }
    fn delete_copy(&mut self, household: &HouseholdId, id: &str) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec("DELETE FROM copy WHERE id = ?", vec![text(id)])?;
        self.exec("DELETE FROM copy_part WHERE id = ?", vec![text(id)])
    }
    fn copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
    ) -> StoreResult<Option<Vec<u8>>> {
        if *household != self.household {
            return Ok(None);
        }
        use base64::Engine;
        one_text(
            self.sql,
            "SELECT part AS v FROM copy_part WHERE id = ? AND idx = ?",
            vec![text(id), SqlStorageValue::Integer(i64::from(index))],
        )?
        .map(|p| {
            base64::engine::general_purpose::STANDARD
                .decode(p)
                .map_err(|e| StorageError(format!("reading a record: {e}")))
        })
        .transpose()
    }
    fn put_copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
        part: &[u8],
    ) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        use base64::Engine;
        let encoded = base64::engine::general_purpose::STANDARD.encode(part);
        self.exec(
            "INSERT INTO copy_part (id, idx, part) VALUES (?, ?, ?) ON CONFLICT (id, idx) DO UPDATE SET part = excluded.part",
            vec![
                text(id),
                SqlStorageValue::Integer(i64::from(index)),
                text(encoded),
            ],
        )
    }
    fn wakes(&mut self, household: &HouseholdId) -> StoreResult<Vec<(DeviceId, String)>> {
        if *household != self.household {
            return Ok(Vec::new());
        }
        #[derive(Deserialize)]
        struct Row {
            device: String,
            address: String,
        }
        let rows: Vec<Row> = self
            .sql
            .exec("SELECT device, address FROM wake ORDER BY device", None)
            .map_err(db)?
            .to_array()
            .map_err(db)?;
        rows.into_iter()
            .map(|r| {
                Ok((
                    DeviceId::parse(&r.device)
                        .map_err(|e| StorageError(format!("reading a record: {e}")))?,
                    r.address,
                ))
            })
            .collect()
    }
    fn clear_wake(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<()> {
        self.mine(household)?;
        self.write()?;
        self.exec(
            "DELETE FROM wake WHERE device = ?",
            vec![text(device.to_text())],
        )
    }
    fn households_after(
        &mut self,
        after: Option<&HouseholdId>,
        limit: usize,
    ) -> StoreResult<Vec<HouseholdId>> {
        // The object is one household.
        let mine = limit > 0
            && after.is_none_or(|a| *a < self.household)
            && self.household(&self.household.clone())?.is_some();
        Ok(if mine {
            vec![self.household]
        } else {
            Vec::new()
        })
    }
}

/// Only the time a delivery was received, read without the rest of it.
#[derive(Deserialize)]
struct Received {
    received: Moment,
}

/// A file's row as the queue reads it.
#[derive(Deserialize)]
struct MetaRow {
    address: String,
    size: i64,
    received: Option<i64>,
    holders: String,
    all_since: Option<i64>,
    clock: Option<i64>,
}

impl MetaRow {
    fn meta(&self) -> StoreResult<FileMeta> {
        let moment = |ms: Option<i64>| {
            ms.map(|ms| {
                Moment::from_millis(ms).map_err(|e| StorageError(format!("reading a record: {e}")))
            })
            .transpose()
        };
        Ok(FileMeta {
            size: u64::try_from(self.size).unwrap_or(0),
            received: moment(self.received)?,
            holders: parse(&self.holders)?,
            all_since: moment(self.all_since)?,
            clock: moment(self.clock)?,
        })
    }
}

fn ms(m: Option<Moment>) -> SqlStorageValue {
    m.map_or(SqlStorageValue::Null, |m| {
        SqlStorageValue::Integer(m.as_millis())
    })
}
