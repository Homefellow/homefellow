//! An appliance form proposes dates, never a fictitious tick. Wording belongs
//! to the editor. The revision binds its confirmation to these exact inputs.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use homefellow_protocol::{FullDate, Length, LengthUnit};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{AddedWith, ApplianceFields, KindFields, NewEntity};
use crate::edits::{refuse, Field, Refusal};
use crate::rounds::{add_days, add_length};
use crate::todos::Timing;
use crate::{CoreError, Result, Store};

/// The last change as the person described it. Omission means reminder off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CareHistory {
    ThisMonth,
    OneToThree,
    ThreeToSix,
    ThisYear,
    LastYear,
    Longer,
    Never,
    Unknown,
}

/// The household day comes from the client, as for the agenda.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplianceChoices {
    pub today: FullDate,
    #[serde(default)]
    pub last: Option<CareHistory>,
    #[serde(default)]
    pub filter_months: Option<u32>,
    #[serde(default)]
    pub monthly_tests: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplianceTask {
    AirFilter,
    WaterFilter,
    Batteries,
    AlarmTest,
    Flush,
}

/// Why this first date was proposed. History changes only the first date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CareReason {
    Estimate,
    Unknown,
    DueSoon,
    MonthlyTest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CareState {
    Planned,
    Off,
    Unanswered,
    NoFilter,
    Sealed,
    NoTank,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlannedReminder {
    pub task: ApplianceTask,
    pub first_due: FullDate,
    pub every: Length,
    pub reason: CareReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppliancePlan {
    pub revision: String,
    pub state: CareState,
    pub tasks: Vec<PlannedReminder>,
}

/// Confirm the original revision against the answers and household day
/// at Save. This is a review check, never a substitute for device access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplianceReview {
    pub choices: ApplianceChoices,
    pub revision: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Estimates {
    air_months: u32,
    water_months: u32,
    fallback_days: i64,
    first_months: BTreeMap<String, [Option<u32>; 12]>,
}

fn estimates() -> &'static Estimates {
    static TABLE: OnceLock<Estimates> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../assets/lists/appliance-care.json"))
            .expect("checked appliance care estimates")
    })
}

fn out_of_range(key: &str) -> CoreError {
    CoreError::DetailOutOfRange { key: key.into() }
}

fn reminder(
    today: FullDate,
    task: ApplianceTask,
    every: Length,
    last: CareHistory,
) -> Result<PlannedReminder> {
    let table = estimates();
    let key = match last {
        CareHistory::ThisMonth => Some("thisMonth"),
        CareHistory::OneToThree => Some("oneToThree"),
        CareHistory::ThreeToSix => Some("threeToSix"),
        CareHistory::ThisYear => Some("thisYear"),
        CareHistory::LastYear | CareHistory::Longer | CareHistory::Never | CareHistory::Unknown => {
            None
        }
    };
    let months = match every.unit() {
        LengthUnit::Years => 12,
        _ => every.count(),
    };
    let offset = key.and_then(|k| table.first_months[k][months as usize - 1]);
    let (due, reason) = match offset {
        Some(n) => (
            add_length(
                today,
                Length::new(n, LengthUnit::Months).map_err(|_| out_of_range("filter_months"))?,
            ),
            CareReason::Estimate,
        ),
        None => (
            add_days(today, table.fallback_days),
            if task == ApplianceTask::AlarmTest {
                CareReason::MonthlyTest
            } else if last == CareHistory::Unknown {
                CareReason::Unknown
            } else {
                CareReason::DueSoon
            },
        ),
    };
    Ok(PlannedReminder {
        task,
        every,
        reason,
        first_due: due.ok_or_else(|| out_of_range("today"))?,
    })
}

/// Pure over the form and the reviewed household day. The actual typed
/// details carry the filter, battery and tank answers used during Save.
pub fn appliance_plan(
    entity: &NewEntity,
    details: &BTreeMap<String, Value>,
    choices: &ApplianceChoices,
) -> Result<AppliancePlan> {
    let KindFields::Appliance(ApplianceFields {
        kind: Field::Set(kind),
        ..
    }) = &entity.fields
    else {
        return Err(out_of_range("kind"));
    };
    if !matches!(choices.filter_months, None | Some(1..=12)) {
        return Err(out_of_range("filter_months"));
    }
    let mut tasks = Vec::new();
    let today = choices.today;
    let mut state = CareState::Off;
    let yearly = Length::new(1, LengthUnit::Years).expect("one year");
    let monthly = |n| Length::new(n, LengthUnit::Months).map_err(|_| out_of_range("filter_months"));
    match kind.as_str() {
        "furnace" | "air_conditioner" | "fridge" => {
            let (task, default) = if kind == "fridge" {
                state = match details.get("has_water_filter") {
                    None | Some(Value::Null) => CareState::Unanswered,
                    Some(Value::Bool(false)) => CareState::NoFilter,
                    Some(Value::Bool(true)) => CareState::Off,
                    _ => return Err(out_of_range("has_water_filter")),
                };
                (ApplianceTask::WaterFilter, estimates().water_months)
            } else {
                (ApplianceTask::AirFilter, estimates().air_months)
            };
            if let (CareState::Off, Some(last)) = (state, choices.last) {
                let every = monthly(choices.filter_months.unwrap_or(default))?;
                tasks.push(reminder(today, task, every, last)?);
            }
        }
        "smoke_alarm" => {
            if details.get("battery_type").and_then(Value::as_str) == Some("sealed") {
                state = CareState::Sealed;
            } else if let Some(last) = choices.last {
                tasks.push(reminder(today, ApplianceTask::Batteries, yearly, last)?);
            }
            if choices.monthly_tests {
                tasks.push(reminder(
                    today,
                    ApplianceTask::AlarmTest,
                    monthly(1)?,
                    CareHistory::Unknown,
                )?);
            }
        }
        "water_heater" => match details.get("water_heater_type").and_then(Value::as_str) {
            Some("tank") => {
                if let Some(last) = choices.last {
                    tasks.push(reminder(today, ApplianceTask::Flush, yearly, last)?);
                }
            }
            Some("tankless") => state = CareState::NoTank,
            _ => state = CareState::Unanswered,
        },
        _ => state = CareState::Unsupported,
    }
    if !tasks.is_empty() {
        state = CareState::Planned;
    }
    // Include the name and parts used in the native title and note. Other
    // fields (a new picture or serial number, for example) do not schedule work.
    let parts = [
        "filter_size",
        "water_filter_model",
        "has_water_filter",
        "alarm_count",
        "battery_type",
        "water_heater_type",
    ]
    .map(|key| details.get(key));
    let facts = (&entity.name, kind, parts, choices, state, &tasks);
    let bytes = serde_json::to_vec(&facts).expect("appliance fields are JSON values");
    Ok(AppliancePlan {
        revision: hex::encode(Sha256::digest(bytes)),
        state,
        tasks,
    })
}

impl Store {
    /// Planning has the same personal-device boundary as this editor.
    pub fn plan_appliance(
        &self,
        entity: &NewEntity,
        with: &AddedWith,
        choices: &ApplianceChoices,
    ) -> Result<AppliancePlan> {
        self.refuse_on_screen()?;
        if !with.todos.is_empty() || with.appliance.is_some() || !with.looks_after.is_empty() {
            return refuse(Refusal::RecordChanged);
        }
        appliance_plan(entity, &with.details, choices)
    }
}

impl ApplianceReview {
    pub(super) fn verify(&self, entity: &NewEntity, with: &AddedWith) -> Result<()> {
        let plan = appliance_plan(entity, &with.details, &self.choices)?;
        let agrees = plan.revision == self.revision
            && plan.tasks.len() == with.todos.len()
            && plan.tasks.iter().zip(&with.todos).all(|(step, todo)| {
                todo.last_done.is_none()
                    && todo.timing
                        == Timing::Repeats {
                            every: step.every,
                            first_due: Some(step.first_due),
                        }
            });
        if !agrees {
            return refuse(Refusal::RecordChanged);
        }
        Ok(())
    }
}
