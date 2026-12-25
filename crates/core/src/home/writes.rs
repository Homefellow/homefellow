//! Home write operations: household, entities, details, other names, provider uses, and dated notes.

use homefellow_protocol::{
    Column, Date, DetailsKey, EntityLeft, FullDate, GroupKind, Kind, RowId, Value,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

use super::installation::legacy_installation;
use super::types::{
    free_key, is_gone, json_to_value, optional_text, row_id_of, text_of, time_zone, AddedWith,
    ApplianceFields, EntityChange, EntityType, HouseholdChange, KindFields, NewEntity, NoteChange,
    PageEdit, VehicleFields, MAX_PER_SAVE, MAX_TODOS_WITH_ENTITY,
};
use crate::edits::{
    field_value, refuse, short_text, text_within, Done, Field, Refusal, MAX_LONG_TEXT,
    MAX_SHORT_TEXT,
};
use crate::error::{CoreError, Result};
use crate::save::{SaveOptions, Who, Write};
use crate::schema;
use crate::store::Store;

pub(crate) fn new_app(app: &str, enabled: bool) -> Write {
    Write::add_with_id(
        "household_app",
        super::types::household_app_id(app),
        [("app", Value::text(app)), ("enabled", Value::Bool(enabled))],
    )
}

/// Validates a weather coordinate (`latitude` in `-90..=90`, `longitude` in `-180..=180`) and rounds it to
/// two decimal places (~1.1 km city-level coarseness) so exact street addresses are never stored or sent.
fn coarse_coord(field: &'static str, raw: &str, max_abs: f64) -> Result<Value> {
    let parsed: f64 = raw
        .trim()
        .parse()
        .map_err(|_| CoreError::Refused(Refusal::OutOfRange { field }))?;
    if !parsed.is_finite() || parsed.abs() > max_abs {
        return refuse(Refusal::OutOfRange { field });
    }
    let rounded = (parsed * 100.0).round() / 100.0;
    // Normalize -0.00 to 0.00.
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    Ok(Value::text(&format!("{normalized:.2}")))
}

fn typed_detail(entry: &str, value: &Value) -> Result<(DetailsKey, Value)> {
    let key = DetailsKey::parse(entry)
        .map_err(|_| CoreError::UnknownDetailsEntry { key: entry.into() })?;
    if !matches!(key, DetailsKey::Core(_)) || schema::detail(entry).is_none() {
        return Err(CoreError::UnknownDetailsEntry { key: entry.into() });
    }
    let value = match value {
        Value::Text(s) => {
            if s.trim().is_empty() {
                Value::Null
            } else {
                text_within("detail", s, MAX_SHORT_TEXT)?
            }
        }
        v => v.clone(),
    };
    Ok((key, value))
}

fn check_free_name(t: EntityType, name: &str) -> Result<()> {
    if super::fields::reserved(t.as_str(), name) {
        return refuse(Refusal::OutOfRange {
            field: "detail name",
        });
    }
    Ok(())
}

fn free_detail(name: &str, value: &str) -> Result<(DetailsKey, Value)> {
    let key = free_key(name)?;
    let value = text_within("value", value, MAX_LONG_TEXT)?;
    Ok((key, value))
}

// Hash the winning *entry IDs* and line identities, never household values.
// A change to another page, a note or an upcoming event cannot invalidate this edit.
fn revision(conn: &rusqlite::Connection, id: &RowId) -> Result<String> {
    row_revision(conn, "entity", id)
}

pub(crate) fn check_revision(
    conn: &rusqlite::Connection,
    id: &RowId,
    expected: &str,
) -> Result<()> {
    if revision(conn, id)? != expected {
        return refuse(Refusal::RecordChanged);
    }
    Ok(())
}

pub(crate) fn row_revision(conn: &rusqlite::Connection, table: &str, id: &RowId) -> Result<String> {
    let sql = if table == "entity" {
        r#"SELECT "table","row","column","log" FROM winner
        WHERE ("row"=?1 AND "table" IN (?2,'person','animal','vehicle','appliance','provider'))
        OR ("table"='entity_name' AND "row" IN (SELECT id FROM entity_name WHERE entity=?1))
        ORDER BY "table","row","column""#
    } else if table == "todo" {
        // The sheet includes the people and things it is about and the completion history.
        r#"SELECT "table","row","column","log" FROM winner
        WHERE ("row"=?1 AND "table"=?2)
        OR ("table"='todo_about' AND "row" IN (SELECT id FROM todo_about WHERE todo=?1))
        OR ("table"='todo_done' AND "row" IN (SELECT id FROM todo_done WHERE todo=?1))
        ORDER BY "table","row","column""#
    } else if table == "event" {
        r#"SELECT "table","row","column","log" FROM winner
        WHERE ("row"=?1 AND "table"=?2)
        OR ("table"='event_for' AND "row" IN (SELECT id FROM event_for WHERE event=?1))
        ORDER BY "table","row","column""#
    } else if table == "chores_chore" {
        r#"SELECT "table","row","column","log" FROM winner
        WHERE ("row"=?1 AND "table"=?2)
        OR ("table"='chores_for' AND "row" IN (SELECT id FROM chores_for WHERE chore=?1))
        ORDER BY "table","row","column""#
    } else if table == "contacts_household" {
        r#"SELECT "table","row","column","log" FROM winner
        WHERE ("row"=?1 AND "table"=?2)
        OR ("table"='contacts_tag' AND "row" IN (SELECT id FROM contacts_tag WHERE household=?1))
        OR ("table"='contacts_card_year' AND "row" IN (SELECT id FROM contacts_card_year WHERE household=?1))
        ORDER BY "table","row","column""#
    } else {
        r#"SELECT "table","row","column","log" FROM winner
        WHERE "table"=?2 AND "row"=?1 ORDER BY "column""#
    };
    let mut stmt = conn.prepare_cached(sql)?;
    let key = id.to_text();
    let mut hash = Sha256::new();
    hash.update(key.as_bytes());
    let mut rows = stmt.query([key.as_str(), table])?;
    while let Some(row) = rows.next()? {
        for i in 0..4 {
            let field = row.get::<_, String>(i)?;
            hash.update((field.len() as u64).to_be_bytes());
            hash.update(field.as_bytes());
        }
    }
    Ok(hex::encode(hash.finalize()))
}

impl Store {
    pub(crate) fn edit_revision(&self, id: &RowId) -> Result<String> {
        revision(&self.conn, id)
    }

    // ----- small reads shared by the typed functions -----

    /// Whether a row is there and not gone.
    /// Reads only the columns asked for, never an entity's `details` (which can be large).
    pub(crate) fn live(&self, table: &str, id: &RowId) -> Result<bool> {
        let desc = schema::table(table).ok_or_else(|| CoreError::UnknownTable(table.into()))?;
        let gone = if desc.gone_line().is_some() {
            r#""gone""#
        } else {
            "0"
        };
        let sql = format!(
            "SELECT {gone} FROM {} WHERE {} = ?1",
            crate::sql::q(desc.name),
            crate::sql::q(desc.key())
        );
        let rows = self.query_rows(&sql, &[Value::from(id)])?;
        Ok(rows
            .first()
            .is_some_and(|r| !matches!(r.first(), Some(Value::Number(1)))))
    }

    /// An entity's type, if it's there (gone or not).
    pub(crate) fn entity_type(&self, id: &RowId) -> Result<Option<EntityType>> {
        let rows = self.query_rows(
            r#"SELECT "type" FROM "entity" WHERE "id" = ?1"#,
            &[Value::from(id)],
        )?;
        Ok(rows
            .first()
            .and_then(|r| r.first())
            .and_then(|v| v.as_text())
            .and_then(EntityType::from_word))
    }

    /// An entity's name, if it's there.
    pub(crate) fn entity_name(&self, id: &RowId) -> Result<Option<String>> {
        Ok(self.entity_name_gone(id)?.map(|(n, _)| n))
    }

    /// An entity's name and whether it's gone, if it's there.
    pub(crate) fn entity_name_gone(&self, id: &RowId) -> Result<Option<(String, bool)>> {
        let rows = self.query_rows(
            r#"SELECT "name", "gone" FROM "entity" WHERE "id" = ?1"#,
            &[Value::from(id)],
        )?;
        Ok(rows.first().map(|r| {
            (
                r.first().and_then(text_of).unwrap_or_default(),
                matches!(r.get(1), Some(Value::Number(1))),
            )
        }))
    }

    /// Refuses unless `id` is an entity that's there, of type `wanted` if given.
    pub(crate) fn need_entity(&self, id: &RowId, wanted: Option<EntityType>) -> Result<EntityType> {
        let Some(t) = self.entity_type(id)? else {
            return refuse(Refusal::NotThere {
                table: "entity",
                id: id.to_text(),
            });
        };
        match wanted {
            Some(w) if w != t => refuse(Refusal::NotA {
                id: id.to_text(),
                wanted: w.as_str(),
            }),
            _ => Ok(t),
        }
    }

    /// One typed save: a person's entry of `kind` with these writes.
    pub(crate) fn typed_save(
        &mut self,
        by: &RowId,
        kind: Kind,
        writes: Vec<Write>,
        opts: &SaveOptions,
    ) -> Result<crate::save::Saved> {
        self.save_with(Who::person(by.clone()), kind, writes, opts)
    }

    // ----- the household -----

    /// Changes the household's row: its name, zone, address, the unknown/none/complete lists and the calendar
    /// for new events. A household not yet recorded is added, which needs its name.
    pub fn set_household(
        &mut self,
        by: &RowId,
        change: &HouseholdChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let mut values: Vec<(&str, Value)> = Vec::new();
        let mut push = |c: &'static str, v: Option<Value>| {
            if let Some(v) = v {
                values.push((c, v));
            }
        };
        push(
            "name",
            field_value(&change.name, |s| short_text("name", s))?,
        );
        push(
            "time_zone",
            field_value(&change.time_zone, |s| time_zone(s))?,
        );
        push(
            "address",
            field_value(&change.address, |s| optional_text("address", s))?,
        );
        push(
            "people_list",
            field_value(&change.people_list, |s| Ok(Value::text(s)))?,
        );
        push(
            "animals_list",
            field_value(&change.animals_list, |s| Ok(Value::text(s)))?,
        );
        push(
            "vehicles_list",
            field_value(&change.vehicles_list, |s| Ok(Value::text(s)))?,
        );
        if let Field::Set(c) = &change.new_events_calendar {
            if !self.live("calendar", c)? {
                return refuse(Refusal::NotThere {
                    table: "calendar",
                    id: c.to_text(),
                });
            }
        }
        push(
            "new_events_calendar",
            field_value(&change.new_events_calendar, |c| Ok(Value::from(c)))?,
        );
        push(
            "week_starts",
            field_value(&change.week_starts, |s| Ok(Value::text(s)))?,
        );
        push(
            "weather_place",
            field_value(&change.weather_place, |s| optional_text("weather_place", s))?,
        );
        push(
            "weather_lat",
            field_value(&change.weather_lat, |s| {
                coarse_coord("weather_lat", s, 90.0)
            })?,
        );
        push(
            "weather_lon",
            field_value(&change.weather_lon, |s| {
                coarse_coord("weather_lon", s, 180.0)
            })?,
        );
        push(
            "weather_unit",
            field_value(&change.weather_unit, |s| Ok(Value::text(s)))?,
        );
        if values.is_empty() {
            return Ok(Done::nothing(RowId::HOUSEHOLD));
        }
        let write = if self.row("household", &RowId::HOUSEHOLD)?.is_some() {
            Write::set("household", RowId::HOUSEHOLD, values)
        } else {
            Write::add("household", values)
        };
        let saved = self.typed_save(by, Kind::Edit, vec![write], opts)?;
        Ok(Done::from_saved(RowId::HOUSEHOLD, &saved))
    }

    /// Turns an optional household app (`lists`, `chores`, …) on or off for the whole household.
    /// Turning an app off only hides its UI; all existing rows stay intact and reappear if turned back on.
    pub fn set_household_app(
        &mut self,
        by: &RowId,
        app: &str,
        enabled: bool,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let id = super::types::household_app_id(app);
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id, &saved));
        }
        let write = if self.row("household_app", &id)?.is_some() {
            // The app key forms the row id and can only be written at creation.
            Write::set(
                "household_app",
                id.clone(),
                vec![
                    ("enabled", Value::Bool(enabled)),
                    ("gone", Value::Bool(false)),
                ],
            )
        } else {
            new_app(app, enabled)
        };
        let saved = self.typed_save(by, Kind::Edit, vec![write], opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    // ----- entities -----

    /// Adds a person, an animal, a vehicle, an appliance or a provider, with its name and whatever of its
    /// columns are known, in one entry.
    pub fn add_entity(&mut self, by: &RowId, new: &NewEntity, opts: &SaveOptions) -> Result<Done> {
        self.add_entity_with(by, new, &AddedWith::default(), opts)
    }

    /// Adds an entity as `add_entity` does, with its typed details, the jobs it does (a provider) and to-dos
    /// about it, all in one entry.
    pub fn add_entity_with(
        &mut self,
        by: &RowId,
        new: &NewEntity,
        with: &AddedWith,
        opts: &SaveOptions,
    ) -> Result<Done> {
        // A reviewed addition must not silently switch to a new ID if a
        // concurrent editor has committed this draft. Take the writer lock
        // before the check, or share the enclosing edit group's lock.
        if with.appliance.is_some() && self.conn.is_autocommit() {
            return crate::save::edit_group(self, |store| {
                store.add_entity_with(by, new, with, opts)
            });
        }
        if with.appliance.is_some() {
            self.refuse_on_screen()?;
        }
        if let Some(saved) = self.repeated(opts)? {
            let id = saved.ids.first().cloned().unwrap_or_else(RowId::random);
            return Ok(Done::from_saved(id, &saved));
        }
        if let Some(review) = &with.appliance {
            review.verify(new, with)?;
        }
        let t = new.fields.entity_type();
        let id = match &with.id {
            Some(given) if *given != RowId::HOUSEHOLD && self.row("entity", given)?.is_none() => {
                given.clone()
            }
            Some(_) if with.appliance.is_some() => return refuse(Refusal::RecordChanged),
            _ => RowId::random(),
        };
        let mut entity = vec![
            ("type".to_owned(), Value::text(t.as_str())),
            ("name".to_owned(), short_text("name", &new.name)?),
        ];
        if let Some(p) = new.picture.as_deref().filter(|p| !p.trim().is_empty()) {
            entity.push(("picture".to_owned(), short_text("picture", p)?));
        }
        if with.details.len() > MAX_PER_SAVE {
            return refuse(Refusal::TooMany {
                what: "details",
                max: MAX_PER_SAVE,
            });
        }
        for (key, v) in &with.details {
            let free = if let Ok(DetailsKey::Free(name)) = DetailsKey::parse(key) {
                // Older heater forms sent an unlisted fuel as this exact custom key.
                let old_fuel = name == "Fuel"
                    && !with.details.contains_key("fuel")
                    && matches!(&new.fields, KindFields::Appliance(ApplianceFields {
                        kind: Field::Set(kind), ..
                    }) if kind == "water_heater");
                if !old_fuel {
                    check_free_name(t, &name)?;
                }
                true
            } else {
                false
            };
            if !free
                && (schema::detail(key).is_none()
                    || !matches!(DetailsKey::parse(key), Ok(DetailsKey::Core(_))))
            {
                return Err(CoreError::UnknownDetailsEntry {
                    key: key.chars().take(128).collect(),
                });
            }
            // A free-form detail is the family's own words: text, as `set_free_detail` takes it.
            let v = match (free, v) {
                (true, serde_json::Value::String(s)) => text_within("value", s, MAX_LONG_TEXT)?,
                (true, _) => {
                    return Err(CoreError::WrongType {
                        table: "entity".into(),
                        column: format!("details/{key}"),
                    })
                }
                (false, v) => json_to_value("details", v)?,
            };
            if !v.is_null() {
                entity.push((format!("details/{key}"), v));
            }
        }
        let mut writes = vec![Write::Add {
            table: "entity".into(),
            id: Some(id.clone()),
            values: entity,
        }];
        let columns: Vec<_> = new
            .fields
            .values()?
            .into_iter()
            .filter(|(_, v)| !v.is_null())
            .collect();
        if !columns.is_empty() {
            writes.push(Write::set(t.as_str(), id.clone(), columns));
        }
        // A registration sets its renewal to-do, in this same entry.
        if let KindFields::Vehicle(VehicleFields {
            registration_expires: Field::Set(reg),
            ..
        }) = &new.fields
        {
            writes.extend(self.registration_writes(&id, &new.name, Some(reg), true)?);
        }
        if !with.looks_after.is_empty() {
            if t != EntityType::Provider {
                return refuse(Refusal::NotA {
                    id: id.to_text(),
                    wanted: EntityType::Provider.as_str(),
                });
            }
            if with.looks_after.len() > MAX_PER_SAVE {
                return refuse(Refusal::TooMany {
                    what: "people and things it looks after",
                    max: MAX_PER_SAVE,
                });
            }
            let mut seen = std::collections::BTreeSet::new();
            for u in &with.looks_after {
                if !seen.insert((u.entity.clone(), u.job.clone())) {
                    continue;
                }
                if let Some(e) = &u.entity {
                    self.need_entity(e, None)?;
                }
                let mut values = vec![("provider", Value::from(&id)), ("for", Value::text(&u.job))];
                if let Some(e) = &u.entity {
                    values.push(("entity", Value::from(e)));
                }
                writes.push(Write::add("uses", values));
            }
        }
        if with.todos.len() > MAX_TODOS_WITH_ENTITY {
            return refuse(Refusal::TooMany {
                what: "to-dos",
                max: MAX_TODOS_WITH_ENTITY,
            });
        }
        for todo in &with.todos {
            let mut todo = todo.clone();
            if !todo.about.contains(&id) {
                todo.about.insert(0, id.clone());
            }
            writes.extend(self.new_todo_writes(by, &RowId::random(), &todo, Some(&id))?);
        }
        let saved = self.typed_save(by, Kind::Add, writes, opts)?;
        // A repeated token hands back the first save's entity, not the id made up this time.
        let id = saved.ids.first().cloned().unwrap_or(id);
        Ok(Done::from_saved(id, &saved))
    }

    /// One editor, one guarded save and one undo. The command token belongs
    /// to the whole edit, including its secondary rows.
    pub fn edit_entity(
        &mut self,
        by: &RowId,
        id: &RowId,
        edit: &PageEdit,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.refuse_on_screen()?;
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        let check = |conn: &rusqlite::Connection| check_revision(conn, id, &edit.revision);
        // Check before building derived changes, then again inside the transaction.
        check(&self.conn)?;
        let mut writes = self.entity_change_writes(id, &edit.change, None)?;
        for (name, raw) in &edit.details {
            let value = json_to_value("detail", raw)?;
            let (key, value) = typed_detail(name, &value)?;
            if name == "installed_between" {
                if let Some(KindFields::Appliance(fields)) = &edit.change.fields {
                    if !fields.installed.is_keep() {
                        if value.is_null() {
                            continue;
                        }
                        return refuse(Refusal::OutOfRange {
                            field: "installation",
                        });
                    }
                }
                if !value.is_null()
                    && (self
                        .row("appliance", id)?
                        .is_some_and(|r| !r.get("installed").is_null())
                        || self
                            .row("entity", id)?
                            .is_some_and(|r| legacy_installation(&r).is_some()))
                {
                    return refuse(Refusal::OutOfRange {
                        field: "installation",
                    });
                }
            }
            let column = Column::Details(key).to_text();
            writes.push(Write::set("entity", id.clone(), [(column.as_str(), value)]));
        }
        if let Some(custom) = &edit.custom {
            let previous = custom.previous_name.as_deref();
            let write = match &custom.value {
                Field::Set(value) if !value.trim().is_empty() => {
                    self.free_detail_write(id, previous, &custom.name, value, true)?
                }
                Field::Clear if previous.is_none() => {
                    let key = Column::Details(free_key(&custom.name)?).to_text();
                    Write::set("entity", id.clone(), [(key.as_str(), Value::Null)])
                }
                _ => return refuse(Refusal::Blank { field: "value" }),
            };
            writes.push(write);
        }
        if !edit.colour.is_keep() {
            let table = match self.need_entity(id, None)? {
                EntityType::Person => "person",
                EntityType::Animal => "animal",
                _ => {
                    return refuse(Refusal::NotA {
                        id: id.to_text(),
                        wanted: "person or animal",
                    })
                }
            };
            let colour = edit
                .colour
                .set_value()
                .map_or(Value::Null, |v| Value::text(v));
            writes.push(Write::set(table, id.clone(), [("colour", colour)]));
        }
        if edit.add_names.len() + edit.remove_names.len() > MAX_PER_SAVE {
            return refuse(Refusal::TooMany {
                what: "other names",
                max: MAX_PER_SAVE,
            });
        }
        let mut added = BTreeSet::new();
        for name in &edit.add_names {
            let value = short_text("name", name)?;
            let alias = RowId::entity_name(id, value.as_text().unwrap_or_default());
            if added.insert(alias.clone()) && !self.live("entity_name", &alias)? {
                writes.push(Write::add_with_id(
                    "entity_name",
                    alias,
                    [("entity", Value::from(id)), ("name", value)],
                ));
            }
        }
        for alias in edit.remove_names.iter().collect::<BTreeSet<_>>() {
            if !self
                .row("entity_name", alias)?
                .is_some_and(|r| !is_gone(&r) && r.get("entity") == &Value::from(id))
            {
                return refuse(Refusal::RecordChanged);
            }
            // Removing and retyping the same name cancels the removal.
            if !added.contains(alias) {
                writes.push(Write::gone("entity_name", alias.clone()));
            }
        }
        if writes.is_empty() {
            return Ok(Done::nothing(id.clone()));
        }
        let saved = self.save_edit_if(Who::person(by.clone()), writes, opts, check)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Changes an entity's name, picture or its type's columns. Only what differs is saved.
    pub fn change_entity(
        &mut self,
        by: &RowId,
        id: &RowId,
        change: &EntityChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.change_entity_with_detail(by, id, change, None, opts)
    }

    /// A page edit can include a single named detail in the same entry.
    pub(crate) fn change_entity_with_detail(
        &mut self,
        by: &RowId,
        id: &RowId,
        change: &EntityChange,
        detail: Option<(&str, &Value)>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let writes = self.entity_change_writes(id, change, detail)?;
        self.save_writes(by, id, Kind::Edit, writes, opts)
    }

    fn entity_change_writes(
        &self,
        id: &RowId,
        change: &EntityChange,
        detail: Option<(&str, &Value)>,
    ) -> Result<Vec<Write>> {
        let t = self.need_entity(id, None)?;
        let mut entity = Vec::new();
        if let Some(v) = field_value(&change.name, |s| short_text("name", s))? {
            if v.is_null() {
                return refuse(Refusal::Blank { field: "name" });
            }
            entity.push(("name", v));
        }
        if let Some(v) = field_value(&change.picture, |s| optional_text("picture", s))? {
            entity.push(("picture", v));
        }
        // Replacing or clearing Installed is one edit, including its estimate
        // and any projected legacy date. Undo restores exactly the previous page.
        let legacy_column;
        if let Some(KindFields::Appliance(fields)) = &change.fields {
            if t == EntityType::Appliance && !fields.installed.is_keep() {
                if let Some(row) = self.row("entity", id)? {
                    if row.detail("installed_between").is_some() {
                        entity.push(("details/installed_between", Value::Null));
                    }
                    if let Some((name, _)) = legacy_installation(&row) {
                        legacy_column = format!("details/free:{name}");
                        entity.push((&legacy_column, Value::Null));
                    }
                }
            }
        }
        let column;
        if let Some((entry, text)) = detail {
            let (key, value) = match entry.strip_prefix("free:") {
                Some(name) => {
                    check_free_name(t, name)?;
                    free_detail(name, text.as_text().unwrap_or_default())?
                }
                None => typed_detail(entry, text)?,
            };
            column = Column::Details(key).to_text();
            entity.push((&column, value));
        }
        let mut writes = Vec::new();
        if !entity.is_empty() {
            writes.push(Write::set("entity", id.clone(), entity));
        }
        if let Some(fields) = &change.fields {
            if fields.entity_type() != t {
                return refuse(Refusal::FieldsForAnotherType {
                    wanted: t.as_str(),
                    given: fields.entity_type().as_str(),
                });
            }
            let columns = fields.values()?;
            if !columns.is_empty() {
                writes.push(Write::set(t.as_str(), id.clone(), columns));
            }
            // The renewal to-do follows the registration, in the same entry: moved, or removed when it's emptied.
            if let KindFields::Vehicle(VehicleFields {
                registration_expires,
                ..
            }) = fields
            {
                let reg = match registration_expires {
                    Field::Keep => None,
                    Field::Set(d) => Some(Some(d)),
                    Field::Clear => Some(None),
                };
                if let Some(reg) = reg {
                    let name = match &change.name {
                        Field::Set(n) => n.clone(),
                        _ => self
                            .entity_name_gone(id)?
                            .map(|(n, _)| n)
                            .unwrap_or_default(),
                    };
                    writes.extend(self.registration_writes(id, &name, reg, false)?);
                }
            }
        }
        Ok(writes)
    }

    /// Marks an entity gone: no longer part of the household, with when (if known) and why. Its page can still
    /// be opened.
    pub fn mark_gone(
        &mut self,
        by: &RowId,
        id: &RowId,
        on: Option<Date>,
        why: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.refuse_on_screen()?;
        if self.role()? == crate::limits::Role::Node {
            return refuse(Refusal::ChildsDevice);
        }
        // An older writer could have removed the entity with this very request.
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        let why = why
            .map(|w| optional_text("why", w))
            .transpose()?
            .and_then(|v| text_of(&v));
        if why.as_deref() == Some(crate::deleting::ADDED_BY_MISTAKE) {
            return refuse(Refusal::OutOfRange { field: "why" });
        }
        self.need_entity(id, None)?;
        let left = EntityLeft {
            gone: Some(true),
            gone_on: on,
            gone_why: why,
        };
        self.set_left(by, id, left, opts)
    }

    /// Brings back an entity that was marked gone.
    pub fn bring_back(&mut self, by: &RowId, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.need_entity(id, None)?;
        self.set_left(
            by,
            id,
            EntityLeft {
                gone: Some(false),
                ..Default::default()
            },
            opts,
        )
    }

    fn set_left(
        &mut self,
        by: &RowId,
        id: &RowId,
        left: EntityLeft,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let writes = vec![Write::set(
            "entity",
            id.clone(),
            [(GroupKind::EntityLeft.column(), left.to_value())],
        )];
        self.save_writes(by, id, Kind::Edit, writes, opts)
    }

    /// Saves writes about one row, or nothing if there are none.
    pub(crate) fn save_writes(
        &mut self,
        by: &RowId,
        id: &RowId,
        kind: Kind,
        writes: Vec<Write>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        // A repeated command hands back its first save, even when there's nothing left to change.
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        if writes.is_empty() {
            return Ok(Done::nothing(id.clone()));
        }
        let saved = self.typed_save(by, kind, writes, opts)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    // ----- details -----

    /// Sets one typed detail (`filter_size`), checked against the list for its entity's kind. The value's type
    /// is the entry's: text, a full date (`"2027-03-01"`), a length (`"P3M"`) or a word.
    pub fn set_detail(
        &mut self,
        by: &RowId,
        entity: &RowId,
        entry: &str,
        value: &Value,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_entity(entity, None)?;
        let (key, value) = typed_detail(entry, value)?;
        self.write_detail(by, entity, key, value, opts)
    }

    /// Sets one free-form detail: a name and a value the family typed ("Shoe size": "3").
    pub fn set_free_detail(
        &mut self,
        by: &RowId,
        entity: &RowId,
        name: &str,
        value: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_free_detail(by, entity, None, name, value, opts)
    }

    /// Rename and replace a detail in one undoable edit. Never overwrite a
    /// different detail, or drop the old value if the new one is refused.
    pub fn edit_free_detail(
        &mut self,
        by: &RowId,
        entity: &RowId,
        previous_name: Option<&str>,
        name: &str,
        value: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(entity.clone(), &saved));
        }
        let write = self.free_detail_write(entity, previous_name, name, value, false)?;
        self.save_writes(by, entity, Kind::Edit, vec![write], opts)
    }

    fn free_detail_write(
        &self,
        entity: &RowId,
        previous_name: Option<&str>,
        name: &str,
        value: &str,
        adding_if_new: bool,
    ) -> Result<Write> {
        let (key, value) = free_detail(name, value)?;
        check_free_name(self.need_entity(entity, None)?, name)?;
        let row = self.row("entity", entity)?.ok_or_else(|| {
            CoreError::Refused(Refusal::NotThere {
                table: "entity",
                id: entity.to_text(),
            })
        })?;
        let to = Column::Details(key.clone()).to_text();
        let Some(previous) = previous_name else {
            if adding_if_new && row.detail(&key.to_text()).is_some() {
                return refuse(Refusal::OutOfRange {
                    field: "detail name",
                });
            }
            return Ok(Write::set("entity", entity.clone(), [(to.as_str(), value)]));
        };
        let old = free_key(previous)?;
        if row.detail(&old.to_text()).is_none() || super::fields::protected(previous).is_some() {
            return refuse(Refusal::OutOfRange {
                field: "previous detail",
            });
        }
        if old == key {
            return Ok(Write::set("entity", entity.clone(), [(to.as_str(), value)]));
        }
        if row.detail(&key.to_text()).is_some() {
            return refuse(Refusal::OutOfRange {
                field: "detail name",
            });
        }
        let from = Column::Details(old).to_text();
        Ok(Write::set(
            "entity",
            entity.clone(),
            [(from.as_str(), Value::Null), (to.as_str(), value)],
        ))
    }

    /// Removes one detail, typed (`filter_size`) or free-form (`free:Shoe size`), by its key as written after
    /// `details/`.
    pub fn remove_detail(
        &mut self,
        by: &RowId,
        entity: &RowId,
        key: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_entity(entity, None)?;
        let key = DetailsKey::parse(key)
            .map_err(|_| CoreError::UnknownDetailsEntry { key: key.into() })?;
        self.write_detail(by, entity, key, Value::Null, opts)
    }

    fn write_detail(
        &mut self,
        by: &RowId,
        entity: &RowId,
        key: DetailsKey,
        value: Value,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let column = Column::Details(key).to_text();
        let writes = vec![Write::set(
            "entity",
            entity.clone(),
            [(column.as_str(), value)],
        )];
        self.save_writes(by, entity, Kind::Edit, writes, opts)
    }

    // ----- other names -----

    /// Adds another name an entity goes by. The row's id is made from the entity and the name's plain form, so
    /// two people adding "Mom" make one row. Adding a name already there saves nothing.
    pub fn add_other_name(
        &mut self,
        by: &RowId,
        entity: &RowId,
        name: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_entity(entity, None)?;
        let name = short_text("name", name)?;
        let text = name.as_text().unwrap_or_default().to_owned();
        let id = RowId::entity_name(entity, &text);
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id, &saved));
        }
        if self.live("entity_name", &id)? {
            return Ok(Done::nothing(id));
        }
        let writes = vec![Write::add_with_id(
            "entity_name",
            id.clone(),
            [("entity", Value::from(entity)), ("name", name)],
        )];
        let saved = self.typed_save(by, Kind::Add, writes, opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Removes another name, by its row. To rename one, remove it and add the new one.
    pub fn remove_other_name(
        &mut self,
        by: &RowId,
        name: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.remove_row(by, "entity_name", name, opts)
    }

    /// Marks a row of a table with `gone` gone; nothing if it already is.
    pub(crate) fn remove_row(
        &mut self,
        by: &RowId,
        table: &'static str,
        id: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let Some(row) = self.row(table, id)? else {
            return refuse(Refusal::NotThere {
                table,
                id: id.to_text(),
            });
        };
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        if is_gone(&row) {
            return Ok(Done::nothing(id.clone()));
        }
        self.save_writes(
            by,
            id,
            Kind::Edit,
            vec![Write::gone(table, id.clone())],
            opts,
        )
    }

    // ----- who looks after what -----

    /// Says a provider looks after an entity (or the household as a whole, `entity` empty) for one job: vet,
    /// groomer, internet. One row per job; a job already recorded saves nothing.
    pub fn add_use(
        &mut self,
        by: &RowId,
        entity: Option<&RowId>,
        provider: &RowId,
        job: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_entity(provider, Some(EntityType::Provider))?;
        if let Some(e) = entity {
            self.need_entity(e, None)?;
        }
        if let Some(saved) = self.repeated(opts)? {
            let id = saved
                .ids
                .first()
                .cloned()
                .unwrap_or_else(|| provider.clone());
            return Ok(Done::from_saved(id, &saved));
        }
        if let Some(existing) = self.find_use(entity, provider, job)? {
            return Ok(Done::nothing(existing));
        }
        let mut values = vec![
            ("provider", Value::from(provider)),
            ("for", Value::text(job)),
        ];
        if let Some(e) = entity {
            values.push(("entity", Value::from(e)));
        }
        let id = RowId::random();
        let saved = self.typed_save(
            by,
            Kind::Add,
            vec![Write::add_with_id("uses", id.clone(), values)],
            opts,
        )?;
        let id = saved.ids.first().cloned().unwrap_or(id);
        Ok(Done::from_saved(id, &saved))
    }

    /// Says a provider already here looks after several at once (`None`: the household), for one job, in one
    /// entry, so one Undo takes it all back. Jobs already recorded are left as they are.
    pub fn add_uses(
        &mut self,
        by: &RowId,
        provider: &RowId,
        entities: &[Option<RowId>],
        job: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_entity(provider, Some(EntityType::Provider))?;
        if entities.len() > MAX_PER_SAVE {
            return refuse(Refusal::TooMany {
                what: "people and things it looks after",
                max: MAX_PER_SAVE,
            });
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(provider.clone(), &saved));
        }
        let mut writes = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for e in entities {
            if !seen.insert(e.clone()) {
                continue;
            }
            if let Some(e) = e {
                self.need_entity(e, None)?;
            }
            if self.find_use(e.as_ref(), provider, job)?.is_some() {
                continue;
            }
            let mut values = vec![
                ("provider", Value::from(provider)),
                ("for", Value::text(job)),
            ];
            if let Some(e) = e {
                values.push(("entity", Value::from(e)));
            }
            writes.push(Write::add("uses", values));
        }
        if writes.is_empty() {
            return Ok(Done::nothing(provider.clone()));
        }
        let saved = self.typed_save(by, Kind::Add, writes, opts)?;
        Ok(Done::from_saved(provider.clone(), &saved))
    }

    /// The `uses` row for this entity, provider and job, if one is there.
    pub(crate) fn find_use(
        &self,
        entity: Option<&RowId>,
        provider: &RowId,
        job: &str,
    ) -> Result<Option<RowId>> {
        Ok(self
            .matching_uses(
                &entity.map_or(Value::Null, Value::from),
                &Value::from(provider),
                &Value::text(job),
                1,
            )?
            .pop())
    }

    // Same tuple and representative (lowest ID) as the directory and both pages.
    // A sparse job and a household-wide subject each compare null-safely.
    fn matching_uses(
        &self,
        entity: &Value,
        provider: &Value,
        job: &Value,
        limit: i64,
    ) -> Result<Vec<RowId>> {
        let rows = self.query_rows(
            r#"SELECT "id" FROM "uses" WHERE "provider" = ?1 AND "for" IS ?2
               AND "entity" IS ?3 AND "gone" IS NOT 1 ORDER BY "id" LIMIT ?4"#,
            &[
                provider.clone(),
                job.clone(),
                entity.clone(),
                Value::Number(limit),
            ],
        )?;
        Ok(rows
            .iter()
            .filter_map(|r| r.first().and_then(row_id_of))
            .collect())
    }

    /// Ends the displayed job, including equivalent rows already received from other devices.
    pub fn remove_use(&mut self, by: &RowId, uses: &RowId, opts: &SaveOptions) -> Result<Done> {
        if self.conn.is_autocommit() {
            return crate::save::edit_group(self, |store| store.remove_use(by, uses, opts));
        }
        self.refuse_on_screen()?;
        if self.role()? == crate::limits::Role::Node {
            return refuse(Refusal::ChildsDevice);
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(uses.clone(), &saved));
        }
        let Some(row) = self.row("uses", uses)? else {
            return refuse(Refusal::NotThere {
                table: "uses",
                id: uses.to_text(),
            });
        };
        // Never let an old selection remove a later addition, even under a new token.
        if is_gone(&row) {
            return self.unchanged(uses.clone(), opts);
        }
        let ids = if row.get("provider").is_null() {
            vec![uses.clone()]
        } else {
            self.matching_uses(row.get("entity"), row.get("provider"), row.get("for"), -1)?
        };
        let writes = ids.into_iter().map(|id| Write::gone("uses", id)).collect();
        let saved = self.typed_save(by, Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(uses.clone(), &saved))
    }

    // ----- notes -----

    pub(crate) fn row_revision(&self, table: &str, id: &RowId) -> Result<String> {
        row_revision(&self.conn, table, id)
    }

    /// Adds a dated note about an entity, by the person writing it.
    pub fn add_note(
        &mut self,
        by: &RowId,
        entity: &RowId,
        on: FullDate,
        text: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.add_note_with_privacy(by, entity, on, text, false, opts)
    }

    /// The first and only entry already has the intended Family Screen visibility.
    pub fn add_note_with_privacy(
        &mut self,
        by: &RowId,
        entity: &RowId,
        on: FullDate,
        text: &str,
        private: bool,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.need_entity(entity, None)?;
        let text = text_within("text", text, MAX_LONG_TEXT)?;
        let id = RowId::random();
        let mut values = vec![
            ("entity", Value::from(entity)),
            ("on", Value::from(on)),
            ("text", text),
            ("by", Value::from(by)),
        ];
        if private {
            values.push(("private", Value::Bool(true)));
        }
        let saved = self.typed_save(
            by,
            Kind::Add,
            vec![Write::add_with_id("note", id.clone(), values)],
            opts,
        )?;
        let id = saved.ids.first().cloned().unwrap_or(id);
        Ok(Done::from_saved(id, &saved))
    }

    /// Changes a note's date or text.
    pub fn change_note(
        &mut self,
        by: &RowId,
        note: &RowId,
        on: Option<FullDate>,
        text: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_note(
            by,
            note,
            NoteChange {
                on,
                text,
                ..Default::default()
            },
            opts,
        )
    }

    /// Saves a note's content and privacy together.
    pub fn edit_note(
        &mut self,
        by: &RowId,
        note: &RowId,
        edit: NoteChange<'_>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let NoteChange {
            revision,
            on,
            text,
            private,
        } = edit;
        let mut values = Vec::new();
        if let Some(on) = on {
            values.push(("on", Value::from(on)));
        }
        if let Some(t) = text {
            values.push(("text", text_within("text", t, MAX_LONG_TEXT)?));
        }
        if let Some(flag) = private {
            values.push((
                "private",
                if flag { Value::Bool(true) } else { Value::Null },
            ));
        }
        let writes = if values.is_empty() {
            Vec::new()
        } else {
            vec![Write::set("note", note.clone(), values)]
        };
        self.save_record_edit(by, "note", note, revision, writes, opts)
    }

    pub(crate) fn save_record_edit(
        &mut self,
        by: &RowId,
        table: &'static str,
        id: &RowId,
        revision: Option<&str>,
        writes: Vec<Write>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.refuse_on_screen()?;
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        if !self.live(table, id)? {
            return refuse(Refusal::NotThere {
                table,
                id: id.to_text(),
            });
        }
        let check = |conn: &rusqlite::Connection| {
            if let Some(expected) = revision {
                if row_revision(conn, table, id)? != expected {
                    return refuse(Refusal::RecordChanged);
                }
            }
            Ok(())
        };
        if writes.is_empty() {
            check(&self.conn)?;
            return Ok(Done::nothing(id.clone()));
        }
        let saved = self.save_edit_if(Who::person(by.clone()), writes, opts, check)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Remove only the version reviewed by the person.
    pub fn remove_note_if(
        &mut self,
        by: &RowId,
        note: &RowId,
        revision: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.save_record_edit(
            by,
            "note",
            note,
            Some(revision),
            vec![Write::gone("note", note.clone())],
            opts,
        )
    }

    /// Removes a note.
    pub fn remove_note(&mut self, by: &RowId, note: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.remove_row(by, "note", note, opts)
    }
}
