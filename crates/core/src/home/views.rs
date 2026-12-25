//! Home read projections: `EntityPage`, `HomeLists`, `EntitySummary`, `NoteView`, `Job`, `OtherName`,
//! `details_for`, and household/entity queries.

use std::collections::BTreeMap;

use serde::Serialize;

use homefellow_protocol::{DetailsKey, FullDate, RowId, Value};

use super::installation::legacy_installation;
use super::types::{is_one, row_id_of, text_of, EntityType, Household, ValueKind};
use crate::due::{self, Occurrence, Occurrences};
use crate::error::{CoreError, Result};
use crate::labels::{column_word_label, label, Choice};
use crate::schema::{self, ColumnType};
use crate::store::Store;

/// One column or typed detail shown on a page: its id, its label, its value, and the value's label for a word.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shown {
    /// The column's or the entry's id.
    pub id: String,
    /// What it's shown as.
    pub label: String,
    /// Its value; `Null` if nobody has said.
    pub value: Value,
    /// For a word from a list, what the word is shown as.
    pub value_label: Option<String>,
    /// What sort of value it takes, for picking the control: the schema's type, dates by the forms allowed.
    pub value_kind: ValueKind,
    /// For a word from a list, every word it may take, with its label.
    pub choices: Vec<Choice>,
}

/// A list's words with their labels, for a column type that takes one.
fn choices_of(ty: ColumnType) -> Vec<Choice> {
    match ty {
        ColumnType::OneOf(words) => words
            .iter()
            .map(|w| Choice {
                id: (*w).to_owned(),
                label: label(w),
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A free-form detail: its name as typed, and its value.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FreeDetail {
    /// "Shoe size".
    pub name: String,
    /// Human-readable heading. Use `name` for edits, removal and provenance.
    pub label: String,
    /// A protected identifier saved under an older custom heading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub requires_unlock: bool,
    /// A competing saved value stays available for review on the personal page.
    #[serde(skip)]
    pub(crate) superseded: bool,
    /// "3".
    pub value: Value,
}

/// Another name an entity goes by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OtherName {
    /// The `entity_name` row, to remove it by.
    pub id: RowId,
    /// "Mom".
    pub name: String,
}

/// One `uses` row as a page shows it: the other side, and the job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Job {
    /// The `uses` row, to remove it by.
    pub id: RowId,
    /// On a page's providers, the provider; on a provider's page, who or what it looks after (`None` for the
    /// household as a whole).
    pub other: Option<RowId>,
    /// The other side's name ("the household" when it's the whole household).
    pub other_name: String,
    /// What for: vet, groomer…
    pub job: Option<String>,
    /// The job's label.
    pub job_label: Option<String>,
    /// The linked provider's main phone on current people and pets' personal pages only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
}

/// A dated note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoteView {
    /// The note's id.
    pub id: RowId,
    /// Opaque version for a note editor.
    pub edit_revision: String,
    /// Its date.
    pub on: Option<FullDate>,
    /// "Serviced, $180".
    pub text: String,
    /// Who wrote it.
    pub by: Option<RowId>,
    /// Whether it's private: never shown on a family screen.
    pub private: bool,
}

/// When and why an entity left the household.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Left {
    /// When, if known.
    pub on: Option<String>,
    /// Why: sold.
    pub why: Option<String>,
    /// What `why` is shown as, when it's one of the reasons offered for its type (`labels::gone_reasons`):
    /// "Sold". None for anything else, which is shown as typed.
    pub why_label: Option<String>,
}

impl Left {
    /// When and why, with the reason's label for an entity of type `t`.
    pub(crate) fn new(t: EntityType, on: Option<String>, why: Option<String>) -> Left {
        let why_label = why
            .as_deref()
            .and_then(|w| crate::labels::gone_reason_label(t, w));
        Left { on, why, why_label }
    }
}

/// Everything an entity's page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EntityPage {
    /// Identifies the saved facts this editor opened. Never includes fact values.
    pub edit_revision: String,
    /// Its id.
    pub id: RowId,
    /// Its type.
    pub entity_type: EntityType,
    /// Its name.
    pub name: String,
    /// A painted face's name or a file's id.
    pub picture: Option<String>,
    /// Set when it's no longer part of the household.
    pub left: Option<Left>,
    /// Its type's columns, in the schema's order, set or not.
    pub columns: Vec<Shown>,
    /// Typed details that fit its kind now, with their labels, in the list's order.
    pub typed: Vec<Shown>,
    /// The typed details its kind could have that aren't filled in, for a form to offer.
    pub typed_unfilled: Vec<Shown>,
    /// Free-form details, by name.
    pub free: Vec<FreeDetail>,
    /// Other names it goes by.
    pub other_names: Vec<OtherName>,
    /// Its providers, and what each is for.
    pub providers: Vec<Job>,
    /// For a provider, who and what it looks after.
    pub looks_after: Vec<Job>,
    /// Its notes, latest first.
    pub notes: Vec<NoteView>,
    /// Available work and completed visits for vehicles, home equipment and pets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<super::ServiceHistory>,
    /// The applicable part and food shortcuts, independent of whether Lists is enabled.
    pub supplies: Vec<super::HouseholdSupply>,
    /// A person's next birthday on or after the day requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_birthday: Option<crate::birthdays::NextBirthday>,
    /// Open to-dos about it, with when each is due.
    pub todos: Vec<due::DueTodo>,
    /// Its events in the next 60 days.
    pub events: Vec<Occurrence>,
}

/// One entity in a Home list, with the parts of its row's second line as typed fields: the screen words them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntitySummary {
    /// Its id.
    pub id: RowId,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub picture: Option<String>,
    /// Its kind, role or line of work.
    pub kind: Option<String>,
    /// What that's shown as.
    pub kind_label: Option<String>,
    /// Its type.
    pub entity_type: EntityType,
    /// A person: whether they live here (a grandparent who visits doesn't); none if nobody has said.
    pub lives_here: Option<bool>,
    /// An animal's breed.
    pub breed: Option<String>,
    /// A vehicle's year.
    pub year: Option<i64>,
    /// A vehicle's or an appliance's make (its maker).
    pub make: Option<String>,
    /// A vehicle's model.
    pub model: Option<String>,
    /// Where an appliance is: basement.
    pub location: Option<String>,
    /// A provider's jobs and who each is for (`other`; none: the household as a whole), as a provider's page
    /// gives them.
    pub jobs: Vec<Job>,
    /// An explicit coverage type or specialty, never a policy number or free text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_focus: Option<Choice>,
    /// When and why it left, for one in `gone`.
    pub left: Option<Left>,
    /// A person's or an animal's colour, theirs everywhere (`colours`); none for anything else, or one that's gone.
    pub colour: Option<&'static str>,
}

/// Home's lists: each type's entities that are there and not gone, by name, with the household's
/// unknown/none/complete for the three lists that have one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HomeLists {
    /// People.
    pub people: Vec<EntitySummary>,
    /// Animals.
    pub animals: Vec<EntitySummary>,
    /// Vehicles.
    pub vehicles: Vec<EntitySummary>,
    /// Appliances and the house's systems.
    pub appliances: Vec<EntitySummary>,
    /// Providers.
    pub providers: Vec<EntitySummary>,
    /// Whether everyone has been added: unknown, none or complete.
    pub people_list: String,
    /// Whether every animal has been added.
    pub animals_list: String,
    /// Whether every vehicle has been added.
    pub vehicles_list: String,
    /// Every entity that's gone, of any type, by name, each with when and why it left: "No longer here".
    pub gone: Vec<EntitySummary>,
}

/// A typed detail a form offers for a kind: its id, label, type and, for a word, its choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetailField {
    /// `filter_size`.
    pub id: String,
    /// "Filter size".
    pub label: String,
    /// text, date, length or word.
    pub value_type: &'static str,
    /// For a word, its choices.
    pub choices: Vec<Choice>,
    /// What sort of value it takes, dates by the forms allowed (`value_type` says only "date").
    pub value_kind: ValueKind,
}

impl Store {
    /// Runs a read-only query on the main connection, for this crate's own reads.
    pub(crate) fn query_rows(&self, sql: &str, args: &[Value]) -> Result<Vec<Vec<Value>>> {
        let mut stmt = self.conn.prepare_cached(sql)?;
        let args: Vec<rusqlite::types::Value> = args.iter().map(crate::sql::to_sql).collect();
        let rows = stmt
            .query_map(rusqlite::params_from_iter(args), crate::sql::read_cells)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Only a deliberate off choice withdraws an app from old personal requests.
    /// A V1 household with no toggle can still create its first list or photo.
    /// The records remain available to sync, backup, undo and later re-enabling.
    pub fn app_switched_off(&self, app: &str) -> Result<bool> {
        if !schema::HOUSEHOLD_APPS.contains(&app) {
            return Ok(true);
        }
        let id = super::types::household_app_id(app);
        Ok(self
            .row("household_app", &id)?
            .is_some_and(|row| !super::is_gone(&row) && !is_one(Some(row.get("enabled")))))
    }

    /// Effective on/off state of every optional household app (`lists`, `chores`, …).
    ///
    /// Explicit `household_app` toggles always win. Before a grown-up sets one, each app defaults to `false`
    /// unless the household already holds live rows for it (so existing households using lists or chores keep
    /// them seamlessly after upgrading). Only the founding entry consults the setup roster.
    pub fn household_apps(&self) -> Result<BTreeMap<String, bool>> {
        let mut explicit: BTreeMap<String, bool> = BTreeMap::new();
        for row in self.query_rows(
            r#"SELECT "app", "enabled" FROM "household_app" WHERE "gone" IS NOT 1"#,
            &[],
        )? {
            if let (Some(app), Some(enabled)) = (row.first().and_then(text_of), row.get(1)) {
                explicit.insert(app, is_one(Some(enabled)));
            }
        }
        let mut out = BTreeMap::new();
        for &app in schema::HOUSEHOLD_APPS {
            let on = match explicit.get(app).copied() {
                Some(v) => v,
                None => self.has_legacy_app_data(app)?,
            };
            out.insert(app.to_owned(), on);
        }
        Ok(out)
    }

    fn has_legacy_app_data(&self, app: &str) -> Result<bool> {
        let exists = |sql: &str, args: &[Value]| -> Result<bool> {
            let rows = self.query_rows(sql, args)?;
            Ok(rows
                .first()
                .and_then(|r| r.first())
                .is_some_and(|v| is_one(Some(v))))
        };
        match app {
            "lists" => {
                let has_item = exists(
                    r#"SELECT EXISTS(SELECT 1 FROM "list_item" WHERE "gone" IS NOT 1)"#,
                    &[],
                )?;
                if has_item {
                    return Ok(true);
                }
                let groceries = crate::family_lists::groceries_id();
                exists(
                    r#"SELECT EXISTS(SELECT 1 FROM "list" WHERE "gone" IS NOT 1 AND "id" != ?1)"#,
                    &[Value::from(&groceries)],
                )
            }
            "chores" => {
                let has_chore = exists(
                    r#"SELECT EXISTS(SELECT 1 FROM "chores_chore" WHERE "gone" IS NOT 1)"#,
                    &[],
                )?;
                if has_chore {
                    return Ok(true);
                }
                exists(
                    r#"SELECT EXISTS(SELECT 1 FROM "chores_reward" WHERE "gone" IS NOT 1)"#,
                    &[],
                )
            }
            "contacts" => exists(
                r#"SELECT EXISTS(SELECT 1 FROM "contacts_household" WHERE "gone" IS NOT 1)"#,
                &[],
            ),
            "photos" => exists(
                r#"SELECT EXISTS(SELECT 1 FROM "photos_collection" WHERE "gone" IS NOT 1)"#,
                &[],
            ),
            _ => Ok(false),
        }
    }

    /// The household's row, if there is one.
    pub fn household(&self) -> Result<Option<Household>> {
        let Some(r) = self.row("household", &RowId::HOUSEHOLD)? else {
            return Ok(None);
        };
        let list = |c: &str| text_of(r.get(c)).unwrap_or_else(|| "unknown".to_owned());
        let apps = self.household_apps()?;
        Ok(Some(Household {
            name: text_of(r.get("name")),
            time_zone: text_of(r.get("time_zone")),
            address: text_of(r.get("address")),
            people_list: list("people_list"),
            animals_list: list("animals_list"),
            vehicles_list: list("vehicles_list"),
            new_events_calendar: row_id_of(r.get("new_events_calendar")),
            week_starts: text_of(r.get("week_starts")),
            weather_place: text_of(r.get("weather_place")),
            weather_lat: text_of(r.get("weather_lat")),
            weather_lon: text_of(r.get("weather_lon")),
            weather_unit: text_of(r.get("weather_unit")),
            apps,
        }))
    }

    /// Project only the active, known choice. A past role's details stay on the record.
    pub(crate) fn provider_focuses(&self) -> Result<BTreeMap<RowId, Choice>> {
        if self.hide_private.get() {
            return Ok(BTreeMap::new());
        }
        // Suppress the extra labels for either shared flag, even before membership
        // is loaded. Check the device once within the projection so a Home refresh
        // does not need a separate series of membership and settings reads.
        let rows = self.query_rows(
            r#"SELECT p.entity, p.does, CASE p.does
                WHEN 'insurer' THEN json_extract(e.details, '$.coverage_type')
                WHEN 'doctor' THEN json_extract(e.details, '$.medical_specialty')
                WHEN 'dentist' THEN json_extract(e.details, '$.dental_specialty')
                END
            FROM provider p JOIN entity e ON e.id = p.entity
            WHERE p.does IN ('insurer','doctor','dentist') AND e.details IS NOT NULL
              AND NOT EXISTS (SELECT 1 FROM device_settings s JOIN device_state d ON s.id=d.device
                              WHERE s.gone IS NOT 1 AND (s.family_screen=1 OR s.shared=1))
              AND NOT EXISTS (SELECT 1 FROM setting WHERE name=?1)"#,
            &[Value::text(crate::limits::SHARED_SETTING)],
        )?;
        Ok(rows.iter().filter_map(|row| {
            let id = row_id_of(row.first()?)?;
            let kind = row.get(1)?.as_text()?;
            let value = row.get(2)?.as_text()?;
            let field = match kind {
                "doctor" => "medical_specialty",
                "dentist" => "dental_specialty",
                "insurer" => "coverage_type",
                _ => return None,
            };
            if value == "other" || !matches!(schema::detail(field)?.ty, ColumnType::OneOf(words) if words.contains(&value)) {
                return None;
            }
            Some((id, Choice { id: value.into(), label: label(value) }))
        }).collect())
    }

    /// Home's lists, by type, each by name, and the entities that are gone. One query a table, however many
    /// entities there are.
    pub fn home_lists(&self) -> Result<HomeLists> {
        let entities = self.query_rows(r#"SELECT "id", "type", "name", "picture", "gone", "gone_on", "gone_why" FROM "entity""#, &[])?;
        let detail = |table: &str, columns: &str| -> Result<BTreeMap<String, Vec<Value>>> {
            let rows = self.query_rows(
                &format!(r#"SELECT "entity", {columns} FROM "{table}""#),
                &[],
            )?;
            Ok(rows
                .into_iter()
                .filter_map(|mut r| {
                    let id = r.first().and_then(text_of)?;
                    r.remove(0);
                    Some((id, r))
                })
                .collect())
        };
        let people = detail("person", r#""role", "lives_here""#)?;
        let animals = detail("animal", r#""kind", "breed""#)?;
        let vehicles = detail("vehicle", r#""kind", "make", "model", "year""#)?;
        let appliances = detail("appliance", r#""kind", "make", "location""#)?;
        let mut focuses = self.provider_focuses()?;
        let providers = detail("provider", r#""does""#)?;
        let names: BTreeMap<String, (String, bool)> = entities
            .iter()
            .filter_map(|r| {
                Some((
                    text_of(r.first()?)?,
                    (
                        r.get(2).and_then(text_of).unwrap_or_default(),
                        is_one(r.get(4)),
                    ),
                ))
            })
            .collect();
        let mut jobs: BTreeMap<String, Vec<Job>> = BTreeMap::new();
        for r in self.query_rows(r#"SELECT "id", "entity", "provider", "for" FROM "uses" WHERE "gone" IS NOT 1 ORDER BY "id""#, &[])? {
            let (Some(uses), Some(provider)) = (r.first().and_then(row_id_of), r.get(2).and_then(text_of)) else { continue };
            let other = r.get(1).and_then(row_id_of);
            let other_name = match &other {
                // Someone or something that's gone or was never added leaves the list, as on the page.
                Some(o) => match names.get(&o.to_text()) {
                    Some((name, false)) => name.clone(),
                    _ => continue,
                },
                None => "the household".to_owned(),
            };
            let job = r.get(3).and_then(text_of);
            let list = jobs.entry(provider).or_default();
            if list.iter().any(|j| j.other == other && j.job == job) {
                continue;
            }
            list.push(Job { id: uses, other, other_name, phone: None, job_label: job.as_deref().map(|j| column_word_label("uses", "for", j)), job });
        }
        for list in jobs.values_mut() {
            list.sort_by(|a, b| {
                (a.other_name.to_lowercase(), &a.job, &a.id).cmp(&(
                    b.other_name.to_lowercase(),
                    &b.job,
                    &b.id,
                ))
            });
        }
        let mut by_type: BTreeMap<EntityType, Vec<EntitySummary>> = BTreeMap::new();
        let mut gone = Vec::new();
        let colours = self.colours()?;
        for r in &entities {
            let Some(t) = r
                .get(1)
                .and_then(|v| v.as_text())
                .and_then(EntityType::from_word)
            else {
                continue;
            };
            let Some(id) = r.first().and_then(row_id_of) else {
                continue;
            };
            let key = id.to_text();
            let cell = |m: &BTreeMap<String, Vec<Value>>, i: usize| {
                m.get(&key)
                    .and_then(|d| d.get(i))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            let txt = |m: &BTreeMap<String, Vec<Value>>, i: usize| text_of(&cell(m, i));
            let mut summary = EntitySummary {
                name: r.get(2).and_then(text_of).unwrap_or_default(),
                picture: r.get(3).and_then(text_of),
                kind: None,
                kind_label: None,
                entity_type: t,
                lives_here: None,
                breed: None,
                year: None,
                make: None,
                model: None,
                location: None,
                jobs: Vec::new(),
                provider_focus: focuses.remove(&id),
                left: None,
                colour: colours.get(&id).map(|c| c.colour),
                id,
            };
            match t {
                EntityType::Person => {
                    summary.kind = txt(&people, 0);
                    summary.lives_here = match cell(&people, 1) {
                        Value::Bool(b) => Some(b),
                        Value::Number(n) => Some(n == 1),
                        _ => None,
                    };
                }
                EntityType::Animal => {
                    summary.kind = txt(&animals, 0);
                    summary.breed = txt(&animals, 1);
                }
                EntityType::Vehicle => {
                    summary.kind = txt(&vehicles, 0);
                    summary.make = txt(&vehicles, 1);
                    summary.model = txt(&vehicles, 2);
                    summary.year = match cell(&vehicles, 3) {
                        Value::Number(n) => Some(n),
                        _ => None,
                    };
                }
                EntityType::Appliance => {
                    summary.kind = txt(&appliances, 0);
                    summary.make = txt(&appliances, 1);
                    summary.location = txt(&appliances, 2);
                }
                EntityType::Provider => {
                    summary.kind = txt(&providers, 0);
                    summary.jobs = jobs.remove(&key).unwrap_or_default();
                }
            }
            summary.kind_label = summary
                .kind
                .as_deref()
                .map(|k| column_word_label(t.as_str(), t.kind_column(), k));
            if is_one(r.get(4)) {
                summary.left = Some(Left::new(
                    t,
                    r.get(5).and_then(text_of),
                    r.get(6).and_then(text_of),
                ));
                gone.push(summary);
            } else {
                by_type.entry(t).or_default().push(summary);
            }
        }
        let by_name = |a: &EntitySummary, b: &EntitySummary| {
            (a.name.to_lowercase(), &a.id).cmp(&(b.name.to_lowercase(), &b.id))
        };
        for list in by_type.values_mut() {
            list.sort_by(by_name);
        }
        gone.sort_by(by_name);
        let h = self.household()?;
        let list = |f: fn(&Household) -> &String| {
            h.as_ref()
                .map_or_else(|| "unknown".to_owned(), |h| f(h).clone())
        };
        let mut take = |t| by_type.remove(&t).unwrap_or_default();
        Ok(HomeLists {
            people: take(EntityType::Person),
            animals: take(EntityType::Animal),
            vehicles: take(EntityType::Vehicle),
            appliances: take(EntityType::Appliance),
            providers: take(EntityType::Provider),
            people_list: list(|h| &h.people_list),
            animals_list: list(|h| &h.animals_list),
            vehicles_list: list(|h| &h.vehicles_list),
            gone,
        })
    }

    /// Everything an entity's page shows. `today` and `events` give its to-dos' dates and its events in the next
    /// 60 days. A gone entity's page can still be opened; `None` if it isn't there at all.
    pub fn entity_page(
        &self,
        id: &RowId,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Option<EntityPage>> {
        let _snapshot = self.household_snapshot()?;
        // A family screen never opens the home's pages: their account numbers, VINs and notes stay off it.
        self.refuse_on_screen()?;
        let Some(e) = self.row("entity", id)? else {
            return Ok(None);
        };
        let Some(t) = e.get("type").as_text().and_then(EntityType::from_word) else {
            return Ok(None);
        };
        let detail_row = self.row(t.as_str(), id)?;
        // A read never rewrites the record. A known installation takes precedence
        // over a legacy year, then a rough age, including after offline merges.
        let legacy = legacy_installation(&e);
        let installed = detail_row
            .as_ref()
            .and_then(|r| r.get("installed").as_text())
            .map(str::to_owned)
            .or_else(|| legacy.map(|(_, date)| date.to_text()));
        let desc =
            schema::table(t.as_str()).ok_or_else(|| CoreError::UnknownTable(t.as_str().into()))?;
        let columns: Vec<_> = desc
            .columns
            .iter()
            .map(|c| {
                let value = if c.name == "installed" {
                    installed.as_deref().map_or(Value::Null, Value::text)
                } else {
                    detail_row
                        .as_ref()
                        .map_or(Value::Null, |r| r.get(c.name).clone())
                };
                shown(c.name, label(c.name), value, c.ty)
            })
            .collect();
        let kind = detail_row
            .as_ref()
            .and_then(|r| text_of(r.get(t.kind_column())));
        let mut typed = Vec::new();
        let mut typed_unfilled = Vec::new();
        let mut free = Vec::new();
        for d in schema::DETAILS.iter().filter(|d| d.table == t.as_str()) {
            // A kind nobody has said yet hides nothing; a kind that doesn't fit keeps the entry, unshown.
            if kind.as_deref().is_some_and(|k| !d.kinds.contains(&k)) {
                continue;
            }
            let value = e
                .details
                .iter()
                .find(|x| x.key.to_text() == d.id)
                .filter(|_| d.id != "installed_between" || installed.is_none())
                .map(|x| x.value.clone());
            match value {
                Some(v) if !v.is_null() => typed.push(shown(d.id, d.label.to_owned(), v, d.ty)),
                _ => typed_unfilled.push(shown(d.id, d.label.to_owned(), Value::Null, d.ty)),
            }
        }
        // Only an explicit selection suppresses combustion-only prompts. Existing facts
        // remain readable and correctable if a family changes the selection.
        let electric = typed
            .iter()
            .any(|d| d.id == "powertrain" && d.value.as_text() == Some("electric"));
        if electric {
            typed_unfilled.retain(|d| {
                !matches!(
                    d.id.as_str(),
                    "oil_grade" | "oil_change_every" | "engine_filter_model"
                )
            });
        }
        // A filter code entered earlier or on another device remains visible for correction.
        if t == EntityType::Appliance
            && kind.as_deref() == Some("fridge")
            && e.detail("has_water_filter") == Some(&Value::Bool(false))
        {
            typed_unfilled.retain(|d| {
                !matches!(
                    d.id.as_str(),
                    "water_filter_model" | "water_filter_location"
                )
            });
        }
        // Keep an existing assistance number even when a policy is reclassified.
        if t == EntityType::Provider
            && kind.as_deref() == Some("insurer")
            && e.detail("coverage_type")
                .and_then(Value::as_text)
                .is_some_and(|v| !matches!(v, "car_insurance" | "other"))
        {
            typed_unfilled.retain(|d| d.id != "roadside_phone");
        }
        for x in &e.details {
            if let DetailsKey::Free(name) = &x.key {
                if !x.value.is_null() && !legacy.is_some_and(|(key, _)| key == name) {
                    let superseded = super::fields::column(t.as_str(), name).is_some_and(|id| {
                        detail_row.as_ref().is_some_and(|r| !r.get(id).is_null())
                    }) || super::fields::detail(t.as_str(), name)
                        .is_some_and(|id| e.detail(id).is_some())
                        || (t == EntityType::Appliance
                            && installed.is_some()
                            && super::installation::installation_key(name));
                    let label = crate::labels::free_detail_label(name);
                    free.push(FreeDetail {
                        name: name.clone(),
                        label: if superseded {
                            format!("Earlier detail · {label}")
                        } else {
                            label
                        },
                        requires_unlock: super::fields::protected(name).is_some(),
                        superseded,
                        value: x.value.clone(),
                    });
                }
            }
        }
        free.sort_by_key(|a| a.name.to_lowercase());
        let left = match e.get("gone") {
            Value::Bool(true) => Some(Left::new(
                t,
                text_of(e.get("gone_on")),
                text_of(e.get("gone_why")),
            )),
            _ => None,
        };
        let facts = self.todo_facts()?;
        let todos = due::todos_about_from(self, &facts, id, today, events)?;
        let mut service = self.service_history(id, t, kind.as_deref(), &e)?;
        let personal = left.is_none()
            && !self.hides_private()?
            && self.role()? == crate::limits::Role::GrownUp;
        let supplies = if personal {
            super::supplies::supplies(t, kind.as_deref(), &e)
        } else {
            vec![]
        };
        if let Some(history) = &mut service {
            if personal {
                for todo in &todos {
                    if let Some(reminder) =
                        super::ServiceReminder::for_item(&facts[&todo.id], id, events)?
                    {
                        history.reminders.push(reminder);
                    }
                }
            }
        }
        let upcoming = match crate::rounds::add_days(today, 60) {
            Some(to) => self.events_about(id, today, to, events)?,
            None => Vec::new(),
        };
        let next_birthday = if t == EntityType::Person {
            columns
                .iter()
                .find(|column| column.id == "birthday")
                .and_then(|column| column.value.as_text())
                .and_then(|date| crate::birthdays::next_birthday(id, date, today))
        } else {
            None
        };
        Ok(Some(EntityPage {
            next_birthday,
            edit_revision: self.edit_revision(id)?,
            id: id.clone(),
            entity_type: t,
            name: text_of(e.get("name")).unwrap_or_default(),
            picture: text_of(e.get("picture")),
            left,
            columns,
            typed,
            typed_unfilled,
            free,
            other_names: self.other_names(id)?,
            providers: self.jobs(
                id,
                false,
                personal && matches!(t, EntityType::Person | EntityType::Animal),
            )?,
            looks_after: if t == EntityType::Provider {
                self.provider_subjects(id)?
            } else {
                Vec::new()
            },
            notes: self.notes(id)?,
            service,
            supplies,
            todos,
            events: upcoming,
        }))
    }

    /// An entity's other names that are there and not gone, by name.
    pub fn other_names(&self, entity: &RowId) -> Result<Vec<OtherName>> {
        let rows = self.query_rows(
            r#"SELECT "id", "name" FROM "entity_name" WHERE "entity" = ?1 AND "gone" IS NOT 1 ORDER BY "name", "id""#,
            &[Value::from(entity)],
        )?;
        Ok(rows
            .iter()
            .filter_map(|r| {
                Some(OtherName {
                    id: row_id_of(r.first()?)?,
                    name: text_of(r.get(1)?)?,
                })
            })
            .collect())
    }

    /// The jobs on an entity's page: its providers, or (`provider_side`) what a provider looks after.
    pub(crate) fn provider_subjects(&self, id: &RowId) -> Result<Vec<Job>> {
        self.jobs(id, true, false)
    }

    fn jobs(&self, id: &RowId, provider_side: bool, with_phone: bool) -> Result<Vec<Job>> {
        let sql = if provider_side {
            r#"SELECT "id", "entity", "for" FROM "uses" WHERE "provider" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#
        } else if with_phone {
            r#"SELECT u.id, u.provider, u."for", p.phone FROM "uses" u
               LEFT JOIN provider p ON p.entity = u.provider
               WHERE u.entity = ?1 AND u.gone IS NOT 1 ORDER BY u.id"#
        } else {
            r#"SELECT "id", "provider", "for" FROM "uses" WHERE "entity" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#
        };
        let mut out = Vec::new();
        for r in self.query_rows(sql, &[Value::from(id)])? {
            let Some(uses) = r.first().and_then(row_id_of) else {
                continue;
            };
            let other = r.get(1).and_then(row_id_of);
            let other_name = match &other {
                Some(o) => match self.entity_name_gone(o)? {
                    // A provider or an entity that's gone or was never added leaves the list.
                    Some((name, false)) => name,
                    _ => continue,
                },
                None if provider_side => "the household".to_owned(),
                None => continue,
            };
            let job = r.get(2).and_then(text_of);
            // Two people saying the same job offline make two rows; it shows once (the first by id).
            if out.iter().any(|j: &Job| j.other == other && j.job == job) {
                continue;
            }
            out.push(Job {
                id: uses,
                phone: r.get(3).and_then(text_of),
                other,
                other_name,
                job_label: job.as_deref().map(|j| column_word_label("uses", "for", j)),
                job,
            });
        }
        out.sort_by(|a, b| {
            (a.other_name.to_lowercase(), &a.job, &a.id).cmp(&(
                b.other_name.to_lowercase(),
                &b.job,
                &b.id,
            ))
        });
        Ok(out)
    }

    /// An entity's notes that are there and not gone, latest first. Private notes are hidden when this device is
    /// on a family screen, and from a lookup answered outside the household.
    pub fn notes(&self, entity: &RowId) -> Result<Vec<NoteView>> {
        let _snapshot = self.household_snapshot()?;
        self.refuse_on_screen()?;
        let on_screen = self.hides_private()?;
        let rows = self.query_rows(
            r#"SELECT "id", "on", "text", "by", "private" FROM "note" WHERE "entity" = ?1 AND "gone" IS NOT 1"#,
            &[Value::from(entity)],
        )?;
        let mut notes: Vec<NoteView> = rows
            .iter()
            .filter_map(|r| {
                let private = is_one(r.get(4));
                if on_screen && private {
                    return None;
                }
                Some(NoteView {
                    id: row_id_of(r.first()?)?,
                    edit_revision: String::new(),
                    on: r
                        .get(1)
                        .and_then(|v| v.as_text())
                        .and_then(|s| FullDate::parse(s).ok()),
                    text: r.get(2).and_then(text_of)?,
                    by: r.get(3).and_then(row_id_of),
                    private,
                })
            })
            .collect();
        for note in &mut notes {
            note.edit_revision = self.row_revision("note", &note.id)?;
        }
        notes.sort_by(|a, b| (b.on, &b.id).cmp(&(a.on, &a.id)));
        Ok(notes)
    }

    /// Events for an entity (through `event_for`) with an occurrence between two days.
    pub(crate) fn events_about(
        &self,
        entity: &RowId,
        from: FullDate,
        to: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Vec<Occurrence>> {
        let rows = self.query_rows(
            r#"SELECT "event" FROM "event_for" WHERE "entity" = ?1 AND "gone" IS NOT 1"#,
            &[Value::from(entity)],
        )?;
        let ids: std::collections::BTreeSet<RowId> = rows
            .iter()
            .filter_map(|r| r.first().and_then(row_id_of))
            .collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut out: Vec<Occurrence> = events
            .between(from, to)?
            .into_iter()
            .filter(|o| ids.contains(&o.event))
            .collect();
        out.truncate(due::MAX_EVENTS);
        Ok(out)
    }
}

/// The typed details a form offers for an entity's type and kind ("furnace" offers filter size and fuel), in
/// the list's order. With no kind, every entry for the type.
pub fn details_for(t: EntityType, kind: Option<&str>) -> Vec<DetailField> {
    schema::DETAILS
        .iter()
        .filter(|d| d.table == t.as_str() && kind.is_none_or(|k| d.kinds.contains(&k)))
        .map(|d| DetailField {
            id: d.id.to_owned(),
            label: d.label.to_owned(),
            value_type: type_name(d.ty),
            choices: crate::labels::detail_choices(d.id).unwrap_or_default(),
            value_kind: ValueKind::of(d.ty),
        })
        .collect()
}

fn type_name(ty: ColumnType) -> &'static str {
    match ty {
        ColumnType::Date(_) => "date",
        ColumnType::Length => "length",
        ColumnType::OneOf(_) => "word",
        ColumnType::Number => "number",
        ColumnType::YesNo => "yes_no",
        _ => "text",
    }
}

fn shown(id: &str, label_text: String, value: Value, ty: ColumnType) -> Shown {
    let value_label = match (ty, &value) {
        (ColumnType::OneOf(words), Value::Text(w)) => Some(crate::labels::word_label(words, w)),
        _ => None,
    };
    Shown {
        id: id.to_owned(),
        label: label_text,
        value,
        value_label,
        value_kind: ValueKind::of(ty),
        choices: choices_of(ty),
    }
}
