//! Storage in one SQLite file. Each request is one SQLite transaction.

use std::path::Path;

use homefellow_protocol::keys::{FileAddress, SealedHouseholdKey, TicketHash};
use homefellow_protocol::mailbox::{Delivery, DeliveryItem, SealedFile};
use homefellow_protocol::{DeviceId, HouseholdId, MailboxError, Moment};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::storage::{
    FileMeta, HouseholdState, ItemHead, NonceState, Page, QueueState, Storage, StorageError,
    StoreResult, StoredBundle, StoredCopy, StoredInvite, StoredItem, Tx,
};

/// The tables as the mailbox first made them, before the queue. A database is brought up to date from here by
/// [`MIGRATIONS`], so one made by any earlier build opens the same way as a new one.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS household (id TEXT PRIMARY KEY, state TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS item (
    household TEXT NOT NULL,
    number INTEGER NOT NULL,
    size INTEGER NOT NULL,
    device TEXT,
    first INTEGER,
    fingerprint TEXT,
    delivery TEXT NOT NULL,
    PRIMARY KEY (household, number)
);
-- A device's bundle is found by its first entry number; there is only ever one (membership rows have no device).
CREATE UNIQUE INDEX IF NOT EXISTS item_bundle ON item (household, device, first);
CREATE TABLE IF NOT EXISTS invite (ticket TEXT PRIMARY KEY, household TEXT NOT NULL, invite TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS invite_household ON invite (household);
CREATE TABLE IF NOT EXISTS sealed_key (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    household TEXT NOT NULL,
    device TEXT NOT NULL,
    key TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS sealed_key_device ON sealed_key (household, device);
CREATE TABLE IF NOT EXISTS file (household TEXT NOT NULL, address TEXT NOT NULL, file TEXT NOT NULL, PRIMARY KEY (household, address));
CREATE TABLE IF NOT EXISTS wake (household TEXT NOT NULL, device TEXT NOT NULL, address TEXT NOT NULL, PRIMARY KEY (household, device));
CREATE TABLE IF NOT EXISTS recovery (ticket TEXT PRIMARY KEY, household TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS nonce (household TEXT NOT NULL, device TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY (household, device));
";

/// Each step after [`SCHEMA`], in order; `PRAGMA user_version` says how many a database has had. A step runs in
/// one transaction with the version's change, so a database is never left half way between two.
const MIGRATIONS: [&str; 1] = [
    // The queue (formats sections 14 to 18). A file's size is worked out once from its stored bytes (standard
    // base64 with padding); its arrival and holders are unknown for a file from before, which the rules treat as
    // received when the household's queue began and held by nobody.
    "
ALTER TABLE file ADD COLUMN size INTEGER;
ALTER TABLE file ADD COLUMN received INTEGER;
ALTER TABLE file ADD COLUMN holders TEXT NOT NULL DEFAULT '[]';
ALTER TABLE file ADD COLUMN all_since INTEGER;
ALTER TABLE file ADD COLUMN clock INTEGER;
UPDATE file SET size = length(json_extract(file, '$.sealed')) / 4 * 3
    - (CASE WHEN json_extract(file, '$.sealed') LIKE '%==' THEN 2 WHEN json_extract(file, '$.sealed') LIKE '%=' THEN 1 ELSE 0 END);
CREATE TABLE IF NOT EXISTS queue (household TEXT PRIMARY KEY, state TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS copy (household TEXT NOT NULL, id TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY (household, id));
CREATE TABLE IF NOT EXISTS copy_part (
    household TEXT NOT NULL,
    id TEXT NOT NULL,
    idx INTEGER NOT NULL,
    part BLOB NOT NULL,
    PRIMARY KEY (household, id, idx)
);
-- Bundles and membership changes, each in number order on their own: what pruning and reading who belongs walk.
CREATE INDEX IF NOT EXISTS item_bundles ON item (household, number) WHERE device IS NOT NULL;
CREATE INDEX IF NOT EXISTS item_membership ON item (household, number) WHERE device IS NULL;
",
];

/// Households kept in one SQLite file.
pub struct SqliteStorage {
    conn: Connection,
}

impl std::fmt::Debug for SqliteStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SqliteStorage")
    }
}

fn db(e: rusqlite::Error) -> StorageError {
    StorageError(format!("database: {e}"))
}

fn json<T: Serialize>(t: &T) -> StoreResult<String> {
    serde_json::to_string(t).map_err(|e| StorageError(format!("writing a record: {e}")))
}

fn parse<T: DeserializeOwned>(s: &str) -> StoreResult<T> {
    serde_json::from_str(s).map_err(|e| StorageError(format!("reading a record: {e}")))
}

fn int(n: u64) -> StoreResult<i64> {
    i64::try_from(n).map_err(|_| StorageError("a number too large to store".into()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    if s.len() != 64 {
        return None;
    }
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

fn hash_text(t: &TicketHash) -> String {
    hex(&t.0)
}

impl SqliteStorage {
    /// Opens (or makes) the database at `path`.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        Self::from_connection(Connection::open(path).map_err(db)?)
    }
    /// A database in memory, for tests.
    pub fn in_memory() -> Result<Self, StorageError> {
        Self::from_connection(Connection::open_in_memory().map_err(db)?)
    }
    fn from_connection(conn: Connection) -> Result<Self, StorageError> {
        // WAL with full sync: a request the mailbox has answered survives a power cut.
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(db)?;
        conn.pragma_update(None, "synchronous", "FULL")
            .map_err(db)?;
        conn.execute_batch(SCHEMA).map_err(db)?;
        let mut storage = SqliteStorage { conn };
        storage.migrate()?;
        Ok(storage)
    }

    /// Brings the tables up to date, one step at a time.
    fn migrate(&mut self) -> Result<(), StorageError> {
        loop {
            let version: i64 = self
                .conn
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .map_err(db)?;
            let Some(step) = usize::try_from(version)
                .ok()
                .and_then(|v| MIGRATIONS.get(v))
            else {
                return Ok(());
            };
            let tx = self.conn.transaction().map_err(db)?;
            tx.execute_batch(step).map_err(db)?;
            tx.pragma_update(None, "user_version", version + 1)
                .map_err(db)?;
            tx.commit().map_err(db)?;
        }
    }

    /// How many migrations the database has had: for tests.
    pub fn schema_version(&self) -> Result<i64, StorageError> {
        self.conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(db)
    }
}

fn ms(m: Option<Moment>) -> Option<i64> {
    m.map(|m| m.as_millis())
}

fn moment(ms: Option<i64>) -> StoreResult<Option<Moment>> {
    ms.map(|ms| Moment::from_millis(ms).map_err(|e| StorageError(format!("reading a record: {e}"))))
        .transpose()
}

fn file_meta_of((size, received, holders, all_since, clock): MetaColumns) -> StoreResult<FileMeta> {
    Ok(FileMeta {
        size: size.and_then(|s| u64::try_from(s).ok()).unwrap_or(0),
        received: moment(received)?,
        holders: parse(&holders)?,
        all_since: moment(all_since)?,
        clock: moment(clock)?,
    })
}

/// A file's row as the queue reads it: its size, when received, its holders and when all held it.
type MetaColumns = (Option<i64>, Option<i64>, String, Option<i64>, Option<i64>);

/// Only the time a delivery was received, read without the rest of it.
#[derive(serde::Deserialize)]
struct Received {
    received: Moment,
}

impl Storage for SqliteStorage {
    fn transact<T>(
        &mut self,
        f: &mut dyn FnMut(&mut dyn Tx) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        let tx = self.conn.transaction().map_err(db)?;
        // Dropping the transaction without committing rolls it back.
        let out = f(&mut SqliteTx(&tx))?;
        tx.commit().map_err(db)?;
        Ok(out)
    }
}

struct SqliteTx<'a>(&'a Transaction<'a>);

impl Tx for SqliteTx<'_> {
    fn household(&mut self, id: &HouseholdId) -> StoreResult<Option<HouseholdState>> {
        let s: Option<String> = self
            .0
            .query_row(
                "SELECT state FROM household WHERE id = ?1",
                [id.to_text()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        s.map(|s| parse(&s)).transpose()
    }
    fn put_household(&mut self, state: &HouseholdState) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO household (id, state) VALUES (?1, ?2)",
                params![state.list.household.to_text(), json(state)?],
            )
            .map_err(db)?;
        Ok(())
    }
    fn household_count(&mut self) -> StoreResult<u64> {
        let n: i64 = self
            .0
            .query_row("SELECT COUNT(*) FROM household", [], |r| r.get(0))
            .map_err(db)?;
        Ok(u64::try_from(n).unwrap_or(0))
    }
    fn append(&mut self, household: &HouseholdId, item: &StoredItem) -> StoreResult<()> {
        let (device, first) = match &item.delivery.item {
            DeliveryItem::Bundle { bundle } => {
                (Some(bundle.device.to_text()), Some(int(bundle.first)?))
            }
            _ => (None, None),
        };
        let fingerprint = item.fingerprint.map(|f| hex(&f));
        self.0
            .execute(
                "INSERT INTO item (household, number, size, device, first, fingerprint, delivery) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![household.to_text(), int(item.delivery.number)?, int(item.size)?, device, first, fingerprint, json(&item.delivery)?],
            )
            .map_err(db)?;
        Ok(())
    }
    fn items_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        let Ok(after) = i64::try_from(after) else {
            return Ok(Page::default());
        };
        let mut stmt =
            self.0.prepare("SELECT delivery, size FROM item WHERE household = ?1 AND number > ?2 ORDER BY number").map_err(db)?;
        let rows = stmt
            .query_map(params![household.to_text(), after], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(db)?;
        let items = rows.map(|row| {
            let (d, size) = row.map_err(db)?;
            let delivery: Delivery = parse(&d)?;
            Ok(StoredItem {
                delivery,
                size: u64::try_from(size).unwrap_or(0),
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
        let Ok(first) = i64::try_from(first) else {
            return Ok(None);
        };
        let row: Option<(String, Option<String>)> = self
            .0
            .query_row(
                "SELECT delivery, fingerprint FROM item WHERE household = ?1 AND device = ?2 AND first = ?3",
                params![household.to_text(), device.to_text(), first],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db)?;
        let Some((d, fingerprint)) = row else {
            return Ok(None);
        };
        let delivery: Delivery = parse(&d)?;
        let fingerprint = fingerprint
            .as_deref()
            .and_then(unhex)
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
        self.0
            .execute(
                "INSERT OR REPLACE INTO invite (ticket, household, invite) VALUES (?1, ?2, ?3)",
                params![hash_text(ticket), invite.household.to_text(), json(invite)?],
            )
            .map_err(db)?;
        Ok(())
    }
    fn invite(&mut self, ticket: &TicketHash) -> StoreResult<Option<StoredInvite>> {
        let s: Option<String> = self
            .0
            .query_row(
                "SELECT invite FROM invite WHERE ticket = ?1",
                [hash_text(ticket)],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        s.map(|s| parse(&s)).transpose()
    }
    fn invites_of(&mut self, household: &HouseholdId) -> StoreResult<Vec<TicketHash>> {
        let mut stmt = self
            .0
            .prepare("SELECT invite FROM invite WHERE household = ?1 ORDER BY ticket")
            .map_err(db)?;
        let rows = stmt
            .query_map([household.to_text()], |r| r.get::<_, String>(0))
            .map_err(db)?;
        rows.map(|s| {
            let invite: StoredInvite = parse(&s.map_err(db)?)?;
            Ok(invite.invite.authorisation.body.ticket_hash)
        })
        .collect()
    }
    fn delete_invite(&mut self, ticket: &TicketHash) -> StoreResult<()> {
        self.0
            .execute("DELETE FROM invite WHERE ticket = ?1", [hash_text(ticket)])
            .map_err(db)?;
        Ok(())
    }
    fn add_sealed_key(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        key: &SealedHouseholdKey,
    ) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT INTO sealed_key (household, device, key) VALUES (?1, ?2, ?3)",
                params![household.to_text(), device.to_text(), json(key)?],
            )
            .map_err(db)?;
        Ok(())
    }
    fn sealed_keys(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
    ) -> StoreResult<Vec<SealedHouseholdKey>> {
        let mut stmt = self
            .0
            .prepare("SELECT key FROM sealed_key WHERE household = ?1 AND device = ?2 ORDER BY seq")
            .map_err(db)?;
        let rows = stmt
            .query_map([household.to_text(), device.to_text()], |r| {
                r.get::<_, String>(0)
            })
            .map_err(db)?;
        rows.map(|s| parse(&s.map_err(db)?)).collect()
    }
    fn put_file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        file: &SealedFile,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO file (household, address, file, size, received, holders, all_since, clock) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    household.to_text(),
                    address.to_text(),
                    json(file)?,
                    int(meta.size)?,
                    ms(meta.received),
                    json(&meta.holders)?,
                    ms(meta.all_since),
                    ms(meta.clock)
                ],
            )
            .map_err(db)?;
        Ok(())
    }
    fn file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<SealedFile>> {
        let s: Option<String> = self
            .0
            .query_row(
                "SELECT file FROM file WHERE household = ?1 AND address = ?2",
                [household.to_text(), address.to_text()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        s.map(|s| parse(&s)).transpose()
    }
    fn set_wake(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        address: &str,
    ) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO wake (household, device, address) VALUES (?1, ?2, ?3)",
                params![household.to_text(), device.to_text(), address],
            )
            .map_err(db)?;
        Ok(())
    }
    fn recovery_owner(&mut self, ticket: &TicketHash) -> StoreResult<Option<HouseholdId>> {
        let s: Option<String> = self
            .0
            .query_row(
                "SELECT household FROM recovery WHERE ticket = ?1",
                [hash_text(ticket)],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        s.map(|s| {
            HouseholdId::parse(&s).map_err(|e| StorageError(format!("reading a record: {e}")))
        })
        .transpose()
    }
    fn set_recovery_owner(
        &mut self,
        ticket: &TicketHash,
        household: Option<&HouseholdId>,
    ) -> StoreResult<()> {
        match household {
            Some(h) => self.0.execute(
                "INSERT OR REPLACE INTO recovery (ticket, household) VALUES (?1, ?2)",
                params![hash_text(ticket), h.to_text()],
            ),
            None => self.0.execute(
                "DELETE FROM recovery WHERE ticket = ?1",
                [hash_text(ticket)],
            ),
        }
        .map_err(db)?;
        Ok(())
    }
    fn nonces(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<NonceState> {
        let s: Option<String> = self
            .0
            .query_row(
                "SELECT state FROM nonce WHERE household = ?1 AND device = ?2",
                [household.to_text(), device.to_text()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        Ok(s.map(|s| parse(&s)).transpose()?.unwrap_or_default())
    }
    fn put_nonces(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        state: &NonceState,
    ) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO nonce (household, device, state) VALUES (?1, ?2, ?3)",
                params![household.to_text(), device.to_text(), json(state)?],
            )
            .map_err(db)?;
        Ok(())
    }

    fn queue(&mut self, household: &HouseholdId) -> StoreResult<Option<QueueState>> {
        let s: Option<String> = self
            .0
            .query_row(
                "SELECT state FROM queue WHERE household = ?1",
                [household.to_text()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        s.map(|s| parse(&s)).transpose()
    }
    fn put_queue(&mut self, household: &HouseholdId, queue: &QueueState) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO queue (household, state) VALUES (?1, ?2)",
                params![household.to_text(), json(queue)?],
            )
            .map_err(db)?;
        Ok(())
    }
    fn bundle_heads(
        &mut self,
        household: &HouseholdId,
        after: u64,
        limit: usize,
    ) -> StoreResult<Vec<ItemHead>> {
        let Ok(after) = i64::try_from(after) else {
            return Ok(Vec::new());
        };
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self
            .0
            .prepare("SELECT number, size, delivery FROM item WHERE household = ?1 AND number > ?2 AND device IS NOT NULL ORDER BY number LIMIT ?3")
            .map_err(db)?;
        let rows = stmt
            .query_map(params![household.to_text(), after, limit], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(db)?;
        rows.map(|row| {
            let (number, size, d) = row.map_err(db)?;
            let r: Received = parse(&d)?;
            Ok(ItemHead {
                number: u64::try_from(number).unwrap_or(0),
                received: r.received,
                size: u64::try_from(size).unwrap_or(0),
            })
        })
        .collect()
    }
    fn drop_item(&mut self, household: &HouseholdId, number: u64) -> StoreResult<()> {
        self.0
            .execute(
                "DELETE FROM item WHERE household = ?1 AND number = ?2",
                params![household.to_text(), int(number)?],
            )
            .map_err(db)?;
        Ok(())
    }
    fn membership_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        let Ok(after) = i64::try_from(after) else {
            return Ok(Page::default());
        };
        let mut stmt = self
            .0
            .prepare("SELECT delivery, size FROM item WHERE household = ?1 AND number > ?2 AND device IS NULL ORDER BY number")
            .map_err(db)?;
        let rows = stmt
            .query_map(params![household.to_text(), after], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(db)?;
        let items = rows.map(|row| {
            let (d, size) = row.map_err(db)?;
            Ok(StoredItem {
                delivery: parse(&d)?,
                size: u64::try_from(size).unwrap_or(0),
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
        let row: Option<MetaColumns> = self
            .0
            .query_row(
                "SELECT size, received, holders, all_since, clock FROM file WHERE household = ?1 AND address = ?2",
                [household.to_text(), address.to_text()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(db)?;
        row.map(file_meta_of).transpose()
    }
    fn put_file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        self.0
            .execute(
                "UPDATE file SET size = ?3, received = ?4, holders = ?5, all_since = ?6, clock = ?7 WHERE household = ?1 AND address = ?2",
                params![
                    household.to_text(),
                    address.to_text(),
                    int(meta.size)?,
                    ms(meta.received),
                    json(&meta.holders)?,
                    ms(meta.all_since),
                    ms(meta.clock)
                ],
            )
            .map_err(db)?;
        Ok(())
    }
    fn files_after(
        &mut self,
        household: &HouseholdId,
        after: Option<&FileAddress>,
        limit: usize,
    ) -> StoreResult<Vec<(FileAddress, FileMeta)>> {
        let after = after.map(|a| a.to_text()).unwrap_or_default();
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self
            .0
            .prepare(
                "SELECT address, size, received, holders, all_since, clock FROM file WHERE household = ?1 AND address > ?2 ORDER BY address LIMIT ?3",
            )
            .map_err(db)?;
        let rows = stmt
            .query_map(params![household.to_text(), after, limit], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?),
                ))
            })
            .map_err(db)?;
        rows.map(|row| {
            let (address, columns) = row.map_err(db)?;
            let address = FileAddress::parse(&address)
                .map_err(|e| StorageError(format!("reading a record: {e}")))?;
            Ok((address, file_meta_of(columns)?))
        })
        .collect()
    }
    fn drop_file(&mut self, household: &HouseholdId, address: &FileAddress) -> StoreResult<()> {
        self.0
            .execute(
                "DELETE FROM file WHERE household = ?1 AND address = ?2",
                [household.to_text(), address.to_text()],
            )
            .map_err(db)?;
        Ok(())
    }
    fn copies(&mut self, household: &HouseholdId) -> StoreResult<Vec<(String, StoredCopy)>> {
        let mut stmt = self
            .0
            .prepare("SELECT id, state FROM copy WHERE household = ?1 ORDER BY id")
            .map_err(db)?;
        let rows = stmt
            .query_map([household.to_text()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(db)?;
        rows.map(|row| {
            let (id, state) = row.map_err(db)?;
            Ok((id, parse(&state)?))
        })
        .collect()
    }
    fn put_copy(
        &mut self,
        household: &HouseholdId,
        id: &str,
        copy: &StoredCopy,
    ) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO copy (household, id, state) VALUES (?1, ?2, ?3)",
                params![household.to_text(), id, json(copy)?],
            )
            .map_err(db)?;
        Ok(())
    }
    fn delete_copy(&mut self, household: &HouseholdId, id: &str) -> StoreResult<()> {
        self.0
            .execute(
                "DELETE FROM copy WHERE household = ?1 AND id = ?2",
                params![household.to_text(), id],
            )
            .map_err(db)?;
        self.0
            .execute(
                "DELETE FROM copy_part WHERE household = ?1 AND id = ?2",
                params![household.to_text(), id],
            )
            .map_err(db)?;
        Ok(())
    }
    fn copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
    ) -> StoreResult<Option<Vec<u8>>> {
        self.0
            .query_row(
                "SELECT part FROM copy_part WHERE household = ?1 AND id = ?2 AND idx = ?3",
                params![household.to_text(), id, i64::from(index)],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)
    }
    fn put_copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
        part: &[u8],
    ) -> StoreResult<()> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO copy_part (household, id, idx, part) VALUES (?1, ?2, ?3, ?4)",
                params![household.to_text(), id, i64::from(index), part],
            )
            .map_err(db)?;
        Ok(())
    }
    fn wakes(&mut self, household: &HouseholdId) -> StoreResult<Vec<(DeviceId, String)>> {
        let mut stmt = self
            .0
            .prepare("SELECT device, address FROM wake WHERE household = ?1 ORDER BY device")
            .map_err(db)?;
        let rows = stmt
            .query_map([household.to_text()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(db)?;
        rows.map(|row| {
            let (device, address) = row.map_err(db)?;
            Ok((
                DeviceId::parse(&device)
                    .map_err(|e| StorageError(format!("reading a record: {e}")))?,
                address,
            ))
        })
        .collect()
    }
    fn clear_wake(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<()> {
        self.0
            .execute(
                "DELETE FROM wake WHERE household = ?1 AND device = ?2",
                [household.to_text(), device.to_text()],
            )
            .map_err(db)?;
        Ok(())
    }
    fn households_after(
        &mut self,
        after: Option<&HouseholdId>,
        limit: usize,
    ) -> StoreResult<Vec<HouseholdId>> {
        let after = after.map(|a| a.to_text()).unwrap_or_default();
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self
            .0
            .prepare("SELECT id FROM household WHERE id > ?1 ORDER BY id LIMIT ?2")
            .map_err(db)?;
        let rows = stmt
            .query_map(params![after, limit], |r| r.get::<_, String>(0))
            .map_err(db)?;
        rows.map(|row| {
            HouseholdId::parse(&row.map_err(db)?)
                .map_err(|e| StorageError(format!("reading a record: {e}")))
        })
        .collect()
    }
}
