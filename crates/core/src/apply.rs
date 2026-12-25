//! Applying entries: each device's entries in the order of their numbers, which change wins each line, undo,
//! and whether a row is there. Everything here runs inside the caller's transaction.

use std::collections::BTreeSet;

use rusqlite::types::Value as SqlValue;
use rusqlite::{params, Connection, OptionalExtension};

use homefellow_protocol::{
    clocks_not_rising, undo_counts, winner, Candidate, Clock, Column, DeviceId, Entry, EntryId,
    Kind, Line, Moment, Value,
};

use crate::error::{CoreError, Result};
use crate::rights;
use crate::schema::{self, ColumnType, GoneLine, TableDesc};
use crate::sql::{q, to_sql};
use crate::store::load_entry;

/// A line as stored: table, row and column as text.
pub(crate) type LineKey = (String, String, String);

pub(crate) fn line_key(line: &Line) -> LineKey {
    (
        line.table().to_owned(),
        line.row().to_text(),
        line.column().to_text(),
    )
}

fn damaged(what: &str) -> CoreError {
    CoreError::Protocol(homefellow_protocol::Error::Format(format!(
        "stored {what} is damaged"
    )))
}

/// A count from outside as SQLite stores it; one beyond its range is kept as the largest, never wrapped.
fn count(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn ms(stamp: Option<Moment>) -> Option<i64> {
    stamp.map(|m| m.as_millis())
}

fn moment(ms: Option<i64>) -> Result<Option<Moment>> {
    Ok(ms.map(Moment::from_millis).transpose()?)
}

/// Writes an understood entry into `log` and `change`.
pub(crate) fn insert_log(conn: &Connection, e: &Entry) -> Result<()> {
    conn.prepare_cached(
        r#"INSERT INTO "log" ("id", "kind", "by", "actor", "device", "number", "at", "clock", "undoes", "needs", "audience", "rank")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"#,
    )?
    .execute(params![
        e.id.to_text(),
        e.kind.as_str(),
        e.by.as_ref().map(|b| b.to_text()),
        e.actor,
        e.device.to_text(),
        // `Entry::check` keeps numbers and ranks within ±(2^53 - 1).
        e.number as i64,
        e.at.to_text(),
        e.clock.to_text(),
        e.undoes.map(|u| u.to_text()),
        e.needs as i64,
        e.audience.as_str(),
        e.rank,
    ])?;
    let mut stmt = conn.prepare_cached(
        r#"INSERT INTO "change" ("log", "seq", "table", "row", "column", "value") VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
    )?;
    for (seq, c) in e.changes.iter().enumerate() {
        let (t, r, col) = line_key(&c.line);
        stmt.execute(params![
            e.id.to_text(),
            seq as i64,
            t,
            r,
            col,
            c.value.to_json_text()?
        ])?;
    }
    Ok(())
}

/// Where an entry stands in its device's order, before it has been taken in order.
pub(crate) struct NewState<'a> {
    pub id: EntryId,
    pub device: DeviceId,
    pub number: u64,
    pub clock: Clock,
    pub needs: u32,
    pub stamp: Option<Moment>,
    pub mailbox: Option<u64>,
    /// The entry's JSON, if this version can't apply it: kept in `held` until it can.
    pub held_json: Option<&'a str>,
}

pub(crate) fn insert_state(conn: &Connection, s: &NewState<'_>) -> Result<()> {
    conn.prepare_cached(
        r#"INSERT INTO "entry_state" ("log", "device", "number", "clock", "needs", "stamp", "mailbox", "state", "held")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'waiting', ?8)"#,
    )?
    .execute(params![
        s.id.to_text(),
        s.device.to_text(),
        s.number as i64,
        s.clock.to_text(),
        s.needs as i64,
        ms(s.stamp),
        s.mailbox.map(count),
        s.held_json.is_some(),
    ])?;
    if let Some(json) = s.held_json {
        conn.execute(
            r#"INSERT INTO "held" ("log", "json") VALUES (?1, ?2)"#,
            params![s.id.to_text(), json],
        )?;
    }
    Ok(())
}

/// Whether this device already holds an entry with this id.
pub(crate) fn holds(conn: &Connection, id: &EntryId) -> Result<bool> {
    Ok(conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "entry_state" WHERE "log" = ?1)"#,
        [id.to_text()],
        |r| r.get(0),
    )?)
}

/// Whether another entry already has this device's number.
pub(crate) fn number_taken(conn: &Connection, device: &DeviceId, number: u64) -> Result<bool> {
    Ok(conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "entry_state" WHERE "device" = ?1 AND "number" = ?2)"#,
        params![device.to_text(), number as i64],
        |r| r.get(0),
    )?)
}

/// Takes a device's waiting entries in the order of their numbers, as far as there's no gap: each is ignored
/// if its clock isn't later than the last one kept from that device, and otherwise kept and, if understood,
/// applied. An ignored entry has no effect at all, an undo included (formats section 7).
pub(crate) fn sequence(conn: &Connection, device: &DeviceId) -> Result<()> {
    loop {
        let seq: Option<(i64, Option<String>)> = conn
            .query_row(
                r#"SELECT "next", "last_kept" FROM "device_seq" WHERE "device" = ?1"#,
                [device.to_text()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (next, last_kept) = seq.unwrap_or((1, None));
        let last_kept = last_kept.map(|c| Clock::parse(&c)).transpose()?;
        let found: Option<(String, String, bool, String)> = conn
            .query_row(
                r#"SELECT "log", "clock", "held", "state" FROM "entry_state"
                   WHERE "device" = ?1 AND "number" = ?2 AND "state" != 'displaced'"#,
                params![device.to_text(), next],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((log, clock, held, state)) = found else {
            // A hole: past a gap that won't fill (formats section 5), the device's entries go on from the first
            // held at or after where it restarts.
            if let Some(r) = restart_of(conn, device)?.filter(|r| *r > next as u64) {
                let first: Option<i64> = conn
                    .query_row(
                        r#"SELECT MIN("number") FROM "entry_state" WHERE "device" = ?1 AND "number" >= ?2 AND "state" != 'displaced'"#,
                        params![device.to_text(), r as i64],
                        |row| row.get(0),
                    )
                    .optional()?
                    .flatten();
                if let Some(first) = first {
                    conn.execute(
                        r#"INSERT INTO "device_seq" ("device", "next", "last_kept") VALUES (?1, ?2, ?3)
                           ON CONFLICT ("device") DO UPDATE SET "next" = excluded."next""#,
                        params![device.to_text(), first, last_kept.map(|c| c.to_text())],
                    )?;
                    continue;
                }
            }
            return Ok(());
        };
        if state != "waiting" {
            return Err(damaged("entry order"));
        }
        let clock = Clock::parse(&clock)?;
        let ignored = !clocks_not_rising(last_kept, [clock]).is_empty();
        conn.execute(
            r#"UPDATE "entry_state" SET "state" = ?2 WHERE "log" = ?1"#,
            params![log, if ignored { "ignored" } else { "kept" }],
        )?;
        let kept = if ignored { last_kept } else { Some(clock) };
        conn.execute(
            r#"INSERT INTO "device_seq" ("device", "next", "last_kept") VALUES (?1, ?2, ?3)
               ON CONFLICT ("device") DO UPDATE SET "next" = excluded."next", "last_kept" = excluded."last_kept""#,
            params![device.to_text(), next.saturating_add(1), kept.map(|c| c.to_text())],
        )?;
        if !ignored && !held {
            activate(conn, &EntryId::parse(&log)?)?;
        }
    }
}

/// Where a device's entries go on from past a hole that won't fill, if they do (formats section 5): kept as the
/// local setting `sync.restart.<device>`.
pub(crate) fn restart_of(conn: &Connection, device: &DeviceId) -> Result<Option<u64>> {
    let v: Option<String> = conn
        .query_row(
            r#"SELECT "value" FROM "setting" WHERE "name" = ?1"#,
            [format!("sync.restart.{}", device.to_text())],
            |r| r.get(0),
        )
        .optional()?;
    Ok(v.and_then(|v| v.parse().ok()))
}

/// One entry for each number (formats section 5): of the entries claiming one device's number, the one in the
/// lowest-numbered bundle counts (one not yet in a bundle comes last, then the lower entry id), and the others
/// are displaced, whatever order they arrived in. When that changes which one counts, the device's entries
/// from that number on are taken in order again.
pub(crate) fn choose(conn: &Connection, device: &DeviceId, number: u64) -> Result<()> {
    let rows: Vec<(String, Option<i64>, String)> = conn
        .prepare_cached(r#"SELECT "log", "mailbox", "state" FROM "entry_state" WHERE "device" = ?1 AND "number" = ?2"#)?
        .query_map(params![device.to_text(), number as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let Some(best) = rows
        .iter()
        .min_by(|a, b| (a.1.unwrap_or(i64::MAX), &a.0).cmp(&(b.1.unwrap_or(i64::MAX), &b.0)))
    else {
        return Ok(());
    };
    let best = best.0.clone();
    let losers: Vec<&(String, Option<i64>, String)> = rows
        .iter()
        .filter(|r| r.0 != best && r.2 != "displaced")
        .collect();
    let best_counted = rows.iter().any(|r| r.0 == best && r.2 != "displaced");
    if best_counted && losers.iter().all(|r| r.2 == "waiting") {
        // Only a newcomer lost: nothing it did was ever applied.
        for l in losers {
            displace(conn, &l.0)?;
        }
        return Ok(());
    }
    if losers.is_empty() && best_counted {
        return Ok(());
    }
    reconsider(conn, device, number, &best)
}

fn displace(conn: &Connection, log: &str) -> Result<()> {
    conn.execute(
        r#"UPDATE "entry_state" SET "state" = 'displaced' WHERE "log" = ?1"#,
        [log],
    )?;
    // The mailbox will never take a second entry under a number it already has.
    conn.execute(r#"DELETE FROM "unsent" WHERE "log" = ?1"#, [log])?;
    Ok(())
}

/// Takes back everything a device's entries from `from` on had done, makes `counts` the one entry numbered
/// `from`, and takes them in order again.
fn reconsider(conn: &Connection, device: &DeviceId, from: u64, counts: &str) -> Result<()> {
    let before: Vec<(String, String, bool)> = conn
        .prepare(r#"SELECT "log", "state", "held" FROM "entry_state" WHERE "device" = ?1 AND "number" >= ?2"#)?
        .query_map(params![device.to_text(), from as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    conn.execute(
        r#"UPDATE "entry_state" SET "state" = 'waiting' WHERE "device" = ?1 AND "number" >= ?2 AND "state" != 'displaced'"#,
        params![device.to_text(), from as i64],
    )?;
    conn.execute(
        r#"UPDATE "entry_state" SET "state" = 'waiting' WHERE "log" = ?1"#,
        [counts],
    )?;
    let others: Vec<String> = conn
        .prepare(r#"SELECT "log" FROM "entry_state" WHERE "device" = ?1 AND "number" = ?2 AND "log" != ?3"#)?
        .query_map(params![device.to_text(), from as i64, counts], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for o in others {
        displace(conn, &o)?;
    }
    let last_kept: Option<String> = conn
        .query_row(
            r#"SELECT "clock" FROM "entry_state" WHERE "device" = ?1 AND "number" < ?2 AND "state" = 'kept'
               ORDER BY "number" DESC LIMIT 1"#,
            params![device.to_text(), from as i64],
            |r| r.get(0),
        )
        .optional()?;
    if from <= 1 {
        conn.execute(
            r#"DELETE FROM "device_seq" WHERE "device" = ?1"#,
            [device.to_text()],
        )?;
    } else {
        conn.execute(
            r#"INSERT INTO "device_seq" ("device", "next", "last_kept") VALUES (?1, ?2, ?3)
               ON CONFLICT ("device") DO UPDATE SET "next" = excluded."next", "last_kept" = excluded."last_kept""#,
            params![device.to_text(), from as i64, last_kept],
        )?;
    }
    // Whatever was applied stops counting: its take-backs and its lines are worked out again without it.
    for (log, _, _) in before.iter().filter(|(_, st, h)| st == "kept" && !h) {
        let id = EntryId::parse(log)?;
        conn.execute(r#"DELETE FROM "taken_back" WHERE "log" = ?1"#, [log])?;
        let e = load_entry(conn, &id)?.ok_or_else(|| damaged("log"))?;
        if let Some(target) = e.undoes {
            untake_if_unsupported(conn, &target)?;
        }
        recompute_lines(conn, &e)?;
    }
    sequence(conn, device)
}

// Begin with the few entries naming this target via log_undoes. Starting
// with held=0 instead visits nearly the whole history on every activation.
pub(crate) const APPLIED_UNDOS: &str = r#"
    SELECT l."id" FROM "log" l WHERE l."undoes" = ?1 AND EXISTS (
        SELECT 1 FROM "entry_state" s
        WHERE s."log" = l."id" AND s."state" = 'kept' AND s."held" = 0
    )"#;

/// A target stays taken back only while an applied undo that counts still names it.
fn untake_if_unsupported(conn: &Connection, target: &EntryId) -> Result<()> {
    let Some(t) = load_entry(conn, target)? else {
        return Ok(());
    };
    let undos: Vec<String> = conn
        .prepare_cached(APPLIED_UNDOS)?
        .query_map([target.to_text()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for u in undos {
        if let Some(u) = load_entry(conn, &EntryId::parse(&u)?)? {
            if undo_counts(u.as_ref(), t.as_ref()) {
                return Ok(());
            }
        }
    }
    if conn.execute(
        r#"DELETE FROM "taken_back" WHERE "log" = ?1"#,
        [target.to_text()],
    )? > 0
    {
        recompute_lines(conn, &t)?;
    }
    Ok(())
}

/// Whether an entry is applied: kept in its device's order and understood.
pub(crate) fn is_applied(conn: &Connection, id: &EntryId) -> Result<bool> {
    Ok(conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "entry_state" WHERE "log" = ?1 AND "state" = 'kept' AND "held" = 0)"#,
        [id.to_text()],
        |r| r.get(0),
    )?)
}

fn stamp_of(conn: &Connection, id: &EntryId) -> Result<Option<Moment>> {
    let ms: Option<i64> = conn.query_row(
        r#"SELECT "stamp" FROM "entry_state" WHERE "log" = ?1"#,
        [id.to_text()],
        |r| r.get(0),
    )?;
    moment(ms)
}

/// Applies an entry that has just become applied.
pub(crate) fn activate(conn: &Connection, id: &EntryId) -> Result<()> {
    let e = load_entry(conn, id)?.ok_or_else(|| damaged("log"))?;
    if e.kind == Kind::Undo {
        // An undo whose entry hasn't arrived waits: that entry looks for it when it's applied.
        if let Some(target) = e.undoes {
            if is_applied(conn, &target)? {
                let t = load_entry(conn, &target)?.ok_or_else(|| damaged("log"))?;
                if undo_counts(e.as_ref(), t.as_ref()) {
                    take_back(conn, &t)?;
                }
            }
        }
        return Ok(());
    }
    // An undo that arrived first takes this entry back as it lands.
    let undos: Vec<String> = conn
        .prepare_cached(APPLIED_UNDOS)?
        .query_map([id.to_text()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for u in undos {
        let u = load_entry(conn, &EntryId::parse(&u)?)?.ok_or_else(|| damaged("log"))?;
        if undo_counts(u.as_ref(), e.as_ref()) {
            conn.execute(
                r#"INSERT OR IGNORE INTO "taken_back" ("log") VALUES (?1)"#,
                [id.to_text()],
            )?;
            let rows = e
                .changes
                .iter()
                .map(|c| (c.line.table().to_owned(), c.line.row().to_text()))
                .collect();
            return materialize_all(conn, rows);
        }
    }
    let mine = Candidate {
        key: id.to_text(),
        entry: e.id,
        rank: e.rank,
        clock: e.clock.effective(stamp_of(conn, id)?),
        applied: true,
        taken_back: false,
    };
    let mut rows = BTreeSet::new();
    let mut deps = rights::Deps::default();
    for c in &e.changes {
        let key = line_key(&c.line);
        deps.note(&key);
        // Rows are looked at even when the change loses: a standing add makes its row there whoever wins `gone`.
        rows.insert((key.0.clone(), key.1.clone()));
        if rights::governed(&key).is_some() {
            // Whether this change counts depends on other lines, so it's worked out once they're applied.
            continue;
        }
        // The winner index means one comparison, not a look at every change the line has had.
        let wins = match current_winner(conn, &key)? {
            None => true,
            Some(cur) => winner(&[cur, mine.clone()]).is_some_and(|w| w.key == mine.key),
        };
        if wins {
            set_winner(conn, &key, Some(&mine.key))?;
        }
    }
    rights::rework(conn, deps, &mut rows)?;
    materialize_all(conn, rows)
}

/// Marks an applied entry taken back, and gives every line it had won to its next winner.
fn take_back(conn: &Connection, target: &Entry) -> Result<()> {
    if conn.execute(
        r#"INSERT OR IGNORE INTO "taken_back" ("log") VALUES (?1)"#,
        [target.id.to_text()],
    )? == 0
    {
        return Ok(());
    }
    recompute_lines(conn, target)
}

/// Works out every line an entry touches again from all its changes: after a take-back or a new stamp.
pub(crate) fn recompute_lines(conn: &Connection, e: &Entry) -> Result<()> {
    let mut rows = BTreeSet::new();
    let mut deps = rights::Deps::default();
    for c in &e.changes {
        let key = line_key(&c.line);
        deps.note(&key);
        if rights::governed(&key).is_none() {
            recompute_line(conn, &key)?;
        }
        rows.insert((key.0, key.1));
    }
    rights::rework(conn, deps, &mut rows)?;
    materialize_all(conn, rows)
}

fn candidate(log: String, rank: i64, clock: &str, stamp: Option<i64>) -> Result<Candidate<String>> {
    let entry = EntryId::parse(&log)?;
    Ok(Candidate {
        key: log,
        entry,
        rank,
        clock: Clock::parse(clock)?.effective(moment(stamp)?),
        applied: true,
        taken_back: false,
    })
}

fn current_winner(conn: &Connection, key: &LineKey) -> Result<Option<Candidate<String>>> {
    let row: Option<(String, i64, String, Option<i64>)> = conn
        .prepare_cached(
            r#"SELECT w."log", l."rank", s."clock", s."stamp" FROM "winner" w
               JOIN "log" l ON l."id" = w."log" JOIN "entry_state" s ON s."log" = w."log"
               WHERE w."table" = ?1 AND w."row" = ?2 AND w."column" = ?3"#,
        )?
        .query_row(params![key.0, key.1, key.2], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?;
    row.map(|(log, rank, clock, stamp)| candidate(log, rank, &clock, stamp))
        .transpose()
}

/// Every change to a line whose entry is applied and not taken back.
pub(crate) fn candidates(conn: &Connection, key: &LineKey) -> Result<Vec<Candidate<String>>> {
    let rows: Vec<(String, i64, String, Option<i64>)> = conn
        .prepare_cached(
            r#"SELECT c."log", l."rank", s."clock", s."stamp" FROM "change" c
               JOIN "log" l ON l."id" = c."log" JOIN "entry_state" s ON s."log" = c."log"
               WHERE c."table" = ?1 AND c."row" = ?2 AND c."column" = ?3 AND s."state" = 'kept' AND s."held" = 0
                 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")"#,
        )?
        .query_map(params![key.0, key.1, key.2], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(log, rank, clock, stamp)| candidate(log, rank, &clock, stamp))
        .collect()
}

/// The change that wins a line now: among those whose entries are applied and not taken back, by the protocol's
/// rule, or, for a line `rights` governs, by its rule.
pub(crate) fn line_winner(conn: &Connection, key: &LineKey) -> Result<Option<String>> {
    if let Some(g) = rights::governed(key) {
        return rights::winner_of(conn, key, &g);
    }
    Ok(winner(&candidates(conn, key)?).map(|c| c.key.clone()))
}

/// Works a line's winner out again from all its changes. Says whether it changed.
pub(crate) fn recompute_line(conn: &Connection, key: &LineKey) -> Result<bool> {
    let before: Option<String> = conn
        .prepare_cached(
            r#"SELECT "log" FROM "winner" WHERE "table" = ?1 AND "row" = ?2 AND "column" = ?3"#,
        )?
        .query_row(params![key.0, key.1, key.2], |r| r.get(0))
        .optional()?;
    let after = line_winner(conn, key)?;
    if before != after {
        set_winner(conn, key, after.as_deref())?;
    }
    Ok(before != after)
}

pub(crate) fn set_winner(conn: &Connection, key: &LineKey, log: Option<&str>) -> Result<()> {
    match log {
        Some(log) => conn
            .prepare_cached(
                r#"INSERT INTO "winner" ("table", "row", "column", "log") VALUES (?1, ?2, ?3, ?4)
                   ON CONFLICT ("table", "row", "column") DO UPDATE SET "log" = excluded."log""#,
            )?
            .execute(params![key.0, key.1, key.2, log])?,
        None => conn
            .prepare_cached(
                r#"DELETE FROM "winner" WHERE "table" = ?1 AND "row" = ?2 AND "column" = ?3"#,
            )?
            .execute(params![key.0, key.1, key.2])?,
    };
    // When this device's grown-ups' code is set, changed or cleared (locally or synced), clear any wrong-code lockout.
    if key.0 == "device_settings" && key.2 == "code" {
        if let Ok(state) = crate::store::load_state(conn) {
            if key.1 == state.device.to_text() {
                conn.execute(
                    r#"DELETE FROM "setting" WHERE "name" IN (?1, ?2)"#,
                    [
                        crate::family_screen::CODE_WRONG,
                        crate::family_screen::CODE_WAIT_UNTIL,
                    ],
                )?;
            }
        }
    }
    Ok(())
}

/// The value a line shows now, or `None` if no change to it stands.
pub(crate) fn winner_value(conn: &Connection, key: &LineKey) -> Result<Option<Value>> {
    let text: Option<String> = conn
        .prepare_cached(
            r#"SELECT c."value" FROM "winner" w JOIN "change" c
                 ON c."log" = w."log" AND c."table" = w."table" AND c."row" = w."row" AND c."column" = w."column"
               WHERE w."table" = ?1 AND w."row" = ?2 AND w."column" = ?3"#,
        )?
        .query_row(params![key.0, key.1, key.2], |r| r.get(0))
        .optional()?;
    Ok(text.map(|t| Value::parse(&t)).transpose()?)
}

/// What learning an entry's stamp and bundle number changed.
pub(crate) struct Learnt {
    pub effective_clock: bool,
    pub mailbox: bool,
}

/// Sets the stamp and bundle number the mailbox gave an entry, keeping the earliest of each if it's told more
/// than once, so every device settles on the same whatever order it hears them in.
pub(crate) fn set_stamp(
    conn: &Connection,
    id: &EntryId,
    stamp: Moment,
    mailbox: Option<u64>,
) -> Result<Learnt> {
    let (cur_stamp, cur_mailbox, clock): (Option<i64>, Option<i64>, String) = conn.query_row(
        r#"SELECT "stamp", "mailbox", "clock" FROM "entry_state" WHERE "log" = ?1"#,
        [id.to_text()],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut learnt = Learnt {
        effective_clock: false,
        mailbox: false,
    };
    if let Some(m) = mailbox.map(count) {
        if cur_mailbox.is_none_or(|c| m < c) {
            conn.execute(
                r#"UPDATE "entry_state" SET "mailbox" = ?2 WHERE "log" = ?1"#,
                params![id.to_text(), m],
            )?;
            learnt.mailbox = true;
        }
    }
    if cur_stamp.is_none_or(|c| stamp.as_millis() < c) {
        conn.execute(
            r#"UPDATE "entry_state" SET "stamp" = ?2 WHERE "log" = ?1"#,
            params![id.to_text(), stamp.as_millis()],
        )?;
        // The receipt is durable even when the clock was already below
        // its cap. Only a changed comparison key can affect line winners.
        let clock = Clock::parse(&clock)?;
        learnt.effective_clock =
            clock.effective(moment(cur_stamp)?) != clock.effective(Some(stamp));
    }
    Ok(learnt)
}

/// Brings each row's place in its table up to date. An entity goes first, since its detail rows follow it.
pub(crate) fn materialize_all(conn: &Connection, rows: BTreeSet<(String, String)>) -> Result<()> {
    let (entities, others): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(t, _)| t == "entity");
    for (t, r) in entities.into_iter().chain(others) {
        materialize(conn, &t, &r)?;
    }
    Ok(())
}

/// Whether a row is there (formats section 4): while at least one standing change set its `gone` to false
/// (every add writes one, and so does bringing a row back); in a table with no `gone`, while its anchor line
/// has a standing change.
fn stands(conn: &Connection, desc: &TableDesc, row: &str) -> Result<bool> {
    let (column, group) = match desc.gone_line() {
        Some(GoneLine::Column) => ("gone", false),
        Some(GoneLine::Group(g)) => (g.column(), true),
        None => match desc.anchor {
            Some(anchor) => (anchor, false),
            None => return Ok(false),
        },
    };
    let mut values: Vec<(String, String)> = conn
        .prepare_cached(
            r#"SELECT c."value", c."log" FROM "change" c JOIN "entry_state" s ON s."log" = c."log"
               WHERE c."table" = ?1 AND c."row" = ?2 AND c."column" = ?3 AND s."state" = 'kept' AND s."held" = 0
                 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")"#,
        )?
        .query_map(params![desc.name, row, column], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if desc.name == "event_source" {
        // Only the device that sends its calendar makes an `event_source` row.
        let sending = rights::source_sender(conn, row)?;
        let mut kept = Vec::with_capacity(values.len());
        for (v, log) in values {
            if sending.is_some() && rights::device_of(conn, &log)? == sending {
                kept.push((v, log));
            }
        }
        values = kept;
    }
    if desc.name == "device" {
        // A device row is made by its own device's joining, not by anyone's ordinary entry.
        let mut kept = Vec::with_capacity(values.len());
        for (v, log) in values {
            let (kind, by) = (rights::kind_of(conn, &log)?, rights::device_of(conn, &log)?);
            if let (Some(kind), Some(by)) = (kind, by) {
                if rights::device_line_counts(row, column, &kind, &by) {
                    kept.push((v, log));
                }
            }
        }
        values = kept;
    }
    if desc.name == "event_change" {
        // On an event on a calendar, only that calendar's sender's readings make an occurrence's row.
        if let Some(sending) = rights::change_sender(conn, row)? {
            let mut kept = Vec::with_capacity(values.len());
            for (v, log) in values {
                if sending.is_some()
                    && rights::device_of(conn, &log)? == sending
                    && rights::kind_of(conn, &log)?.as_deref() == Some("calendar")
                {
                    kept.push((v, log));
                }
            }
            values = kept;
        }
    }
    let values: Vec<String> = values.into_iter().map(|(v, _)| v).collect();
    if desc.gone_line().is_none() {
        return Ok(!values.is_empty());
    }
    let not_gone = |v: &Value| match (group, v) {
        (false, Value::Bool(false)) => true,
        (true, Value::Group(m)) => m.get("gone") == Some(&Value::Bool(false)),
        _ => false,
    };
    Ok(values
        .iter()
        .any(|v| Value::parse(v).is_ok_and(|v| not_gone(&v))))
}

/// Whether an entity was deleted: its `left` line says it went because it was added by mistake. Such an entity
/// isn't there at all, as a to-do added by mistake isn't (`deleting.rs`).
pub(crate) fn deleted(conn: &Connection, row: &str) -> Result<bool> {
    let key = (
        "entity".to_owned(),
        row.to_owned(),
        homefellow_protocol::GroupKind::EntityLeft
            .column()
            .to_owned(),
    );
    Ok(match winner_value(conn, &key)? {
        Some(Value::Group(m)) => {
            m.get("gone") == Some(&Value::Bool(true))
                && m.get("gone_why") == Some(&Value::text(crate::deleting::ADDED_BY_MISTAKE))
        }
        _ => false,
    })
}

/// Writes a row into its table from the winner of each of its lines, or takes it out if it isn't there.
/// Lines this version has no column for (a newer version's) stay in `winner` and `change` only.
pub(crate) fn materialize(conn: &Connection, table: &str, row: &str) -> Result<()> {
    let Some(desc) = schema::table(table) else {
        return Ok(());
    };
    // Design question: "a detail table's row is there when its entity is" would put an empty `vehicle` row
    // under every person; here it's there when its entity is and one of its own lines is set.
    let there = if desc.is_detail() {
        let entity: bool = conn.query_row(
            r#"SELECT EXISTS (SELECT 1 FROM "entity" WHERE "id" = ?1)"#,
            [row],
            |r| r.get(0),
        )?;
        let any: bool = conn.query_row(
            r#"SELECT EXISTS (SELECT 1 FROM "winner" WHERE "table" = ?1 AND "row" = ?2)"#,
            [table, row],
            |r| r.get(0),
        )?;
        entity && any
    } else {
        stands(conn, desc, row)? && !(desc.name == "entity" && deleted(conn, row)?)
    };
    if !there {
        conn.execute(
            &format!("DELETE FROM {} WHERE {} = ?1", q(desc.name), q(desc.key())),
            [row],
        )?;
    } else {
        let lines: Vec<(String, String)> = conn
            .prepare_cached(
                r#"SELECT w."column", c."value" FROM "winner" w JOIN "change" c
                     ON c."log" = w."log" AND c."table" = w."table" AND c."row" = w."row" AND c."column" = w."column"
                   WHERE w."table" = ?1 AND w."row" = ?2"#,
            )?
            .query_map([table, row], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut cells: Vec<(&str, SqlValue)> = desc
            .columns
            .iter()
            .map(|c| (c.name, SqlValue::Null))
            .collect();
        let mut set = |name: &str, v: &Value| {
            if let Some(cell) = cells.iter_mut().find(|(n, _)| *n == name) {
                cell.1 = to_sql(v);
            }
        };
        let mut doc = serde_json::Map::new();
        let groups = desc.groups();
        for (column, text) in lines {
            let (Ok(column), Ok(v)) = (Column::parse(&column), Value::parse(&text)) else {
                continue;
            };
            match column {
                Column::Plain(name) => {
                    if let Some(g) = groups.iter().find(|g| g.column() == name) {
                        for m in g.members() {
                            let member = match &v {
                                Value::Group(map) => map.get(*m).cloned().unwrap_or(Value::Null),
                                _ => Value::Null,
                            };
                            set(m, &member);
                        }
                    } else if let Some(c) = desc.column(&name) {
                        // A group's member written on its own line (only possible from elsewhere) is never
                        // shown: the group's line is the one place its members come from.
                        if c.group.is_none() && c.ty != ColumnType::Details {
                            set(&name, &v);
                        }
                    }
                }
                Column::Details(key) => {
                    if !v.is_null() {
                        doc.insert(
                            key.to_text(),
                            serde_json::to_value(&v).map_err(homefellow_protocol::Error::from)?,
                        );
                    }
                }
            }
        }
        if desc.has_details() {
            // Keys sorted, so the document is written the same on every device.
            let text =
                homefellow_protocol::canonical::sorted(&serde_json::Value::Object(doc)).to_string();
            for (n, cell) in cells.iter_mut() {
                if desc.column(n).is_some_and(|c| c.ty == ColumnType::Details) {
                    *cell = SqlValue::Text(text.clone());
                }
            }
        }
        let names: Vec<String> = std::iter::once(q(desc.key()))
            .chain(cells.iter().map(|(n, _)| q(n)))
            .collect();
        let marks: Vec<String> = (1..=names.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            "INSERT OR REPLACE INTO {} ({}) VALUES ({})",
            q(desc.name),
            names.join(", "),
            marks.join(", ")
        );
        let values: Vec<SqlValue> = std::iter::once(SqlValue::Text(row.to_owned()))
            .chain(cells.into_iter().map(|(_, v)| v))
            .collect();
        conn.prepare_cached(&sql)?
            .execute(rusqlite::params_from_iter(values))?;
    }
    if desc.name == "entity" {
        for d in schema::detail_tables() {
            materialize(conn, d.name, row)?;
        }
    }
    Ok(())
}
