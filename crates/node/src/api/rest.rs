//! The scoped REST API: small JSON answers for Home Assistant and scripts, and a few writes.
//!
//! | Request | Scope (and guardrail) | Answer |
//! |---|---|---|
//! | `GET /api/v1/today` | `read:today` | today's events, the to-dos showing today, and the chores still to do |
//! | `GET /api/v1/home` | `read:home` | the people, animals, vehicles, appliances and providers |
//! | `GET /api/v1/lists` | `read:lists` | every list with what's to get and what's ticked |
//! | `GET /api/v1/todos` | `read:todos` | every open to-do, with when it's due |
//! | `GET /api/v1/contacts` | `read:contacts` | the address book's households |
//! | `POST /api/v1/lists/{list}/items` | `write:lists` + `[writes] lists` | adds `{"text"}` or `{"items": […]}` |
//! | `POST /api/v1/lists/{list}/items/{item}/tick` | `write:lists` + `[writes] lists` | ticks (`{"ticked": false}` puts back) |
//! | `POST /api/v1/todos` | `write:todos` + `[writes] todos` | adds `{"title", "note"?, "due"?}` |
//! | `POST /api/v1/todos/{id}/done` | `write:todos` + `[writes] todos` | marks it done (`{"by"?, "on"?}`) |
//!
//! `{list}` is `groceries`, a list's id, or its name (any case). `{item}` is an item's id or its words. Nothing
//! private is ever in an answer or written to: a dashboard is a shared surface, like a family screen. Every write
//! goes through the household's one door on the hub's device, by no person, with the actor `Via Home Hub API
//! (<token name>)`, so the household sees what made it; an `Idempotency-Key` header makes a write safe to send
//! again.

use std::collections::BTreeMap;
use std::time::Duration;

use homefellow_core::edits::Refusal;
use homefellow_core::{AgendaOptions, ContactsFilter, CoreError, Store, Who, Write};
use homefellow_protocol::{FullDate, Kind, Moment, RowId, Value};
use serde::Deserialize;
use serde_json::{json, Value as Json};

use super::{authorize, json_body, writes_allowed, ApiState, WriteKind};
mod delivery;
use crate::config::ApiTokenConfig;
use crate::http::{path_decode, Request, Response};
use crate::NodeError;
use delivery::{visible_list, Delivery, Intent};

/// How long a write waits for the hub's loop.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
/// The longest to-do title taken, in characters.
const MAX_TITLE: usize = 200;
/// The longest note or item taken, in characters.
const MAX_NOTE: usize = 4000;
/// The longest item taken, in characters.
const MAX_ITEM: usize = 200;
/// The longest `Idempotency-Key` taken, in bytes.
const MAX_KEY: usize = 128;

/// Answers a request under `/api/v1/` that isn't for photos.
pub fn route(state: &ApiState, req: &Request) -> Response {
    let rest = req.path.trim_start_matches("/api/v1/");
    let parts: Vec<String> = rest
        .split('/')
        .filter(|p| !p.is_empty())
        .map(path_decode)
        .collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let method = req.method.as_str();
    let get = |scope: &str, f: fn(&ApiState) -> Result<Json, Response>| -> Response {
        if !matches!(method, "GET" | "HEAD") {
            return not_allowed("GET");
        }
        if let Err(r) = authorize(state, req, scope) {
            return r;
        }
        if let Err(r) = joined(state) {
            return r;
        }
        match f(state) {
            Ok(v) => Response::json(200, &v),
            Err(r) => r,
        }
    };
    match parts.as_slice() {
        ["today"] => get("read:today", today),
        ["home"] => get("read:home", home),
        ["lists"] => get("read:lists", lists),
        ["todos"] if method != "POST" => get("read:todos", todos),
        ["contacts"] => get("read:contacts", contacts),
        ["lists", list, "items"] => write(state, req, "POST", WriteKind::Lists, |token| {
            add_items(state, req, token, list)
        }),
        ["lists", list, "items", item, "tick"] => {
            write(state, req, "POST", WriteKind::Lists, |token| {
                tick_item(state, req, token, list, item)
            })
        }
        ["todos"] => write(state, req, "POST", WriteKind::Todos, |token| {
            add_todo(state, req, token)
        }),
        ["todos", id, "done"] => write(state, req, "POST", WriteKind::Todos, |token| {
            todo_done(state, req, token, id)
        }),
        _ => Response::error(404, "there's nothing here"),
    }
}

fn not_allowed(allow: &str) -> Response {
    Response::error(405, &format!("use {allow}")).with("Allow", allow)
}

fn joined(state: &ApiState) -> Result<(), Response> {
    if state.ctx.joined() {
        Ok(())
    } else {
        Err(Response::error(
            503,
            "the hub isn't part of a household yet",
        ))
    }
}

/// A write: the method, the token's scope, the hub's guardrail, then `f` with the token's name.
fn write(
    state: &ApiState,
    req: &Request,
    method: &str,
    kind: WriteKind,
    f: impl FnOnce(&ApiTokenConfig) -> Result<Response, Response>,
) -> Response {
    if req.method != method {
        return not_allowed(method);
    }
    let scope = match kind {
        WriteKind::Lists => "write:lists",
        WriteKind::Todos => "write:todos",
    };
    let token = match authorize(state, req, scope) {
        Ok(t) => t,
        Err(r) => return r,
    };
    if let Err(r) = writes_allowed(state, kind) {
        return r;
    }
    if let Err(r) = joined(state) {
        return r;
    }
    f(token).unwrap_or_else(|r| r)
}

/// A read through the hub's read connection, with core errors said briefly.
fn read<R>(
    state: &ApiState,
    f: impl FnOnce(&Store) -> Result<R, CoreError>,
) -> Result<R, Response> {
    state
        .ctx
        .read(|s| f(s).map_err(|e| NodeError::Sync(e.into())))
        .map_err(|e| {
            log_line!("warn", "hub API read: {e}");
            Response::error(500, "the household couldn't be read just now")
        })
}

/// The actor the household sees on what a token writes.
fn actor(token: &ApiTokenConfig) -> Who {
    Who::actor(&actor_name(token))
}

fn actor_name(token: &ApiTokenConfig) -> String {
    format!("Via Home Hub API ({})", token.name)
}

/// A core refusal as an answer: what's missing is 404, what isn't allowed 403, what's wrong with what was sent
/// 422, anything else a short 500 (the detail goes to the log, never to the caller).
pub fn refused(e: &CoreError) -> Response {
    match e {
        CoreError::Refused(r) => {
            let status = match r {
                Refusal::NotThere { .. } => 404,
                Refusal::ChildsDevice
                | Refusal::NotOnAScreen
                | Refusal::NeedsCode
                | Refusal::NoPerson => 403,
                _ => 422,
            };
            Response::error(status, &r.to_string())
        }
        CoreError::DeviceRemoved | CoreError::DeviceNeedsInvite => Response::error(
            503,
            "the hub isn't part of the household any more; it needs a new invite",
        ),
        e => {
            log_line!("warn", "hub API write refused: {e}");
            Response::error(500, "the household refused that change")
        }
    }
}

fn text_of(v: &Value) -> Option<String> {
    v.as_text().map(str::to_owned)
}

fn is_yes(v: &Value) -> bool {
    matches!(v, Value::Bool(true) | Value::Number(1))
}

/// Every entity's name, by id, for saying who.
fn names(store: &Store) -> Result<BTreeMap<RowId, String>, CoreError> {
    let mut out = BTreeMap::new();
    for r in store.rows("entity", true)? {
        if let (Ok(id), Some(name)) = (RowId::parse(&r.id), text_of(r.get("name"))) {
            out.insert(id, name);
        }
    }
    Ok(out)
}

fn who_json(names: &BTreeMap<RowId, String>, id: &Option<RowId>) -> Json {
    match id {
        Some(id) => json!({ "id": id, "name": names.get(id) }),
        None => Json::Null,
    }
}

// ----- reads -----

fn today(state: &ApiState) -> Result<Json, Response> {
    let (zone_name, zone, zone_known) = state.ctx.zone().map_err(internal)?;
    let day = state.ctx.today().map_err(internal)?;
    let next = homefellow_core::rounds::add_days(day, 1).ok_or_else(|| internal("no next day"))?;
    let start = homefellow_core::repeats::day_start(&zone, day)
        .and_then(|ms| Moment::from_millis(ms).ok())
        .ok_or_else(|| internal("no start of day"))?;
    let end = homefellow_core::repeats::day_start(&zone, next)
        .and_then(|ms| Moment::from_millis(ms).ok())
        .ok_or_else(|| internal("no end of day"))?;
    read(state, |s| {
        let names = names(s)?;
        let agenda = s.agenda(start, end, &AgendaOptions::default())?;
        let events: Vec<Json> = agenda
            .items
            .iter()
            .map(|i| {
                let busy = i.calendar.as_ref().is_some_and(|c| c.busy_only);
                json!({
                    "event": i.event,
                    "title": if busy { Some("Busy".to_owned()) } else { i.title.clone() },
                    "starts": i.starts,
                    "ends": i.ends,
                    "all_day": i.all_day,
                    "place": i.place,
                    "calendar": i.calendar.as_ref().and_then(|c| c.name.clone()),
                    "for": i.for_whom.iter().filter_map(|w| w.name.clone()).collect::<Vec<_>>(),
                })
            })
            .collect();
        let todos: Vec<Json> = s
            .today_for_household(day, &s.calendar_events())?
            .into_iter()
            .filter(|t| !t.private && t.open && !t.done)
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "who": who_json(&names, &t.who),
                    "due": t.due,
                    "overdue": t.overdue,
                    "repeats": t.repeats,
                })
            })
            .collect();
        let chart = s.chores_on(day)?;
        let mut chores_left = 0;
        let chores: Vec<Json> = chart
            .children
            .iter()
            .filter(|c| !c.chores.is_empty())
            .map(|c| {
                chores_left += c.left;
                json!({
                    "child": { "id": c.child, "name": c.name },
                    "left": c.left,
                    "stars": c.stars,
                    "chores": c.chores.iter().map(|ch| json!({
                        "title": ch.title,
                        "stars": ch.stars,
                        "done": ch.done.is_some(),
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        Ok(json!({
            "today": day,
            "zone": zone_name,
            "zone_known": zone_known,
            "counts": {
                "events": events.len(),
                "todos": todos.len(),
                "chores_left": chores_left,
            },
            "events": events,
            "todos": todos,
            "chores": chores,
        }))
    })
}

fn home(state: &ApiState) -> Result<Json, Response> {
    read(state, |s| {
        let h = s.home_lists()?;
        let summary = |list: &[homefellow_core::home::EntitySummary]| -> Vec<Json> {
            list.iter()
                .map(|e| {
                    json!({
                        "id": e.id,
                        "name": e.name,
                        "type": e.entity_type,
                        "kind": e.kind_label.clone().or_else(|| e.kind.clone()),
                    })
                })
                .collect()
        };
        Ok(json!({
            "household": s.household()?.and_then(|h| h.name),
            "counts": {
                "people": h.people.len(),
                "animals": h.animals.len(),
                "vehicles": h.vehicles.len(),
                "appliances": h.appliances.len(),
                "providers": h.providers.len(),
            },
            "people": summary(&h.people),
            "animals": summary(&h.animals),
            "vehicles": summary(&h.vehicles),
            "appliances": summary(&h.appliances),
            "providers": summary(&h.providers),
        }))
    })
}

fn lists(state: &ApiState) -> Result<Json, Response> {
    read(state, |s| {
        let names = names(s)?;
        let mut out = Vec::new();
        for l in s.lists()? {
            if l.private {
                continue;
            }
            let view = if l.made { s.list(&l.id)? } else { None };
            let item = |i: &homefellow_core::family_lists::Item| {
                json!({
                    "id": i.id,
                    "text": i.text,
                    "added_by": i.added.as_ref().and_then(|a| {
                        a.person.as_ref().and_then(|p| names.get(p).cloned()).or_else(|| a.screen.clone())
                    }),
                })
            };
            let (to_get, ticked) = match &view {
                Some(v) => (
                    v.to_get.iter().map(item).collect::<Vec<_>>(),
                    v.ticked.iter().map(item).collect::<Vec<_>>(),
                ),
                None => (Vec::new(), Vec::new()),
            };
            out.push(json!({
                "id": l.id,
                "name": l.name,
                "icon": l.icon,
                "groceries": l.groceries,
                "made": l.made,
                "to_get": to_get,
                "ticked": ticked,
            }));
        }
        Ok(json!({ "lists": out }))
    })
}

fn todos(state: &ApiState) -> Result<Json, Response> {
    let day = state.ctx.today().map_err(internal)?;
    read(state, |s| {
        let names = names(s)?;
        let mut open: Vec<_> = s
            .due_on(day, &s.calendar_events())?
            .into_values()
            .filter(|t| t.open && !t.done && !t.private && !t.about_gone)
            .collect();
        open.sort_by(|a, b| {
            (a.due.is_none(), a.due, &a.title).cmp(&(b.due.is_none(), b.due, &b.title))
        });
        let todos: Vec<Json> = open
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "who": who_json(&names, &t.who),
                    "due": t.due,
                    "week_of": t.week_of,
                    "overdue": t.overdue,
                    "showing": t.showing,
                    "repeats": t.repeats,
                    "about": t.about.iter().filter_map(|a| names.get(a).cloned()).collect::<Vec<_>>(),
                })
            })
            .collect();
        Ok(json!({ "today": day, "count": todos.len(), "todos": todos }))
    })
}

fn contacts(state: &ApiState) -> Result<Json, Response> {
    read(state, |s| {
        let list = s.contacts_list(&ContactsFilter::default())?;
        Ok(json!({ "count": list.len(), "contacts": list }))
    })
}

fn internal(e: impl std::fmt::Display) -> Response {
    log_line!("warn", "hub API: {e}");
    Response::error(500, "the household couldn't be read just now")
}

// ----- writes -----

/// The list a path names: `groceries`, a list's id, or a list's name in any case. Never a private one.
fn find_list(state: &ApiState, given: &str) -> Result<RowId, Response> {
    let given = given.trim();
    let not_there = || Response::error(404, &format!("there's no list {given:?}"));
    if given.eq_ignore_ascii_case("groceries") {
        let id = homefellow_core::family_lists::groceries_id();
        let private = read(state, |s| {
            Ok(s.row("list", &id)?
                .is_some_and(|r| is_yes(r.get("private"))))
        })?;
        return if private { Err(not_there()) } else { Ok(id) };
    }
    let lists = read(state, |s| s.lists())?;
    let wanted = homefellow_protocol::plain_name(given);
    lists
        .iter()
        .filter(|l| !l.private)
        .find(|l| l.id.to_text() == given)
        .or_else(|| {
            lists
                .iter()
                .filter(|l| !l.private)
                .find(|l| homefellow_protocol::plain_name(&l.name) == wanted)
        })
        .map(|l| l.id.clone())
        .ok_or_else(not_there)
}

/// Text from a body: trimmed, not blank, at most `max` characters.
fn checked_text(field: &str, s: &str, max: usize) -> Result<String, Response> {
    let t = s.trim();
    if t.is_empty() {
        return Err(Response::error(422, &format!("{field} can't be empty")));
    }
    if t.chars().count() > max {
        return Err(Response::error(
            422,
            &format!("{field} is at most {max} characters"),
        ));
    }
    Ok(homefellow_protocol::value::nfc(t))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewItems {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    items: Vec<String>,
}

fn add_items(
    state: &ApiState,
    req: &Request,
    token: &ApiTokenConfig,
    list: &str,
) -> Result<Response, Response> {
    let body: NewItems = json_body(req)?;
    let mut texts: Vec<String> = body.text.into_iter().chain(body.items).collect();
    if texts.is_empty() {
        return Err(Response::error(
            422,
            "say what to add: {\"text\": \"milk\"} or {\"items\": [\"milk\", \"eggs\"]}",
        ));
    }
    if texts.len() > homefellow_core::family_lists::MAX_ITEMS_PER_SAVE {
        return Err(Response::error(
            422,
            &format!(
                "at most {} items at once",
                homefellow_core::family_lists::MAX_ITEMS_PER_SAVE
            ),
        ));
    }
    for t in &mut texts {
        *t = checked_text("an item", t, MAX_ITEM)?;
    }
    let list = find_list(state, list)?;
    let delivery = Delivery::prepare(state, req, token, Intent::AddItems(&list, &texts))?;
    let who = actor(token);
    let ids: Vec<RowId> = {
        let mut seen = std::collections::BTreeSet::new();
        texts
            .iter()
            .map(|t| homefellow_protocol::plain_name(t))
            .filter(|p| seen.insert(p.clone()))
            .map(|p| homefellow_core::schema::made_from("list_item", &[&list.to_text(), &p]))
            .collect()
    };
    let list_for_job = list.clone();
    let done = delivery.run(state, move |s, opts, _| {
        visible_list(s, &list_for_job, None)?;
        let result = s.add_list_items(&who, &list_for_job, &texts, opts)?;
        let repeated = result.repeated;
        Ok((result, repeated))
    })?;
    Ok(Response::json(
        if done.entry.is_some() && !done.repeated {
            201
        } else {
            200
        },
        &json!({
            "list": list,
            "items": ids,
            "changed": done.entry.is_some() && !done.repeated,
            "repeated": done.repeated,
        }),
    ))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct TickBody {
    #[serde(default)]
    ticked: Option<bool>,
}

fn tick_item(
    state: &ApiState,
    req: &Request,
    token: &ApiTokenConfig,
    list: &str,
    item: &str,
) -> Result<Response, Response> {
    let body: TickBody = if req.body.iter().all(u8::is_ascii_whitespace) {
        TickBody::default()
    } else {
        json_body(req)?
    };
    let ticked = body.ticked.unwrap_or(true);
    let list = find_list(state, list)?;
    let item_id = find_item(state, &list, item)?;
    let delivery = Delivery::prepare(state, req, token, Intent::TickItem(&list, &item_id, ticked))?;
    let who = actor(token);
    let id = item_id.clone();
    let done = delivery.run(state, move |s, opts, _| {
        visible_list(s, &list, Some(&id))?;
        let result = s.tick_list_item(&who, &id, ticked, opts)?;
        let repeated = result.repeated;
        Ok((result, repeated))
    })?;
    Ok(Response::json(
        200,
        &json!({
            "item": item_id,
            "ticked": ticked,
            "changed": done.entry.is_some() && !done.repeated,
        }),
    ))
}

/// An item on a list, by its id or its words.
fn find_item(state: &ApiState, list: &RowId, given: &str) -> Result<RowId, Response> {
    let not_there = || Response::error(404, &format!("there's no item {given:?} on that list"));
    let view = read(state, |s| s.list(list))?.ok_or_else(not_there)?;
    let wanted = homefellow_protocol::plain_name(given.trim());
    view.to_get
        .iter()
        .chain(view.ticked.iter())
        .find(|i| i.id.to_text() == given.trim())
        .or_else(|| {
            view.to_get
                .iter()
                .chain(view.ticked.iter())
                .find(|i| homefellow_protocol::plain_name(&i.text) == wanted)
        })
        .map(|i| i.id.clone())
        .ok_or_else(not_there)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewTodoBody {
    title: String,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    due: Option<String>,
}

fn add_todo(state: &ApiState, req: &Request, token: &ApiTokenConfig) -> Result<Response, Response> {
    let body: NewTodoBody = json_body(req)?;
    let title = checked_text("title", &body.title, MAX_TITLE)?;
    let mut values = vec![
        ("title", Value::text(&title)),
        ("status", Value::text("open")),
    ];
    if let Some(n) = body.note.as_deref().filter(|n| !n.trim().is_empty()) {
        values.push(("note", Value::text(&checked_text("note", n, MAX_NOTE)?)));
    }
    if let Some(due) = &body.due {
        let day = FullDate::parse(due.trim())
            .ok()
            .filter(|d| d.to_text() == due.trim())
            .ok_or_else(|| Response::error(422, "due is a date: YYYY-MM-DD"))?;
        values.push(("timing", timing_on(day)));
    }
    let delivery = Delivery::prepare(state, req, token, Intent::AddTodo(&values))?;
    let who = actor(token);
    let saved = delivery.run(state, move |s, opts, _| {
        let result = s.save_with(who, Kind::Add, vec![Write::add("todo", values)], opts)?;
        if result.repeated {
            let id = result.ids.first().ok_or(CoreError::BadToken)?;
            let visible = s
                .row("todo", id)?
                .is_some_and(|row| !is_yes(row.get("gone")) && !is_yes(row.get("private")));
            if !visible {
                return Err(Response::error(404, "The to-do is unavailable.").into());
            }
        }
        let repeated = result.repeated;
        Ok((result, repeated))
    })?;
    let id = saved.ids.first().cloned();
    Ok(Response::json(
        if saved.repeated { 200 } else { 201 },
        &json!({ "id": id, "title": title, "repeated": saved.repeated }),
    ))
}

/// A to-do's timing group, due on a day: every member present, the rest empty.
fn timing_on(day: FullDate) -> Value {
    homefellow_core::group([
        ("due", Value::Text(day.to_text())),
        ("before_event", Value::Null),
        ("before_occurrence", Value::Null),
        ("before_todo", Value::Null),
        ("days_before", Value::Null),
        ("repeats_every", Value::Null),
        ("first_due", Value::Null),
        ("appointment", Value::Null),
    ])
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct DoneBody {
    #[serde(default)]
    by: Option<String>,
    #[serde(default)]
    on: Option<String>,
}

fn todo_done(
    state: &ApiState,
    req: &Request,
    token: &ApiTokenConfig,
    id: &str,
) -> Result<Response, Response> {
    let body: DoneBody = if req.body.iter().all(u8::is_ascii_whitespace) {
        DoneBody::default()
    } else {
        json_body(req)?
    };
    let not_there = || Response::error(404, &format!("there's no to-do {id:?}"));
    let todo = RowId::parse(id.trim()).map_err(|_| not_there())?;
    let on = match body.on.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(d) => Some(
            FullDate::parse(d)
                .ok()
                .filter(|x| x.to_text() == d)
                .ok_or_else(|| Response::error(422, "on is a date: YYYY-MM-DD"))?,
        ),
    };
    let given = body
        .by
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let by = match &given {
        None => None,
        Some(given) => Some(find_person(
            &read(state, |s| s.home_lists().map(|h| h.people))?,
            given,
        )?),
    };
    let delivery = Delivery::prepare(state, req, token, Intent::Complete(&todo, by.as_ref(), on))?;
    let source = actor_name(token);
    let todo_for_job = todo.clone();
    let by_for_job = by.clone();
    let (on, changed, already) = delivery.run(state, move |s, opts, day| {
        if let Some(given) = given {
            let current = find_person(&s.home_lists()?.people, &given)?;
            if Some(&current) != by_for_job.as_ref() {
                return Err(Response::error(
                    422,
                    "The selected person changed. Check the name or use their id.",
                )
                .into());
            }
        }
        let on = day.ok_or(CoreError::BadToken)?;
        let result = s.tick_from_hub(&source, &todo_for_job, on, by_for_job.as_ref(), opts)?;
        let changed = result.entry.is_some() && !result.repeated;
        // After a correction a valid retry must neither restore that tick
        // nor claim it is still standing.
        let already = !changed
            && s.todo_ticks(&todo_for_job)?
                .iter()
                .any(|tick| tick.on == on && tick.by == by_for_job && !tick.skipped);
        Ok(((on, changed, already), result.repeated))
    })?;
    Ok(Response::json(
        200,
        &json!({
            "todo": todo,
            "on": on,
            "by": by,
            "changed": changed,
            "already_done": already,
        }),
    ))
}

/// A person in the household, by id or by name (any case; one person only).
fn find_person(
    people: &[homefellow_core::home::EntitySummary],
    given: &str,
) -> Result<RowId, Response> {
    if let Some(p) = people.iter().find(|p| p.id.to_text() == given) {
        return Ok(p.id.clone());
    }
    let wanted = homefellow_protocol::plain_name(given);
    let matches: Vec<_> = people
        .iter()
        .filter(|p| homefellow_protocol::plain_name(&p.name) == wanted)
        .collect();
    match matches.as_slice() {
        [one] => Ok(one.id.clone()),
        [] => Err(Response::error(
            422,
            &format!("there's nobody called {given:?} in the household"),
        )),
        _ => Err(Response::error(
            422,
            &format!("more than one person is called {given:?}: give their id"),
        )),
    }
}
