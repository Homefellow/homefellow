//! The one door: every change made on this device goes through `save` (or `undo`), is checked against the
//! tables' descriptions, recorded as one log entry with its changes, applied and queued to send.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension};

use homefellow_protocol::{
    Change, Column, Date, DateParts, DetailsKey, EntityLeft, Entry, EntryId, EventStart, GroupKind,
    Kind, Length, Line, ListWord, Moment, NewEntry, RowId, TodoTiming, Value,
};

use crate::apply::{self, line_key, winner_value, NewState};
use crate::error::{CoreError, Result, TimingProblem};
use crate::schema::{
    self, ColumnDesc, ColumnType, DateForm, GoneLine, IdKind, MadeFrom, TableDesc,
};
use crate::sql::q;
use crate::store::{load_entry, load_state, save_state, Store};

// A single entry is either the outer immediate write or a nested
// savepoint inside a caller's edit group. Both roll back on early return.
pub(crate) enum EntryWrite<'a> {
    Single(rusqlite::Transaction<'a>),
    Grouped(rusqlite::Savepoint<'a>),
}

impl<'a> EntryWrite<'a> {
    pub(crate) fn begin(store: &'a mut Store) -> Result<Self> {
        let tx = if store.conn.is_autocommit() {
            Self::Single(store.conn.transaction()?)
        } else {
            Self::Grouped(store.conn.savepoint()?)
        };
        if let Some(expected) = &store.expected_access {
            expected.check(&tx)?;
        }
        Ok(tx)
    }

    pub(crate) fn commit(self) -> rusqlite::Result<()> {
        match self {
            Self::Single(tx) => tx.commit(),
            Self::Grouped(tx) => tx.commit(),
        }
    }
}

impl std::ops::Deref for EntryWrite<'_> {
    type Target = Connection;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Single(tx) => tx,
            Self::Grouped(tx) => tx,
        }
    }
}

/// One local form can need several dependent saves (e.g. make a list,
/// then mark the new row private). Keep their separate V1 log entries and
/// ordinary limits. Publish none of them, including tokens and local marks,
/// until the last save succeeds. This is local atomicity. Peers can still
/// receive the entries in different sync rounds.
///
/// `owner` must keep the same store throughout. Only run synchronous edits
/// and undo here. Do not initiate sync, pairing, or external side effects.
pub fn edit_group<C, T, E>(
    owner: &mut C,
    edits: impl FnOnce(&mut C) -> std::result::Result<T, E>,
) -> std::result::Result<T, E>
where
    C: AsMut<Store>,
    E: From<CoreError>,
{
    // Holding a rusqlite Transaction would borrow the connection across
    // the calls to Store::save. Keep the owner borrowed by the guard instead.
    struct Pending<'a, C: AsMut<Store>>(&'a mut C);
    impl<C: AsMut<Store>> Drop for Pending<'_, C> {
        fn drop(&mut self) {
            let conn = &self.0.as_mut().conn;
            if !conn.is_autocommit() {
                let _ = conn.execute_batch("ROLLBACK");
            }
        }
    }
    owner
        .as_mut()
        .conn
        .execute_batch("BEGIN IMMEDIATE")
        .map_err(CoreError::from)?;
    let pending = Pending(owner);
    let store = pending.0.as_mut();
    if let Some(expected) = &store.expected_access {
        expected.check(&store.conn)?;
    }
    let result = edits(pending.0)?;
    pending
        .0
        .as_mut()
        .conn
        .execute_batch("COMMIT")
        .map_err(CoreError::from)?;
    Ok(result)
}

impl AsMut<Store> for Store {
    fn as_mut(&mut self) -> &mut Store {
        self
    }
}

/// Who is making a change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Who {
    /// The person, an entity id. Empty for a calendar reading.
    pub by: Option<RowId>,
    /// What made it, when not a person directly: a calendar, a rule, Ask, an app.
    pub actor: Option<String>,
}

impl Who {
    /// A person, directly.
    pub fn person(by: RowId) -> Who {
        Who {
            by: Some(by),
            actor: None,
        }
    }
    /// Something other than a person, such as a calendar.
    pub fn actor(actor: &str) -> Who {
        Who {
            by: None,
            actor: Some(actor.to_owned()),
        }
    }
}

/// One write in a save. Columns are named as in the schema: a plain column (`plate`), a group by its name
/// (`timing`, with its whole object), or a `details` entry (`details/filter_size`, `null` to remove it).
#[derive(Debug, Clone, PartialEq)]
pub enum Write {
    /// A new row. The id is made here unless given: random, or made from its parts. A detail table's row needs
    /// its entity's id, and a file's the id made from its contents. `gone` is written as no.
    Add {
        table: String,
        id: Option<RowId>,
        values: Vec<(String, Value)>,
    },
    /// Some lines of a row.
    Set {
        table: String,
        row: RowId,
        values: Vec<(String, Value)>,
    },
    /// Marks a row gone.
    Gone { table: String, row: RowId },
}

fn pairs<'a>(values: impl IntoIterator<Item = (&'a str, Value)>) -> Vec<(String, Value)> {
    values.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

impl Write {
    /// A new row whose id the core makes.
    pub fn add<'a>(table: &str, values: impl IntoIterator<Item = (&'a str, Value)>) -> Write {
        Write::Add {
            table: table.into(),
            id: None,
            values: pairs(values),
        }
    }
    /// A new row with an id the caller has: a detail row's entity, a file's, or one it made up front.
    pub fn add_with_id<'a>(
        table: &str,
        id: RowId,
        values: impl IntoIterator<Item = (&'a str, Value)>,
    ) -> Write {
        Write::Add {
            table: table.into(),
            id: Some(id),
            values: pairs(values),
        }
    }
    /// Lines of a row.
    pub fn set<'a>(
        table: &str,
        row: RowId,
        values: impl IntoIterator<Item = (&'a str, Value)>,
    ) -> Write {
        Write::Set {
            table: table.into(),
            row,
            values: pairs(values),
        }
    }
    /// Marks a row gone.
    pub fn gone(table: &str, row: RowId) -> Write {
        Write::Gone {
            table: table.into(),
            row,
        }
    }
}

/// What a save did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// The entry it recorded, or `None` if nothing changed.
    pub entry: Option<Entry>,
    /// The id of each row added, in the order of the adds.
    pub ids: Vec<RowId>,
    /// True when this was a save with a token already used: it saved nothing, and `entry` and `ids` are the
    /// first save's.
    pub repeated: bool,
}

/// What a caller may add to a save, all in its one transaction.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveOptions {
    /// An opaque token naming the command. A second save with the same token saves nothing and returns what the
    /// first returned, so a command can be delivered any number of times, however often it's cut off. 1 to 256
    /// bytes.
    pub token: Option<String>,
    /// One value of the caller's own to keep on this device (the local key-value store, as `local_set`), written
    /// with the save, or not at all. The name is 1 to 128 bytes and may not start with `sync.`, which this crate
    /// keeps for itself; the value is at most 64 KB. Not written again on a repeated token.
    pub local: Option<(String, String)>,
}

impl SaveOptions {
    /// Options with just a token.
    pub fn token(token: &str) -> SaveOptions {
        SaveOptions {
            token: Some(token.to_owned()),
            local: None,
        }
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self
            .token
            .as_ref()
            .is_some_and(|t| t.is_empty() || t.len() > 256)
        {
            return Err(CoreError::BadToken);
        }
        if let Some((name, value)) = &self.local {
            if name.is_empty()
                || name.len() > 128
                || name.starts_with("sync.")
                || value.len() > 64 * 1024
            {
                return Err(CoreError::BadLocalWrite);
            }
        }
        Ok(())
    }
}

/// The first save with this token, if there was one: its entry id (none if it changed nothing) and added ids.
pub(crate) fn used_token(
    conn: &Connection,
    opts: &SaveOptions,
) -> Result<Option<(Option<EntryId>, Vec<RowId>)>> {
    let Some(token) = &opts.token else {
        return Ok(None);
    };
    let row: Option<(Option<String>, String)> =
        rusqlite::OptionalExtension::optional(conn.query_row(
            r#"SELECT "log", "ids" FROM "save_token" WHERE "token" = ?1"#,
            [token],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ))?;
    let Some((log, ids)) = row else {
        return Ok(None);
    };
    let damaged = || {
        CoreError::Protocol(homefellow_protocol::Error::Format(
            "stored save token is damaged".into(),
        ))
    };
    let ids: Vec<String> = serde_json::from_str(&ids).map_err(|_| damaged())?;
    let ids = ids
        .iter()
        .map(|i| RowId::parse(i))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(Some((log.map(|l| EntryId::parse(&l)).transpose()?, ids)))
}

/// Recover the first save even when the adapter was interrupted before recording its reply.
pub(crate) fn repeated_save(conn: &Connection, opts: &SaveOptions) -> Result<Option<Saved>> {
    let Some((log, ids)) = used_token(conn, opts)? else {
        return Ok(None);
    };
    let entry = log
        .map(|id| load_entry(conn, &id)?.ok_or(CoreError::UnknownEntry(id)))
        .transpose()?;
    Ok(Some(Saved {
        entry,
        ids,
        repeated: true,
    }))
}

/// Keeps the token and the caller's local write, inside the save's transaction.
pub(crate) fn record_extras(
    conn: &Connection,
    opts: &SaveOptions,
    entry: Option<&EntryId>,
    ids: &[RowId],
) -> Result<()> {
    if let Some(token) = &opts.token {
        let ids: Vec<String> = ids.iter().map(RowId::to_text).collect();
        let ids = serde_json::to_string(&ids).map_err(homefellow_protocol::Error::from)?;
        conn.execute(
            r#"INSERT INTO "save_token" ("token", "log", "ids") VALUES (?1, ?2, ?3)"#,
            rusqlite::params![token, entry.map(EntryId::to_text), ids],
        )?;
    }
    if let Some((name, value)) = &opts.local {
        conn.execute(
            r#"INSERT INTO "setting" ("name", "value") VALUES (?1, ?2)
               ON CONFLICT ("name") DO UPDATE SET "value" = excluded."value""#,
            [name, value],
        )?;
    }
    Ok(())
}

fn table_desc(name: &str) -> Result<&'static TableDesc> {
    schema::table(name).ok_or_else(|| CoreError::UnknownTable(name.into()))
}

/// Checks a value against a column's type, as a local save does. Empty is always allowed.
pub(crate) fn check_type(ty: ColumnType, v: &Value, table: &str, column: &str) -> Result<()> {
    let wrong = || CoreError::WrongType {
        table: table.into(),
        column: column.into(),
    };
    if v.check().is_err() {
        return Err(wrong());
    }
    if v.is_null() {
        return Ok(());
    }
    // A typed text form must read back as exactly what was given, so what's signed is what's shown.
    fn round_trips<T>(
        s: &str,
        parse: impl Fn(&str) -> Result<T, homefellow_protocol::Error>,
        write: impl Fn(&T) -> String,
    ) -> Option<T> {
        parse(s).ok().filter(|t| write(t) == s)
    }
    match (ty, v) {
        (ColumnType::Text, Value::Text(_))
        | (ColumnType::Number, Value::Number(_))
        | (ColumnType::YesNo, Value::Bool(_)) => Ok(()),
        (ColumnType::Date(form), Value::Text(s)) => {
            let d = round_trips(s, Date::parse, Date::to_text).ok_or_else(wrong)?;
            let ok = matches!(
                (form, d.parts()),
                (_, DateParts::Full(_))
                    | (DateForm::Any, _)
                    | (DateForm::YearOptional, DateParts::NoYear { .. })
                    | (
                        DateForm::DayOptional,
                        DateParts::YearMonth { .. } | DateParts::Year(_)
                    )
            );
            if ok {
                Ok(())
            } else {
                Err(wrong())
            }
        }
        (ColumnType::Moment, Value::Text(s)) => round_trips(s, Moment::parse, Moment::to_text)
            .map(|_| ())
            .ok_or_else(wrong),
        (ColumnType::EventStart, Value::Text(s)) => {
            round_trips(s, EventStart::parse, EventStart::to_text)
                .map(|_| ())
                .ok_or_else(wrong)
        }
        (ColumnType::Length, Value::Text(s)) => round_trips(s, Length::parse, Length::to_text)
            .map(|_| ())
            .ok_or_else(wrong),
        (ColumnType::OneOf(words), Value::Text(s)) => {
            ListWord::parse(s).map_err(|_| wrong())?;
            if words.contains(&s.as_str()) {
                Ok(())
            } else {
                Err(CoreError::UnknownWord {
                    table: table.into(),
                    column: column.into(),
                    word: s.clone(),
                })
            }
        }
        (ColumnType::Ref(_), Value::Text(s)) => match RowId::parse(s) {
            Ok(r) if r != RowId::HOUSEHOLD => Ok(()),
            _ => Err(CoreError::BadReference {
                table: table.into(),
                column: column.into(),
            }),
        },
        (ColumnType::Ref(_), _) => Err(CoreError::BadReference {
            table: table.into(),
            column: column.into(),
        }),
        _ => Err(wrong()),
    }
}

/// The column a write names, checked against the table: what it is, and that it can be written this way.
fn check_write(desc: &TableDesc, name: &str, v: &Value, adding: bool) -> Result<Column> {
    let unknown = || CoreError::UnknownColumn {
        table: desc.name.into(),
        column: name.into(),
    };
    let column = Column::parse(name).map_err(|_| unknown())?;
    match &column {
        Column::Details(key) => {
            if !desc.has_details() {
                return Err(CoreError::NoDetails {
                    table: desc.name.into(),
                });
            }
            match key {
                DetailsKey::Core(id) => {
                    let d = schema::detail(id.as_str())
                        .ok_or_else(|| CoreError::UnknownDetailsEntry { key: key.to_text() })?;
                    check_type(d.ty, v, desc.name, name)?;
                    if !v.is_null() && !d.fits.allows(v) {
                        return Err(CoreError::DetailOutOfRange {
                            key: id.as_str().into(),
                        });
                    }
                }
                // Version 1 has no add-ons, so no add-on's entry can be checked, and none is accepted here.
                DetailsKey::AddOn { .. } => {
                    return Err(CoreError::UnknownDetailsEntry { key: key.to_text() })
                }
                DetailsKey::Free(_) => check_type(ColumnType::Text, v, desc.name, name)?,
            }
        }
        Column::Plain(n) => {
            if n == desc.key() {
                return Err(CoreError::NotWritable {
                    table: desc.name.into(),
                    column: name.into(),
                });
            }
            if let Some(g) = desc.groups().into_iter().find(|g| g.column() == n) {
                if v.check().is_err() || g.check_value(v).is_err() {
                    return Err(CoreError::WrongType {
                        table: desc.name.into(),
                        column: name.into(),
                    });
                }
                return Ok(column);
            }
            let c: &ColumnDesc = desc.column(n).ok_or_else(unknown)?;
            if c.group.is_some() || c.ty == ColumnType::Details {
                return Err(CoreError::NotWritable {
                    table: desc.name.into(),
                    column: name.into(),
                });
            }
            if c.part && !adding {
                return Err(CoreError::MadeFromPartChanged {
                    table: desc.name.into(),
                    column: name.into(),
                });
            }
            check_type(c.ty, v, desc.name, name)?;
        }
    }
    Ok(column)
}

fn is_gone_line(desc: &TableDesc, column: &Column) -> bool {
    match (desc.gone_line(), column) {
        (Some(GoneLine::Column), Column::Plain(n)) => n == "gone",
        (Some(GoneLine::Group(g)), Column::Plain(n)) => n == g.column(),
        _ => false,
    }
}

/// The id of a row being added.
fn add_id(desc: &TableDesc, given: Option<RowId>, values: &[(Column, Value)]) -> Result<RowId> {
    let table = desc.name.to_owned();
    if given.as_ref() == Some(&RowId::HOUSEHOLD) && desc.id != IdKind::Household {
        return Err(CoreError::BadReference {
            table,
            column: desc.key().into(),
        });
    }
    match desc.id {
        IdKind::Random => Ok(given.unwrap_or_else(RowId::random)),
        IdKind::Household => match given {
            None => Ok(RowId::HOUSEHOLD),
            Some(_) => Err(CoreError::BadReference {
                table,
                column: desc.key().into(),
            }),
        },
        IdKind::Entity | IdKind::MadeFrom(MadeFrom::FileContents) => {
            given.ok_or(CoreError::IdRequired { table })
        }
        IdKind::MadeFrom(how) => {
            let part = |name: &str| {
                values
                    .iter()
                    .find(|(c, _)| *c == Column::Plain(name.into()))
                    .and_then(|(_, v)| v.as_text().map(str::to_owned))
            };
            if let Some(missing) = desc
                .columns
                .iter()
                .find(|c| c.part && part(c.name).is_none())
            {
                return Err(CoreError::MissingPart {
                    table,
                    column: missing.name.into(),
                });
            }
            let id = schema::made_id(how, part).ok_or(CoreError::MissingPart {
                table: table.clone(),
                column: desc.key().into(),
            })?;
            match given {
                Some(g) if g != id => Err(CoreError::WrongMadeFromId { table }),
                _ => Ok(id),
            }
        }
    }
}

/// The checked changes of a save, before unchanged ones are dropped, and the lines that are recorded even if
/// unchanged: each add's `gone` = false, so a second person's add of the same row stands on its own.
fn changes_of(
    conn: &Connection,
    writes: Vec<Write>,
    needs: Option<u32>,
) -> Result<(Vec<Change>, Vec<RowId>, Vec<Line>)> {
    if writes.is_empty() {
        return Err(CoreError::EmptyWrite);
    }
    let mut changes = Vec::new();
    let mut ids = Vec::new();
    let mut forced = Vec::new();
    let mut added: BTreeSet<(&'static str, RowId)> = BTreeSet::new();
    let mut touched: Vec<(&'static TableDesc, RowId)> = Vec::new();
    for w in writes {
        if matches!(&w, Write::Add { values, .. } | Write::Set { values, .. } if values.is_empty())
        {
            return Err(CoreError::EmptyWrite);
        }
        match w {
            Write::Add { table, id, values } => {
                let desc = table_desc(&table)?;
                let checked = values
                    .iter()
                    .map(|(n, v)| {
                        // ADR 010 keeps this evidence in the log, on a gated
                        // add only. It is never a mutable projection field.
                        if needs == Some(homefellow_protocol::MERGE_EARNINGS_RULES)
                            && table == "chores_done"
                            && n == crate::chores::earnings::MARKER
                            && v.as_text().is_some()
                        {
                            return Ok((Column::Plain(n.clone()), v.clone()));
                        }
                        Ok((check_write(desc, n, v, true)?, v.clone()))
                    })
                    .collect::<Result<Vec<_>>>()?;
                if checked.iter().any(|(c, _)| is_gone_line(desc, c)) {
                    return Err(CoreError::AddSetsGone { table });
                }
                if let Some(anchor) = desc.anchor {
                    if !checked
                        .iter()
                        .any(|(c, v)| *c == Column::Plain(anchor.into()) && !v.is_null())
                    {
                        return Err(CoreError::AddWithoutAnchor { table });
                    }
                }
                let id = add_id(desc, id, &checked)?;
                for (column, v) in checked {
                    let line = Line::new(desc.name, id.clone(), column)?;
                    // Include the full destination even if a past, removed
                    // add supplied the same values and is later undone.
                    if needs == Some(homefellow_protocol::MERGE_EARNINGS_RULES)
                        && table == "chores_done"
                    {
                        forced.push(line.clone());
                    }
                    changes.push(Change::new(line, v));
                }
                let gone = match desc.gone_line() {
                    Some(GoneLine::Column) => Some(Change::new(
                        Line::plain(desc.name, id.clone(), "gone")?,
                        false,
                    )),
                    Some(GoneLine::Group(g)) => {
                        let left = EntityLeft {
                            gone: Some(false),
                            ..Default::default()
                        };
                        Some(Change::new(
                            Line::plain(desc.name, id.clone(), g.column())?,
                            left.to_value(),
                        ))
                    }
                    None => None,
                };
                if let Some(c) = gone {
                    forced.push(c.line.clone());
                    changes.push(c);
                }
                added.insert((desc.name, id.clone()));
                if desc.is_detail() {
                    touched.push((desc, id.clone()));
                }
                ids.push(id);
            }
            Write::Set { table, row, values } => {
                let desc = table_desc(&table)?;
                if (row == RowId::HOUSEHOLD) != (desc.id == IdKind::Household) {
                    return Err(CoreError::BadReference {
                        table,
                        column: desc.key().into(),
                    });
                }
                for (n, v) in values {
                    let column = check_write(desc, &n, &v, false)?;
                    changes.push(Change::new(Line::new(desc.name, row.clone(), column)?, v));
                }
                touched.push((desc, row));
            }
            Write::Gone { table, row } => {
                let desc = table_desc(&table)?;
                touched.push((desc, row.clone()));
                match desc.gone_line() {
                    None => return Err(CoreError::NoGone { table }),
                    Some(GoneLine::Column) => {
                        changes.push(Change::new(Line::plain(desc.name, row, "gone")?, true))
                    }
                    Some(GoneLine::Group(g)) => {
                        // Marking gone keeps whatever was said about when and why.
                        let line = Line::plain(desc.name, row, g.column())?;
                        let mut left = match winner_value(conn, &line_key(&line))? {
                            Some(v) if !v.is_null() => EntityLeft::from_value(&v)?,
                            _ => EntityLeft::default(),
                        };
                        left.gone = Some(true);
                        changes.push(Change::new(line, left.to_value()));
                    }
                }
            }
        }
    }
    let mut lines = BTreeSet::new();
    for c in &changes {
        if !lines.insert(&c.line) {
            return Err(CoreError::TwoWritesToOneLine {
                table: c.line.table().into(),
                row: c.line.row().to_text(),
                column: c.line.column().to_text(),
            });
        }
    }
    // Only a row that's there, or added in this save, can be changed or marked gone; a detail row needs an entity
    // of its own type.
    let there = |table: &str, key: &str, row: &RowId| -> Result<bool> {
        Ok(conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM {} WHERE {} = ?1)",
                q(table),
                q(key)
            ),
            [row.to_text()],
            |r| r.get(0),
        )?)
    };
    for (desc, row) in touched {
        if desc.is_detail() {
            if !added.contains(&("entity", row.clone())) && !there("entity", "id", &row)? {
                return Err(CoreError::NoEntity {
                    table: desc.name.into(),
                    row: row.to_text(),
                });
            }
            match after_save(conn, &changes, &Line::plain("entity", row.clone(), "type")?)? {
                Some(Value::Text(t)) if t == desc.name => {}
                Some(Value::Text(t)) => {
                    return Err(CoreError::WrongEntityType {
                        table: desc.name.into(),
                        entity_type: t,
                    })
                }
                _ => {
                    return Err(CoreError::NoEntity {
                        table: desc.name.into(),
                        row: row.to_text(),
                    })
                }
            }
        } else if !added.contains(&(desc.name, row.clone())) && !there(desc.name, desc.key(), &row)?
        {
            return Err(CoreError::RowNotThere {
                table: desc.name.into(),
                row: row.to_text(),
            });
        }
    }
    for c in &changes {
        match (c.line.group(), &c.value) {
            (Some(GroupKind::EventTime), Value::Null) => return Err(CoreError::EmptyEventTime),
            (Some(GroupKind::EventTime), Value::Group(m)) if m.values().all(Value::is_null) => {
                return Err(CoreError::EmptyEventTime)
            }
            (Some(GroupKind::TodoTiming), v) if !v.is_null() => {
                check_timing(&TodoTiming::from_value(v)?)?
            }
            _ => {}
        }
    }
    Ok((changes, ids, forced))
}

/// What schema.md allows of a to-do's timing: at most one way, and the members that go with it.
fn check_timing(t: &TodoTiming) -> Result<()> {
    let ways = [
        t.due.is_some(),
        t.before_event.is_some(),
        t.before_todo.is_some(),
        t.repeats_every.is_some(),
    ];
    let problem = if ways.iter().filter(|w| **w).count() > 1 {
        Some(TimingProblem::MoreThanOneWay)
    } else if t.days_before.is_some_and(|d| d < 0)
        || (t.days_before.is_some() && t.before_event.is_none() && t.before_todo.is_none())
    {
        Some(TimingProblem::DaysBefore)
    } else if t.before_occurrence.is_some() && t.before_event.is_none() {
        Some(TimingProblem::OccurrenceWithoutEvent)
    } else if (t.first_due.is_some() || t.appointment.is_some()) && t.repeats_every.is_none() {
        Some(TimingProblem::NotRepeating)
    } else {
        None
    };
    problem.map_or(Ok(()), |p| Err(CoreError::BadTiming(p)))
}

/// The value a line will have: from this save if it writes it, else as it stands.
fn after_save(conn: &Connection, changes: &[Change], line: &Line) -> Result<Option<Value>> {
    match changes.iter().find(|c| &c.line == line) {
        Some(c) => Ok(Some(c.value.clone())),
        None => winner_value(conn, &line_key(line)),
    }
}

/// A typed `details` entry must fit its entity's type and kind, where those are known.
fn check_details_kinds(conn: &Connection, changes: &[Change]) -> Result<()> {
    for c in changes {
        let (Column::Details(DetailsKey::Core(id)), false) = (c.line.column(), c.value.is_null())
        else {
            continue;
        };
        let Some(d) = schema::detail(id.as_str()) else {
            continue;
        };
        let wrong = |kind: &str| CoreError::DetailsWrongKind {
            key: id.as_str().into(),
            kind: kind.into(),
        };
        let ty = after_save(
            conn,
            changes,
            &Line::plain(c.line.table(), c.line.row().clone(), "type")?,
        )?;
        if let Some(Value::Text(t)) = &ty {
            if t != d.table {
                return Err(wrong(t));
            }
        }
        let kind = after_save(
            conn,
            changes,
            &Line::plain(d.table, c.line.row().clone(), d.kind_column())?,
        )?;
        if let Some(Value::Text(k)) = &kind {
            if !d.kinds.contains(&k.as_str()) {
                return Err(wrong(k));
            }
        }
    }
    Ok(())
}

/// A to-do can't be timed from itself, directly or through others (formats section 13). The one rule in the
/// door that names a table.
fn check_timing_loops(conn: &Connection, changes: &[Change]) -> Result<()> {
    let before = |row: &RowId| -> Result<Option<RowId>> {
        let line = Line::plain("todo", row.clone(), GroupKind::TodoTiming.column())?;
        Ok(match after_save(conn, changes, &line)? {
            Some(v) if !v.is_null() => TodoTiming::from_value(&v)?.before_todo,
            _ => None,
        })
    };
    for c in changes {
        if c.line.group() != Some(GroupKind::TodoTiming) {
            continue;
        }
        let me = c.line.row();
        let mut seen = BTreeSet::new();
        let mut next = before(me)?;
        while let Some(t) = next {
            if &t == me {
                return Err(CoreError::TimingLoop { todo: me.to_text() });
            }
            // A loop elsewhere, made by two devices at once, isn't this save's to refuse.
            if !seen.insert(t.clone()) {
                break;
            }
            next = before(&t)?;
        }
    }
    Ok(())
}

impl Store {
    /// The one door. Checks every write against its table's description, drops writes that change nothing,
    /// and records the rest as one entry of `kind` by `who`, applied and marked unsent, all in one transaction.
    /// A save that changes nothing records nothing. Kinds `join` and `remove` go through `save_membership`.
    pub fn save(&mut self, who: Who, kind: Kind, writes: Vec<Write>) -> Result<Saved> {
        self.save_with(who, kind, writes, &SaveOptions::default())
    }

    /// Ownership proof for a V1 retry predating access-scoped journal rows.
    /// No match means no token. A no-op has no entry or personal attribution.
    pub fn saved_by(&self, token: &str, person: &RowId) -> Result<Option<bool>> {
        Ok(self
            .conn
            .query_row(
                r#"SELECT t."log" IS NULL OR coalesce(l."by" = ?2, 0)
               FROM "save_token" t LEFT JOIN "log" l ON l."id" = t."log"
               WHERE t."token" = ?1"#,
                (token, person.to_text()),
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Older browser forms have an outer command digest and one token per
    /// step. A no-op contributes no author. Every attributed step must
    /// belong to the person now asking for the grouped receipt.
    pub fn saved_group_by(&self, token: &str, person: &RowId) -> Result<Option<bool>> {
        // Exactly the indexed range with prefix "form:<token>:". Neither
        // separator can appear in a command ID.
        Ok(self.conn.query_row(
            r#"SELECT min(t."log" IS NULL OR coalesce(l."by" = ?3, 0))
               FROM "save_token" t LEFT JOIN "log" l ON l."id" = t."log"
               WHERE t."token" >= ?1 AND t."token" < ?2"#,
            (
                format!("form:{token}:"),
                format!("form:{token};"),
                person.to_text(),
            ),
            |row| row.get(0),
        )?)
    }

    /// A typed action can check its receipt before looking up a row the first save moved or removed.
    pub(crate) fn repeated(&self, opts: &SaveOptions) -> Result<Option<Saved>> {
        repeated_save(&self.conn, opts)
    }

    /// A successful command can have no writes to submit, e.g. all the requested
    /// items are already on the list. Keep the delivery just like a save whose
    /// writes turned out to be unchanged. No household entry or Undo is created.
    pub(crate) fn unchanged(
        &mut self,
        id: RowId,
        opts: &SaveOptions,
    ) -> Result<crate::edits::Done> {
        self.unchanged_returning(id, &[], opts)
    }

    /// When the command discovers its result row (e.g. a standing tick),
    /// a retry must still return that ID even after the row has gone.
    pub(crate) fn unchanged_returning(
        &mut self,
        id: RowId,
        ids: &[RowId],
        opts: &SaveOptions,
    ) -> Result<crate::edits::Done> {
        if opts.token.is_some() || opts.local.is_some() {
            opts.check()?;
            let tx = EntryWrite::begin(self)?;
            if let Some(saved) = repeated_save(&tx, opts)? {
                return Ok(crate::edits::Done::from_saved(id, &saved));
            }
            record_extras(&tx, opts, None, ids)?;
            tx.commit()?;
        }
        Ok(crate::edits::Done::nothing(id))
    }

    /// `save`, with a token that makes it safe to repeat and an optional local write, in the same transaction.
    pub fn save_with(
        &mut self,
        who: Who,
        kind: Kind,
        writes: Vec<Write>,
        opts: &SaveOptions,
    ) -> Result<Saved> {
        if matches!(
            kind,
            Kind::Undo | Kind::Join | Kind::Remove | Kind::Other(_)
        ) {
            return Err(CoreError::BadKind(kind.as_str().into()));
        }
        self.save_kind(who, kind, writes, None, opts, crate::limits::Through::Door)
    }

    /// The door, for a typed function that has checked what the door can't (a screen's grown-up's code).
    pub(crate) fn save_through(
        &mut self,
        who: Who,
        kind: Kind,
        writes: Vec<Write>,
        opts: &SaveOptions,
        through: crate::limits::Through,
    ) -> Result<Saved> {
        self.save_kind(who, kind, writes, None, opts, through)
    }

    /// The same door, for an entry that needs a newer version of the rules than version 1: what a later build
    /// makes when a change uses something version 1 doesn't know. A device holding an older version holds such
    /// an entry without applying it. `needs` must be supported by this store.
    pub fn save_needing(
        &mut self,
        who: Who,
        kind: Kind,
        writes: Vec<Write>,
        needs: u32,
    ) -> Result<Saved> {
        self.save_needing_with(who, kind, writes, needs, &SaveOptions::default())
    }

    /// `save_needing`, with a token and an optional local write.
    pub fn save_needing_with(
        &mut self,
        who: Who,
        kind: Kind,
        writes: Vec<Write>,
        needs: u32,
        opts: &SaveOptions,
    ) -> Result<Saved> {
        if matches!(
            kind,
            Kind::Undo | Kind::Join | Kind::Remove | Kind::Other(_)
        ) {
            return Err(CoreError::BadKind(kind.as_str().into()));
        }
        let known = load_state(&self.conn)?.rules_version;
        if !homefellow_protocol::rules_cover(known, needs) {
            return Err(CoreError::NeedsUnknownRules { needs, known });
        }
        self.save_kind(
            who,
            kind,
            writes,
            Some(needs),
            opts,
            crate::limits::Through::Door,
        )
    }

    /// Records a device joining or being removed (kind `join` or `remove`), for package F, through the same
    /// checks as `save`. Such entries can't be undone.
    pub fn save_membership(&mut self, who: Who, kind: Kind, writes: Vec<Write>) -> Result<Saved> {
        self.save_membership_with(who, kind, writes, &SaveOptions::default())
    }

    /// `save_membership`, with a token and an optional local write.
    pub fn save_membership_with(
        &mut self,
        who: Who,
        kind: Kind,
        writes: Vec<Write>,
        opts: &SaveOptions,
    ) -> Result<Saved> {
        if !matches!(kind, Kind::Join | Kind::Remove) {
            return Err(CoreError::BadKind(kind.as_str().into()));
        }
        self.save_kind(who, kind, writes, None, opts, crate::limits::Through::Door)
    }

    fn save_kind(
        &mut self,
        who: Who,
        kind: Kind,
        writes: Vec<Write>,
        needs: Option<u32>,
        opts: &SaveOptions,
        through: crate::limits::Through,
    ) -> Result<Saved> {
        self.save_checked(who, kind, writes, needs, opts, through, |_| Ok(()))
    }

    /// A linked add (a file and the picture it replaces) checks the reviewed
    /// page under the same writer lock as the log entry and the upload marker.
    pub(crate) fn save_add_if(
        &mut self,
        who: Who,
        writes: Vec<Write>,
        opts: &SaveOptions,
        check: impl FnOnce(&Connection) -> Result<()>,
    ) -> Result<Saved> {
        self.save_checked(
            who,
            Kind::Add,
            writes,
            None,
            opts,
            crate::limits::Through::Door,
            check,
        )
    }

    /// A conditional edit uses the same transaction as the door. A retry
    /// returns the original receipt before checking the now-changed record.
    pub(crate) fn save_edit_if(
        &mut self,
        who: Who,
        writes: Vec<Write>,
        opts: &SaveOptions,
        check: impl FnOnce(&Connection) -> Result<()>,
    ) -> Result<Saved> {
        self.save_edit_through_if(who, writes, opts, crate::limits::Through::Door, check)
    }

    /// Preserve the caller's role checks when the same reviewed edit can also come from a screen.
    pub(crate) fn save_edit_through_if(
        &mut self,
        who: Who,
        writes: Vec<Write>,
        opts: &SaveOptions,
        through: crate::limits::Through,
        check: impl FnOnce(&Connection) -> Result<()>,
    ) -> Result<Saved> {
        self.save_checked(who, Kind::Edit, writes, None, opts, through, check)
    }

    #[allow(clippy::too_many_arguments)]
    fn save_checked(
        &mut self,
        mut who: Who,
        kind: Kind,
        writes: Vec<Write>,
        needs: Option<u32>,
        opts: &SaveOptions,
        through: crate::limits::Through,
        check: impl FnOnce(&Connection) -> Result<()>,
    ) -> Result<Saved> {
        if self.ask_actor.get() && who.actor.is_none() {
            who.actor = Some("ask".to_owned());
        }
        opts.check()?;
        check_who(&who, &kind)?;
        let now = self.now();
        #[cfg(test)]
        let fail = self.fail;
        let tx = EntryWrite::begin(self)?;
        // A token already used: this command was saved before. Nothing more is saved.
        if let Some(saved) = repeated_save(&tx, opts)? {
            return Ok(saved);
        }
        check(&tx)?;
        let (entry, ids) = save_in_with(&tx, &who, kind, writes, needs, now, through, |_p| {
            #[cfg(test)]
            crate::store::check_fail(fail, crate::store::FailPoint::Save(_p))?;
            Ok(())
        })?;
        record_extras(&tx, opts, entry.as_ref().map(|e| &e.id), &ids)?;
        tx.commit()?;
        Ok(Saved {
            entry,
            ids,
            repeated: false,
        })
    }

    /// Takes back one of `by`'s own earlier entries: an add, an edit or a tick. The undo is recorded whatever it
    /// names; one that doesn't count (someone else's entry, an undo, a calendar reading) changes nothing, here or
    /// on any device. One whose entry hasn't arrived yet takes effect when it does.
    pub fn undo(&mut self, entry: EntryId, by: RowId) -> Result<Entry> {
        self.undo_with(entry, by, &SaveOptions::default())
    }

    /// `undo`, with a token that makes it safe to repeat and an optional local write. A repeated token returns
    /// the first undo's entry and records nothing.
    pub fn undo_with(&mut self, entry: EntryId, by: RowId, opts: &SaveOptions) -> Result<Entry> {
        opts.check()?;
        let now = self.now();
        #[cfg(test)]
        let fail = self.fail;
        let tx = EntryWrite::begin(self)?;
        check_device_can_save(&tx)?;
        if !person_said(&tx)? {
            return Err(CoreError::Refused(crate::edits::Refusal::NoPerson));
        }
        // A screen takes back only what it did a moment ago, with the opposite change (`undo_on_screen`); a home
        // hub takes nothing back (an undo names anyone's entry, and its door never removes anything).
        match crate::limits::role(&tx)? {
            crate::limits::Role::Shared => {
                return Err(CoreError::Refused(crate::edits::Refusal::NotOnAScreen))
            }
            crate::limits::Role::Node => {
                return Err(CoreError::Refused(crate::edits::Refusal::ChildsDevice))
            }
            crate::limits::Role::GrownUp | crate::limits::Role::Child => {}
        }
        if let Some((log, _)) = used_token(&tx, opts)? {
            // The token named a save that changed nothing, not an undo: a caller mixing up its tokens.
            let log = log.ok_or(CoreError::BadToken)?;
            return load_entry(&tx, &log)?.ok_or(CoreError::UnknownEntry(log));
        }
        let e = record_own(&tx, NewEntry::undo(by, entry), None, now, |_p| {
            #[cfg(test)]
            crate::store::check_fail(fail, crate::store::FailPoint::Save(_p))?;
            Ok(())
        })?;
        record_extras(&tx, opts, Some(&e.id), &[])?;
        tx.commit()?;
        Ok(e)
    }
}

/// Who may make a save of this kind: a calendar reading is by no person; anything else names someone.
fn check_who(who: &Who, kind: &Kind) -> Result<()> {
    if who.actor.as_ref().is_some_and(|a| a.trim().is_empty()) {
        return Err(CoreError::EmptyActor);
    }
    match (kind, &who.by, &who.actor) {
        (Kind::Calendar, Some(_), _) => return Err(CoreError::CalendarByPerson),
        (_, None, None) => return Err(CoreError::NoWho),
        _ => {}
    }
    if who.by.as_ref() == Some(&RowId::HOUSEHOLD) {
        return Err(CoreError::BadReference {
            table: "log".into(),
            column: "by".into(),
        });
    }
    Ok(())
}

/// The door inside a transaction the caller holds, so one transaction can make several entries (a calendar
/// reading). Returns the entry made, if anything changed, and the ids of the rows added.
pub(crate) fn save_in(
    conn: &Connection,
    who: &Who,
    kind: Kind,
    writes: Vec<Write>,
    needs: Option<u32>,
    now: Moment,
) -> Result<(Option<Entry>, Vec<RowId>)> {
    save_in_through(
        conn,
        who,
        kind,
        writes,
        needs,
        now,
        crate::limits::Through::Door,
    )
}

/// `save_in` through a typed function that checked something the door itself can't (such as a shared screen's
/// grown-up code or `events_edit` policy).
pub(crate) fn save_in_through(
    conn: &Connection,
    who: &Who,
    kind: Kind,
    writes: Vec<Write>,
    needs: Option<u32>,
    now: Moment,
    through: crate::limits::Through,
) -> Result<(Option<Entry>, Vec<RowId>)> {
    check_who(who, &kind)?;
    save_in_with(conn, who, kind, writes, needs, now, through, |_| Ok(()))
}

/// The local setting marking a device that joined or recovered to say whose it is afterwards (`Person::Later`).
pub(crate) const PERSON_PENDING: &str = "device.person_pending";

/// Whether this device may make changes as far as its person goes: true unless it joined or recovered to say
/// whose it is later and hasn't yet (its own `device` row has no person).
pub(crate) fn person_said(conn: &Connection) -> Result<bool> {
    let pending: bool = conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "setting" WHERE "name" = ?1)"#,
        [PERSON_PENDING],
        |r| r.get(0),
    )?;
    if !pending {
        return Ok(true);
    }
    let me = crate::store::load_state(conn)?.device;
    let person: Option<String> = conn
        .query_row(
            r#"SELECT "person" FROM "device" WHERE "id" = ?1"#,
            [RowId::from_bytes(*me.as_bytes()).to_text()],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(person.is_some())
}

/// Until its person is said, a device can read and keep in step, and the only change it makes is the one that
/// says it (an entry setting its own row's `person`): everything else, by anyone or anything acting on it (a
/// calendar reading, a file, a rule, an undo), is `Refused(NoPerson)`. Joining and removals go on.
fn check_person_said(
    conn: &Connection,
    kind: &Kind,
    changes: &[homefellow_protocol::Change],
) -> Result<()> {
    if matches!(kind, Kind::Join | Kind::Remove) || person_said(conn)? {
        return Ok(());
    }
    let me = RowId::from_bytes(*crate::store::load_state(conn)?.device.as_bytes());
    let says = changes.iter().any(|c| {
        c.line.table() == "device"
            && *c.line.row() == me
            && c.line.column().to_text() == "person"
            && !c.value.is_null()
    });
    if says {
        Ok(())
    } else {
        Err(CoreError::Refused(crate::edits::Refusal::NoPerson))
    }
}

/// Refuses any save on a device whose saves could never reach anyone: one removed from the household, or one
/// with a household and no keys, waiting to be invited again. Settings kept by the device's sync.
pub(crate) fn check_device_can_save(conn: &Connection) -> Result<()> {
    let has = |name: &str| -> Result<bool> {
        Ok(conn.query_row(
            r#"SELECT EXISTS (SELECT 1 FROM "setting" WHERE "name" = ?1)"#,
            [name],
            |r| r.get(0),
        )?)
    };
    if has("sync.removed")? {
        return Err(CoreError::DeviceRemoved);
    }
    if has("sync.needs_invite")? {
        return Err(CoreError::DeviceNeedsInvite);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn save_in_with(
    conn: &Connection,
    who: &Who,
    kind: Kind,
    writes: Vec<Write>,
    needs: Option<u32>,
    now: Moment,
    through: crate::limits::Through,
    fail: impl Fn(crate::store::FailAt) -> Result<()>,
) -> Result<(Option<Entry>, Vec<RowId>)> {
    check_device_can_save(conn)?;
    let (changes, ids, forced) = changes_of(conn, writes, needs)?;
    check_person_said(conn, &kind, &changes)?;
    crate::limits::check(conn, &kind, &changes, through, now)?;
    check_details_kinds(conn, &changes)?;
    check_timing_loops(conn, &changes)?;
    crate::rights::check_door(conn, &kind, &changes, &forced)?;
    let kept = drop_unchanged(conn, changes, &forced)?;
    if kept.is_empty() {
        return Ok((None, ids));
    }
    let mut new = NewEntry::new(kind, who.by.clone(), kept);
    if let Some(a) = &who.actor {
        new = new.with_actor(a);
    }
    Ok((Some(record_own(conn, new, needs, now, fail)?), ids))
}

/// The changes that would change something, and the lines recorded even if unchanged.
fn drop_unchanged(conn: &Connection, changes: Vec<Change>, forced: &[Line]) -> Result<Vec<Change>> {
    let mut kept = Vec::new();
    for c in changes {
        let same = match winner_value(conn, &line_key(&c.line))? {
            Some(current) => current == c.value,
            None => c.value.is_null(),
        };
        if !same || forced.contains(&c.line) {
            kept.push(c);
        }
    }
    Ok(kept)
}

/// Whether these writes, checked as a save would check them, would change nothing.
pub(crate) fn changes_nothing(conn: &Connection, writes: Vec<Write>) -> Result<bool> {
    let (changes, _, forced) = changes_of(conn, writes, None)?;
    Ok(drop_unchanged(conn, changes, &forced)?.is_empty())
}

/// Makes this device's next entry, records it, applies it and marks it unsent. `Entry::check` runs before
/// anything is written.
fn record_own(
    conn: &Connection,
    new: NewEntry,
    needs: Option<u32>,
    now: Moment,
    fail: impl Fn(crate::store::FailAt) -> Result<()>,
) -> Result<Entry> {
    let mut state = load_state(conn)?;
    let number = state.count.checked_add(1).ok_or(CoreError::Protocol(
        homefellow_protocol::Error::Format("entry count full".into()),
    ))?;
    if apply::number_taken(conn, &state.device, number)? {
        return Err(CoreError::NumberTaken {
            device: state.device,
            number,
        });
    }
    let mut entry = new.finish(state.device, number, &mut state.hlc, now)?;
    if let Some(needs) = needs {
        entry.needs = needs;
        entry.check()?;
    }
    state.count = number;
    save_state(conn, &state)?;
    apply::insert_log(conn, &entry)?;
    apply::insert_state(
        conn,
        &NewState {
            id: entry.id,
            device: entry.device,
            number,
            clock: entry.clock,
            needs: entry.needs,
            stamp: None,
            mailbox: None,
            held_json: None,
        },
    )?;
    fail(crate::store::FailAt::AfterRecord)?;
    apply::sequence(conn, &entry.device)?;
    conn.execute(
        r#"INSERT INTO "unsent" ("log") VALUES (?1)"#,
        [entry.id.to_text()],
    )?;
    fail(crate::store::FailAt::BeforeCommit)?;
    Ok(entry)
}

/// Lets tests and callers pass group values by member name.
pub fn group<'a>(members: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
    Value::Group(
        members
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}
