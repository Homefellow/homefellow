//! Who set a line: the person and day of the change that stands now, and how it came about. Reads the record;
//! saves nothing. "Everything remembers who or what set it."

use rusqlite::OptionalExtension;
use serde::Serialize;

use homefellow_protocol::{
    Column, DetailsKey, EntryId, FullDate, GroupKind, Kind, Line, Moment, RowId,
};

use crate::agenda::{entity_names, household_zone, whom_of, Whom};
use crate::device::Device;
use crate::error::{CoreError, Result};
use crate::store::{load_entry, Store};
use crate::SyncResult;

/// How the standing value of a line came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SetHow {
    /// A person's own entry: typed, picked or answered in the app.
    Person,
    /// A phone reading one of its calendars.
    Calendar,
    /// One of Homefellow's rules: a birthday's event.
    Rule,
    /// Something else acting, named in `actor`.
    Other,
}

/// Who set a line, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetBy {
    /// The person, when a person set it (on their own or through something acting for them).
    pub by: Option<Whom>,
    /// How it came about.
    pub how: SetHow,
    /// What acted, when not a person directly: `calendar:<id>`, `rule:person.birthday_event`.
    pub actor: Option<String>,
    /// When, by the clock of the phone that set it.
    pub at: Moment,
    /// The day that was in the household's zone.
    pub on: Option<FullDate>,
    /// The entry whose change stands.
    pub entry: EntryId,
}

impl Store {
    /// Who set one line, as it stands now: `column` is a column (`plate`), a group by its name or by one of its
    /// members (`time`, `starts`, `left`, `gone_why`), or a details entry (`details/filter_size`,
    /// `details/free:Shoe size`). None when nobody has set it. Refused with `UnknownTable` or `UnknownColumn`
    /// for a line that isn't one.
    pub fn who_set(&self, table: &str, row: &RowId, column: &str) -> Result<Option<SetBy>> {
        self.refuse_on_screen()?;
        let line = if (table, column) == ("appliance", "installed") {
            self.installation_line(row)?
        } else {
            line_of(table, row, column)?
        };
        let winner: Option<String> = self
            .conn
            .prepare_cached(
                r#"SELECT "log" FROM "winner" WHERE "table" = ?1 AND "row" = ?2 AND "column" = ?3"#,
            )?
            .query_row(
                [
                    line.table().to_owned(),
                    line.row().to_text(),
                    line.column().to_text(),
                ],
                |r| r.get(0),
            )
            .optional()?;
        let Some(log) = winner else { return Ok(None) };
        let Some(e) = load_entry(&self.conn, &EntryId::parse(&log)?)? else {
            return Ok(None);
        };
        let how = match (&e.kind, &e.by, e.actor.as_deref()) {
            (Kind::Calendar, _, _) => SetHow::Calendar,
            (_, _, Some(a)) if a.starts_with("calendar:") => SetHow::Calendar,
            (_, Some(_), None) => SetHow::Person,
            // A rule acts as `rule:` and its name: `rule:person.birthday_event`.
            (_, None, Some(a)) if a.starts_with("rule:") => SetHow::Rule,
            _ => SetHow::Other,
        };
        let by = match &e.by {
            Some(p) => whom_of(&entity_names(&self.conn)?, &p.to_text()),
            None => None,
        };
        let (_, hz, _) = household_zone(&self.conn)?;
        let on = crate::repeats::wall_text(&hz, e.at.as_millis())
            .and_then(|w| w.get(..10).and_then(|d| FullDate::parse(d).ok()));
        Ok(Some(SetBy {
            by,
            how,
            actor: e.actor.clone(),
            at: e.at,
            on,
            entry: e.id,
        }))
    }
}

/// The line a column names, checked against the table's description.
fn line_of(table: &str, row: &RowId, column: &str) -> Result<Line> {
    let desc = crate::schema::table(table)
        .ok_or_else(|| CoreError::UnknownTable(table.chars().take(64).collect()))?;
    let unknown = || CoreError::UnknownColumn {
        table: desc.name.to_owned(),
        column: column.chars().take(128).collect(),
    };
    let column = if let Some(key) = column.strip_prefix("details/") {
        if !desc.has_details() {
            return Err(unknown());
        }
        Column::Details(DetailsKey::parse(key).map_err(|_| unknown())?)
    } else if let Some(g) = GroupKind::ALL
        .iter()
        .find(|g| g.table() == desc.name && g.column() == column)
    {
        Column::plain(g.column()).map_err(|_| unknown())?
    } else {
        let c = desc
            .column(column)
            .filter(|c| c.name != desc.key() && c.name != "details")
            .ok_or_else(unknown)?;
        Column::plain(c.group.map_or(c.name, |g| g.column())).map_err(|_| unknown())?
    };
    Line::new(desc.name, row.clone(), column).map_err(|_| unknown())
}

impl Device {
    /// Who set one line (`Store::who_set`).
    pub fn who_set(&self, table: &str, row: &RowId, column: &str) -> SyncResult<Option<SetBy>> {
        Ok(self.store().who_set(table, row, column)?)
    }
}
