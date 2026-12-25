//! The tool adapter: the core's lookups, registered with the library from their descriptions
//! (`lookups::LOOKUPS`, never retyped here), and a model's call to one answered by the core.

#[cfg(any(feature = "agent", target_os = "ios"))]
use std::sync::Arc;

#[cfg(any(feature = "agent", target_os = "ios"))]
use rmcp::model::{CallToolResult, ContentBlock, Tool};
use serde_json::{json, Map, Value as Json};

use homefellow_protocol::FullDate;

use super::chat::LookedUp;
use super::guidance::cut;
use super::proposals::WRITE_TOOLS;
use crate::error::Result;
use crate::lookups::{LookupDesc, Opens, LOOKUPS};
use crate::occurrences::CalendarEvents;
use crate::store::Store;

/// The one argument schema for native inference, browser inference and the hub.
fn parameters(desc: &LookupDesc) -> Map<String, Json> {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for arg in desc.args {
        properties.insert(
            arg.name.into(),
            json!({ "type": "string", "description": arg.description }),
        );
        if arg.required {
            required.push(arg.name);
        }
    }
    let mut schema = Map::new();
    schema.insert("type".into(), json!("object"));
    schema.insert("properties".into(), Json::Object(properties));
    schema.insert("required".into(), json!(required));
    schema
}

pub(super) fn function(desc: &LookupDesc) -> Json {
    json!({
        "type": "function",
        "function": {
            "name": desc.name,
            "description": desc.description,
            "parameters": parameters(desc),
        }
    })
}

#[cfg(any(test, target_os = "wasi"))]
pub(super) fn device_functions() -> Vec<Json> {
    LOOKUPS.iter().chain(WRITE_TOOLS).map(function).collect()
}

#[cfg(any(feature = "agent", target_os = "ios"))]
fn build_tools<'a>(descs: impl Iterator<Item = &'a LookupDesc>) -> Vec<Tool> {
    descs
        .map(|l| Tool::new(l.name, l.description, Arc::new(parameters(l))))
        .collect()
}

#[cfg(any(feature = "agent", target_os = "ios"))]
/// Provide the full set of lookups, including last_done and history, to small models too.
/// Each tool has a name, a description and string arguments.
pub(super) fn tools() -> Vec<Tool> {
    build_tools(LOOKUPS.iter().chain(WRITE_TOOLS.iter()))
}

#[cfg(any(feature = "agent", target_os = "ios"))]
/// Read-only lookups only (omitting `WRITE_TOOLS`), sent on a shared Family Screen so writes are
/// structurally impossible and prompt tokens stay lean.
pub(super) fn read_only_tools() -> Vec<Tool> {
    build_tools(LOOKUPS.iter())
}

#[cfg(any(feature = "agent", target_os = "ios"))]
/// Renders a list of `rmcp::model::Tool`s in canonical OpenAI function-calling schema JSON
/// (`{"type": "function", "function": {"name", "description", "parameters"}}`) for trace export.
pub(super) fn openai_tools(tools: &[Tool]) -> Vec<Json> {
    tools
        .iter()
        .map(|t| {
            json!({
                "type": "function",
                "function": {
                    "name": t.name,
                    "description": t.description.as_deref().unwrap_or(""),
                    "parameters": t.input_schema.as_ref(),
                }
            })
        })
        .collect()
}

/// The argument a chip names: the first of the lookup's arguments that was given.
fn main_arg(name: &str, args: &Json) -> Option<String> {
    let desc = LOOKUPS
        .iter()
        .chain(WRITE_TOOLS.iter())
        .find(|l| l.name == name)?;
    let text = |v: &Json| match v {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let given = match args {
        Json::Object(m) => desc
            .args
            .iter()
            .find_map(|a| m.get(a.name).and_then(text))
            .or_else(|| m.values().find_map(text)),
        other => text(other),
    }?;
    let given = cut(&given, 80);
    (!given.is_empty()).then_some(given)
}

/// The arguments as the model gave them, as JSON cut short: for "Show Ask's working".
fn args_text(args: &Json) -> String {
    cut(&serde_json::to_string(args).unwrap_or_default(), 200)
}

fn chip_target(store: &Store, tool: &str, name: &str) -> Option<crate::search::Found> {
    match tool {
        "entity_page" | "find_entity" | "history" => store.household_match(name),
        _ => store.best_entity(name),
    }
    .ok()
    .flatten()
}

/// A lookup the model asked for, before it runs: what it's about, as far as can be told without running it (the
/// entity a name finds, the words for days), for a chip that shows it's under way.
pub(super) fn preview(store: &Store, name: &str, args: &Json) -> LookedUp {
    let asked = main_arg(name, args);
    let key = match (name, args) {
        ("events_between" | "whats_on", Json::Object(m)) => m
            .get("about")
            .or_else(|| m.get("who"))
            .and_then(Json::as_str)
            .map(str::to_owned),
        ("todos", Json::Object(m)) => m.get("about").and_then(Json::as_str).map(str::to_owned),
        // Neither is about one thing at home: the address book's households aren't Home's people.
        ("search" | "address_book" | "lists", _) => None,
        (n, _) if super::proposals::is_write_tool(n) => None,
        _ => asked.clone(),
    };
    let found = key.and_then(|k| chip_target(store, name, &k));
    LookedUp {
        lookup: cut(name, 64),
        asked,
        matched: None,
        entity: found.as_ref().map(|f| f.id.to_text()),
        name: found.map(|f| f.name),
        from: None,
        to: None,
        found: false,
        args: Some(args_text(args)),
        ms: None,
        rows: None,
    }
}

/// "2026-11-02 to 2026-11-08", as `events_between` says what it read.
fn span(matched: &str) -> Option<(String, String)> {
    let (from, rest) = matched.split_once(" to ")?;
    let to: String = rest.chars().take(10).collect();
    let ok = |d: &str| FullDate::parse(d).is_ok();
    (ok(from) && ok(&to)).then(|| (from.to_owned(), to))
}

/// Runs one call to a lookup and says what it looked at. Arguments that aren't an object (or a bare string) are
/// answered with a note, so the model can try again.
#[cfg(test)]
pub(super) fn run(
    store: &Store,
    name: &str,
    args: &Json,
    today: FullDate,
) -> Result<(String, LookedUp)> {
    run_for_turn(store, name, args, today, &mut Default::default())
}

pub(super) fn run_for_turn(
    store: &Store,
    name: &str,
    args: &Json,
    today: FullDate,
    unresolved: &mut std::collections::BTreeSet<homefellow_protocol::RowId>,
) -> Result<(String, LookedUp)> {
    let started = std::time::Instant::now();
    let (answer, shown) =
        store.lookup_with_evidence(name, args, today, &CalendarEvents(store), unresolved)?;
    let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let asked = main_arg(name, args);
    let mut looked = LookedUp {
        lookup: cut(name, 64),
        asked: asked.clone(),
        matched: answer.matched.clone(),
        entity: None,
        name: None,
        from: None,
        to: None,
        found: shown.found,
        args: Some(args_text(args)),
        ms: Some(ms),
        rows: Some(shown.rows),
    };
    match name {
        "events_between" | "whats_on" => {
            if let Some((from, to)) = answer.matched.as_deref().and_then(span) {
                looked.from = Some(from);
                looked.to = Some(to);
            }
            let about = match args {
                Json::Object(m) => m
                    .get("about")
                    .or_else(|| m.get("who"))
                    .and_then(Json::as_str)
                    .map(str::to_owned),
                _ => None,
            };
            if let Some(f) = about.and_then(|a| store.best_entity(&a).ok().flatten()) {
                looked.entity = Some(f.id.to_text());
                looked.name = Some(f.name);
            }
        }
        _ if !looked.found => {}
        // The record the lookup read itself: never a second match for the words it was given.
        "last_done" if shown.opens != Opens::Unsaid => {
            if let Opens::Record(id) = &shown.opens {
                if let Some(n) = store.entity_name(id)? {
                    looked.entity = Some(id.to_text());
                    looked.name = Some(n);
                }
            }
        }
        "find_entity" | "entity_page" | "history" | "todos" | "last_done" => {
            // The lookup's own best match for the name it was given, so the chip opens what was read.
            let key = match (name, args) {
                ("todos", Json::Object(m)) => {
                    m.get("about").and_then(Json::as_str).map(str::to_owned)
                }
                ("todos", _) => None,
                _ => asked,
            };
            if let Some(f) = key.and_then(|k| chip_target(store, name, &k)) {
                looked.entity = Some(f.id.to_text());
                looked.name = Some(f.name);
            }
        }
        _ => {}
    }
    Ok((answer.to_text(), looked))
}

#[cfg(any(feature = "agent", target_os = "ios"))]
/// A lookup's answer as the library's tool result: plain text, so the model reads the JSON itself, not a quoted
/// string of it.
pub(super) fn result_text(text: String) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text)])
}

#[cfg(any(feature = "agent", target_os = "ios"))]
/// A note back to the model, as an error result it can correct itself from.
pub(super) fn result_note(text: &str) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text.to_owned())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_functions_and_read_only_hub_share_their_lookup_schemas() {
        let all = device_functions();
        let read = crate::ask::hub::tools();
        let read = read.as_array().unwrap();
        assert_eq!((read.len(), all.len()), (8, 13));
        assert_eq!(read, &all[..8]);
        assert!(read
            .iter()
            .all(|v| !v["function"]["name"].as_str().unwrap().ends_with("_write")));
        let list = all
            .iter()
            .find(|v| v["function"]["name"] == "list_write")
            .unwrap();
        let schema = &list["function"]["parameters"];
        assert_eq!(schema["required"], json!(["op"]));
        assert_eq!(schema["properties"]["items"]["type"], "string");
        #[cfg(any(feature = "agent", target_os = "ios"))]
        {
            assert_eq!(openai_tools(&tools()), all);
            assert_eq!(&openai_tools(&read_only_tools()), read);
        }
    }

    use crate::home::ServiceDraft;
    use crate::todos::NewTodo;
    use crate::{SaveOptions, StoredEvents};
    use homefellow_protocol::{Date, RowId};

    struct Home {
        _dir: tempfile::TempDir,
        store: Store,
        by: RowId,
    }

    fn home() -> Home {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("riveras.sqlite"), Default::default()).unwrap();
        Home {
            _dir: dir,
            store,
            by: RowId::random(),
        }
    }

    fn add(h: &mut Home, fields: Json) -> RowId {
        let new = serde_json::from_value(fields).unwrap();
        h.store
            .add_entity(&h.by, &new, &SaveOptions::default())
            .unwrap()
            .id
    }

    fn dog(h: &mut Home, name: &str) -> RowId {
        add(
            h,
            json!({"name":name,"fields":{"type":"animal","kind":"dog"}}),
        )
    }

    fn car(h: &mut Home, name: &str) -> RowId {
        add(
            h,
            json!({"name":name,"fields":{"type":"vehicle","kind":"car"}}),
        )
    }

    fn visit(h: &mut Home, id: &RowId, work: &str, on: Option<&str>, note: Option<&str>) -> RowId {
        let draft = ServiceDraft {
            work: vec![work.into()],
            on: on.map(|d| Date::parse(d).unwrap()),
            note: note.map(str::to_owned),
            ..Default::default()
        };
        h.store
            .save_service(&h.by, id, &draft, &SaveOptions::default())
            .unwrap()
            .id
    }

    fn day(s: &str) -> FullDate {
        FullDate::parse(s).unwrap()
    }

    fn last_done(h: &Home, what: &str) -> (Json, LookedUp) {
        let (text, trail) = run(
            &h.store,
            "last_done",
            &json!({ "what": what }),
            day("2026-12-01"),
        )
        .unwrap();
        let answer: Json = serde_json::from_str(&text).unwrap();
        (answer["result"].clone(), trail)
    }

    #[test]
    fn a_matching_note_is_evidence_and_opens_its_own_record() {
        let mut h = home();
        let first = dog(&mut h, "Biscuit");
        let second = dog(&mut h, "Biscuit");
        let opts = SaveOptions::default();
        h.store
            .add_note(&h.by, &second, day("2026-11-03"), "Grooming", &opts)
            .unwrap();
        let (result, trail) = last_done(&h, "Biscuit grooming");
        assert_eq!(result["note_on"], "2026-11-03");
        assert_eq!(result["note"], "Grooming");
        assert!(trail.found);
        assert_eq!(trail.rows, Some(1));
        // The note's own record, not a second match for the words: a namesake never stands in.
        assert_eq!(trail.entity, Some(second.to_text()));
        assert_ne!(trail.entity, Some(first.to_text()));
        assert_eq!(trail.name.as_deref(), Some("Biscuit"));
        // The model's answer carries no record ids, and stays as it was.
        let (text, _) = run(
            &h.store,
            "last_done",
            &json!({"what":"Biscuit grooming"}),
            day("2026-12-01"),
        )
        .unwrap();
        assert!(!text.contains(&second.to_text()) && !text.contains("opens"));
        // Repeated identical hits are the same evidence.
        let again = last_done(&h, "Biscuit grooming").1;
        assert_eq!(trail_without_ms(again), trail_without_ms(trail.clone()));

        // A departed subject's note is still evidence, with nothing to open.
        h.store
            .mark_gone(&h.by, &second, None, Some("rehomed"), &opts)
            .unwrap();
        let (result, trail) = last_done(&h, "Biscuit grooming");
        assert_eq!(result["note"], "Grooming");
        assert!(trail.found && trail.rows == Some(1));
        assert_eq!((trail.entity, trail.name), (None, None));
    }

    fn trail_without_ms(mut l: LookedUp) -> LookedUp {
        l.ms = None;
        l
    }

    #[test]
    fn misses_and_invalid_arguments_show_nothing() {
        let mut h = home();
        dog(&mut h, "Biscuit");
        for args in [json!({"what":"zebra stripes"}), json!({}), json!(7)] {
            let (_, trail) = run(&h.store, "last_done", &args, day("2026-12-01")).unwrap();
            assert!(!trail.found, "{args}");
            assert_eq!(trail.rows, Some(0), "{args}");
            assert_eq!(trail.entity, None, "{args}");
        }
    }

    #[test]
    fn a_private_note_is_neither_shown_nor_counted_outside_the_household() {
        let mut h = home();
        let id = dog(&mut h, "Biscuit");
        h.store
            .add_note_with_privacy(
                &h.by,
                &id,
                day("2026-11-03"),
                "Grooming",
                true,
                &SaveOptions::default(),
            )
            .unwrap();
        let args = json!({"what":"Biscuit grooming"});
        let inside = h
            .store
            .lookup(
                "last_done",
                &args,
                day("2026-12-01"),
                &StoredEvents(&h.store),
            )
            .unwrap();
        assert_eq!(inside.result["note"], "Grooming");
        let outside = h
            .store
            .lookup_without_private(
                "last_done",
                &args,
                day("2026-12-01"),
                &StoredEvents(&h.store),
            )
            .unwrap();
        assert!(!outside.to_text().contains("2026-11-03"));
    }

    #[test]
    fn last_done_reports_recorded_care_apart_from_an_unticked_reminder() {
        let mut h = home();
        let id = dog(&mut h, "Biscuit");
        let first = visit(
            &mut h,
            &id,
            "grooming",
            Some("2026-10-01"),
            Some("matted coat, gate code 4411"),
        );
        visit(
            &mut h,
            &id,
            "grooming",
            None,
            Some("nail trim, no date kept"),
        );
        let task = NewTodo {
            title: "Grooming".into(),
            about: vec![id.clone()],
            ..Default::default()
        };
        h.store
            .add_todo(&h.by, &task, &SaveOptions::default())
            .unwrap();
        // A corrected visit: the record as it is now.
        let corrected = ServiceDraft {
            id: Some(first.clone()),
            work: vec!["grooming".into()],
            on: Some(Date::parse("2026-11-03").unwrap()),
            note: Some("matted coat, gate code 4411".into()),
            ..Default::default()
        };
        h.store
            .save_service(&h.by, &id, &corrected, &SaveOptions::default())
            .unwrap();
        let (result, trail) = last_done(&h, "Biscuit grooming");
        assert_eq!(result["recorded_work"]["on"], "2026-11-03");
        assert_eq!(result["recorded_work"]["work"], "Grooming");
        assert_eq!(result["recorded_work"]["subject"], "Biscuit");
        assert_eq!(result["recorded_work"]["also_undated"], true);
        // The task's own status: no tick recorded, never an inferred completion or due date.
        assert_eq!(result["todo"], "Grooming");
        assert_eq!(result["last_ticked"], "no tick recorded");
        assert!(result.get("last_done").is_none());
        let text = result.to_string();
        assert!(!text.contains("gate code") && !text.contains("nail trim"));
        assert!(!text.contains(&first.to_text()) && !text.contains(&id.to_text()));
        assert!(trail.found && trail.rows == Some(2));
        assert_eq!(trail.entity, Some(id.to_text()));

        // Outside the household, recorded work is neither shown nor hinted at.
        let args = json!({"what":"Biscuit grooming"});
        let outside = h
            .store
            .lookup_without_private(
                "last_done",
                &args,
                day("2026-12-01"),
                &StoredEvents(&h.store),
            )
            .unwrap();
        let text = outside.to_text();
        assert!(!text.contains("recorded_work") && !text.contains("2026-11-03"));
        assert_eq!(outside.result["last_done"], "never");
    }

    #[test]
    fn recorded_work_needs_one_subject_and_one_kind_of_work() {
        let mut h = home();
        let honda = car(&mut h, "Honda");
        let subaru = car(&mut h, "Subaru");
        visit(&mut h, &honda, "oil_change", Some("2026-09-14"), None);
        // A missing visit on another car is not a match for the first car.
        for q in ["Subaru oil change", "Ford oil change"] {
            let (result, trail) = last_done(&h, q);
            assert!(!result.to_string().contains("2026-09-14"), "{q}: {result}");
            assert!(trail.entity.is_none());
        }
        visit(&mut h, &subaru, "oil_change", Some("2026-10-02"), None);
        // Two cars and no subject: ask which, and show neither date.
        let (result, trail) = last_done(&h, "oil change");
        let text = result.to_string();
        assert!(!text.contains("2026-09-14") && !text.contains("2026-10-02"));
        assert!(result["recorded_work_clarify"]
            .as_str()
            .unwrap()
            .contains("Honda, Subaru"));
        assert!(!trail.found && trail.entity.is_none());
        // Named: that car's alone.
        let (result, trail) = last_done(&h, "Subaru oil change");
        assert_eq!(result["recorded_work"]["on"], "2026-10-02");
        assert_eq!(trail.entity, Some(subaru.to_text()));
        // A partial date stays as recorded; another kind of work isn't this one.
        visit(&mut h, &honda, "tire_rotation", Some("2026-08"), None);
        let (result, _) = last_done(&h, "Honda tire rotation");
        assert_eq!(result["recorded_work"]["on"], "2026-08");
        assert_eq!(last_done(&h, "Honda brakes").0.get("recorded_work"), None);
    }

    #[test]
    fn an_explanation_beside_items_counts_the_items() {
        let mut h = home();
        let opts = SaveOptions::default();
        let task = NewTodo {
            title: "Return library books".into(),
            timing: crate::todos::Timing::On {
                due: day("2026-12-01"),
            },
            ..Default::default()
        };
        h.store.add_todo(&h.by, &task, &opts).unwrap();
        let (_, empty) = run(
            &h.store,
            "whats_on",
            &json!({"when":"2026-12-02"}),
            day("2026-12-01"),
        )
        .unwrap();
        assert!(!empty.found && empty.rows == Some(0));
        let (_, today) = run(
            &h.store,
            "whats_on",
            &json!({"when":"today"}),
            day("2026-12-01"),
        )
        .unwrap();
        assert!(today.found && today.rows == Some(1));
    }
}
