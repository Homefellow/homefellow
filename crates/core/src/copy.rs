//! Copies of the household (formats section 15), as the record sees them: writing one of the record up to a
//! mailbox position, and loading one as a union, all of it or none of it: nothing the device holds is deleted.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use rusqlite::params;
use sha2::Digest;

use homefellow_protocol::copy::{
    check_header, BodyPlan, CopyKey, CopyOpener, CopyReader, CopyRecord, CopySeal, CopyWriter,
};
use homefellow_protocol::{
    DeviceId, DeviceSigningKey, EntryId, Hlc, HouseholdId, MemberList, Moment, Received,
};

use crate::apply::{insert_log, insert_state, NewState};
use crate::error::{CoreError, Result};
use crate::schema::TABLES;
use crate::sql::q;
use crate::store::{load_entry, load_state, save_state, DeviceState, Store};

/// Who makes a copy and what it says of the household.
pub struct CopyMaker<'a> {
    /// The household.
    pub household: HouseholdId,
    /// This device, which signs it.
    pub device: DeviceId,
    /// Its signing key.
    pub signing: &'a DeviceSigningKey,
    /// The member list's version as this device has checked it.
    pub list_version: u64,
    /// The household key in force.
    pub key_number: u32,
    /// The last mailbox number it holds in order: the copy's position.
    pub position: u64,
    /// When, by its clock.
    pub now: Moment,
    /// Its recorded gaps at or below its position (formats section 14).
    pub gaps: Vec<[u64; 2]>,
    /// Optional household recovery signing key (`RecoveryCode::signing_key`), attached when an adult device
    /// writes a backup so the header is cryptographically self-authenticating under the 24 recovery words.
    pub recovery_signing: Option<&'a DeviceSigningKey>,
}

/// What a copy written holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyMade {
    /// Its position.
    pub position: u64,
    /// How many records.
    pub records: u64,
    /// How many bytes were written: the copy's whole length, as a carrier sends it.
    pub bytes: u64,
    /// The SHA-256 of those bytes, in hex: for a carrier to check what arrived before handing it over.
    pub sha256: String,
    /// Non-displaced entries absent from the file, including unconfirmed ones.
    pub omitted: u64,
    /// This device's entries that lack a mailbox number or receipt stamp.
    pub unconfirmed: u64,
}

/// What loading a copy did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyLoaded {
    /// The copy's position, now this device's.
    pub position: u64,
    /// How many records it held.
    pub records: u64,
    /// The device that made it.
    pub made_by: DeviceId,
    /// The maker's recorded gaps, from the header.
    pub gaps: Vec<[u64; 2]>,
    /// How many of its records this device didn't hold.
    pub added: u64,
}

/// What a copy is checked against when it's loaded.
pub struct CopyCheck<'a> {
    /// This device's household.
    pub household: HouseholdId,
    /// The member list this device has checked.
    pub list: &'a MemberList,
    /// What opens it.
    pub opener: CopyOpener<'a>,
    /// Side by side: the SHA-256, in hex, of the secret this device's code showed.
    pub pairing: Option<&'a str>,
}

fn bad(e: homefellow_protocol::Error) -> CoreError {
    CoreError::BadCopy(e)
}

impl Store {
    /// Every record this device holds up to `position`, in the copy's order, each handed to `f`.
    fn each_record(
        &self,
        position: u64,
        f: &mut dyn FnMut(&CopyRecord) -> Result<()>,
    ) -> Result<(u64, u64)> {
        let me = load_state(&self.conn)?.device.to_text();
        let mut query = self.conn.prepare(
            r#"SELECT "log", "mailbox", "stamp", "held", "device" = ?1, "state" != 'displaced'
               FROM "entry_state" ORDER BY "mailbox", "device", "number""#,
        )?;
        let mut rows = query.query([&me])?;
        let (mut omitted, mut unconfirmed) = (0, 0);
        while let Some(row) = rows.next()? {
            let own: bool = row.get(4)?;
            let active: bool = row.get(5)?;
            let (Some(mailbox), Some(stamp)) =
                (row.get::<_, Option<i64>>(1)?, row.get::<_, Option<i64>>(2)?)
            else {
                omitted += u64::from(active);
                unconfirmed += u64::from(active && own);
                continue;
            };
            // Keep our numbered entries above the position too. A lost
            // acknowledgement cannot be inferred from the unsent queue.
            if !own && mailbox > position as i64 {
                omitted += u64::from(active);
                continue;
            }
            let log: String = row.get(0)?;
            let held: bool = row.get(3)?;
            let stamp = Moment::from_millis(stamp)?;
            let mailbox = u64::try_from(mailbox)
                .map_err(|_| bad(homefellow_protocol::Error::Format("mailbox number".into())))?;
            let record = if held {
                let json: String = self.conn.query_row(
                    r#"SELECT "json" FROM "held" WHERE "log" = ?1"#,
                    [&log],
                    |r| r.get(0),
                )?;
                CopyRecord::held(&json, mailbox, stamp)?
            } else {
                let Some(entry) = load_entry(&self.conn, &EntryId::parse(&log)?)? else {
                    omitted += u64::from(active);
                    continue;
                };
                CopyRecord::known(&entry, mailbox, stamp)?
            };
            f(&record)?;
        }
        Ok((omitted, unconfirmed))
    }

    /// Writes a copy of the record up to the maker's position to `out`, as a stream: the records are read twice
    /// (once to count and hash them for the header, once to seal them), never held whole.
    pub fn write_copy(
        &self,
        maker: &CopyMaker<'_>,
        seal: CopySeal,
        key: CopyKey,
        out: &mut dyn std::io::Write,
    ) -> Result<CopyMade> {
        let _snapshot = self.household_snapshot()?;
        let mut plan = BodyPlan::new();
        let (omitted, unconfirmed) = self.each_record(maker.position, &mut |r| {
            plan.add(&r.line()?);
            Ok(())
        })?;
        let mut header = plan.header(
            maker.household,
            maker.device,
            maker.now,
            maker.position,
            maker.list_version,
            maker.key_number,
            seal,
        );
        header.gaps = maker.gaps.clone();
        if let Some(rk) = maker.recovery_signing {
            header.sign_recovery(rk)?;
        }
        let records = header.records;
        let mut writer = CopyWriter::new(header, maker.device, maker.signing, key)?;
        let mut bytes = 0u64;
        let mut hash = sha2::Sha256::new();
        let mut put = |b: &[u8]| -> Result<()> {
            out.write_all(b).map_err(|e| {
                bad(homefellow_protocol::Error::Format(format!(
                    "writing the copy: {e}"
                )))
            })?;
            bytes += b.len() as u64;
            hash.update(b);
            Ok(())
        };
        put(&writer.start())?;
        self.each_record(maker.position, &mut |r| {
            let chunks = writer.push(&r.line()?)?;
            put(&chunks)
        })?;
        put(&writer.finish()?)?;
        Ok(CopyMade {
            position: maker.position,
            records,
            bytes,
            sha256: hex::encode(hash.finalize()),
            omitted,
            unconfirmed,
        })
    }

    /// Loads a copy from a file as a union, in one transaction: all of it or none of it. The records this device
    /// lacks are added; an entry it holds already only learns a bundle number or stamp it didn't know. Nothing is
    /// deleted. Every shared table is then worked out from all of it, as a rebuild works it out. `settings` are
    /// written in the same transaction, given the copy's position and gaps.
    pub(crate) fn load_copy_file(
        &mut self,
        path: &Path,
        check: CopyCheck<'_>,
        settings: &CopySettings<'_>,
    ) -> Result<CopyLoaded> {
        let mut file = std::fs::File::open(path).map_err(|e| {
            bad(homefellow_protocol::Error::Format(format!(
                "the copy file: {e}"
            )))
        })?;
        let now = self.now();
        let tx = self.conn.transaction()?;
        let mut state = load_state(&tx)?;
        let mut reader = CopyReader::new();
        let mut buf = vec![0u8; 256 * 1024];
        let mut unlocked = false;
        let mut opener = Some(check.opener);
        let mut made_by = None;
        let mut position = 0;
        let mut gaps = Vec::new();
        let mut records = 0u64;
        let mut added = 0u64;
        loop {
            let n = file.read(&mut buf).map_err(|e| {
                bad(homefellow_protocol::Error::Format(format!(
                    "reading the copy: {e}"
                )))
            })?;
            let got = reader.feed(&buf[..n]).map_err(bad)?;
            if !unlocked {
                if let Some(h) = reader.header() {
                    check_header(h, &check.household, check.list).map_err(bad)?;
                    if let Some(want) = check.pairing {
                        let pairing = match &h.body.seal {
                            homefellow_protocol::copy::CopySeal::Device { pairing, .. } => {
                                pairing.as_deref()
                            }
                            _ => None,
                        };
                        if pairing != Some(want) {
                            return Err(bad(homefellow_protocol::Error::Format(
                                "a copy for another pairing".into(),
                            )));
                        }
                    }
                    if !homefellow_protocol::mailbox::gaps_ok(&h.body.gaps)
                        || h.body.gaps.last().is_some_and(|g| g[1] > h.body.position)
                    {
                        return Err(bad(homefellow_protocol::Error::Format(
                            "a copy's gaps".into(),
                        )));
                    }
                    made_by = Some(h.body.made_by);
                    position = h.body.position;
                    gaps = h.body.gaps.clone();
                    reader
                        .unlock(
                            opener
                                .take()
                                .ok_or_else(|| bad(homefellow_protocol::Error::CannotOpen))?,
                        )
                        .map_err(bad)?;
                    unlocked = true;
                    for r in reader.feed(&[]).map_err(bad)? {
                        added += u64::from(stage(&tx, &r, &mut state, now)?);
                        records += 1;
                    }
                }
            }
            for r in got {
                added += u64::from(stage(&tx, &r, &mut state, now)?);
                records += 1;
            }
            if n == 0 {
                break;
            }
        }
        reader.finish().map_err(bad)?;
        let made_by =
            made_by.ok_or_else(|| bad(homefellow_protocol::Error::Format("no header".into())))?;
        save_state(&tx, &state)?;
        // Worked out again from all of it, from scratch, as a rebuild does.
        rederive(&tx)?;
        // An entry of this device's that lost its number to one in the copy will never be taken by the mailbox.
        tx.execute(r#"DELETE FROM "unsent" WHERE "log" IN (SELECT "log" FROM "entry_state" WHERE "state" = 'displaced')"#, [])?;
        for (name, value) in settings(position, &gaps, &tx)? {
            tx.execute(
                r#"INSERT INTO "setting" ("name", "value") VALUES (?1, ?2) ON CONFLICT ("name") DO UPDATE SET "value" = excluded."value""#,
                params![name, value],
            )?;
        }
        tx.commit()?;
        Ok(CopyLoaded {
            position,
            records,
            made_by,
            gaps,
            added,
        })
    }

    /// Where `device`'s entries go on from past a hole that won't fill (only ever rises).
    pub(crate) fn set_restart(&mut self, device: &DeviceId, from: u64) -> Result<()> {
        if crate::apply::restart_of(&self.conn, device)?.is_some_and(|r| r >= from) {
            return Ok(());
        }
        self.conn.execute(
            r#"INSERT INTO "setting" ("name", "value") VALUES (?1, ?2) ON CONFLICT ("name") DO UPDATE SET "value" = excluded."value""#,
            params![format!("sync.restart.{}", device.to_text()), from.to_string()],
        )?;
        Ok(())
    }

    /// Past a hole that won't fill (formats section 5): each device's (or `only`'s) entries waiting behind a hole
    /// are taken from the first one held after it, in order. The device's restart point only rises.
    pub(crate) fn go_on_past_holes(&mut self, only: Option<DeviceId>) -> Result<u64> {
        let me = load_state(&self.conn)?.device;
        let tx = self.conn.transaction()?;
        let rows: Vec<(String, i64)> = tx
            .prepare(r#"SELECT "device", MIN("number") FROM "entry_state" WHERE "state" = 'waiting' GROUP BY "device""#)?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut moved = 0;
        for (device, first) in rows {
            let device = DeviceId::parse(&device)?;
            if device == me || only.is_some_and(|o| o != device) {
                continue;
            }
            let first = u64::try_from(first).unwrap_or(0);
            if crate::apply::restart_of(&tx, &device)?.is_some_and(|r| r >= first) {
                continue;
            }
            tx.execute(
                r#"INSERT INTO "setting" ("name", "value") VALUES (?1, ?2) ON CONFLICT ("name") DO UPDATE SET "value" = excluded."value""#,
                params![format!("sync.restart.{}", device.to_text()), first.to_string()],
            )?;
            crate::apply::sequence(&tx, &device)?;
            moved += 1;
        }
        tx.commit()?;
        Ok(moved)
    }

    /// The mailbox numbers of the entries this device holds within `first..=last`.
    pub(crate) fn held_numbers(
        &self,
        first: u64,
        last: u64,
    ) -> Result<std::collections::BTreeSet<u64>> {
        held_numbers(&self.conn, first, last)
    }

    /// Whether this device holds any entry numbered within one of `gaps`.
    pub(crate) fn holds_any_in(&self, gaps: &[[u64; 2]]) -> Result<bool> {
        for [a, b] in gaps {
            let any: bool = self.conn.query_row(
                r#"SELECT EXISTS (SELECT 1 FROM "entry_state" WHERE "mailbox" BETWEEN ?1 AND ?2)"#,
                params![*a as i64, (*b).min(i64::MAX as u64) as i64],
                |r| r.get(0),
            )?;
            if any {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Works every shared table out again from the record, from scratch, as a rebuild does.
pub(crate) fn rederive(tx: &rusqlite::Connection) -> Result<()> {
    tx.execute_batch(
        r#"UPDATE "entry_state" SET "state" = 'waiting';
           DELETE FROM "device_seq"; DELETE FROM "winner"; DELETE FROM "taken_back";"#,
    )?;
    for t in TABLES {
        tx.execute(&format!("DELETE FROM {}", q(t.name)), [])?;
    }
    crate::rebuild::derive(tx)
}

/// The local settings written with a loaded copy, in its transaction: given the copy's position, its gaps and the
/// transaction (to read what the device now holds), the names and values to set.
pub(crate) type CopySettings<'a> =
    dyn Fn(u64, &[[u64; 2]], &rusqlite::Connection) -> Result<Vec<(String, String)>> + 'a;

pub(crate) fn held_numbers(
    conn: &rusqlite::Connection,
    first: u64,
    last: u64,
) -> Result<std::collections::BTreeSet<u64>> {
    if first > last {
        return Ok(Default::default());
    }
    let rows: Vec<i64> = conn
        .prepare(
            r#"SELECT DISTINCT "mailbox" FROM "entry_state" WHERE "mailbox" BETWEEN ?1 AND ?2"#,
        )?
        .query_map(
            params![first as i64, last.min(i64::MAX as u64) as i64],
            |r| r.get(0),
        )?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|n| u64::try_from(n).ok())
        .collect())
}

pub(crate) fn carried_from(conn: &rusqlite::Connection) -> Result<BTreeMap<String, (u64, u64)>> {
    let me = load_state(conn)?.device.to_text();
    let rows: Vec<(String, i64, Option<i64>)> = conn
        .prepare(r#"SELECT "device", "number", "mailbox" FROM "entry_state" WHERE "state" != 'displaced' AND "device" != ?1 ORDER BY "device", "number""#)?
        .query_map([&me], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for (device, number, mailbox) in rows {
        let (at, last) = out.get(&device).copied().unwrap_or((0, 0));
        // Only the run from 1 with no hole.
        if u64::try_from(number).ok() == last.checked_add(1) {
            let m = mailbox.and_then(|m| u64::try_from(m).ok()).unwrap_or(at);
            out.insert(device, (at.max(m), last + 1));
        }
    }
    Ok(out)
}

/// Puts one record in the record, or, for one of this device's own it already holds, learns its number and stamp.
///
/// The device's clock learns from each record as from an entry received, so what it saves next comes after
/// everything in the copy; one of its own it didn't hold (lost in a crash after sending) moves its count on.
fn stage(
    conn: &rusqlite::Connection,
    r: &CopyRecord,
    state: &mut DeviceState,
    now: Moment,
) -> Result<bool> {
    let received = r.received().map_err(bad)?;
    let (id, device, number, clock, needs) = match &received {
        Received::Known(e) => {
            e.check().map_err(bad)?;
            (e.id, e.device, e.number, e.clock, e.needs)
        }
        Received::Held(h) => (h.id, h.device, h.number, h.clock, h.needs),
    };
    state.hlc.receive(&clock, Some(r.stamp), now)?;
    if device == state.device {
        state.count = state.count.max(number);
        if (clock.time(), clock.counter()) > (state.hlc.time(), state.hlc.counter()) {
            state.hlc = Hlc::from_parts(clock.time(), clock.counter())?;
        }
    }
    let held: bool = conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "entry_state" WHERE "log" = ?1)"#,
        [id.to_text()],
        |row| row.get(0),
    )?;
    if held {
        crate::apply::set_stamp(conn, &id, r.stamp, Some(r.mailbox))?;
        return Ok(false);
    }
    // Understood if this store knows the rules it needs (matching `sync::receive_one`).
    let understood = if !homefellow_protocol::rules_cover(state.rules_version, needs) {
        None
    } else {
        match &received {
            Received::Known(e) => Some(e.clone()),
            Received::Held(h) => {
                crate::sync::read_held(&h.json, &id, &device, number, &clock, needs)
            }
        }
    };
    let held_json = match (&understood, &received) {
        (Some(_), _) => None,
        (None, Received::Held(h)) => Some(h.json.clone()),
        (None, Received::Known(e)) => {
            Some(String::from_utf8_lossy(&e.to_canonical_json()?).into_owned())
        }
    };
    if let Some(e) = &understood {
        insert_log(conn, e)?;
    }
    insert_state(
        conn,
        &NewState {
            id,
            device,
            number,
            clock,
            needs,
            stamp: Some(r.stamp),
            mailbox: Some(r.mailbox),
            held_json: held_json.as_deref(),
        },
    )?;
    Ok(true)
}
