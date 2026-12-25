//! Entity types, per-kind field structs, change payloads, and validation helpers for the home domain.

use super::ApplianceReview;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use homefellow_protocol::{Date, DetailsKey, FullDate, GroupKind, Line, RowId, Value};

use crate::edits::{refuse, short_text, Field, Refusal};
use crate::error::{CoreError, Result};
use crate::schema::{self, ColumnType};
use crate::store::Row;

/// The five types of entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityType {
    /// Someone in the family, or close to it.
    Person,
    /// A pet.
    Animal,
    /// A car, a bicycle, a boat.
    Vehicle,
    /// An appliance or a system of the house.
    Appliance,
    /// A company or a person outside the family that the household relies on.
    Provider,
}

impl EntityType {
    /// Every type, in the order Home lists them.
    pub const ALL: [EntityType; 5] = [
        EntityType::Person,
        EntityType::Animal,
        EntityType::Vehicle,
        EntityType::Appliance,
        EntityType::Provider,
    ];

    /// Its word in `entity.type`, which is also its detail table's name.
    pub fn as_str(self) -> &'static str {
        match self {
            EntityType::Person => "person",
            EntityType::Animal => "animal",
            EntityType::Vehicle => "vehicle",
            EntityType::Appliance => "appliance",
            EntityType::Provider => "provider",
        }
    }

    /// The type a word names, if it names one.
    pub fn from_word(w: &str) -> Option<EntityType> {
        EntityType::ALL.into_iter().find(|t| t.as_str() == w)
    }

    /// The column of its detail table that says what kind it is: `kind`, `role` for a person, `does` for a
    /// provider.
    pub fn kind_column(self) -> &'static str {
        match self {
            EntityType::Person => "role",
            EntityType::Provider => "does",
            _ => "kind",
        }
    }
}

macro_rules! fields {
    ($(#[$doc:meta])* $name:ident { $($(#[$fdoc:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $($(#[$fdoc])* #[serde(default, skip_serializing_if = "Field::is_keep")] pub $field: Field<$ty>,)*
        }
    };
}

fields!(
    /// A person's columns (schema.md `person`).
    PersonFields {
        /// March 3, or May 9, 2018.
        birthday: Date,
        /// adult, child, other.
        role: String,
        /// A grandparent who visits is `false`.
        lives_here: bool,
        /// Their phone.
        phone: String,
        /// Their email.
        email: String,
    }
);

fields!(
    /// An animal's columns.
    AnimalFields {
        /// dog, cat, bird, fish, rabbit, other.
        kind: String,
        /// beagle.
        breed: String,
        /// June 2022.
        born: Date,
    }
);

fields!(
    /// A vehicle's columns.
    VehicleFields {
        /// car, motorcycle, bicycle, boat, trailer, other.
        kind: String,
        /// Honda.
        make: String,
        /// CR-V.
        model: String,
        /// 2019.
        year: i64,
        /// Its plate.
        plate: String,
        /// Shown masked.
        vin: String,
        /// The month its registration runs out (`2027-03`), or the day.
        registration_expires: Date,
    }
);

fields!(
    /// An appliance's columns.
    ApplianceFields {
        /// furnace, air_conditioner, water_heater, fridge, dishwasher, oven, washer, dryer, smoke_alarm, solar_panels, inverter, home_battery, other.
        kind: String,
        /// Carrier.
        make: String,
        /// 59SC5.
        model: String,
        /// Its serial number.
        serial: String,
        /// basement.
        location: String,
        /// 2019.
        installed: Date,
        /// When its warranty ends.
        warranty_until: FullDate,
    }
);

fields!(
    /// A provider's columns.
    ProviderFields {
        /// Its main line of work: vet, groomer, dentist, internet…
        does: String,
        /// Its phone.
        phone: String,
        /// Its email.
        email: String,
        /// Its website.
        website: String,
        /// Its address.
        address: String,
        /// An account or policy number, shown masked.
        account: String,
    }
);

/// The columns of one type of entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum KindFields {
    /// A person's.
    Person(PersonFields),
    /// An animal's.
    Animal(AnimalFields),
    /// A vehicle's.
    Vehicle(VehicleFields),
    /// An appliance's.
    Appliance(ApplianceFields),
    /// A provider's.
    Provider(ProviderFields),
}

impl KindFields {
    /// The type these fields are for.
    pub fn entity_type(&self) -> EntityType {
        match self {
            KindFields::Person(_) => EntityType::Person,
            KindFields::Animal(_) => EntityType::Animal,
            KindFields::Vehicle(_) => EntityType::Vehicle,
            KindFields::Appliance(_) => EntityType::Appliance,
            KindFields::Provider(_) => EntityType::Provider,
        }
    }

    /// Fields with nothing in them, for a type.
    pub fn empty(t: EntityType) -> KindFields {
        match t {
            EntityType::Person => KindFields::Person(PersonFields::default()),
            EntityType::Animal => KindFields::Animal(AnimalFields::default()),
            EntityType::Vehicle => KindFields::Vehicle(VehicleFields::default()),
            EntityType::Appliance => KindFields::Appliance(ApplianceFields::default()),
            EntityType::Provider => KindFields::Provider(ProviderFields::default()),
        }
    }

    /// The writes these fields make, by column, with each value checked as far as this layer can: text
    /// trimmed and bounded (blank text empties the line), numbers within range. The door checks the rest.
    pub(super) fn values(&self) -> Result<Vec<(&'static str, Value)>> {
        let json = match self {
            KindFields::Person(f) => serde_json::to_value(f),
            KindFields::Animal(f) => serde_json::to_value(f),
            KindFields::Vehicle(f) => serde_json::to_value(f),
            KindFields::Appliance(f) => serde_json::to_value(f),
            KindFields::Provider(f) => serde_json::to_value(f),
        }
        .map_err(homefellow_protocol::Error::from)?;
        let desc = schema::table(self.entity_type().as_str())
            .ok_or_else(|| CoreError::UnknownTable(self.entity_type().as_str().into()))?;
        let serde_json::Value::Object(map) = json else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for c in desc.columns {
            let Some(v) = map.get(c.name) else { continue };
            out.push((c.name, json_to_value(c.name, v)?));
        }
        Ok(out)
    }
}

/// A field's JSON as a door value. Blank text is emptied.
pub(super) fn json_to_value(field: &'static str, v: &serde_json::Value) -> Result<Value> {
    Ok(match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => {
            let n = n.as_i64().ok_or_else(|| CoreError::WrongType {
                table: "entity".into(),
                column: field.into(),
            })?;
            Value::number(n).map_err(|_| CoreError::WrongType {
                table: "entity".into(),
                column: field.into(),
            })?
        }
        serde_json::Value::String(s) if s.trim().is_empty() => Value::Null,
        serde_json::Value::String(s) => short_text(field, s)?,
        _ => {
            return Err(CoreError::WrongType {
                table: "entity".into(),
                column: field.into(),
            })
        }
    })
}

/// A new entity: its name (the only thing required), a picture, and its type's columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewEntity {
    /// What the family calls it.
    pub name: String,
    /// A painted face's name, or a file's id.
    #[serde(default)]
    pub picture: Option<String>,
    /// Its type, and whatever of its columns are known.
    pub fields: KindFields,
}

/// What may be added with a new entity, in the same entry, so one Undo takes it all back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddedWith {
    /// Details known when it's added: typed ones by entry id (`filter_size`), each checked against its kind and its
    /// rule as `set_detail` checks it, and the family's own as `free:` and a name (`free:Fuel`).
    #[serde(default)]
    pub details: BTreeMap<String, serde_json::Value>,
    /// For a provider: who it looks after and the job (`entity` empty: the household).
    #[serde(default)]
    pub looks_after: Vec<NewUse>,
    /// To-dos about it ("Renew the Pilot's registration"). Each is about the new entity, as well as anything it
    /// names.
    #[serde(default)]
    pub todos: Vec<crate::todos::NewTodo>,
    /// Present when confirming a reviewed appliance reminder plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appliance: Option<ApplianceReview>,
    /// The id to give it, made at random on the phone as the sheet opens, so its colour is the same from the first
    /// step to Home. One already taken is passed over for a new one.
    #[serde(default)]
    pub id: Option<RowId>,
}

/// One job a provider does for someone, given when it's added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewUse {
    /// Who or what it looks after; empty: the household as a whole.
    #[serde(default)]
    pub entity: Option<RowId>,
    /// The job: one of `provider.does`'s words.
    pub job: String,
}

/// At most this many to-dos are added with an entity.
pub const MAX_TODOS_WITH_ENTITY: usize = 8;

/// A change to an entity. Its type can't change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityChange {
    /// What the family calls it.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub name: Field<String>,
    /// A painted face's name, or a file's id.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub picture: Field<String>,
    /// Its type's columns; must be for its own type.
    #[serde(default)]
    pub fields: Option<KindFields>,
}

/// All changes made by one Household editor. An omitted value stays untouched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageEdit {
    /// The opaque revision from the page the person actually edited.
    pub revision: String,
    /// Name, drawing and kind-specific columns.
    #[serde(default)]
    pub change: EntityChange,
    /// Typed details. Explicit null clears an answer.
    #[serde(default)]
    pub details: BTreeMap<String, serde_json::Value>,
    /// Person or animal colour, null for automatic.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub colour: Field<String>,
    /// Alternate names to add.
    #[serde(default)]
    pub add_names: Vec<String>,
    /// Existing alternate names of this entity to remove.
    #[serde(default)]
    pub remove_names: Vec<RowId>,
    /// One custom detail editor, with an explicit original key when replacing.
    #[serde(default)]
    pub custom: Option<CustomEdit>,
}

/// A custom detail. Omitting the value is never a removal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomEdit {
    /// Destination key, or the key being removed.
    pub name: String,
    /// Original key for a replacement or rename. Absent when adding.
    pub previous_name: Option<String>,
    /// New value, or an explicit null for removal.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub value: Field<String>,
}

/// A dated note edit. Omitted properties retain their current value.
#[derive(Default)]
pub struct NoteChange<'a> {
    /// Original note version. Legacy callers may omit it.
    pub revision: Option<&'a str>,
    /// Replacement day.
    pub on: Option<FullDate>,
    /// Replacement text.
    pub text: Option<&'a str>,
    /// Whether the note is hidden from the Family Screen.
    pub private: Option<bool>,
}

/// A change to the household's one row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseholdChange {
    /// The Riveras.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub name: Field<String>,
    /// America/Chicago.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub time_zone: Field<String>,
    /// Optional.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub address: Field<String>,
    /// unknown, none, complete.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub people_list: Field<String>,
    /// "We have no pets" is `none`.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub animals_list: Field<String>,
    /// unknown, none, complete.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub vehicles_list: Field<String>,
    /// Where an event added in Homefellow is written. Empty: kept in Homefellow only.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub new_events_calendar: Field<RowId>,
    /// The day a week starts on, for "the week of": sunday or monday.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub week_starts: Field<String>,
    /// Coarse city/town label for local weather (never an exact street address): "Chicago, IL".
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub weather_place: Field<String>,
    /// Coarse city latitude rounded to 0.01° (~1.1 km): "41.88".
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub weather_lat: Field<String>,
    /// Coarse city longitude rounded to 0.01°: "-87.63".
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub weather_lon: Field<String>,
    /// Temperature unit: "f" or "c".
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub weather_unit: Field<String>,
}

/// The household's row, as read. Empty fields are `None`; a list nobody has said anything about is `unknown`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Household {
    /// The Riveras.
    pub name: Option<String>,
    /// America/Chicago.
    pub time_zone: Option<String>,
    /// Optional.
    pub address: Option<String>,
    /// unknown, none or complete.
    pub people_list: String,
    /// unknown, none or complete.
    pub animals_list: String,
    /// unknown, none or complete.
    pub vehicles_list: String,
    /// Where new events go.
    pub new_events_calendar: Option<RowId>,
    /// sunday or monday; `None` until the device that started the household says (read as Monday).
    pub week_starts: Option<String>,
    /// Coarse city/town label for local weather, when turned on.
    pub weather_place: Option<String>,
    /// Coarse city latitude rounded to 0.01°.
    pub weather_lat: Option<String>,
    /// Coarse city longitude rounded to 0.01°.
    pub weather_lon: Option<String>,
    /// Temperature unit: "f" or "c"; `None` follows device locale.
    pub weather_unit: Option<String>,
    /// Optional built-in household apps (`lists`, `chores`, …) and whether each is turned on.
    pub apps: BTreeMap<String, bool>,
}

/// Deterministic row id for an optional household app (`made_from("household_app", &[app])`).
pub fn household_app_id(app: &str) -> RowId {
    crate::schema::made_from("household_app", &[app])
}

/// What sort of value a column or typed detail takes, as the schema's list distinguishes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    /// Words.
    Text,
    /// A whole number: a year of make.
    Number,
    /// Yes or no.
    YesNo,
    /// A whole day: `2027-03-01`.
    Day,
    /// A whole day, or a month and day with the year left out: a birthday.
    DayYearOptional,
    /// A whole day, a month and year, or a year alone: when an animal was born, an appliance installed.
    DayOptional,
    /// Any of those forms.
    AnyDate,
    /// An exact moment.
    Moment,
    /// A length of time: every 3 months.
    Length,
    /// One word from a list (`choices`).
    Choice,
    /// Another row: a calendar, a person.
    Row,
}

impl ValueKind {
    /// The kind of value a column type takes.
    pub fn of(ty: ColumnType) -> ValueKind {
        use crate::schema::DateForm;
        match ty {
            ColumnType::Text | ColumnType::Details => ValueKind::Text,
            ColumnType::Number => ValueKind::Number,
            ColumnType::YesNo => ValueKind::YesNo,
            ColumnType::Date(DateForm::Full) => ValueKind::Day,
            ColumnType::Date(DateForm::YearOptional) => ValueKind::DayYearOptional,
            ColumnType::Date(DateForm::DayOptional) => ValueKind::DayOptional,
            ColumnType::Date(DateForm::Any) => ValueKind::AnyDate,
            ColumnType::Moment | ColumnType::EventStart => ValueKind::Moment,
            ColumnType::Length => ValueKind::Length,
            ColumnType::OneOf(_) => ValueKind::Choice,
            ColumnType::Ref(_) => ValueKind::Row,
        }
    }
}

/// The most rows one typed save adds at once (other names, about-entities, guided answers).
pub const MAX_PER_SAVE: usize = 50;

pub(crate) fn text_of(v: &Value) -> Option<String> {
    v.as_text().map(str::to_owned)
}

pub(crate) fn row_id_of(v: &Value) -> Option<RowId> {
    v.as_text().and_then(|s| RowId::parse(s).ok())
}

/// A yes read as SQLite holds it.
pub(super) fn is_one(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Number(1)) | Some(Value::Bool(true)))
}

pub(crate) fn is_gone(r: &Row) -> bool {
    matches!(r.get("gone"), Value::Bool(true))
}

/// Optional text: blank empties it.
pub(super) fn optional_text(field: &'static str, s: &str) -> Result<Value> {
    if s.trim().is_empty() {
        Ok(Value::Null)
    } else {
        short_text(field, s)
    }
}

/// A free-form detail's key from its name as typed.
pub(super) fn free_key(name: &str) -> Result<DetailsKey> {
    let name = name.trim();
    if name.is_empty() {
        return refuse(Refusal::Blank { field: "name" });
    }
    if name.len() > 128 {
        return refuse(Refusal::TooLong {
            field: "name",
            max: 128,
        });
    }
    DetailsKey::free(name).map_err(CoreError::from)
}

/// A time zone's name, as the zone database writes them (`America/Chicago`, `UTC`, `Etc/GMT+5`), that the
/// core's bundled zone database knows: "Mars/Olympus" is refused with `BadTimeZone`, so nothing is ever read in a
/// zone silently put in its place.
pub(crate) fn time_zone(s: &str) -> Result<Value> {
    let s = s.trim();
    let ok = !s.is_empty()
        && s.len() <= 64
        && s.split('/').all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c))
        })
        && crate::repeats::zone(s).is_some();
    if ok {
        Ok(Value::text(s))
    } else {
        refuse(Refusal::BadTimeZone)
    }
}

/// Refuses a zone given with an event that the bundled zone database doesn't know (`BadTimeZone`). An event's
/// zone that isn't one would have its times read in the household's zone, silently. A calendar reading is
/// deliberately not checked here: refusing a whole reading for one event's zone would lose every other event,
/// so such an event is kept and shown in the household's zone with `zone_not_known`.
pub(crate) fn known_zone(zone: Option<&str>) -> Result<()> {
    match zone {
        Some(z) if crate::repeats::zone(z).is_none() => refuse(Refusal::BadTimeZone),
        _ => Ok(()),
    }
}

/// The line an entity's `left` group is written to, for reading its history.
pub fn left_line(entity: &RowId) -> Result<Line> {
    Line::plain("entity", entity.clone(), GroupKind::EntityLeft.column()).map_err(CoreError::from)
}
