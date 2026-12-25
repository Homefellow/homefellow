//! A car's registration and the to-do it sets: "Renew the Pilot's registration", due two weeks before the month it
//! runs out ends (or two weeks before the day, when a day is said). The to-do is the rule's own
//! (`vehicle.registration`, its id made from the rule and the car), an ordinary dated to-do about the car, and it
//! follows the registration in the same entry that changes it: a new month moves its due day, an emptied
//! registration removes it.

use homefellow_protocol::{Date, DateParts, FullDate, GroupKind, RowId, Value};

use crate::edits::{refuse, Refusal};
use crate::error::Result;
use crate::save::Write;
use crate::store::Store;
use crate::todos::Timing;
use serde::Serialize;

/// The rule's name, in the to-do's `made_by` and its id.
pub const REGISTRATION_RULE: &str = "vehicle.registration";

/// The to-do a car's registration sets.
pub fn registration_todo(car: &RowId) -> RowId {
    RowId::todo_by_rule(REGISTRATION_RULE, car)
}

/// When the renewal is due: two weeks before the last day of the month it runs out, or before the day. A year
/// alone sets none.
pub fn registration_due(reg: &Date) -> Option<FullDate> {
    match reg.parts() {
        DateParts::Full(d) => crate::rounds::add_days(d, -14),
        DateParts::YearMonth { year, month } => {
            let (y, m) = if month == 12 {
                (u32::from(year) + 1, 1)
            } else {
                (u32::from(year), u32::from(month) + 1)
            };
            crate::rounds::add_days(FullDate::new(y, m, 1).ok()?, -15)
        }
        _ => None,
    }
}

/// "Renew the Pilot's registration", "Renew Grandpa's truck's registration".
pub fn renewal_title(name: &str) -> String {
    let n = name.trim();
    let n = match n.strip_prefix("The ") {
        Some(rest) => format!("the {rest}"),
        None => n.to_owned(),
    };
    let owner = if n.ends_with('s') {
        format!("{n}'")
    } else {
        format!("{n}'s")
    };
    format!("Renew {owner} registration")
}

/// One selectable month and its next valid year in the household's calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegistrationMonth {
    /// January is one.
    pub month: u32,
    /// A month already past this year is next available next year.
    pub first_year: u32,
}

/// Both editing an existing registration and adding one use this preview.
/// Opening an old registration never silently moves its saved date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegistrationPlan {
    /// The exact rule due date for the supplied value. No renewal for an empty field or year alone.
    pub due: Option<FullDate>,
    /// This year and the next three plus the current value so that a picker can still display it.
    pub years: Vec<u32>,
    /// Available months, in calendar order.
    pub months: Vec<RegistrationMonth>,
}

fn choices(today: FullDate, expires: Option<Date>) -> Result<RegistrationPlan> {
    let year = today.year();
    let mut years: Vec<_> = (year..=(year + 3).min(9999)).collect();
    let saved = match expires.map(|v| v.parts()) {
        Some(DateParts::Year(y) | DateParts::YearMonth { year: y, .. }) => Some(u32::from(y)),
        Some(DateParts::Full(d)) => Some(d.year()),
        Some(DateParts::NoYear { .. }) => {
            return refuse(Refusal::OutOfRange {
                field: "registration_expires",
            })
        }
        None => None,
    };
    if let Some(saved) = saved {
        if let Err(i) = years.binary_search(&saved) {
            years.insert(i, saved);
        }
    }
    let months = (1..=12)
        .filter_map(|month| {
            let first_year = year + u32::from(month < today.month());
            (first_year <= 9999).then_some(RegistrationMonth { month, first_year })
        })
        .collect();
    Ok(RegistrationPlan {
        due: expires.as_ref().and_then(registration_due),
        years,
        months,
    })
}

impl Store {
    /// Read the same renewal rule that saving this registration applies.
    pub fn plan_registration(
        &self,
        today: FullDate,
        expires: Option<Date>,
    ) -> Result<RegistrationPlan> {
        self.refuse_on_screen()?;
        choices(today, expires)
    }

    /// The writes that keep a car's renewal to-do with its registration, as it will stand after the save:
    /// added (or brought back) and dated when there's a due day, re-dated when it's already there, removed when
    /// there's none. `adding` is true while the car itself is being added in the same save.
    pub(crate) fn registration_writes(
        &self,
        car: &RowId,
        name: &str,
        reg: Option<&Date>,
        adding: bool,
    ) -> Result<Vec<Write>> {
        let id = registration_todo(car);
        let there = !adding && self.live("todo", &id)?;
        let timing_line = GroupKind::TodoTiming.column();
        Ok(match reg.and_then(registration_due) {
            Some(due) => {
                let timing = Timing::On { due }.to_group(None).to_value();
                if there {
                    vec![Write::set("todo", id, [(timing_line, timing)])]
                } else {
                    let title = Value::text(&renewal_title(name));
                    vec![
                        Write::add_with_id(
                            "todo",
                            id.clone(),
                            [
                                ("title", title),
                                ("status", Value::text("open")),
                                (timing_line, timing),
                                ("made_by", Value::text(REGISTRATION_RULE)),
                            ],
                        ),
                        Write::add(
                            "todo_about",
                            [("todo", Value::from(&id)), ("entity", Value::from(car))],
                        ),
                    ]
                }
            }
            None if there => vec![Write::gone("todo", id)],
            None => Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_registration_stays_visible_without_offering_a_past_renewal() {
        let today = FullDate::parse("2026-11-25").unwrap();
        let plan = choices(today, Some(Date::parse("2021-03").unwrap())).unwrap();
        assert_eq!(plan.years, [2021, 2026, 2027, 2028, 2029]);
        assert_eq!(plan.months[2].first_year, 2027);
        assert_eq!(plan.months[10].first_year, 2026);
        assert_eq!(plan.due.unwrap().to_text(), "2021-03-17");
        let far = choices(today, Some(Date::parse("2031").unwrap())).unwrap();
        assert_eq!(far.years, [2026, 2027, 2028, 2029, 2031]);
        assert!(far.due.is_none());
        let end = choices(FullDate::parse("9999-12-01").unwrap(), None).unwrap();
        assert_eq!(end.years, [9999]);
        assert_eq!(
            end.months,
            [RegistrationMonth {
                month: 12,
                first_year: 9999
            }]
        );
    }

    #[test]
    fn due_two_weeks_before_the_month_ends_or_the_day() {
        let d = |s: &str| registration_due(&Date::parse(s).unwrap()).map(|d| d.to_text());
        assert_eq!(d("2027-03").as_deref(), Some("2027-03-17"));
        assert_eq!(d("2028-02").as_deref(), Some("2028-02-15"));
        assert_eq!(d("2026-12").as_deref(), Some("2026-12-17"));
        assert_eq!(d("2027-01-31").as_deref(), Some("2027-01-17"));
        assert_eq!(d("2027"), None);
        assert_eq!(renewal_title("The Pilot"), "Renew the Pilot's registration");
        assert_eq!(
            renewal_title("Jo's bikes"),
            "Renew Jo's bikes' registration"
        );
    }
}
