//! A card names one list. Additions can coexist with other shoppers' additions.
//! Changes to selected items require the same items in the same part of the list.

use std::collections::BTreeMap;

use super::{field, ActionProposal};
use crate::edits::{Done, Refusal};
use crate::error::{CoreError, Result};
use crate::family_lists::ItemChange;
use crate::save::{SaveOptions, Who};
use crate::store::Store;
use homefellow_protocol::{plain_name, RowId};
use serde::Deserialize;
use serde_json::{json, Value as Json};

pub(super) fn has_namesake(lists: &[crate::family_lists::ListSummary], name: &str) -> bool {
    let name = plain_name(name);
    lists
        .iter()
        .filter(|list| plain_name(&list.name) == name)
        .nth(1)
        .is_some()
}

pub(super) fn add_label(count: usize) -> String {
    match count {
        1 => "Add item".into(),
        n => format!("Add {n} items"),
    }
}

pub(super) fn apply_edit(card: &mut ActionProposal, edit: &Json) -> Result<()> {
    let invalid = || CoreError::Refused(Refusal::OutOfRange { field: "card edit" });
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NewItems {
        items: Vec<String>,
    }
    let NewItems { mut items } = serde_json::from_value(edit.clone()).map_err(|_| invalid())?;
    for item in &mut items {
        *item = item.trim().to_owned();
    }
    if items.is_empty() || items.iter().any(String::is_empty) {
        return Err(CoreError::Refused(Refusal::Blank { field: "items" }));
    }
    if card.op == "add_items" {
        card.confirm_label = add_label(items.len());
    }
    card.details.retain(|line| line.label != "Items");
    card.details.push(field("Items", items.join(", ")));
    let payload = card.payload.as_object_mut().ok_or_else(invalid)?;
    payload.insert("items".into(), json!(items));
    Ok(())
}

#[derive(Deserialize)]
struct Selection {
    list_name: String,
    list_id: Option<RowId>,
    list_private: Option<bool>,
    list_query: Option<String>,
    default_has_namesake: Option<bool>,
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    item_ids: Vec<RowId>,
}

pub(super) fn save(
    store: &mut Store,
    who: &Who,
    card: &ActionProposal,
    opts: &SaveOptions,
) -> Result<Done> {
    let changed = || CoreError::Refused(Refusal::RecordChanged);
    let selection: Selection =
        serde_json::from_value(card.payload.clone()).map_err(|_| changed())?;
    let Selection {
        list_name,
        list_id,
        list_private,
        list_query,
        default_has_namesake,
        items,
        item_ids,
    } = selection;
    if let Some(saved) = store.repeated(opts)? {
        let result = match card.op.as_str() {
            "clear_ticked" => list_id,
            "create_list" | "add_items" => saved.ids.first().cloned().or(list_id),
            _ => item_ids.first().cloned(),
        };
        return Ok(Done::from_saved(result.ok_or_else(changed)?, &saved));
    }
    if card.op == "create_list" {
        let name = plain_name(&list_name);
        if store
            .lists()?
            .iter()
            .any(|list| plain_name(&list.name) == name)
        {
            return Err(changed());
        }
        return store.add_list_with_items(who, &list_name, None, false, &items, opts);
    }
    let id = list_id.ok_or_else(changed)?;
    let view = store.list(&id)?.ok_or_else(changed)?;
    // A card carries the original selector and visibility. Legacy pending cards
    // without the visibility decision require fresh review. Retries returned above.
    if view.name != list_name || list_private != Some(view.private) {
        return Err(changed());
    }
    let selected = match list_query {
        Some(query) => {
            crate::family_lists::resolve_list(&store.lists()?, &query, &mut Default::default())
                .is_ok_and(|target| target.is_some_and(|list| list.id == id))
        }
        None => {
            view.groceries
                && default_has_namesake == Some(has_namesake(&store.lists()?, &list_name))
        }
    };
    if !selected {
        return Err(changed());
    }
    if card.op == "add_items" {
        if items.is_empty() {
            return Err(changed());
        }
        return store.add_list_items(who, &id, &items, opts);
    }
    let pool = match card.op.as_str() {
        "untick" | "clear_ticked" => &view.ticked,
        "tick" | "remove_items" => &view.to_get,
        _ => return Err(changed()),
    };
    if items.len() != item_ids.len() || items.is_empty() {
        return Err(changed());
    }
    let mut current: BTreeMap<_, _> = pool.iter().map(|item| (&item.id, &item.text)).collect();
    for (id, name) in item_ids.iter().zip(&items) {
        if current.remove(id) != Some(name) {
            return Err(changed());
        }
    }
    if card.op == "clear_ticked" {
        // A second person could have ticked something after the review.
        if !current.is_empty() {
            return Err(changed());
        }
        return store.clear_ticked(who, &id, opts);
    }
    let change = match card.op.as_str() {
        "remove_items" => ItemChange::Remove,
        _ => ItemChange::Tick(card.op == "tick"),
    };
    store.change_list_items(who, &item_ids, change, opts)
}
