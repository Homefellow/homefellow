//! Resolve a log position against the effective household. The loop queues
//! eligible changes. The sender rechecks them on the hub's existing reader
//! without waking the sync loop or holding a database lock during a POST.
use std::collections::{BTreeMap, BTreeSet};

use homefellow_core::{schema, Result, Row, Store};
use homefellow_protocol::{Entry, EntryId, Kind, RowId, Value};
use serde_json::{json, Value as Json};

pub(super) struct Event {
    pub slot: usize,
    pub name: &'static str,
    pub body: Json,
}

/// Read only understood, applied entries which are still standing. In
/// particular an Undo does not itself produce an event.
fn standing(store: &Store, position: i64) -> Result<Option<Entry>> {
    let rows = store.query(
        r#"SELECT l."id" FROM "log" l JOIN "entry_state" s ON l."id"=s."log"
           WHERE l.rowid=?1 AND s."state"='kept' AND s."held"=0
             AND l."audience"='household' AND l."kind"<>'undo'
             AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log"=l."id")"#,
        &[Value::Number(position)],
    )?;
    match rows
        .first()
        .and_then(|r| r.first())
        .and_then(Value::as_text)
    {
        Some(id) => store.entry(&EntryId::parse(id)?),
        None => Ok(None),
    }
}

fn live(store: &Store, table: &str, id: &RowId) -> Result<Option<Row>> {
    let Some(anchor) = schema::table(table).and_then(|t| t.anchor) else {
        return Ok(None);
    };
    Ok(store.row(table, id)?.filter(|row| {
        !row.get(anchor).is_null() && matches!(row.get("gone"), Value::Null | Value::Bool(false))
    }))
}

/// A formerly private name or text can be retained even after the parent
/// is shared again. V1 has no consent to export that history, including a
/// private flag later taken back. Legacy empty privacy means shared.
fn always_shared(store: &Store, table: &str, row: &Row) -> Result<bool> {
    if !matches!(row.get("private"), Value::Null | Value::Bool(false)) {
        return Ok(false);
    }
    Ok(store
        .query(
            r#"SELECT 1 FROM "change" WHERE "table"=?1 AND "row"=?2 AND "column"='private'
           AND "value" NOT IN ('false','null') LIMIT 1"#,
            &[Value::text(table), Value::text(&row.id)],
        )?
        .is_empty())
}

fn no_later_toggle(store: &Store, app: &str, position: i64) -> Result<bool> {
    // Turning an app back on does not release an older queue or backfill
    // changes made while off. Include Undo of the app setting in the cut.
    let id = schema::made_from("household_app", &[app]);
    Ok(store
        .query(
            r#"SELECT 1 FROM "change" c JOIN "log" l ON c."log"=l."id"
           LEFT JOIN "log" u ON u."undoes"=l."id"
           WHERE c."table"='household_app' AND c."row"=?1
           AND (l.rowid>?2 OR u.rowid>?2) LIMIT 1"#,
            &[Value::from(&id), Value::Number(position)],
        )?
        .is_empty())
}

fn reference(row: &Row, column: &str) -> Option<RowId> {
    RowId::parse(row.get(column).as_text()?).ok()
}

fn person(store: &Store, id: Option<&RowId>) -> Result<Option<Json>> {
    let Some(id) = id else {
        return Ok(Some(Json::Null));
    };
    Ok(live(store, "entity", id)?.and_then(|r| {
        if r.get("type").as_text() != Some("person") {
            return None;
        }
        let name = r.get("name").as_text()?;
        Some(json!({"id":id, "name":name}))
    }))
}

type Lines<'a> = BTreeMap<String, &'a Value>;

/// Every value in the payload comes from the live row. Historical lines
/// identify an action only. A missing reference is never permission.
fn resolve(
    store: &Store,
    entry: &Entry,
    table: &str,
    id: &RowId,
    lines: &Lines<'_>,
) -> Result<Option<(&'static str, Json)>> {
    let Some(row) = live(store, table, id)? else {
        return Ok(None);
    };
    let unchanged = |column: &str| lines.get(column).is_none_or(|v| **v == *row.get(column));
    let yes = |column: &str| lines.get(column).copied() == Some(&Value::Bool(true));
    Ok(match table {
        "list_item" => {
            let Some(parent) = reference(&row, "list") else {
                return Ok(None);
            };
            let Some(list) = live(store, "list", &parent)? else {
                return Ok(None);
            };
            let Some(text) = row.get("text").as_text() else {
                return Ok(None);
            };
            if !unchanged("list") || !unchanged("text") || !always_shared(store, "list", &list)? {
                return Ok(None);
            }
            let restored = ["gone", "ticked"]
                .iter()
                .any(|key| lines.get(*key).copied() == Some(&Value::Bool(false)) && unchanged(key));
            let name = if entry.kind == Kind::Add && (lines.contains_key("text") || restored) {
                "list.item_added"
            } else if yes("ticked") && unchanged("ticked") {
                "list.item_ticked"
            } else {
                return Ok(None);
            };
            Some((
                name,
                json!({
                    "list":{"id":parent,"name":list.get("name")},
                    "item":{"id":id,"text":text}
                }),
            ))
        }
        "todo" if entry.kind == Kind::Add && lines.contains_key("title") => {
            if !unchanged("title") || !always_shared(store, table, &row)? {
                return Ok(None);
            }
            Some((
                "todo.added",
                json!({"todo":{"id":id,"title":row.get("title")}}),
            ))
        }
        "todo_done" if lines.contains_key("todo") && !yes("skipped") => {
            let Some(parent) = reference(&row, "todo") else {
                return Ok(None);
            };
            let Some(todo) = live(store, "todo", &parent)? else {
                return Ok(None);
            };
            if !unchanged("todo")
                || !unchanged("on")
                || !unchanged("by")
                || !matches!(row.get("skipped"), Value::Null | Value::Bool(false))
                || row.get("on").is_null()
                || !always_shared(store, "todo", &todo)?
            {
                return Ok(None);
            }
            let actor = reference(&row, "by");
            if actor.is_none() && !row.get("by").is_null() {
                return Ok(None);
            }
            let Some(by) = person(store, actor.as_ref())? else {
                return Ok(None);
            };
            Some((
                "todo.completed",
                json!({
                    "todo":{"id":parent,"title":todo.get("title")},
                    "on":row.get("on"),"done_by":by
                }),
            ))
        }
        "chores_done" if lines.contains_key("chore") && !yes("gone") => {
            let Some(parent) = reference(&row, "chore") else {
                return Ok(None);
            };
            let Some(chore) = live(store, "chores_chore", &parent)? else {
                return Ok(None);
            };
            let Some(kid) = reference(&row, "child") else {
                return Ok(None);
            };
            let Some(child) = person(store, Some(&kid))? else {
                return Ok(None);
            };
            if !["chore", "child", "on", "stars"].into_iter().all(unchanged)
                || row.get("on").is_null()
            {
                return Ok(None);
            }
            Some((
                "chore.ticked",
                json!({
                    "chore":{"id":parent, "title":chore.get("title")},
                    "child":child,"on":row.get("on"),"stars":row.get("stars")
                }),
            ))
        }
        "contacts_household" | "contacts_tag" | "contacts_card_year" => {
            let contact = if table == "contacts_household" {
                row
            } else {
                let Some(parent) = reference(&row, "household") else {
                    return Ok(None);
                };
                if !unchanged("household") {
                    return Ok(None);
                }
                let Some(contact) = live(store, "contacts_household", &parent)? else {
                    return Ok(None);
                };
                contact
            };
            Some((
                "contact.changed",
                json!({"contact":{"id":contact.id,"label":contact.get("label")}}),
            ))
        }
        _ => None,
    })
}

/// Queries over the reader and the typed store must agree. A commit
/// between them invalidates the result. Bound contention and fail closed.
pub(super) fn recheck(store: &Store, position: i64, slot: usize) -> Result<Option<Event>> {
    let version = || -> Result<Option<i64>> {
        let rows = store.query("SELECT data_version FROM pragma_data_version", &[])?;
        Ok(rows.first().and_then(|r| super::number(r.first())))
    };
    for _ in 0..3 {
        let Some(before) = version()? else { break };
        let event = at(store, position, Some(slot))?.pop();
        if version()? == Some(before) {
            return Ok(event);
        }
    }
    Ok(None)
}

pub(super) fn at(store: &Store, position: i64, only: Option<usize>) -> Result<Vec<Event>> {
    let mut out = Vec::new();
    if !store.device_access()?.active_node() {
        return Ok(out);
    }
    let Some(entry) = standing(store, position)? else {
        return Ok(out);
    };
    let Some(household) = store.household()? else {
        return Ok(out);
    };
    let Some(by) = person(store, entry.by.as_ref())? else {
        return Ok(out);
    };
    let mut rows = BTreeMap::<_, Lines>::new();
    for change in &entry.changes {
        let line = &change.line;
        rows.entry((line.table(), line.row()))
            .or_default()
            .insert(line.column().to_text(), &change.value);
    }
    let mut contacts = BTreeSet::new();
    for (slot, ((table, id), lines)) in rows.into_iter().enumerate() {
        if only.is_some_and(|i| i != slot) {
            continue;
        }
        let app = match table {
            "list_item" => Some("lists"),
            "chores_done" => Some("chores"),
            "contacts_household" | "contacts_tag" | "contacts_card_year" => Some("contacts"),
            "todo" | "todo_done" => None,
            _ => continue,
        };
        if let Some(app) = app {
            if household.apps.get(app) != Some(&true) || !no_later_toggle(store, app, position)? {
                continue;
            }
        }
        if let Some((name, data)) = resolve(store, &entry, table, id, &lines)? {
            if name == "contact.changed"
                && !contacts.insert(data["contact"]["id"].as_str().map(str::to_owned))
            {
                continue;
            }
            out.push(Event {
                slot,
                name,
                body: json!({
                    "event":name,"delivery":Json::Null, "household":household.name,
                    "at":entry.at,"entry":entry.id,"by":by,"actor":entry.actor,"data":data,
                }),
            });
        }
    }
    Ok(out)
}
