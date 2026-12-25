//! Restocking uses the same part the family sees on the saved page. Neither the
//! equipment's location nor anything from a service note goes on the list.
use homefellow_protocol::{RowId, Value};
use serde::Serialize;

use super::{is_gone, EntityType};
use crate::edits::{refuse, Done, Refusal};
use crate::limits::Role;
use crate::store::Row;
use crate::{Result, SaveOptions, Store, Who};

/// An action on existing typed details. The keys open the ordinary editors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HouseholdSupply {
    pub detail: &'static str,
    pub label: &'static str,
    pub location_detail: Option<&'static str>,
    pub work: Option<&'static str>,
    /// Exact list wording. Missing when the family can fill in the part later.
    pub item: Option<String>,
}

pub(super) fn supplies(ty: EntityType, kind: Option<&str>, owner: &Row) -> Vec<HouseholdSupply> {
    let text = |key: &str| {
        owner
            .detail(key)
            .and_then(Value::as_text)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let mut out = Vec::new();
    let mut offer = |detail, label, location_detail, work, show_missing: bool| {
        let item = text(detail).map(|value| {
            if detail == "food" {
                value.to_owned()
            } else {
                format!("{label} {value}")
            }
        });
        if item.is_some() || show_missing {
            out.push(HouseholdSupply {
                detail,
                label,
                location_detail,
                work,
                item,
            });
        }
    };
    match (ty, kind) {
        (EntityType::Appliance, Some("furnace" | "air_conditioner")) => {
            offer(
                "filter_size",
                "Air filter",
                Some("filter_location"),
                Some("filter"),
                true,
            );
        }
        (EntityType::Appliance, Some("fridge"))
            if owner.detail("has_water_filter") != Some(&Value::Bool(false)) =>
        {
            let known = owner.detail("has_water_filter") == Some(&Value::Bool(true))
                || text("water_filter_location").is_some();
            offer(
                "water_filter_model",
                "Water filter",
                Some("water_filter_location"),
                Some("water_filter"),
                known,
            );
        }
        (EntityType::Appliance, Some("smoke_alarm")) if text("battery_type") != Some("sealed") => {
            offer(
                "battery_type",
                "Smoke alarm battery",
                None,
                Some("battery"),
                false,
            );
        }
        (EntityType::Vehicle, Some("car" | "motorcycle")) => {
            if kind == Some("car") {
                offer(
                    "cabin_filter_model",
                    "Cabin air filter",
                    None,
                    Some("cabin_filter"),
                    false,
                );
            }
            if text("powertrain") != Some("electric") {
                offer(
                    "engine_filter_model",
                    "Engine air filter",
                    None,
                    Some("air_filter"),
                    false,
                );
            }
        }
        (EntityType::Animal, _) => offer("food", "Usual food", None, None, false),
        _ => {}
    }
    out
}

impl Store {
    /// Revalidate the choice in the same call that adds it. A sync while the picker
    /// is open can retire the item or change its part. Never substitute another one.
    pub fn restock_supply(
        &mut self,
        by: &RowId,
        entity: &RowId,
        detail: &str,
        item: &str,
        list: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if self.hides_private()? {
            return refuse(Refusal::NotOnAScreen);
        }
        if self.role()? != Role::GrownUp {
            return refuse(Refusal::ChildsDevice);
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(
                saved.ids.first().cloned().unwrap_or_else(|| list.clone()),
                &saved,
            ));
        }
        if self.household_apps()?.get("lists") != Some(&true) {
            return refuse(Refusal::OutOfRange { field: "lists" });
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
        let choice = supplies(ty, kind, &owner)
            .into_iter()
            .find(|s| s.detail == detail)
            .and_then(|s| s.item);
        let Some(current) = choice.filter(|text| text == item) else {
            return refuse(Refusal::OutOfRange { field: "supply" });
        };
        self.add_list_items(&Who::person(by.clone()), list, &[current], opts)
    }
}
