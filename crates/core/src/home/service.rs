//! Completed work belongs to an item. One visit can add several independently correctable
//! records in one undoable entry. No schedule is inferred from a visit.
use crate::due::{Occurrences, TodoFacts};
use crate::rounds;
use homefellow_protocol::{Date, DateParts, FullDate, Kind, Length, RowId, Value};
use serde::{Deserialize, Serialize};

use super::{is_gone, row_id_of, text_of, EntityType};
use crate::edits::{refuse, text_within, Done, Refusal, MAX_LONG_TEXT};
use crate::labels::Choice;
use crate::save::{SaveOptions, Write};
use crate::store::Row;
use crate::{Result, Store};

/// Full replacement of one record, or a visit with one or more kinds of work.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceDraft {
    /// Only supplied for a correction.
    pub id: Option<RowId>,
    /// IDs from the item's service options.
    pub work: Vec<String>,
    /// Year, month or day. Unknown is absent.
    pub on: Option<Date>,
    /// Whole miles or kilometres, if known.
    pub odometer: Option<u32>,
    /// Required with an odometer.
    pub unit: Option<String>,
    /// Additional details about the work.
    pub note: Option<String>,
    /// Only the repeating to-dos explicitly selected for this visit.
    #[serde(default)]
    pub complete: Vec<ServiceReminder>,
}

/// One completed task on the item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServiceRecord {
    /// The row to correct or remove.
    pub id: RowId,
    /// Opaque version of that row, independent of other visits.
    pub edit_revision: String,
    /// Stable task id.
    pub work: String,
    /// Still available for a correction after the equipment type changes.
    pub work_label: String,
    /// Precision is preserved exactly as entered.
    pub on: Option<String>,
    /// Recorded reading, without conversion.
    pub odometer: Option<u32>,
    /// mi or km.
    pub unit: Option<String>,
    /// Supplied by the family.
    pub note: Option<String>,
}

/// Both the picker and history, scoped to this page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServiceHistory {
    /// Ordered suggestions supported for this kind.
    pub options: Vec<Choice>,
    /// Dated entries newest first, then those with an unknown date.
    pub records: Vec<ServiceRecord>,
    /// Choices for a new visit, in the same order as the page's upcoming to-dos.
    pub reminders: Vec<ServiceReminder>,
}

/// The choice a person saw. Recheck it before saving so a changed to-do cannot
/// be completed silently by an old form. No title matching or new schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceReminder {
    pub id: RowId,
    pub title: String,
    pub every: Length,
    pub due: Option<FullDate>,
    /// A visit cannot predate a booking or reopen an earlier round.
    pub earliest: Option<FullDate>,
}

impl ServiceReminder {
    pub(super) fn for_item(
        task: &TodoFacts,
        entity: &RowId,
        events: &dyn Occurrences,
    ) -> Result<Option<Self>> {
        let Some(every) = task.timing.repeats_every else {
            return Ok(None);
        };
        if !task.open || task.about_gone || !task.about.contains(entity) {
            return Ok(None);
        }
        let booked = match &task.timing.appointment {
            Some(id) => events.day_of(id, None)?,
            None => None,
        };
        let after = match rounds::moved_on_from(&task.ticks) {
            Some(day) => {
                let Some(next) = rounds::add_days(day, 1) else {
                    return Ok(None);
                };
                Some(next)
            }
            None => None,
        };
        Ok(Some(Self {
            id: task.id.clone(),
            title: task.title.clone(),
            every,
            due: rounds::next_due(&task.timing, &task.ticks, booked),
            earliest: after.max(booked),
        }))
    }
}

// Keep the vocabulary for earlier visits separate from today's picker eligibility.
fn applies(work: &str, owner: &Row) -> bool {
    let detail = |key: &str| owner.detail(key).and_then(Value::as_text);
    match work {
        "oil_change" | "air_filter" => detail("powertrain") != Some("electric"),
        "water_filter" => owner.detail("has_water_filter") != Some(&Value::Bool(false)),
        "vent" => detail("dryer_venting") != Some("ventless"),
        "condenser_cleaning" => detail("dryer_venting") == Some("ventless"),
        "flush" => detail("water_heater_type") != Some("tankless"),
        "anode" => detail("water_heater_type") == Some("tank"),
        "descaling" => detail("water_heater_type") == Some("tankless"),
        "battery" => detail("battery_type") != Some("sealed"),
        _ => true,
    }
}

pub(crate) fn jobs(ty: EntityType, kind: Option<&str>) -> Vec<Choice> {
    let mut choices = Vec::new();
    let mut add = |id: &str, label: &str| {
        choices.push(Choice {
            id: id.into(),
            label: label.into(),
        });
    };
    match (ty, kind) {
        (EntityType::Vehicle, Some("car" | "motorcycle")) => {
            add("oil_change", "Oil change");
            if kind == Some("car") {
                add("tire_rotation", "Tire rotation");
            }
            add("brakes", "Brake service");
            add("tires", "Tire replacement");
            add("battery", "Battery replacement");
            add("inspection", "Inspection");
            add("air_filter", "Engine air filter");
            if kind == Some("car") {
                add("alignment", "Wheel alignment");
                add("cabin_filter", "Cabin air filter");
                add("wipers", "Wiper blades");
            }
            add("coolant", "Coolant service");
            add("transmission", "Transmission service");
        }
        (EntityType::Animal, kind) => {
            add("vet_visit", "Vet visit");
            if matches!(kind, Some("dog" | "cat")) {
                add("grooming", "Grooming");
            }
            add("boarding", "Boarding");
            add("other", "Other care");
            return choices;
        }
        (EntityType::Appliance, Some(kind)) => {
            // Specific jobs get their own history. Never reinterpret an older
            // generic Cleaning or Routine service record as a specific job.
            match kind {
                "fridge" => {
                    add("water_filter", "Water filter change");
                    add("coil_cleaning", "Condenser coil cleaning");
                    add("door_seal", "Door seal replacement");
                }
                "dishwasher" => {
                    add("dishwasher_filter", "Dishwasher filter cleaning");
                    add("spray_arms", "Spray arm cleaning");
                    add("cleaning", "Cleaning");
                }
                "washer" => {
                    add("tub_cleaning", "Tub cleaning cycle");
                    add("pump_filter", "Drain pump filter cleaning");
                    add("washer_hoses", "Hose replacement");
                }
                "dryer" => {
                    add("vent", "Vent cleaning");
                    add("lint_filter", "Lint filter cleaning");
                    add("condenser_cleaning", "Condenser cleaning");
                }
                "oven" => {
                    add("oven_cleaning", "Oven cleaning");
                    add("door_seal", "Door seal replacement");
                    add("oven_calibration", "Temperature calibration");
                }
                "furnace" => {
                    add("filter", "Air filter change");
                    add("heating_check", "Heating system check");
                    add("cleaning", "Cleaning");
                }
                "air_conditioner" => {
                    add("filter", "Air filter change");
                    add("coil_cleaning", "Condenser coil cleaning");
                    add("condensate_drain", "Condensate drain cleaning");
                    add("cooling_check", "Cooling system check");
                }
                "water_heater" => {
                    add("flush", "Tank flush");
                    add("anode", "Anode rod replacement");
                    add("descaling", "Tankless heater descaling");
                    add("heater_check", "Water heater inspection");
                }
                "smoke_alarm" => {
                    add("alarm_test", "Alarm test");
                    add("battery", "Battery replacement");
                    add("alarm_replacement", "Alarm replacement");
                }
                "solar_panels" => {
                    add("inspection", "Panel inspection");
                    add("panel_cleaning", "Panel cleaning");
                }
                "inverter" => {
                    add("inspection", "Inverter inspection");
                    add("output_check", "Power output check");
                }
                "home_battery" => {
                    add("inspection", "Battery inspection");
                    add("backup_test", "Backup power test");
                }
                _ => add("cleaning", "Cleaning"),
            }
            add("service", "Routine service");
            add("repair", "Repair");
        }
        _ => return choices,
    }
    add("other", "Other work");
    choices
}

impl Store {
    pub(super) fn service_history(
        &self,
        id: &RowId,
        ty: EntityType,
        kind: Option<&str>,
        owner: &Row,
    ) -> Result<Option<ServiceHistory>> {
        let mut options = jobs(ty, kind);
        if options.is_empty() || self.hides_private()? {
            return Ok(None);
        }
        let rows = self.query_rows(
            r#"SELECT "id","work","on","odometer","note" FROM "service"
            WHERE "entity"=?1 AND "gone" IS NOT 1 ORDER BY "id""#,
            &[Value::from(id)],
        )?;
        let mut records: Vec<_> = rows
            .iter()
            .filter_map(|r| {
                let reading = r
                    .get(3)?
                    .as_text()
                    .and_then(|v| v.split_once(' '))
                    .and_then(|(n, u)| {
                        if !matches!(u, "mi" | "km") {
                            return None;
                        }
                        Some((n.parse::<u32>().ok()?, u.to_owned()))
                    });
                let (odometer, unit) = reading.unzip();
                let on = r
                    .get(2)?
                    .as_text()
                    .filter(|s| !s.starts_with("--") && Date::parse(s).is_ok())
                    .map(str::to_string);
                let work = text_of(r.get(1)?)?;
                let work_label = options
                    .iter()
                    .find(|choice| choice.id == work)
                    .map(|choice| choice.label.clone())
                    .unwrap_or_else(|| crate::labels::label(&work));
                Some(ServiceRecord {
                    id: row_id_of(r.first()?)?,
                    edit_revision: String::new(),
                    work,
                    work_label,
                    on,
                    odometer,
                    unit,
                    note: r.get(4).and_then(text_of),
                })
            })
            .collect();
        for record in &mut records {
            record.edit_revision = self.row_revision("service", &record.id)?;
        }
        // Keep the original unit. Break date ties (including undated records) by
        // distance when available, then fall back to the stable row order.
        records.sort_by_cached_key(|record| {
            let distance = record.odometer.map(|value| {
                u64::from(value)
                    * if record.unit.as_deref() == Some("mi") {
                        1_609_344
                    } else {
                        1_000_000
                    }
            });
            std::cmp::Reverse((record.on.clone(), distance))
        });
        options.retain(|job| applies(&job.id, owner));
        Ok(Some(ServiceHistory {
            options,
            records,
            reminders: vec![],
        }))
    }

    /// Reconcile a pending, new visit after the caller stopped between
    /// commit and recording the receipt. A different command, task, item
    /// or author with the same key cannot be acknowledged as this visit.
    pub fn saved_visit(&self, by: &RowId, entity: &RowId, delivery: &str) -> Result<Option<Done>> {
        self.refuse_on_screen()?;
        let opts = SaveOptions {
            token: Some(delivery.to_owned()),
            local: None,
        };
        let Some(saved) = self.repeated(&opts)? else {
            return Ok(None);
        };
        let (Some(entry), Some(id)) = (&saved.entry, saved.ids.first()) else {
            return Err(crate::CoreError::BadToken);
        };
        if entry.kind != Kind::Add
            || entry.by.as_ref() != Some(by)
            || !entry.changes.iter().any(|change| {
                change.line.table() == "service"
                    && change.line.row() == id
                    && change.line.column().to_text() == "entity"
                    && change.value == Value::from(entity)
            })
        {
            return Err(crate::CoreError::BadToken);
        }
        Ok(Some(Done::from_saved(id.clone(), &saved)))
    }

    /// Check a correction or removal against the original entry, even
    /// after a later edit or Undo. An unchanged correction has no log.
    pub fn saved_service_edit(
        &self,
        by: &RowId,
        id: &RowId,
        delivery: &str,
    ) -> Result<Option<homefellow_protocol::EntryId>> {
        self.refuse_on_screen()?;
        let Some(entry) = self
            .repeated(&SaveOptions::token(delivery))?
            .and_then(|s| s.entry)
        else {
            return Ok(None);
        };
        if entry.kind != Kind::Edit
            || entry.by.as_ref() != Some(by)
            || !entry
                .changes
                .iter()
                .any(|change| change.line.table() == "service" && change.line.row() == id)
        {
            return Err(crate::CoreError::BadToken);
        }
        Ok(Some(entry.id))
    }

    /// Save one visit or correct a record. Replaying the same token returns its original first id.
    pub fn save_service(
        &mut self,
        by: &RowId,
        entity: &RowId,
        draft: &ServiceDraft,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.save_service_if(by, entity, draft, None, opts)
    }

    /// A correction replaces the whole visit, so check the version the editor opened.
    pub fn save_service_if(
        &mut self,
        by: &RowId,
        entity: &RowId,
        draft: &ServiceDraft,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        Ok(self
            .save_service_with_revision(by, entity, draft, revision, opts)?
            .0)
    }

    /// The version is of the first job as committed. A recovered token
    /// without a cached receipt cannot prove the old revision after another
    /// edit, so leave it absent. Never bless the current row on that retry.
    pub fn save_service_with_revision(
        &mut self,
        by: &RowId,
        entity: &RowId,
        draft: &ServiceDraft,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<(Done, Option<String>)> {
        let save = |store: &mut Store| {
            let saved = store.record_service(by, entity, draft, revision, opts)?;
            let version = (!saved.repeated)
                .then(|| store.row_revision("service", &saved.id))
                .transpose()?;
            Ok((saved, version))
        };
        // Validate the work and any selected occurrence in the transaction
        // that will record them, even when a second connection is syncing.
        if self.conn.is_autocommit() {
            crate::edit_group(self, save)
        } else {
            save(self)
        }
    }

    fn record_service(
        &mut self,
        by: &RowId,
        entity: &RowId,
        draft: &ServiceDraft,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.refuse_on_screen()?;
        if revision.is_some() && draft.id.is_none() {
            return refuse(Refusal::RecordChanged);
        }
        if let Some(saved) = self.repeated(opts)? {
            if let Some(id) = draft.id.as_ref().or(saved.ids.first()) {
                return Ok(Done::from_saved(id.clone(), &saved));
            }
        }
        let ty = self.need_entity(entity, None)?;
        let Some(owner) = self.row("entity", entity)?.filter(|e| !is_gone(e)) else {
            return refuse(Refusal::NotThere {
                table: "entity",
                id: entity.to_text(),
            });
        };
        let fields = self.row(ty.as_str(), entity)?;
        let kind = fields
            .as_ref()
            .and_then(|r| r.get(ty.kind_column()).as_text());
        let mut choices = jobs(ty, kind);
        choices.retain(|job| applies(&job.id, &owner));
        let existing = if let Some(id) = &draft.id {
            let Some(row) = self
                .row("service", id)?
                .filter(|r| !is_gone(r) && row_id_of(r.get("entity")).as_ref() == Some(entity))
            else {
                return refuse(Refusal::NotThere {
                    table: "service",
                    id: id.to_text(),
                });
            };
            Some(row)
        } else {
            None
        };
        // A corrected kind or powertrain can retire a picker option. Keep the
        // original job editable without offering it for new visits.
        let original = existing.as_ref().and_then(|r| r.get("work").as_text());
        if draft.work.is_empty()
            || draft.work.len() > choices.len()
            || (draft.id.is_some() && draft.work.len() != 1)
            || draft.work.iter().enumerate().any(|(i, w)| {
                draft.work[..i].contains(w)
                    || (original != Some(w.as_str()) && !choices.iter().any(|c| c.id == *w))
            })
        {
            return refuse(Refusal::OutOfRange { field: "work" });
        }
        let on = draft.on.as_ref().map(Date::to_text);
        if let Some(date) = &on {
            if date.starts_with("--")
                || crate::limits::household_today(&self.conn, self.now())?
                    .is_some_and(|today| date > &today)
            {
                return refuse(Refusal::OutOfRange { field: "on" });
            }
        }
        // One column prevents concurrent corrections from combining a reading with another unit.
        let reading = match (draft.odometer, draft.unit.as_deref()) {
            (None, None) => Value::Null,
            (Some(n), Some(u @ ("mi" | "km"))) if ty == EntityType::Vehicle && n <= 9_999_999 => {
                Value::text(&format!("{n} {u}"))
            }
            _ => return refuse(Refusal::OutOfRange { field: "odometer" }),
        };
        let note = match draft
            .note
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            Some(s) => text_within("note", s, MAX_LONG_TEXT)?,
            None => Value::Null,
        };
        if (on.is_none() && reading.is_null() || draft.work.iter().any(|w| w == "other"))
            && note.is_null()
        {
            return refuse(Refusal::Blank { field: "note" });
        }
        if draft.id.is_some() && !draft.complete.is_empty() {
            return refuse(Refusal::OutOfRange { field: "complete" });
        }
        let values = |work: &str| {
            [
                ("work", Value::text(work)),
                ("on", on.as_deref().map_or(Value::Null, Value::text)),
                ("odometer", reading.clone()),
                ("note", note.clone()),
            ]
        };
        if let (Some(id), Some(row)) = (&draft.id, existing) {
            let changes: Vec<_> = values(&draft.work[0])
                .into_iter()
                .filter(|(key, v)| row.get(key) != v)
                .collect();
            let writes = if changes.is_empty() {
                vec![]
            } else {
                vec![Write::set("service", id.clone(), changes)]
            };
            return self.save_record_edit(by, "service", id, revision, writes, opts);
        }
        let first = RowId::random();
        let mut writes: Vec<_> = draft
            .work
            .iter()
            .enumerate()
            .map(|(i, work)| {
                let id = if i == 0 {
                    first.clone()
                } else {
                    RowId::random()
                };
                let mut fields = vec![("entity", Value::from(entity))];
                fields.extend(values(work).into_iter().filter(|(_, v)| !v.is_null()));
                Write::add_with_id("service", id, fields)
            })
            .collect();
        if !draft.complete.is_empty() {
            let Some(DateParts::Full(day)) = draft.on.map(|d| d.parts()) else {
                return refuse(Refusal::OutOfRange { field: "on" });
            };
            self.complete_service_todos(by, entity, day, &draft.complete, &mut writes)?;
        }
        let saved = self.typed_save(by, Kind::Add, writes, opts)?;
        Ok(Done::from_saved(first, &saved))
    }

    /// A linked completion uses an ordinary tick. A booked appointment is never untied here.
    fn complete_service_todos(
        &self,
        by: &RowId,
        entity: &RowId,
        day: FullDate,
        selected: &[ServiceReminder],
        writes: &mut Vec<Write>,
    ) -> Result<()> {
        if self.role()? != crate::limits::Role::GrownUp {
            return refuse(Refusal::ChildsDevice);
        }
        if selected.len() > super::MAX_PER_SAVE {
            return refuse(Refusal::OutOfRange { field: "complete" });
        }
        let mut tasks = self.todo_facts()?;
        for choice in selected {
            // Removing the candidate also rejects a duplicate id in this save.
            let Some(task) = tasks.remove(&choice.id) else {
                return refuse(Refusal::OutOfRange { field: "complete" });
            };
            let current = ServiceReminder::for_item(&task, entity, &self.calendar_events())?;
            if current.as_ref() != Some(choice) || choice.earliest.is_some_and(|from| day < from) {
                return refuse(Refusal::OutOfRange { field: "complete" });
            }
            writes.push(crate::todos::tick_write(
                None,
                &choice.id,
                day,
                Some(by),
                false,
            ));
        }
        Ok(())
    }

    /// Remove only the visit as reviewed.
    pub fn remove_service_if(
        &mut self,
        by: &RowId,
        id: &RowId,
        revision: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.save_record_edit(
            by,
            "service",
            id,
            Some(revision),
            vec![Write::gone("service", id.clone())],
            opts,
        )
    }

    /// Remove just this work record, without disturbing any others from the same visit.
    pub fn remove_service(&mut self, by: &RowId, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.refuse_on_screen()?;
        self.remove_row(by, "service", id, opts)
    }
}
