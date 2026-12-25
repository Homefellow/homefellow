//! Starting a household with what the home layer needs from the start: the household's time zone (so
//! notifications can be planned at once) and the first day of its week, both from the device starting it.

use homefellow_protocol::{HouseholdId, Kind, RowId, Value};

use super::{Device, Person, SyncError, SyncResult};
use crate::save::{SaveOptions, Who, Write};

/// The founding device's calendar and roster. V1 callers without a setup
/// roster keep sole responsibility for any explicit app choices.
pub struct HouseholdSetup<'a> {
    pub time_zone: &'a str,
    pub week_starts: &'a str,
    pub has_children: Option<bool>,
}

impl Device {
    /// `start_household`, then the household's zone (`America/Chicago`, the phone's) and first day of the
    /// week (`sunday` or `monday`, the phone's), in one more entry by the person starting it. Starting is safe
    /// to call again; so is this second step, which saves nothing once they're set.
    pub fn start_household_with(
        &mut self,
        mailbox: &str,
        household_name: &str,
        device_name: &str,
        person: Person,
        time_zone: &str,
        week_starts: &str,
    ) -> SyncResult<HouseholdId> {
        self.start_with_setup(
            mailbox,
            household_name,
            device_name,
            person,
            HouseholdSetup {
                time_zone,
                week_starts,
                has_children: None,
            },
        )
    }

    /// Create the initial app rows with the household, before another device
    /// can receive a copy. Joining and recovery have no setup roster.
    pub fn start_with_setup(
        &mut self,
        mailbox: &str,
        household_name: &str,
        device_name: &str,
        person: Person,
        setup: HouseholdSetup<'_>,
    ) -> SyncResult<HouseholdId> {
        let HouseholdSetup {
            time_zone,
            week_starts,
            has_children,
        } = setup;
        // Checked first, so a bad zone or day refuses before anything is started.
        let zone = crate::home::time_zone(time_zone)?;
        if !["sunday", "monday"].contains(&week_starts) {
            return Err(SyncError::Core(crate::error::CoreError::UnknownWord {
                table: "household".into(),
                column: "week_starts".into(),
                word: week_starts.chars().take(32).collect(),
            }));
        }
        let by = person.id().cloned();
        let household =
            self.start_for_roster(mailbox, household_name, device_name, person, has_children)?;
        let who = match by {
            Some(p) => Who::person(p),
            None => Who::actor("setup"),
        };
        let write = Write::set(
            "household",
            RowId::HOUSEHOLD,
            [
                ("time_zone", zone),
                ("week_starts", Value::text(week_starts)),
            ],
        );
        self.store
            .save_with(who, Kind::Edit, vec![write], &SaveOptions::default())?;
        Ok(household)
    }
}
