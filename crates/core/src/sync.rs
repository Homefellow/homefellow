//! What package F calls: entries from elsewhere, the mailbox's stamps, the unsent queue, and how far this
//! device has each other device's entries. Also `upgrade`, which applies what was held.

use std::collections::BTreeMap;

use rusqlite::params;

use homefellow_protocol::canonical::is_safe_count;
use homefellow_protocol::{Clock, DeviceId, Entry, EntryId, Hlc, Moment, Received};

use crate::apply::{self, NewState};
use crate::error::{CoreError, Result};
use crate::store::{load_entry, load_state, save_state, DeviceProgress, FailAt, Store};

/// One entry collected from the mailbox, with what the mailbox added to its bundle. Package F has checked the
/// bundle's signature and that its device belonged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    /// The entry, as `Bundle::open` gave it.
    pub entry: Received,
    /// Its bundle's number in the household's count.
    pub mailbox_number: u64,
    /// When the mailbox received its bundle.
    pub stamp: Moment,
}

/// What became of one incoming entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Already held; at most its stamp was learnt.
    Duplicate,
    /// Stored; an earlier entry from its device is missing, so it waits.
    Waiting,
    /// Stored and applied (with any later entries from its device that were waiting for it).
    Applied,
    /// Stored; it needs newer rules, so nothing in it is applied until `upgrade`.
    Held,
    /// Stored; its clock wasn't later than its device's previous entry, so none of its changes can win.
    Ignored,
}

impl Store {
    /// Takes entries from elsewhere, one transaction each. They are never checked against this device's tables.
    /// Each moves the clock, even one held or ignored.
    pub fn receive(&mut self, incoming: &[Incoming]) -> Vec<Result<Outcome>> {
        incoming.iter().map(|i| self.receive_one(i)).collect()
    }

    pub(crate) fn receive_one(&mut self, inc: &Incoming) -> Result<Outcome> {
        let now = self.now();
        #[cfg(test)]
        let fail = self.fail;
        let check = |_at: FailAt| -> Result<()> {
            #[cfg(test)]
            crate::store::check_fail(fail, crate::store::FailPoint::Receive(_at))?;
            Ok(())
        };
        // `Bundle::open` checks what it gives, but these are plain structs: check again before trusting a number.
        let (id, device, number, clock, needs) = match &inc.entry {
            Received::Known(e) => {
                e.check()?;
                (e.id, e.device, e.number, e.clock, e.needs)
            }
            Received::Held(h) => {
                if h.number == 0
                    || !is_safe_count(h.number)
                    || h.clock.device() != h.device
                    || h.needs == 0
                {
                    return Err(CoreError::Protocol(homefellow_protocol::Error::Format(
                        "held entry's number, clock or needs".into(),
                    )));
                }
                (h.id, h.device, h.number, h.clock, h.needs)
            }
        };
        let tx = self.conn.transaction()?;
        if apply::holds(&tx, &id)? {
            learn(&tx, &id, device, number, inc.stamp, inc.mailbox_number)?;
            tx.commit()?;
            return Ok(Outcome::Duplicate);
        }
        let mut state = load_state(&tx)?;
        state.hlc.receive(&clock, Some(inc.stamp), now)?;
        if device == state.device {
            // A device can meet its own entries (formats section 5): one it lost in a crash after sending it is
            // taken as its own, and it carries on counting, and its clock, from after it.
            state.count = state.count.max(number);
            if (clock.time(), clock.counter()) > (state.hlc.time(), state.hlc.counter()) {
                state.hlc = Hlc::from_parts(clock.time(), clock.counter())?;
            }
        }
        save_state(&tx, &state)?;
        // Understood if this build knows the rules it needs; a held entry from the protocol crate's point of view
        // may still be readable by a store told it knows newer rules.
        let understood: Option<Entry> =
            if !homefellow_protocol::rules_cover(state.rules_version, needs) {
                None
            } else {
                match &inc.entry {
                    Received::Known(e) => Some(e.clone()),
                    Received::Held(h) => read_held(&h.json, &id, &device, number, &clock, needs),
                }
            };
        let held_json = match (&understood, &inc.entry) {
            (Some(_), _) => None,
            (None, Received::Held(h)) => Some(h.json.clone()),
            (None, Received::Known(e)) => {
                Some(String::from_utf8_lossy(&e.to_canonical_json()?).into_owned())
            }
        };
        if let Some(e) = &understood {
            apply::insert_log(&tx, e)?;
        }
        apply::insert_state(
            &tx,
            &NewState {
                id,
                device,
                number,
                clock,
                needs,
                stamp: Some(inc.stamp),
                mailbox: Some(inc.mailbox_number),
                held_json: held_json.as_deref(),
            },
        )?;
        check(FailAt::AfterRecord)?;
        apply::choose(&tx, &device, number)?;
        apply::sequence(&tx, &device)?;
        // An entry from a hole its device's entries went on past (formats section 5): it takes its place, and
        // everything is worked out again.
        if apply::restart_of(&tx, &device)?.is_some() {
            let next: Option<i64> = tx
                .query_row(
                    r#"SELECT "next" FROM "device_seq" WHERE "device" = ?1"#,
                    [device.to_text()],
                    |r| r.get(0),
                )
                .ok();
            if next.is_some_and(|n| (number as i64) < n) {
                crate::copy::rederive(&tx)?;
            }
        }
        let (state, held): (String, bool) = tx.query_row(
            r#"SELECT "state", "held" FROM "entry_state" WHERE "log" = ?1"#,
            [id.to_text()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        check(FailAt::BeforeCommit)?;
        tx.commit()?;
        Ok(match (state.as_str(), held) {
            ("waiting", _) => Outcome::Waiting,
            ("ignored" | "displaced", _) => Outcome::Ignored,
            (_, true) => Outcome::Held,
            _ => Outcome::Applied,
        })
    }

    /// The mailbox stamped this device's entries `ids` when it received their bundle, numbered
    /// `mailbox_number`. A stamp can make an entry count as earlier, and so change some winners.
    pub fn stamped(&mut self, ids: &[EntryId], stamp: Moment, mailbox_number: u64) -> Result<()> {
        let tx = self.conn.transaction()?;
        for id in ids {
            if !apply::holds(&tx, id)? {
                return Err(CoreError::UnknownEntry(*id));
            }
            let (device, number): (String, i64) = tx.query_row(
                r#"SELECT "device", "number" FROM "entry_state" WHERE "log" = ?1"#,
                [id.to_text()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            learn(
                &tx,
                id,
                DeviceId::parse(&device)?,
                number.max(0) as u64,
                stamp,
                mailbox_number,
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Status counts the same queue as `unsent` without materializing each change.
    pub fn unsent_count(&self) -> Result<u64> {
        let n: i64 = self.conn.query_row(
            r#"SELECT COUNT(*) FROM "unsent" u JOIN "log" l ON l."id" = u."log""#,
            [],
            |r| r.get(0),
        )?;
        Ok(n.max(0) as u64)
    }

    /// This device's entries the mailbox doesn't have yet, in the order of their numbers.
    pub fn unsent(&self) -> Result<Vec<Entry>> {
        self.unsent_until(|_| Ok(false))
    }

    /// Leave the first entry of the next bundle in the durable queue.
    pub(crate) fn unsent_until(
        &self,
        mut starts_next: impl FnMut(&Entry) -> Result<bool>,
    ) -> Result<Vec<Entry>> {
        let mut stmt = self.conn.prepare(
            r#"SELECT u."log" FROM "unsent" u JOIN "log" l ON l."id" = u."log" ORDER BY l."number""#,
        )?;
        let mut entries = Vec::new();
        for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
            let id = EntryId::parse(&row?)?;
            let entry = load_entry(&self.conn, &id)?.ok_or(CoreError::UnknownEntry(id))?;
            if starts_next(&entry)? {
                break;
            }
            entries.push(entry);
        }
        Ok(entries)
    }

    /// The mailbox has these entries now; they're no longer unsent.
    pub fn mark_sent(&mut self, ids: &[EntryId]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for id in ids {
            tx.execute(r#"DELETE FROM "unsent" WHERE "log" = ?1"#, [id.to_text()])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// This device's own entries numbered after `after` that count (none displaced), in number order: what
    /// to send again when the mailbox says its numbers stop at `after`. At most `limit` of them.
    pub fn own_entries_after(&self, after: u64, limit: usize) -> Result<Vec<Entry>> {
        let me = load_state(&self.conn)?.device;
        let after = i64::try_from(after).unwrap_or(i64::MAX);
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let ids: Vec<String> = self
            .conn
            .prepare(
                r#"SELECT s."log" FROM "entry_state" s JOIN "log" l ON l."id" = s."log"
                   WHERE s."device" = ?1 AND s."number" > ?2 AND s."state" != 'displaced'
                   ORDER BY s."number" LIMIT ?3"#,
            )?
            .query_map(params![me.to_text(), after, limit], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.iter()
            .map(|id| {
                load_entry(&self.conn, &EntryId::parse(id)?)?
                    .ok_or(CoreError::UnknownEntry(EntryId::parse(id)?))
            })
            .collect()
    }

    /// This device's own entries that lost their number to another entry with the same number from the
    /// mailbox (formats section 5). Their changes are not redone; the app may tell the person.
    pub fn displaced_own(&self) -> Result<Vec<EntryId>> {
        let me = load_state(&self.conn)?.device;
        let ids: Vec<String> = self
            .conn
            .prepare(r#"SELECT "log" FROM "entry_state" WHERE "device" = ?1 AND "state" = 'displaced' ORDER BY "number""#)?
            .query_map([me.to_text()], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.iter().map(|id| Ok(EntryId::parse(id)?)).collect()
    }

    /// Empties every table, shared and local, and takes a new device id, in one transaction: for a phone
    /// restored from a backup, which has the database but not the keys and so must not carry on as the old
    /// device. Nothing unsent from the old identity is kept as this device's own. Returns the new id.
    pub fn start_over_as_new_device(&mut self) -> Result<DeviceId> {
        let tx = self.conn.transaction()?;
        // How to wake this device is the device's, not the household's: it's kept (formats section 18).
        let wake: Option<String> = tx
            .query_row(
                r#"SELECT "value" FROM "setting" WHERE "name" = 'sync.wake_address'"#,
                [],
                |r| r.get(0),
            )
            .ok();
        let tables: Vec<String> = tx
            .prepare(r#"SELECT "name" FROM "sqlite_master" WHERE "type" = 'table' AND "name" NOT LIKE 'sqlite_%' AND "name" != 'device_state'"#)?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for t in tables {
            tx.execute(&format!("DELETE FROM {}", crate::sql::q(&t)), [])?;
        }
        let device = DeviceId::random();
        // The clock is kept: it only ever goes up, and keeping it costs nothing.
        tx.execute(
            r#"UPDATE "device_state" SET "device" = ?1, "count" = 0"#,
            [device.to_text()],
        )?;
        if let Some(w) = wake {
            tx.execute(
                r#"INSERT INTO "setting" ("name", "value") VALUES ('sync.wake_address', ?1)"#,
                [w],
            )?;
        }
        tx.commit()?;
        Ok(device)
    }

    /// Writes the write-ahead log into the database and rebuilds the file, so rows deleted before leave nothing
    /// readable in either.
    pub(crate) fn compact(&mut self) -> Result<()> {
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        self.conn.execute_batch("VACUUM")?;
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// For each device this one has entries from (itself included), how far they're here in order and the
    /// highest number held. A gap between the two means something is missing.
    pub fn progress(&self) -> Result<BTreeMap<DeviceId, DeviceProgress>> {
        let rows: Vec<(String, i64, Option<i64>)> = self
            .conn
            .prepare(
                r#"SELECT s."device", MAX(s."number"), (SELECT d."next" FROM "device_seq" d WHERE d."device" = s."device")
                   FROM "entry_state" s GROUP BY s."device""#,
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .map(|(d, highest, next)| {
                let in_order = next.unwrap_or(1).saturating_sub(1).max(0) as u64;
                Ok((
                    DeviceId::parse(&d)?,
                    DeviceProgress {
                        in_order,
                        highest: highest.max(0) as u64,
                    },
                ))
            })
            .collect()
    }

    /// Moves to a newer version of the rules and applies whatever was held and is now understood, with the
    /// same result as if it had been understood when it arrived. A lower version is refused.
    pub fn upgrade(&mut self, rules_version: u32) -> Result<()> {
        let tx = self.conn.transaction()?;
        let mut state = load_state(&tx)?;
        if !homefellow_protocol::rules_cover(rules_version, state.rules_version) {
            return Err(CoreError::RulesVersionLower {
                stored: state.rules_version,
                build: rules_version,
            });
        }
        state.rules_version = rules_version;
        save_state(&tx, &state)?;
        let held: Vec<(String, String, String, u32)> = tx
            .prepare(
                r#"SELECT s."log", s."state", h."json", s."needs" FROM "entry_state" s JOIN "held" h ON h."log" = s."log"
                   WHERE s."held" = 1 AND s."needs" <= ?1 ORDER BY s."device", s."number""#,
            )?
            .query_map([rules_version as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (log, entry_state, json, needs) in held {
            if !homefellow_protocol::rules_cover(rules_version, needs) {
                continue;
            }
            let id = EntryId::parse(&log)?;
            // Still unreadable by these rules: it stays held.
            let (device, number, clock): (String, i64, String) = tx.query_row(
                r#"SELECT "device", "number", "clock" FROM "entry_state" WHERE "log" = ?1"#,
                [&log],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let (device, clock) = (DeviceId::parse(&device)?, Clock::parse(&clock)?);
            let Some(e) = read_held(&json, &id, &device, number.max(0) as u64, &clock, needs)
            else {
                continue;
            };
            apply::insert_log(&tx, &e)?;
            tx.execute(
                r#"UPDATE "entry_state" SET "held" = 0 WHERE "log" = ?1"#,
                [&log],
            )?;
            tx.execute(r#"DELETE FROM "held" WHERE "log" = ?1"#, [&log])?;
            // Its place in its device's order was settled on arrival; a waiting one is applied when its turn comes.
            if entry_state == "kept" {
                apply::activate(&tx, &id)?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// How many entries are held because they need newer rules.
    pub fn held_count(&self) -> Result<u64> {
        let n: i64 = self
            .conn
            .query_row(r#"SELECT COUNT(*) FROM "held""#, params![], |r| r.get(0))?;
        Ok(n.max(0) as u64)
    }
}

/// A held entry's JSON, read by these rules, if it reads and agrees with the fields it came with.
pub(crate) fn read_held(
    json: &str,
    id: &EntryId,
    device: &DeviceId,
    number: u64,
    clock: &Clock,
    needs: u32,
) -> Option<Entry> {
    Entry::from_json(json.as_bytes()).ok().filter(|e| {
        e.id == *id
            && e.device == *device
            && e.number == number
            && e.clock == *clock
            && e.needs == needs
    })
}

/// Learns an entry's stamp and bundle number again: a lower bundle number may change which entry counts for its
/// number, and an earlier stamp may change winners.
fn learn(
    conn: &rusqlite::Connection,
    id: &EntryId,
    device: DeviceId,
    number: u64,
    stamp: Moment,
    mailbox: u64,
) -> Result<()> {
    let learnt = apply::set_stamp(conn, id, stamp, Some(mailbox))?;
    if learnt.mailbox {
        apply::choose(conn, &device, number)?;
    }
    if learnt.effective_clock {
        restamped(conn, id)?;
    }
    Ok(())
}

/// An applied entry's effective clock changed: every line it touches is worked out again.
fn restamped(conn: &rusqlite::Connection, id: &EntryId) -> Result<()> {
    if !apply::is_applied(conn, id)? {
        return Ok(());
    }
    match load_entry(conn, id)? {
        Some(e) => apply::recompute_lines(conn, &e),
        None => Ok(()),
    }
}
