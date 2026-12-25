//! Ask's lookups (docs/architecture.md, "Ask"): read-only functions returning small, plain results for a model
//! with a short context. Each is described once, as data, so the agent layer can register them as tools. Each
//! takes loose arguments, says what it matched, caps what it returns, and reads only shared tables: nothing kept
//! on this device only (chats, settings, what was read from a calendar) is ever in an answer. Answered for someone
//! outside the household ([`Store::lookup_without_private`], the hub's MCP server), nothing private is either: no
//! private to-do, note or list, as on a family screen.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{json, Map, Value as Json};

use homefellow_protocol::{Column, DetailsKey, FullDate, Line, RowId, Value};

use crate::apps::App;
use crate::due::{DueTodo, Occurrences};
use crate::error::Result;
use crate::home::{row_id_of, text_of, EntityType};
use crate::labels::label;
use crate::rounds;
use crate::schema;
use crate::search::{name_score, search_words, Found};
use crate::store::Store;

/// The most bytes an answer takes, written as JSON: about 700 tokens.
pub const MAX_ANSWER: usize = 2800;
/// How far ahead `search`, and an `events_between` that found nothing for someone, look.
pub const SEARCH_AHEAD_DAYS: i64 = 92;
/// The longest span of days `events_between` reads.
pub const MAX_SPAN_DAYS: i64 = 92;
/// The longest argument text looked at, in bytes.
const MAX_ARG: usize = 256;

/// One argument a lookup takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ArgDesc {
    /// Its name.
    pub name: &'static str,
    /// What to give, in a line.
    pub description: &'static str,
    /// Whether the lookup needs it.
    pub required: bool,
}

/// One lookup, described for a model: its name, a one-line description, and its arguments (all text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LookupDesc {
    /// Its name.
    pub name: &'static str,
    /// What it answers, in a line.
    pub description: &'static str,
    /// Its arguments.
    pub args: &'static [ArgDesc],
}

const fn arg(name: &'static str, description: &'static str, required: bool) -> ArgDesc {
    ArgDesc {
        name,
        description,
        required,
    }
}

/// Every lookup, as the agent layer registers them.
pub const LOOKUPS: &[LookupDesc] = &[
    LookupDesc {
        name: "entity_page",
        description: "One person, pet, vehicle, appliance or provider. Details, contacts, recent work or care, notes, to-dos and events. Give a name, room and item, or subject and role. Clarify tied choices first. If also_undated is true, report the last dated visit only.",
        args: &[arg("name", "its name, or what it is", true)],
    },
    LookupDesc {
        name: "whats_on",
        description: "What's on: the calendar's events, to-dos due, and (for today) kids' chores_today, for a day or a few days, optionally only someone's.",
        args: &[
            arg("when", "today, tomorrow, a weekday (friday), this weekend, this week, next week, or a date YYYY-MM-DD", false),
            arg("who", "a name (or comma-separated names), or omit for everyone", false),
        ],
    },
    LookupDesc {
        name: "todos",
        description: "Open to-dos, today's kids' chores (chores_today), and chore stars/rewards, optionally only those about someone or something; with which = due_soon, only those due in the next two weeks.",
        args: &[arg("which", "due_soon, or leave it out for every open one", false), arg("about", "the name (or comma-separated names) of who or what they're about", false)],
    },
    LookupDesc {
        name: "last_done",
        description: "Recorded care or maintenance and reminder ticks, or a matching note. Use the subject and job, e.g. Biscuit grooming or Honda oil change.",
        args: &[arg("what", "what was done, and to whom or what", true)],
    },
    LookupDesc {
        name: "lists",
        description: "The family's shared lists (Groceries, packing, etc.): every list, or the items still to get on one list.",
        args: &[
            arg("list", "the list's name (\"Groceries\"), or leave out for every list", false),
            arg("include_ticked", "yes to also include recently ticked-off items", false),
        ],
    },
    LookupDesc {
        name: "search",
        description: "Search the calendar, to-dos, notes and shared lists for words: \"dentist Nora\". Words match whole, so give the words a calendar would use, and other words for the same thing: \"vet veterinarian checkup\". What matches all of them comes first; failing that, what matches any.",
        args: &[arg("words", "the words to look for: names and things, not the question", true)],
    },
    LookupDesc {
        name: "address_book",
        description: "The family's address book of households and friends: their address, phone, email, tags and holiday cards. Give words in a name or address (\"Millers\"), a tag (pass tag=\"holiday_cards\" when asked about the holiday cards list — don't mix in untagged contacts), a year for that year's cards, or missing_address yes.",
        args: &[
            arg("query", "words in their name, who's in it or their address: \"Millers\", \"Chicago\"", false),
            arg("tag", "only those with this tag: holiday_cards, family, neighbors", false),
            arg("year", "a year YYYY: each one's card that year; with no query, only that year's card list", false),
            arg("missing_address", "yes for only those missing a street, city or postal code", false),
        ],
    },
    LookupDesc {
        name: "history",
        description: "Every value one detail has had, with who set it and when: name \"the Honda\", field \"plate\". Only for how a detail changed; entity_page gives its value now.",
        args: &[arg("name", "whose detail", true), arg("field", "which detail", true)],
    },
];

/// A lookup's answer: what it matched its arguments to, and a small plain result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answer {
    /// What the arguments were taken to mean: "grooming Biscuit → Take Biscuit to the groomer".
    pub matched: Option<String>,
    /// The result.
    pub result: Json,
    /// Whether the result was cut to fit.
    pub truncated: bool,
}

/// What a lookup showed, for the trail only: never part of the model's answer. A miss, an invalid argument, a
/// clarification and an answer too long to show find nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Evidence {
    /// Whether it showed anything: always `rows > 0`.
    pub found: bool,
    /// How many rows it showed.
    pub rows: u32,
    /// What the trail may open.
    pub opens: Opens,
}

/// What the trail opens for a lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Opens {
    /// The lookup didn't say: the trail opens its own best match for the name it was given, as before.
    #[default]
    Unsaid,
    /// Nothing: the record read is gone, or it isn't one record.
    Nothing,
    /// The visible, active record the lookup read itself.
    Record(RowId),
}

/// A lookup's own account of what it showed, before the answer is fitted.
struct Shown {
    rows: u32,
    opens: Opens,
}

impl Evidence {
    /// From the answer's shape: the items of its lists, or one for a page. An explanation counts only the
    /// visible items beside it, never the choices of a clarification.
    fn of(a: &Answer) -> Evidence {
        let n: usize = match &a.result {
            Json::Array(v) => v.len(),
            Json::Object(m) if m.contains_key("note") => m
                .iter()
                .filter(|(k, _)| k.as_str() != "choices")
                .filter_map(|(_, v)| v.as_array())
                .map(Vec::len)
                .sum(),
            Json::Object(m) => {
                let lists: Vec<usize> = m
                    .values()
                    .filter_map(Json::as_array)
                    .map(Vec::len)
                    .collect();
                if lists.is_empty() {
                    1
                } else {
                    lists.iter().sum()
                }
            }
            _ => 0,
        };
        Evidence::rows(u32::try_from(n).unwrap_or(u32::MAX), Opens::Unsaid)
    }

    fn rows(rows: u32, opens: Opens) -> Evidence {
        Evidence {
            found: rows > 0,
            rows,
            opens: if rows > 0 { opens } else { Opens::Nothing },
        }
    }
}

impl Answer {
    fn note(text: &str) -> Answer {
        Answer {
            matched: None,
            result: json!({ "note": text }),
            truncated: false,
        }
    }
    /// The answer as the JSON text given to the model; always within [`MAX_ANSWER`] bytes.
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// One argument, read loosely: the named member, or the first of its other names, or, for a lookup with one
/// argument, a bare string or the only member. Cut to [`MAX_ARG`] bytes.
fn loose_arg(args: &Json, names: &[&str], only: bool) -> Option<String> {
    let s = match args {
        Json::String(s) if only => Some(s.clone()),
        Json::Object(m) => names
            .iter()
            .find_map(|n| m.get(*n).and_then(json_text))
            .or_else(|| {
                if only && m.len() == 1 {
                    m.values().next().and_then(json_text)
                } else {
                    None
                }
            }),
        _ => None,
    }?;
    let mut cut = s.len().min(MAX_ARG);
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    let s = s[..cut].trim().to_owned();
    (!s.is_empty()).then_some(s)
}

fn json_text(v: &Json) -> Option<String> {
    match v {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// How much of an event's notes a list of events carries, in characters.
const LIST_NOTES: usize = 200;

/// The event list already includes only a preview of long invitations. Shorten these previews
/// before dropping an appointment or cutting an unrelated household note.
fn shorten_event_preview(result: &mut Json) -> bool {
    let Some(events) = result.get_mut("events").and_then(Json::as_array_mut) else {
        return false;
    };
    let longest = events
        .iter_mut()
        .filter(|event| event.get("notes_more").and_then(Json::as_bool) == Some(true))
        .filter_map(|event| event.get_mut("notes"))
        .max_by_key(|notes| notes.as_str().map_or(0, str::len));
    longest.is_some_and(|notes| shorten_longest_text(notes, 48))
}

/// Keep normal notes intact when a result is too long. After previews and very long fields,
/// drop tail items from the longest list before shortening the remaining short texts.
#[cfg(test)]
fn fit(answer: Answer) -> Answer {
    fit_whole(answer).0
}

/// [`fit`], and whether the whole result was replaced: then nothing is shown.
fn fit_whole(mut answer: Answer) -> (Answer, bool) {
    for _ in 0..10_000 {
        if answer.to_text().len() <= MAX_ANSWER {
            return (answer, false);
        }
        answer.truncated = true;
        if !shorten_event_preview(&mut answer.result)
            && !shorten_longest_text(&mut answer.result, 240)
            && !drop_from_longest_list(&mut answer.result)
            && !shorten_longest_text(&mut answer.result, 40)
        {
            break;
        }
    }
    // Nothing left to drop: say only that it didn't fit.
    let replaced = Answer {
        matched: answer.matched.map(|m| m.chars().take(200).collect()),
        result: json!({ "note": "too long to show" }),
        truncated: true,
    };
    (replaced, true)
}

/// One step into a JSON value.
enum Step {
    Index(usize),
    Key(String),
}

/// The path to the longest non-empty list in a value (our own answers, a few levels deep).
fn longest_path(v: &Json, path: &mut Vec<Step>, best: &mut Option<(usize, Vec<Step>)>) {
    match v {
        Json::Array(a) => {
            // Keep a page’s last recorded link when shortening a long answer.
            // Otherwise a missing relationship and a clipped one look the same.
            let last_link = a.len() == 1
                && matches!(path.as_slice(), [Step::Key(k)] if k == "providers" || k == "looks_after");
            if !last_link && !a.is_empty() && best.as_ref().is_none_or(|(n, _)| a.len() > *n) {
                *best = Some((
                    a.len(),
                    path.iter()
                        .map(|s| match s {
                            Step::Index(i) => Step::Index(*i),
                            Step::Key(k) => Step::Key(k.clone()),
                        })
                        .collect(),
                ));
            }
            for (i, x) in a.iter().enumerate() {
                path.push(Step::Index(i));
                longest_path(x, path, best);
                path.pop();
            }
        }
        Json::Object(m) => {
            for (k, x) in m {
                path.push(Step::Key(k.clone()));
                longest_path(x, path, best);
                path.pop();
            }
        }
        _ => {}
    }
}

fn drop_from_longest_list(v: &mut Json) -> bool {
    let mut best = None;
    longest_path(v, &mut Vec::new(), &mut best);
    let Some((_, path)) = best else { return false };
    let mut at = v;
    for step in path {
        let next = match (step, at) {
            (Step::Index(i), Json::Array(a)) => a.get_mut(i),
            (Step::Key(k), Json::Object(m)) => m.get_mut(&k),
            _ => None,
        };
        match next {
            Some(n) => at = n,
            None => return false,
        }
    }
    match at {
        Json::Array(a) => a.pop().is_some(),
        _ => false,
    }
}

fn shorten_longest_text(v: &mut Json, min_bytes: usize) -> bool {
    let mut best: Option<&mut String> = None;
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        match v {
            Json::String(s) => {
                if s.len() > min_bytes && best.as_ref().is_none_or(|b| s.len() > b.len()) {
                    best = Some(s);
                }
            }
            Json::Array(a) => stack.extend(a.iter_mut()),
            Json::Object(m) => stack.extend(m.values_mut()),
            _ => {}
        }
    }
    let Some(s) = best else { return false };
    let keep: String = s.chars().take(s.chars().count() / 2).collect();
    *s = format!("{keep}…");
    true
}

/// The day of the week a date falls on: "Saturday".
pub fn weekday(d: FullDate) -> Option<&'static str> {
    let y = i16::try_from(d.year()).ok()?;
    let j = jiff::civil::Date::new(
        y,
        i8::try_from(d.month()).ok()?,
        i8::try_from(d.day()).ok()?,
    )
    .ok()?;
    Some(match j.weekday() {
        jiff::civil::Weekday::Monday => "Monday",
        jiff::civil::Weekday::Tuesday => "Tuesday",
        jiff::civil::Weekday::Wednesday => "Wednesday",
        jiff::civil::Weekday::Thursday => "Thursday",
        jiff::civil::Weekday::Friday => "Friday",
        jiff::civil::Weekday::Saturday => "Saturday",
        jiff::civil::Weekday::Sunday => "Sunday",
    })
}

/// Beside every member holding a whole date (`"day": "2026-11-28"`), its weekday (`"day_weekday": "Saturday"`), so
/// a model never has to work one out. Only adds; nothing already there changes.
fn with_weekdays(v: &mut Json) {
    match v {
        Json::Object(m) => {
            let mut added = Vec::new();
            for (k, x) in m.iter_mut() {
                match x {
                    Json::String(s) => {
                        let day = s
                            .get(..10)
                            .filter(|_| s.len() == 10)
                            .and_then(|d| FullDate::parse(d).ok());
                        if let Some(w) = day.and_then(weekday) {
                            added.push((format!("{k}_weekday"), w));
                        }
                    }
                    other => with_weekdays(other),
                }
            }
            for (k, w) in added {
                m.entry(k).or_insert_with(|| Json::String(w.to_owned()));
            }
        }
        Json::Array(a) => a.iter_mut().for_each(with_weekdays),
        _ => {}
    }
}

/// A household's card for the year an address-book lookup asked about.
fn card_of(c: &crate::contacts::Contact) -> Option<&crate::contacts::CardYear> {
    c.card_year.as_ref()
}

/// A note found by `last_done`: its entity, that entity's name and whether it's gone, the note's date and text.
struct NoteHit {
    entity: RowId,
    name: String,
    gone: bool,
    on: Option<String>,
    text: String,
}

/// Recorded work `last_done`'s words name in full: one subject's, or several subjects' with none named.
enum Recorded {
    Nothing,
    /// The latest record of one work kind for one subject, summarized as the entity page does.
    One {
        subject: RowId,
        active: bool,
        summary: Json,
    },
    /// Names of possible subjects, independent of whether anyone recorded a visit.
    Several(Vec<String>),
}

/// The record a lookup read, for the trail to open only while it's there.
fn opens(id: &RowId, active: bool) -> Opens {
    if active {
        Opens::Record(id.clone())
    } else {
        Opens::Nothing
    }
}

/// One kind of recorded work, as the entity page summarizes it: never an id or the visit's notes.
fn work_summary(entry: &crate::home::ServiceRecord, undated: bool) -> Json {
    let mut summary =
        json!({"work":entry.work_label,"on":entry.on,"odometer":entry.odometer,"unit":entry.unit});
    if entry.on.is_some() && undated {
        summary["also_undated"] = json!(true);
    }
    summary
}

/// Masks all but the last four characters: an account or a VIN is shown masked.
pub(crate) fn masked(s: &str) -> String {
    let n = s.chars().count();
    // A short number would be shown whole by its last four: it's all masked.
    if n <= 8 {
        return "••••".to_owned();
    }
    let tail: String = s.chars().skip(n - 4).collect();
    format!("••••{tail}")
}

/// A value as plain JSON for a model: words by their label.
fn plain(v: &Value, word: bool) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Number(n) => json!(n),
        Value::Text(s) if word => Json::String(label(s)),
        Value::Text(s) => Json::String(s.clone()),
        Value::Group(m) => Json::Object(
            m.iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), plain(v, false)))
                .collect(),
        ),
    }
}

fn due_json(store: &Store, d: &DueTodo) -> Result<Json> {
    let mut m = Map::new();
    m.insert("title".into(), json!(d.title));
    if let Some(due) = d.due {
        if let Some(w) = d.week_of {
            m.insert("due".into(), json!(format!("the week of {w}")));
        } else {
            m.insert("due".into(), json!(due.to_text()));
        }
    } else {
        m.insert("due".into(), json!("no date"));
    }
    if d.overdue {
        m.insert("overdue".into(), json!(true));
    }
    if let Some(w) = &d.who {
        m.insert(
            "who".into(),
            json!(store.entity_name(w)?.unwrap_or_default()),
        );
    }
    if d.repeats {
        m.insert("repeats".into(), json!(true));
        if let Some(l) = d.last_done {
            m.insert("last_done".into(), json!(l.to_text()));
        }
    }
    Ok(Json::Object(m))
}

/// Word matching for to-dos and fields: the same word, whole. Other forms of a word ("groomer" for "grooming")
/// are the model's to pass; no code here knows which words go together.
fn loose_word(q: &str, n: &str) -> bool {
    q == n
}

fn overlap(q: &[String], words: &[String]) -> usize {
    q.iter()
        .filter(|w| words.iter().any(|n| loose_word(w, n)))
        .count()
}

impl Store {
    /// Runs a lookup by name with loose arguments (a JSON object, or a bare string for one with one argument).
    /// `today` is the household's today; events come through `events`. An unknown lookup or missing argument
    /// is answered with a note, not refused, so a model can correct itself.
    pub fn lookup(
        &self,
        name: &str,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Answer> {
        self.lookup_for_turn(name, args, today, events, &mut BTreeSet::new())
    }

    /// Track ambiguous targets in local turn state. IDs never enter the
    /// tool response, and clipping the response does not remove the guard.
    pub(crate) fn lookup_for_turn(
        &self,
        name: &str,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
        unresolved: &mut BTreeSet<RowId>,
    ) -> Result<Answer> {
        Ok(self
            .lookup_with_evidence(name, args, today, events, unresolved)?
            .0)
    }

    /// [`Store::lookup_for_turn`], and what it showed for the trail, worked out after the answer is fitted.
    pub(crate) fn lookup_with_evidence(
        &self,
        name: &str,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
        unresolved: &mut BTreeSet<RowId>,
    ) -> Result<(Answer, Evidence)> {
        self.refuse_on_screen()?;
        let mut shown = None;
        let answer = match name {
            "find_entity" => self.lookup_find(args, unresolved)?,
            "entity_page" => self.lookup_page(args, today, events, unresolved)?,
            "whats_on" => self.lookup_whats_on(args, today, events)?,
            "events_between" => self.lookup_events(args, today, events)?,
            "todos" => self.lookup_todos(args, today, events)?,
            "lists" if self.app_switched_off(App::Lists.key())? => {
                Answer::note("Lists is turned off in this household.")
            }
            "lists" => self.lookup_lists(args, unresolved)?,
            "last_done" => {
                let (answer, said) = self.lookup_last_done(args, today, events)?;
                shown = said;
                answer
            }
            "history" => self.lookup_history(args)?,
            "search" => self.lookup_search(args, today, events, unresolved)?,
            "address_book" if self.app_switched_off(App::Contacts.key())? => {
                Answer::note("Address book is turned off in this household.")
            }
            "address_book" => self.lookup_address_book(args)?,
            other => {
                let names: Vec<&str> = LOOKUPS.iter().map(|l| l.name).collect();
                let other: String = other.chars().take(64).collect();
                Answer::note(&format!(
                    "no lookup {other:?}; there are {}",
                    names.join(", ")
                ))
            }
        };
        let mut answer = answer;
        with_weekdays(&mut answer.result);
        let (answer, replaced) = fit_whole(answer);
        let evidence = match shown {
            _ if replaced => Evidence::default(),
            Some(Shown { rows, opens }) => Evidence::rows(rows, opens),
            None => Evidence::of(&answer),
        };
        Ok((answer, evidence))
    }

    /// Runs a lookup as [`Store::lookup`] does, for someone outside the household (the hub's MCP server): nothing
    /// private (a to-do, note or list marked private) is in its answer, as on a family screen.
    pub fn lookup_without_private(
        &self,
        name: &str,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Answer> {
        /// Puts the switch back as it was, however the lookup ends.
        struct Restore<'a>(&'a std::cell::Cell<bool>, bool);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.0.set(self.1);
            }
        }
        let _restore = Restore(&self.hide_private, self.hide_private.replace(true));
        self.lookup(name, args, today, events)
    }

    /// The notes there and not gone, latest first, as (entity, on, text): the private ones left out when this read
    /// hides them ([`Store::hides_private`]).
    fn shown_notes(&self) -> Result<Vec<Vec<Value>>> {
        let sql = if self.hides_private()? {
            r#"SELECT "entity", "on", "text" FROM "note" WHERE "gone" IS NOT 1 AND "private" IS NOT 1 ORDER BY "on" DESC, "id" LIMIT 2000"#
        } else {
            r#"SELECT "entity", "on", "text" FROM "note" WHERE "gone" IS NOT 1 ORDER BY "on" DESC, "id" LIMIT 2000"#
        };
        self.query_rows(sql, &[])
    }

    /// Only open a single record when there is one best match.
    pub(crate) fn best_entity(&self, name: &str) -> Result<Option<Found>> {
        Ok(Found::unique_best(&self.find_for_resolution(name, 2)?).cloned())
    }

    /// Household tool targets must respect all qualifiers. Calendar subject
    /// filters have their own handling of extra words and lists of people.
    pub(crate) fn household_match(&self, name: &str) -> Result<Option<Found>> {
        Ok(Found::unique_best(&self.find_for_ask(name)?).cloned())
    }

    /// Only distinguishing facts, never a policy number, VIN, serial or visit notes.
    fn distinguish(&self, hit: &Found, item: &mut Map<String, Json>) -> Result<()> {
        if self.hides_private()? {
            return Ok(());
        }
        match hit.entity_type {
            EntityType::Provider => {
                let names: BTreeSet<_> = self
                    .provider_subjects(&hit.id)?
                    .into_iter()
                    .map(|j| j.other_name)
                    .collect();
                if !names.is_empty() {
                    item.insert(
                        "linked_to".into(),
                        json!(names.into_iter().take(8).collect::<Vec<_>>()),
                    );
                }
                if matches!(hit.kind.as_deref(), Some("doctor" | "dentist" | "vet")) {
                    if let Some(row) = self.row("entity", &hit.id)? {
                        if let Some(Value::Text(name)) = row.detail("practitioner_name") {
                            item.insert("practitioner".into(), json!(name));
                        }
                    }
                }
            }
            EntityType::Vehicle | EntityType::Appliance => {
                if let Some(row) = self.row(hit.entity_type.as_str(), &hit.id)? {
                    for key in ["make", "model", "location", "year"] {
                        let value = row.get(key);
                        if !value.is_null() {
                            item.insert(key.into(), plain(value, false));
                        }
                    }
                    // A renewal to-do for one car is not the other car's expiry.
                    // Surface missing facts alongside the choices, without
                    // disclosing identifiers or loading either full page.
                    if !hit.gone {
                        let keys: &[&str] = match hit.entity_type {
                            EntityType::Vehicle
                                if matches!(hit.kind.as_deref(), Some("car" | "motorcycle")) =>
                            {
                                &["make", "model", "year", "registration_expires"]
                            }
                            EntityType::Appliance => &["make", "model", "location"],
                            _ => &[],
                        };
                        let missing: Vec<_> = keys
                            .iter()
                            .filter(|k| row.get(k).is_null())
                            .map(|k| label(k))
                            .collect();
                        if !missing.is_empty() {
                            item.insert("not_recorded".into(), json!(missing));
                        }
                    }
                }
            }
            _ => (),
        }
        Ok(())
    }

    fn lookup_find(&self, args: &Json, unresolved: &mut BTreeSet<RowId>) -> Result<Answer> {
        let Some(q) = loose_arg(args, &["name", "query", "entity", "who", "what"], true) else {
            return Ok(Answer::note("give a name to look for"));
        };
        let found = self.find_for_ask(&q)?;
        unresolved.extend(Found::tied(&found).iter().map(|h| h.id.clone()));
        if found.is_empty() {
            return Ok(Answer {
                matched: Some(format!("{q} → nothing")),
                result: json!([]),
                truncated: false,
            });
        }
        let focuses = self.provider_focuses()?;
        let mut list = Vec::new();
        for f in found.iter().take(5) {
            let others: Vec<String> = self
                .other_names(&f.id)?
                .into_iter()
                .map(|o| o.name)
                .collect();
            let mut m = Map::new();
            m.insert("name".into(), json!(f.name));
            m.insert("type".into(), json!(f.entity_type.as_str()));
            if let Some(k) = &f.kind {
                m.insert("kind".into(), json!(label(k)));
            }
            self.distinguish(f, &mut m)?;
            if let Some(focus) = focuses.get(&f.id) {
                m.insert("focus".into(), json!(focus.label));
            }
            if !others.is_empty() {
                m.insert("also_called".into(), json!(others));
            }
            if f.gone {
                m.insert("gone".into(), json!(true));
            }
            // Someone who helps: how to reach them, so "who and how do I reach them" needs one lookup.
            if f.entity_type == EntityType::Provider {
                if let Some(phone) = self
                    .row("provider", &f.id)?
                    .and_then(|r| r.get("phone").as_text().map(str::to_owned))
                {
                    m.insert("phone".into(), json!(phone));
                }
            }
            list.push(Json::Object(m));
        }
        Ok(Answer {
            matched: Found::unique_best(&found).map(|f| format!("{q} → {}", f.name)),
            result: Json::Array(list),
            truncated: found.len() > 5,
        })
    }

    /// Only the tied leaders, with a short selection for the family to choose from.
    fn household_choices(
        &self,
        found: &[Found],
        unresolved: &mut BTreeSet<RowId>,
    ) -> Result<(Json, bool)> {
        let tied = Found::tied(found);
        unresolved.extend(tied.iter().map(|hit| hit.id.clone()));
        let focuses = self.provider_focuses()?;
        let mut choices = Vec::new();
        for hit in tied.iter().take(5) {
            let mut item = Map::new();
            item.insert("name".into(), json!(hit.name));
            item.insert("type".into(), json!(hit.entity_type.as_str()));
            item.insert("kind".into(), json!(hit.kind));
            if let Some(focus) = focuses.get(&hit.id) {
                item.insert("focus".into(), json!(focus.label));
            }
            self.distinguish(hit, &mut item)?;
            choices.push(Json::Object(item));
        }
        Ok((Json::Array(choices), tied.len() > 5))
    }

    fn lookup_page(
        &self,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
        unresolved: &mut BTreeSet<RowId>,
    ) -> Result<Answer> {
        let Some(q) = loose_arg(args, &["name", "entity", "who", "what", "query"], true) else {
            return Ok(Answer::note("give a name"));
        };
        let found = self.find_for_ask(&q)?;
        let Some(f) = found.first().cloned() else {
            return Ok(Answer::note(&format!(
                "nothing in the home is called {q:?}; try search with words for it"
            )));
        };
        if Found::unique_best(&found).is_none() {
            // Give the model distinguishing labels, never a guessed page, its notes or its identifiers.
            let mut answer = Answer::note("Several records match. Ask the family which one they mean. A date for one record does not apply to the others. Use a room and item, year and model, or linked subject and role to distinguish them.");
            let (choices, more) = self.household_choices(&found, unresolved)?;
            answer.result["choices"] = choices;
            answer.truncated = more;
            return Ok(answer);
        }
        let Some(page) = self.entity_page(&f.id, today, events)? else {
            return Ok(Answer::note("not there"));
        };
        let mut facts = Map::new();
        for c in page.columns.iter().chain(page.typed.iter()) {
            if c.value.is_null() {
                continue;
            }
            let v = match (c.id.as_str(), &c.value) {
                ("account" | "vin", Value::Text(s)) => json!(masked(s)),
                ("installed_between", Value::Text(s)) => {
                    json!(crate::home::installation::estimate_words(s))
                }
                ("oil_change_every", Value::Text(s)) => {
                    let Ok(length) = homefellow_protocol::Length::parse(s) else {
                        continue;
                    };
                    json!(crate::labels::interval(length))
                }
                (_, v) => c
                    .value_label
                    .clone()
                    .map_or_else(|| plain(v, false), Json::String),
            };
            facts.insert(c.label.clone(), v);
        }
        // Bounded before the answer is fitted: at most 20 free-form details, each cut to 200 characters.
        // Older clients could save a second, unprotected value for a known
        // field. Never pass those competing values to Ask or the hub.
        for d in page
            .free
            .iter()
            .filter(|d| !d.requires_unlock && !d.superseded)
            .take(20)
        {
            let v = match &d.value {
                Value::Text(t) if t.chars().count() > 200 => {
                    json!(format!("{}…", t.chars().take(200).collect::<String>()))
                }
                v => plain(v, false),
            };
            facts
                .entry(d.label.chars().take(100).collect::<String>())
                .or_insert(v);
        }
        let mut m = Map::new();
        m.insert("name".into(), json!(page.name));
        m.insert("type".into(), json!(page.entity_type.as_str()));
        if let Some(l) = &page.left {
            m.insert("left".into(), json!({ "on": l.on, "why": l.why }));
        }
        if !facts.is_empty() {
            m.insert("details".into(), Json::Object(facts));
        }
        let others: Vec<&str> = page.other_names.iter().map(|o| o.name.as_str()).collect();
        if !others.is_empty() {
            m.insert("also_called".into(), json!(others));
        }
        let job = |j: &crate::home::Job| match &j.job_label {
            Some(l) => format!("{} ({})", j.other_name, l.to_lowercase()),
            None => j.other_name.clone(),
        };
        if !page.providers.is_empty() {
            m.insert(
                "providers".into(),
                json!(page.providers.iter().map(job).collect::<Vec<_>>()),
            );
        } else if page.entity_type != EntityType::Provider {
            m.insert(
                "provider_links".into(),
                json!("No provider is linked to this record."),
            );
        }
        if !page.looks_after.is_empty() {
            m.insert(
                "looks_after".into(),
                json!(page.looks_after.iter().map(job).collect::<Vec<_>>()),
            );
        } else if page.entity_type == EntityType::Provider {
            let status = "This provider has no recorded links to individual people, pets, vehicles or appliances.";
            m.insert("provider_links".into(), json!(status));
        }
        // Its to-dos and coming events by tag or by name, not only those tagged on the page.
        let subject = self.subject(&f)?;
        let todos = self.todos_for(&subject, today, events)?;
        if !todos.is_empty() {
            let mut t = Vec::new();
            for (d, how) in todos.iter().take(8) {
                let mut j = due_json(self, d)?;
                if let Json::Object(o) = &mut j {
                    o.insert("found_by".into(), json!(how));
                }
                t.push(j);
            }
            m.insert("todos".into(), Json::Array(t));
        }
        let until = rounds::add_days(today, SEARCH_AHEAD_DAYS).unwrap_or(today);
        let coming = self.events_for(&subject, today, until, events)?;
        if !coming.is_empty() {
            let e = coming
                .iter()
                .take(8)
                .map(|(o, how)| self.event_answer(o, how))
                .collect::<Result<Vec<_>>>()?;
            m.insert("events".into(), Json::Array(e));
        }
        m.insert(
            "looked_at".into(),
            json!(format!(
                "its events from {} through {}, and its open to-dos",
                today.to_text(),
                until.to_text()
            )),
        );
        // The regular entity tool can answer questions about past work. No ids,
        // free-form workshop notes or inferred due dates are sent to the model.
        if let Some(history) = &page.service {
            let mut seen = std::collections::BTreeSet::new();
            let undated: BTreeSet<_> = history
                .records
                .iter()
                .filter(|r| r.on.is_none())
                .map(|r| &r.work)
                .collect();
            let work: Vec<_> = history
                .records
                .iter()
                .filter(|entry| seen.insert(&entry.work))
                .take(16)
                .map(|entry| work_summary(entry, undated.contains(&entry.work)))
                .collect();
            if !work.is_empty() {
                let key = if page.entity_type == crate::home::EntityType::Animal {
                    "recent_care"
                } else {
                    "recent_maintenance"
                };
                m.insert(key.into(), Json::Array(work));
            }
        }
        if !page.notes.is_empty() {
            let n: Vec<Json> = page
                .notes
                .iter()
                .take(6)
                .map(|n| json!({ "on": n.on.map(|d| d.to_text()), "text": n.text }))
                .collect();
            m.insert("notes".into(), Json::Array(n));
        }
        // Others it might have meant: their names and kinds, to ask for their page instead.
        let others: Vec<Json> = found
            .iter()
            .skip(1)
            .filter(|o| o.id != f.id)
            .map(|o| json!({ "name": o.name, "type": o.entity_type.as_str() }))
            .collect();
        if !others.is_empty() {
            m.insert("close_matches".into(), Json::Array(others));
        }
        Ok(Answer {
            matched: Some(format!("{q} → {}", page.name)),
            result: Json::Object(m),
            truncated: false,
        })
    }

    fn lookup_events(
        &self,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Answer> {
        let from_text = loose_arg(args, &["from", "start", "date", "day", "when"], false);
        let to_text = loose_arg(args, &["to", "end", "until"], false);
        let (mut from, mut to) = match from_text.as_deref().map(|s| loose_days(s, today)) {
            Some(Some(span)) => span,
            Some(None) => return Ok(Answer::note("from should be a date, YYYY-MM-DD, or today, tomorrow, this week, next week, this weekend")),
            None => (today, rounds::add_days(today, 6).unwrap_or(today)),
        };
        if let Some(t) = to_text.as_deref() {
            match loose_days(t, today) {
                Some((_, end)) => to = end,
                None => return Ok(Answer::note("to should be a date, YYYY-MM-DD")),
            }
        }
        if to < from {
            std::mem::swap(&mut from, &mut to);
        }
        let mut note = None;
        if rounds::days_between(from, to) > MAX_SPAN_DAYS {
            to = rounds::add_days(from, MAX_SPAN_DAYS).unwrap_or(to);
            note = Some(format!("only the first {MAX_SPAN_DAYS} days"));
        }
        let about = loose_arg(args, &["about", "for", "who", "entity"], false);
        let mut matched = format!("{from} to {to}");
        // Someone or something's events by tag or by name; or, for words that name no one, events holding them.
        let subject = match &about {
            Some(a) => self
                .best_entity(a)?
                .filter(|f| f.score >= 60)
                .map(|f| self.subject(&f))
                .transpose()?,
            None => None,
        };
        let words: Vec<String> = about.as_deref().map(search_words).unwrap_or_default();
        let look =
            |from: FullDate, to: FullDate| -> Result<Vec<(crate::due::Occurrence, String)>> {
                Ok(match (&subject, &about) {
                    (Some(s), _) => self.events_for(s, from, to, events)?,
                    (None, Some(_)) => self
                        .events_with_words(&words, from, to, events)?
                        .into_iter()
                        .map(|o| (o, "its words".to_owned()))
                        .collect(),
                    (None, None) => events
                        .between(from, to)?
                        .into_iter()
                        .map(|o| (o, String::new()))
                        .collect(),
                })
            };
        let mut list = look(from, to)?;
        if let Some(a) = &about {
            let whose = subject
                .as_ref()
                .map_or_else(|| format!("{a:?}"), |s| s.name.clone());
            matched.push_str(&format!(", for {whose}"));
            if list.is_empty() {
                // Nothing in the days asked about: look wider before anyone hears "there isn't one".
                let wide_from = rounds::add_days(today, -30).unwrap_or(today);
                let wide_to = rounds::add_days(today, SEARCH_AHEAD_DAYS).unwrap_or(today);
                list = look(wide_from, wide_to)?;
                let how = "tagged for them or named in their title, place or note";
                note = Some(if list.is_empty() {
                    format!(
                        "nothing for {whose} from {} through {}, {how}",
                        wide_from.to_text(),
                        wide_to.to_text()
                    )
                } else {
                    format!(
                        "nothing for {whose} from {} to {}; these are from {} through {}, {how}",
                        from.to_text(),
                        to.to_text(),
                        wide_from.to_text(),
                        wide_to.to_text()
                    )
                });
            }
        }
        let mut items = Vec::new();
        for (o, how) in &list {
            let mut e = self.event_answer(o, how)?;
            let who = self.event_for_names(&o.event)?;
            if let (Json::Object(m), false) = (&mut e, who.is_empty()) {
                m.insert("for".into(), json!(who));
            }
            items.push(e);
        }
        let mut result = json!({ "events": items });
        let note = match (note, items.is_empty(), &about) {
            (Some(n), true, _) => Some(format!("{n}; try search with other words for it")),
            (None, true, None) => Some(format!(
                "nothing on the calendar from {} to {}",
                from.to_text(),
                to.to_text()
            )),
            (n, _, _) => n,
        };
        if let (Some(n), Json::Object(m)) = (note, &mut result) {
            m.insert("note".into(), json!(n));
        }
        Ok(Answer {
            matched: Some(matched),
            result,
            truncated: false,
        })
    }

    fn event_for_names(&self, event: &RowId) -> Result<Vec<String>> {
        let rows = self.query_rows(r#"SELECT "entity" FROM "event_for" WHERE "event" = ?1 AND "gone" IS NOT 1 ORDER BY "entity""#, &[Value::from(event)])?;
        let mut names = Vec::new();
        for r in rows {
            if let Some(n) = r
                .first()
                .and_then(row_id_of)
                .map(|e| self.entity_name(&e))
                .transpose()?
                .flatten()
            {
                names.push(n);
            }
        }
        Ok(names)
    }

    // The ordinary to-do and calendar tools still work with Chores off.
    // Suppress the chart before resolving people, rewards or matches.
    fn lookup_chores(&self, today: FullDate) -> Result<Option<crate::chores::ChoresDay>> {
        if self.app_switched_off(App::Chores.key())? {
            return Ok(None);
        }
        Ok(self.chores_on(today).ok())
    }

    /// What's on for a day or a few days: the events (someone's, when a name or names are given, as `events_between`
    /// finds them) and the open to-dos due then (overdue ones too, for days from today on).
    fn lookup_whats_on(
        &self,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Answer> {
        let when = loose_arg(args, &["when", "day", "days", "date", "from"], false)
            .unwrap_or_else(|| "today".into());
        let Some((from, to)) = loose_days(&when, today) else {
            return Ok(Answer::note("when should be today, tomorrow, a weekday (friday), this weekend, this week, next week, or a date YYYY-MM-DD"));
        };
        let who = loose_arg(args, &["who", "about", "for", "name"], false);
        let filter = match &who {
            Some(w) => self.resolve_who_subjects(w)?,
            None => WhoFilter::Everyone,
        };
        if let (WhoFilter::Relationship, Some(w)) = (&filter, &who) {
            return Ok(relationship_note(w));
        }

        let (matched, event_list, ev_note, open, subject_ids) = match &filter {
            WhoFilter::Everyone => {
                let ev_args = json!({ "from": from.to_text(), "to": to.to_text() });
                let ev = self.lookup_events(&ev_args, today, events)?;
                let event_list = ev
                    .result
                    .get("events")
                    .cloned()
                    .unwrap_or_else(|| json!([]));
                let open: Vec<DueTodo> = self
                    .due_on(today, events)?
                    .into_values()
                    .filter(|d| d.open && !d.done && !d.about_gone)
                    .collect();
                (
                    ev.matched,
                    event_list,
                    ev.result.get("note").cloned(),
                    open,
                    None::<BTreeSet<RowId>>,
                )
            }
            WhoFilter::Subjects(subs) if subs.len() == 1 => {
                let s = &subs[0];
                let ev_args =
                    json!({ "from": from.to_text(), "to": to.to_text(), "about": s.name });
                let ev = self.lookup_events(&ev_args, today, events)?;
                let event_list = ev
                    .result
                    .get("events")
                    .cloned()
                    .unwrap_or_else(|| json!([]));
                let open = self
                    .todos_for(s, today, events)?
                    .into_iter()
                    .map(|(d, _)| d)
                    .collect();
                let mut ids = BTreeSet::new();
                ids.insert(s.id.clone());
                (
                    ev.matched,
                    event_list,
                    ev.result.get("note").cloned(),
                    open,
                    Some(ids),
                )
            }
            WhoFilter::Subjects(subs) => {
                let mut seen_ev: BTreeSet<(RowId, String)> = BTreeSet::new();
                let mut raw_events: Vec<(crate::due::Occurrence, String)> = Vec::new();
                let mut seen_todos: BTreeSet<RowId> = BTreeSet::new();
                let mut open: Vec<DueTodo> = Vec::new();
                let mut ids: BTreeSet<RowId> = BTreeSet::new();
                let mut names: Vec<&str> = Vec::new();
                for s in subs {
                    ids.insert(s.id.clone());
                    names.push(s.name.as_str());
                    for (o, how) in self.events_for(s, from, to, events)? {
                        let key = (o.event.clone(), o.starts.to_text());
                        if seen_ev.insert(key) {
                            raw_events.push((o, how));
                        }
                    }
                    for (d, _) in self.todos_for(s, today, events)? {
                        if seen_todos.insert(d.id.clone()) {
                            open.push(d);
                        }
                    }
                }
                raw_events.sort_by(|a, b| {
                    a.0.starts
                        .to_text()
                        .cmp(&b.0.starts.to_text())
                        .then_with(|| a.0.event.cmp(&b.0.event))
                });
                let mut items = Vec::new();
                for (o, how) in &raw_events {
                    let mut e = self.event_answer(o, how)?;
                    let ev_who = self.event_for_names(&o.event)?;
                    if let (Json::Object(m), false) = (&mut e, ev_who.is_empty()) {
                        m.insert("for".into(), json!(ev_who));
                    }
                    items.push(e);
                }
                (
                    Some(format!("{from} to {to}, for {}", names.join(", "))),
                    Json::Array(items),
                    None,
                    open,
                    Some(ids),
                )
            }
            WhoFilter::Unmatched | WhoFilter::Relationship => {
                let w = who.as_deref().unwrap_or("");
                let ev_args = json!({ "from": from.to_text(), "to": to.to_text(), "about": w });
                let ev = self.lookup_events(&ev_args, today, events)?;
                let event_list = ev
                    .result
                    .get("events")
                    .cloned()
                    .unwrap_or_else(|| json!([]));
                let note = match ev.result.get("note").and_then(Json::as_str) {
                    Some(n) => Some(json!(format!("{n}; omit who to see everyone"))),
                    None => Some(json!(format!(
                        "couldn't match who={w:?} to a person or thing; omit who to see everyone"
                    ))),
                };
                (
                    ev.matched,
                    event_list,
                    note,
                    Vec::new(),
                    Some(BTreeSet::new()),
                )
            }
        };

        let mut due: Vec<DueTodo> = open
            .into_iter()
            .filter(|d| d.due.is_some_and(|x| x >= from && x <= to) || (d.overdue && from <= today))
            .collect();
        crate::due::sort_due(&mut due);
        let mut todos = Vec::new();
        for d in due.iter().take(20) {
            todos.push(due_json(self, d)?);
        }
        let days = |d: FullDate| {
            format!("{} {}", weekday(d).unwrap_or(""), d.to_text())
                .trim()
                .to_owned()
        };
        let mut result = Map::new();
        result.insert(
            "days".into(),
            json!(if from == to {
                days(from)
            } else {
                format!("{} to {}", days(from), days(to))
            }),
        );
        let mut chores_today = Vec::new();
        if from <= today && to >= today {
            if let Some(day) = self.lookup_chores(today)? {
                for child in day.children {
                    if subject_ids
                        .as_ref()
                        .is_some_and(|ids| !ids.contains(&child.child))
                    {
                        continue;
                    }
                    for ch in child.chores {
                        chores_today.push(json!({
                            "child": child.name,
                            "title": ch.title,
                            "stars": ch.stars,
                            "done": ch.done.is_some(),
                        }));
                    }
                }
            }
        }
        let none = event_list.as_array().is_none_or(Vec::is_empty)
            && todos.is_empty()
            && chores_today.is_empty();
        result.insert("events".into(), event_list);
        result.insert("todos_due".into(), json!(todos));
        if !chores_today.is_empty() {
            result.insert("chores_today".into(), Json::Array(chores_today));
        }
        if let Some(n) = ev_note {
            if !none || matches!(filter, WhoFilter::Subjects(_) | WhoFilter::Unmatched) {
                result.insert("note".into(), n);
            }
        }
        if none && matches!(filter, WhoFilter::Everyone) {
            result.insert(
                "note".into(),
                json!("nothing on the calendar and no to-dos due then"),
            );
        }
        Ok(Answer {
            matched,
            result: Json::Object(result),
            truncated: false,
        })
    }

    fn lookup_todos(
        &self,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Answer> {
        let which = loose_arg(args, &["which", "kind", "filter", "status"], false)
            .unwrap_or_default()
            .to_lowercase();
        // The values its description gives: "due_soon", or open.
        let soon = which == "due_soon";
        let about = loose_arg(args, &["about", "for", "entity", "who", "name"], false);
        let mut matched = if soon {
            "due soon".to_owned()
        } else {
            "open".to_owned()
        };
        let filter = match &about {
            Some(a) => self.resolve_who_subjects(a)?,
            None => WhoFilter::Everyone,
        };
        let (subjects, subject_ids): (Option<Vec<Subject>>, Option<BTreeSet<RowId>>) = match filter
        {
            WhoFilter::Everyone => (None, None),
            WhoFilter::Subjects(subs) => {
                let names: Vec<&str> = subs.iter().map(|s| s.name.as_str()).collect();
                matched.push_str(&format!(", about {}", names.join(", ")));
                let ids: BTreeSet<RowId> = subs.iter().map(|s| s.id.clone()).collect();
                (Some(subs), Some(ids))
            }
            WhoFilter::Unmatched => {
                let a = about.as_deref().unwrap_or("");
                return Ok(Answer::note(&format!(
                    "nothing in the home is called {a:?}; try search with words for it"
                )));
            }
            WhoFilter::Relationship => {
                return Ok(relationship_note(about.as_deref().unwrap_or("")));
            }
        };
        let horizon = rounds::add_days(today, 14).unwrap_or(today);
        let found: Vec<(DueTodo, String)> = match &subjects {
            Some(subs) if subs.len() == 1 => self.todos_for(&subs[0], today, events)?,
            Some(subs) => {
                let mut seen = BTreeSet::new();
                let mut combined: Vec<(DueTodo, String)> = Vec::new();
                for s in subs {
                    for (d, how) in self.todos_for(s, today, events)? {
                        if seen.insert(d.id.clone()) {
                            combined.push((d, how));
                        }
                    }
                }
                let mut only_due: Vec<DueTodo> = combined.iter().map(|(d, _)| d.clone()).collect();
                crate::due::sort_due(&mut only_due);
                let how_by_id: BTreeMap<RowId, String> =
                    combined.into_iter().map(|(d, how)| (d.id, how)).collect();
                only_due
                    .into_iter()
                    .map(|d| {
                        let how = how_by_id.get(&d.id).cloned().unwrap_or_default();
                        (d, how)
                    })
                    .collect()
            }
            None => {
                let mut all: Vec<DueTodo> = self
                    .due_on(today, events)?
                    .into_values()
                    // A gone thing's to-dos have stopped (rules.md, "When things change").
                    .filter(|d| d.open && !d.done && !d.about_gone)
                    .collect();
                crate::due::sort_due(&mut all);
                all.into_iter().map(|d| (d, String::new())).collect()
            }
        };
        let list: Vec<(DueTodo, String)> = found
            .into_iter()
            .filter(|(d, _)| !soon || d.overdue || d.due.is_some_and(|x| x <= horizon))
            .collect();
        let mut items = Vec::new();
        for (d, how) in list.iter().take(30) {
            let mut j = due_json(self, d)?;
            if let (Json::Object(m), false) = (&mut j, how.is_empty()) {
                m.insert("found_by".into(), json!(how));
            }
            items.push(j);
        }
        let mut chores_today = Vec::new();
        let mut chore_stars = Vec::new();
        let mut family_reward = None;
        if let Some(day) = self.lookup_chores(today)? {
            for child in day.children {
                if subject_ids
                    .as_ref()
                    .is_some_and(|ids| !ids.contains(&child.child))
                {
                    continue;
                }
                if child.stars > 0 || child.goal.is_some() {
                    let mut entry = Map::new();
                    entry.insert("child".into(), json!(child.name));
                    entry.insert("stars".into(), json!(child.stars));
                    if let Some(goal) = &child.goal {
                        entry.insert("goal".into(), json!(goal.title));
                        entry.insert("goal_stars".into(), json!(goal.stars));
                        entry.insert("goal_reached".into(), json!(goal.reached));
                    }
                    chore_stars.push(Json::Object(entry));
                }
                for ch in child.chores {
                    chores_today.push(json!({
                        "child": child.name,
                        "title": ch.title,
                        "stars": ch.stars,
                        "done": ch.done.is_some(),
                    }));
                }
            }
            if subject_ids.is_none() || !chore_stars.is_empty() || !chores_today.is_empty() {
                if let Some(fam) = day.family {
                    family_reward = Some(json!({
                        "title": fam.title,
                        "stars": fam.have,
                        "goal_stars": fam.stars,
                        "reached": fam.reached,
                    }));
                }
            }
        }
        if let (true, true, true, Some(subs)) = (
            items.is_empty(),
            chores_today.is_empty(),
            chore_stars.is_empty(),
            &subjects,
        ) {
            let names: Vec<&str> = subs.iter().map(|s| s.name.as_str()).collect();
            return Ok(Answer {
                matched: Some(matched),
                result: json!({ "todos": [], "note": format!("no open to-dos for {}: none tagged for them, none naming them in title or note, none timed from their events; try search with other words", names.join(", ")) }),
                truncated: false,
            });
        }
        let mut res = Map::new();
        res.insert("todos".into(), Json::Array(items));
        if !chores_today.is_empty() {
            res.insert("chores_today".into(), Json::Array(chores_today));
        }
        if !chore_stars.is_empty() {
            res.insert("chore_stars".into(), Json::Array(chore_stars));
        }
        if let Some(fam) = family_reward {
            res.insert("family_reward".into(), fam);
        }
        Ok(Answer {
            matched: Some(matched),
            result: Json::Object(res),
            truncated: list.len() > 30,
        })
    }

    fn lookup_lists(&self, args: &Json, unresolved: &mut BTreeSet<RowId>) -> Result<Answer> {
        let wanted = match args {
            Json::String(_) => loose_arg(args, &[], true),
            _ => loose_arg(args, &["list", "name", "which", "query"], false),
        };
        let include_ticked = loose_arg(args, &["include_ticked", "ticked", "all"], false)
            .is_some_and(|v| matches!(v.to_lowercase().as_str(), "yes" | "true" | "y" | "1"));
        let all = self.lists()?;
        if let Some(q) = wanted {
            let picked = match crate::family_lists::resolve_list(&all, &q, unresolved) {
                Ok(picked) => picked,
                Err(note) => return Ok(Answer::note(&note)),
            };
            let Some(picked) = picked else {
                let names: Vec<&str> = all.iter().map(|l| l.name.as_str()).collect();
                return Ok(Answer::note(&format!(
                    "no list called {q:?}; lists are {}",
                    names.join(", ")
                )));
            };
            let Some(view) = self.list(&picked.id)? else {
                return Ok(Answer::note(&format!("no list called {q:?}")));
            };
            let to_get: Vec<&str> = view.to_get.iter().map(|i| i.text.as_str()).collect();
            let mut m = Map::new();
            m.insert("list".into(), json!(view.name));
            m.insert("items".into(), json!(to_get));
            if include_ticked {
                let ticked: Vec<&str> = view
                    .ticked
                    .iter()
                    .take(20)
                    .map(|i| i.text.as_str())
                    .collect();
                m.insert("ticked".into(), json!(ticked));
            }
            return Ok(Answer {
                matched: Some(format!("{q} → {}", view.name)),
                result: Json::Object(m),
                truncated: false,
            });
        }
        let mut summaries = Vec::new();
        for l in &all {
            let mut m = Map::new();
            m.insert("name".into(), json!(l.name));
            m.insert("to_get".into(), json!(l.to_get));
            if all.len() <= 5 {
                if let Some(view) = self.list(&l.id)? {
                    const PREVIEW_LIMIT: usize = 20;
                    let preview: Vec<&str> = view
                        .to_get
                        .iter()
                        .take(PREVIEW_LIMIT)
                        .map(|i| i.text.as_str())
                        .collect();
                    m.insert("items".into(), json!(preview));
                    if view.to_get.len() > preview.len() {
                        m.insert("more".into(), json!(view.to_get.len() - preview.len()));
                        m.insert(
                            "note".into(),
                            json!(format!(
                                "showing first {} of {} items; call lists(list={:?}) for all items",
                                preview.len(),
                                view.to_get.len(),
                                view.name
                            )),
                        );
                    }
                }
            }
            summaries.push(Json::Object(m));
        }
        Ok(Answer {
            matched: Some(format!("{} lists", summaries.len())),
            result: json!({ "lists": summaries }),
            truncated: false,
        })
    }

    /// Recorded work whose kind the words name in full, for the one subject they name, or the only subject with
    /// it. Nothing is read where history is hidden: no record, and no sign that one exists.
    fn recorded_work(
        &self,
        words: &[String],
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Recorded> {
        if self.hides_private()? {
            return Ok(Recorded::Nothing);
        }
        // Resolve the subject before reading history. A car with a visit is
        // no better a match than another car whose owner has logged none.
        let home = self.home_lists()?;
        let mut candidates = Vec::new();
        for item in home
            .animals
            .iter()
            .chain(&home.vehicles)
            .chain(&home.appliances)
            .chain(&home.gone)
        {
            let mut aliases = None;
            for job in crate::home::service_jobs(item.entity_type, item.kind.as_deref()) {
                for term in [job.label.as_str(), &job.id.replace('_', " ")] {
                    let work = search_words(term);
                    if work.is_empty() || !work.iter().all(|w| words.contains(w)) {
                        continue;
                    }
                    let subject: Vec<_> = words
                        .iter()
                        .filter(|w| !work.contains(w))
                        .cloned()
                        .collect();
                    if !subject.is_empty() && search_words(&item.name) != subject {
                        if aliases.is_none() {
                            aliases = Some(self.other_names(&item.id)?);
                        }
                        if !aliases
                            .iter()
                            .flatten()
                            .any(|a| search_words(&a.name) == subject)
                        {
                            continue;
                        }
                    }
                    candidates.push((item, job.id.clone()));
                    break;
                }
            }
        }
        let (subject, work) = match candidates.as_slice() {
            [] => return Ok(Recorded::Nothing),
            [(item, work)] => (&item.id, work),
            _ => {
                let mut names: Vec<_> = candidates
                    .into_iter()
                    .map(|(item, _)| item.name.clone())
                    .collect();
                names.sort();
                names.truncate(5);
                return Ok(Recorded::Several(names));
            }
        };
        let Some(page) = self.entity_page(subject, today, events)? else {
            return Ok(Recorded::Nothing);
        };
        let Some(history) = &page.service else {
            return Ok(Recorded::Nothing);
        };
        let records: Vec<_> = history.records.iter().filter(|r| &r.work == work).collect();
        let Some(latest) = records.first() else {
            return Ok(Recorded::Nothing);
        };
        let mut summary = work_summary(latest, records.iter().any(|r| r.on.is_none()));
        summary["subject"] = json!(page.name);
        Ok(Recorded::One {
            subject: subject.clone(),
            active: page.left.is_none(),
            summary,
        })
    }

    fn lookup_last_done(
        &self,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<(Answer, Option<Shown>)> {
        let Some(q) = loose_arg(args, &["what", "todo", "name", "query", "task"], true) else {
            return Ok((Answer::note("say what was done"), None));
        };
        let words = search_words(&q);
        let recorded = self.recorded_work(&words, today, events)?;
        let several = match &recorded {
            Recorded::Several(names) => Some(json!(format!(
                "Several records could fit ({}). Ask which one, then look again with its name and the work done.",
                names.join(", ")
            ))),
            _ => None,
        };
        let facts = self.todo_facts()?;
        // Each to-do's words: its title's, and the names of what it's about (read once per entity, by name only).
        let mut names: BTreeMap<RowId, Vec<String>> = BTreeMap::new();
        let mut scored: Vec<(usize, u8, &crate::due::TodoFacts)> = Vec::new();
        for f in facts.values() {
            let mut w = search_words(&f.title);
            for a in &f.about {
                if !names.contains_key(a) {
                    let mut aw = self
                        .entity_name(a)?
                        .map(|n| search_words(&n))
                        .unwrap_or_default();
                    for o in self.other_names(a)?.into_iter().take(20) {
                        aw.extend(search_words(&o.name));
                    }
                    names.insert(a.clone(), aw);
                }
                w.extend(names.get(a).into_iter().flatten().cloned());
            }
            let score = overlap(&words, &w);
            if score > 0 && score * 2 >= words.len() {
                // The upkeep itself before what's timed from it: a repeating to-do first, then one that's been done.
                let rank = u8::from(f.repeats()) * 2 + u8::from(!f.ticks.is_empty());
                scored.push((score, rank, f));
            }
        }
        let best = scored.iter().map(|(s, r, _)| (*s, *r)).max();
        let mut top: Vec<&crate::due::TodoFacts> = scored
            .iter()
            .filter(|(s, r, _)| Some((*s, *r)) == best)
            .map(|(_, _, f)| *f)
            .collect();
        // Of two equally good, one timed from the other gives way to it: "booking the grooming" to "the grooming".
        let ids: Vec<RowId> = top.iter().map(|f| f.id.clone()).collect();
        top.retain(|f| {
            !f.timing
                .before_todo
                .as_ref()
                .is_some_and(|b| ids.contains(b))
        });
        top.sort_by_key(|f| (f.title.to_lowercase(), rounds::last_done(&f.ticks)));
        if let (
            true,
            Recorded::One {
                subject,
                active,
                summary,
            },
        ) = (top.is_empty(), &recorded)
        {
            let answer = Answer {
                matched: Some(format!(
                    "{q} → {} for {}",
                    summary["work"].as_str().unwrap_or_default(),
                    summary["subject"].as_str().unwrap_or_default()
                )),
                result: json!({ "recorded_work": summary }),
                truncated: false,
            };
            return Ok((
                answer,
                Some(Shown {
                    rows: 1,
                    opens: opens(subject, *active),
                }),
            ));
        }
        if top.is_empty() {
            let (mut answer, shown) = match self.best_note(&words)? {
                Some(hit) => (
                    Answer {
                        matched: Some(format!("{q} → a note about {}", hit.name)),
                        result: json!({ "note_on": hit.on, "note": hit.text, "about": hit.name }),
                        truncated: false,
                    },
                    Some(Shown {
                        rows: 1,
                        opens: opens(&hit.entity, !hit.gone),
                    }),
                ),
                None => (
                    Answer::note(&format!(
                        "no to-do or note matches {q:?}; try other words, or search"
                    )),
                    None,
                ),
            };
            if let Some(clarify) = several {
                answer.result["recorded_work_clarify"] = clarify;
            }
            return Ok((answer, shown));
        }
        let due = self.due_on(today, events)?;
        let mut answers = Vec::new();
        for f in top.iter().take(3) {
            let last = rounds::last_done(&f.ticks);
            let mut m = Map::new();
            m.insert("todo".into(), json!(f.title));
            m.insert(
                "last_done".into(),
                json!(last.map(|d| d.to_text()).unwrap_or_else(|| "never".into())),
            );
            let by = self.last_tick_by(&f.id, last)?;
            if !by.is_empty() {
                m.insert("by".into(), json!(by.join(" and ")));
            }
            // When it was last done stays history; a gone thing's to-do has no next time.
            if let Some(d) = due.get(&f.id).filter(|d| !d.about_gone) {
                if let Json::Object(dj) = due_json(self, d)? {
                    if let Some(next) = dj.get("due") {
                        m.insert("next_due".into(), next.clone());
                    }
                }
            }
            // The to-do timed before it: booking the grooming.
            let mut before: Vec<&crate::due::TodoFacts> = facts
                .values()
                .filter(|b| b.timing.before_todo.as_ref() == Some(&f.id) && b.open)
                .collect();
            before.sort_by_key(|b| b.title.to_lowercase());
            if let Some(b) = before.first() {
                if let Some(d) = due.get(&b.id) {
                    m.insert("before_it".into(), json!({ "title": b.title, "due": d.due.map(|x| x.to_text()), "done_this_round": d.done }));
                }
            }
            // Recorded work is its own history: then a to-do's ticks say only that none was recorded.
            if matches!(recorded, Recorded::One { .. }) {
                if let Some(last) = m.remove("last_done") {
                    let last = if last == "never" {
                        json!("no tick recorded")
                    } else {
                        last
                    };
                    m.insert("last_ticked".into(), last);
                }
            }
            answers.push(Json::Object(m));
        }
        let shown_todos = u32::try_from(answers.len()).unwrap_or(u32::MAX);
        let mut answer = if answers.len() == 1 {
            let only = answers.pop().unwrap_or_default();
            Answer {
                matched: Some(format!("{q} → {}", top[0].title)),
                result: only,
                truncated: false,
            }
        } else {
            // Genuinely close: both, each with what it is, for the model to tell apart.
            let titles: Vec<&str> = top.iter().take(3).map(|f| f.title.as_str()).collect();
            Answer {
                matched: Some(format!("{q} → {}", titles.join(" or "))),
                result: json!({ "candidates": answers }),
                truncated: false,
            }
        };
        if let Some(clarify) = several {
            answer.result["recorded_work_clarify"] = clarify;
        }
        let shown = match recorded {
            Recorded::One {
                subject,
                active,
                summary,
            } => {
                answer.result["recorded_work"] = summary;
                Some(Shown {
                    rows: shown_todos.saturating_add(1),
                    opens: opens(&subject, active),
                })
            }
            _ => None,
        };
        Ok((answer, shown))
    }

    /// Who made the standing tick on that day.
    fn last_tick_by(&self, todo: &RowId, on: Option<FullDate>) -> Result<Vec<String>> {
        let Some(on) = on else { return Ok(Vec::new()) };
        let rows = self.query_rows(
            r#"SELECT DISTINCT "by" FROM "todo_done" WHERE "todo" = ?1 AND "on" = ?2 AND "gone" IS NOT 1 AND "skipped" IS NOT 1 LIMIT 10"#,
            &[Value::from(todo), Value::from(on)],
        )?;
        let mut names = Vec::new();
        for p in rows.iter().filter_map(|r| r.first().and_then(row_id_of)) {
            if let Some(n) = self.entity_name(&p)? {
                names.push(n);
            }
        }
        names.sort();
        names.dedup();
        Ok(names)
    }

    /// The latest note whose entity and text best match the words: "furnace serviced".
    fn best_note(&self, words: &[String]) -> Result<Option<NoteHit>> {
        let rows = self.shown_notes()?;
        let mut best: Option<(usize, NoteHit)> = None;
        let mut names: BTreeMap<RowId, (String, bool)> = BTreeMap::new();
        for r in rows {
            let (Some(e), Some(text)) = (r.first().and_then(row_id_of), r.get(2).and_then(text_of))
            else {
                continue;
            };
            if !names.contains_key(&e) {
                // An entity this device lacks is no record to open.
                let named = self.entity_name_gone(&e)?.unwrap_or_default();
                let gone = named.1 || named.0.is_empty();
                names.insert(e.clone(), (named.0, gone));
            }
            let (name, gone) = names.get(&e).cloned().unwrap_or_default();
            let mut w = search_words(&text);
            w.extend(search_words(&name));
            let score = overlap(words, &w);
            if score * 2 >= words.len().max(1) && best.as_ref().is_none_or(|(s, _)| score > *s) {
                let on = r.get(1).and_then(text_of);
                best = Some((
                    score,
                    NoteHit {
                        entity: e,
                        name,
                        gone,
                        on,
                        text,
                    },
                ));
            }
        }
        Ok(best.map(|(_, b)| b))
    }

    fn lookup_history(&self, args: &Json) -> Result<Answer> {
        let name = loose_arg(args, &["name", "entity", "who", "what"], false);
        let field = loose_arg(args, &["field", "detail", "column", "value", "line"], false);
        let Some(name) = name else {
            return Ok(Answer::note("give whose detail, and which"));
        };
        let Some(f) = self.household_match(&name)? else {
            return Ok(Answer::note(&format!("nothing called {name:?}")));
        };
        let lines = self.entity_lines(&f.id, f.entity_type)?;
        let Some(field) = field else {
            let labels: Vec<&str> = lines.iter().map(|(l, _)| l.as_str()).collect();
            return Ok(Answer {
                matched: Some(format!("{name} → {}", f.name)),
                result: json!({ "fields": labels }),
                truncated: false,
            });
        };
        let table = f.entity_type.as_str();
        let heading = if f.entity_type == EntityType::Appliance
            && crate::home::installation::installation_key(&field)
        {
            Some("Installed".to_owned())
        } else {
            crate::home::fields::column(table, &field)
                .map(label)
                .or_else(|| {
                    crate::home::fields::detail(table, &field)
                        .and_then(schema::detail)
                        .map(|d| d.label.to_owned())
                })
        };
        let fw = search_words(heading.as_deref().unwrap_or(&field));
        let best = lines
            .iter()
            .map(|(l, line)| {
                let lw = search_words(l);
                let s = if lw == fw {
                    100
                } else {
                    name_score(&fw, &lw).max(if overlap(&fw, &lw) == fw.len() { 50 } else { 0 })
                };
                (s, l, line)
            })
            .filter(|(s, _, _)| *s > 0)
            .max_by_key(|(s, _, _)| *s);
        let Some((_, l, line)) = best else {
            let labels: Vec<&str> = lines.iter().map(|(l, _)| l.as_str()).collect();
            return Ok(Answer {
                matched: Some(format!("{name} → {}; no field {field:?}", f.name)),
                result: json!({ "fields": labels }),
                truncated: false,
            });
        };
        let word = matches!(line.column(), Column::Plain(c) if schema::table(line.table()).and_then(|t| t.column(c)).is_some_and(|c| matches!(c.ty, schema::ColumnType::OneOf(_))));
        let secret = matches!(line.column(), Column::Plain(c) if c == "account" || c == "vin");
        let mut items = Vec::new();
        for h in self.history(line)?.into_iter().rev().take(10) {
            let who = match (&h.by, &h.actor) {
                (Some(p), _) => self.entity_name(p)?.unwrap_or_else(|| "someone".into()),
                (None, Some(a)) if a.starts_with("calendar:") => "a calendar".into(),
                (None, Some(_)) => "Homefellow".into(),
                (None, None) => "someone".into(),
            };
            let value = match (&h.value, secret) {
                (Value::Text(s), true) => json!(masked(s)),
                (Value::Text(s), _) if matches!(line.column(), Column::Details(DetailsKey::Core(k)) if k.as_str() == "oil_change_every") =>
                {
                    json!(homefellow_protocol::Length::parse(s)
                        .ok()
                        .map(crate::labels::interval))
                }
                (v, _) => plain(v, word),
            };
            let standing = match h.standing {
                crate::store::Standing::Winning => "current",
                crate::store::Standing::TakenBack => "undone",
                crate::store::Standing::Lost => "replaced",
                _ => "not counted",
            };
            items.push(json!({ "value": value, "who": who, "when": h.at.to_text().get(..10).unwrap_or(""), "is": standing }));
        }
        Ok(Answer {
            matched: Some(format!("{name} → {}, {l}", f.name)),
            result: json!({ "changes": items }),
            truncated: false,
        })
    }

    /// The address book's households: those whose words (name, greeting, who's in it, address, email) hold every
    /// word of the query, a slip or a plural's letter allowed, the best named first; with a tag, only those with
    /// it; with a year, each one's card that year, and with no query only that year's card list; with
    /// missing_address, only those missing part of their address.
    fn lookup_address_book(&self, args: &Json) -> Result<Answer> {
        let query = match args {
            Json::String(_) => loose_arg(args, &[], true),
            _ => loose_arg(args, &["query", "name", "words", "who"], false),
        };
        let tag = match loose_arg(args, &["tag", "tags", "group"], false) {
            Some(t) => match crate::contacts::canonical_tag(&t) {
                Some(t) => Some(t),
                None => return Ok(Answer::note(&format!("{t:?} isn't a tag"))),
            },
            None => None,
        };
        let year = match loose_arg(args, &["year", "card_year"], false) {
            Some(y) => match crate::contacts::card_year(&y) {
                Some(y) => Some(y),
                None => return Ok(Answer::note("a year is four digits: 2026")),
            },
            None => None,
        };
        let missing = loose_arg(args, &["missing_address", "missing"], false)
            .is_some_and(|v| matches!(v.to_lowercase().as_str(), "yes" | "true" | "y" | "1"));
        let all = self.contacts_list(&crate::contacts::ContactsFilter {
            tag: tag.clone(),
            missing_address_only: missing,
            include_card_year: year.clone(),
            ..Default::default()
        })?;
        let mut said: Vec<String> = Vec::new();
        if let Some(q) = &query {
            said.push(format!("{q:?}"));
        }
        if let Some(t) = &tag {
            said.push(format!("tag {t}"));
        }
        if let Some(y) = &year {
            said.push(if query.is_some() {
                format!("{y} cards")
            } else {
                format!("the {y} card list")
            });
        }
        if missing {
            said.push("missing an address".into());
        }
        let mut found: Vec<(u32, crate::contacts::Contact)> = match &query {
            Some(q) => {
                let qw = search_words(q);
                all.into_iter()
                    .filter_map(|c| {
                        let words: Vec<String> = [
                            Some(&c.label),
                            c.greeting.as_ref(),
                            c.members.as_ref(),
                            c.street1.as_ref(),
                            c.street2.as_ref(),
                            c.city.as_ref(),
                            c.region.as_ref(),
                            c.postal_code.as_ref(),
                            c.email.as_ref(),
                        ]
                        .into_iter()
                        .flatten()
                        .flat_map(|t| search_words(t))
                        .collect();
                        let every = qw
                            .iter()
                            .all(|w| name_score(std::slice::from_ref(w), &words) > 0);
                        every.then(|| (name_score(&qw, &search_words(&c.label)), c))
                    })
                    .collect()
            }
            None => all
                .into_iter()
                .filter(|c| year.is_none() || c.card_year.as_ref().is_some_and(|y| y.include))
                .map(|c| (0, c))
                .collect(),
        };
        // The best named first; the rest stay in the address book's order (by name).
        found.sort_by_key(|a| std::cmp::Reverse(a.0));
        let matched = (!said.is_empty()).then(|| said.join(", "));
        if found.is_empty() {
            let empty = self
                .contacts_list(&crate::contacts::ContactsFilter::default())?
                .is_empty();
            return Ok(Answer {
                matched,
                result: json!({ "households": [], "note": if empty {
                    "the address book is empty".to_owned()
                } else {
                    format!("no household in the address book matches {}; try fewer words, or no tag or year", said.join(", "))
                } }),
                truncated: false,
            });
        }
        let mut result = Map::new();
        if let Some(y) = &year {
            let on = found
                .iter()
                .filter(|(_, c)| card_of(c).is_some_and(|k| k.include))
                .count();
            let sent = found
                .iter()
                .filter(|(_, c)| card_of(c).is_some_and(|k| k.sent_on.is_some()))
                .count();
            let received = found
                .iter()
                .filter(|(_, c)| card_of(c).is_some_and(|k| k.received_on.is_some()))
                .count();
            let no_address = found
                .iter()
                .filter(|(_, c)| !c.missing_address.is_empty())
                .count();
            result.insert(
                "cards".into(),
                json!({ "year": y, "on_the_list": on, "sent": sent, "received": received, "missing_an_address": no_address }),
            );
        }
        result.insert("count".into(), json!(found.len()));
        let shown = found.len().min(40);
        let households: Vec<Json> = found
            .iter()
            .take(shown)
            .map(|(_, c)| {
                let mut m = Map::new();
                m.insert("name".into(), json!(c.label));
                for (k, v) in [("greeting", &c.greeting), ("members", &c.members)] {
                    if let Some(v) = v {
                        m.insert(k.into(), json!(v));
                    }
                }
                let city_line = [c.city.as_deref(), c.region.as_deref(), c.postal_code.as_deref()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                let city_line = match (c.city.as_deref(), city_line.len()) {
                    (Some(city), n) if n > 1 => format!("{city}, {}", city_line[1..].join(" ")),
                    _ => city_line.join(" "),
                };
                let address: Vec<&str> = [
                    c.street1.as_deref(),
                    c.street2.as_deref(),
                    Some(city_line.as_str()).filter(|s| !s.is_empty()),
                    c.country.as_deref(),
                ]
                .into_iter()
                .flatten()
                .collect();
                if !address.is_empty() {
                    m.insert("address".into(), json!(address.join(", ")));
                }
                if !c.missing_address.is_empty() {
                    let lacks: Vec<&str> = c
                        .missing_address
                        .iter()
                        .map(|f| match *f {
                            "street1" => "street",
                            "postal_code" => "postal code",
                            other => other,
                        })
                        .collect();
                    m.insert("missing".into(), json!(lacks));
                }
                for (k, v) in [("phone", &c.phone), ("email", &c.email), ("address_checked", &c.verified_on)] {
                    if let Some(v) = v {
                        m.insert(k.into(), json!(v));
                    }
                }
                if !c.tags.is_empty() {
                    m.insert("tags".into(), json!(c.tags));
                }
                if year.is_some() {
                    let k = card_of(c);
                    m.insert(
                        "card".into(),
                        json!({
                            "on_the_list": k.is_some_and(|k| k.include),
                            "sent": k.and_then(|k| k.sent_on.clone()).unwrap_or_else(|| "not yet".into()),
                            "received": k.and_then(|k| k.received_on.clone()).unwrap_or_else(|| "not yet".into()),
                        }),
                    );
                }
                if let Some(n) = &c.notes {
                    m.insert("notes".into(), json!(n));
                }
                Json::Object(m)
            })
            .collect();
        result.insert("households".into(), Json::Array(households));
        Ok(Answer {
            matched,
            result: Json::Object(result),
            truncated: shown < found.len(),
        })
    }

    /// An entity's lines a person can ask the history of, by label: its name, its type's columns, its details.
    fn entity_lines(&self, id: &RowId, t: EntityType) -> Result<Vec<(String, Line)>> {
        let mut out = vec![(
            "Name".to_owned(),
            Line::plain("entity", id.clone(), "name")?,
        )];
        let mut projected = None;
        if let Some(desc) = schema::table(t.as_str()) {
            for c in desc.columns {
                let line = if t == EntityType::Appliance && c.name == "installed" {
                    let line = self.installation_line(id)?;
                    if let Column::Details(key) = line.column() {
                        projected = Some(key.to_text());
                    }
                    line
                } else {
                    Line::plain(t.as_str(), id.clone(), c.name)?
                };
                out.push((label(c.name), line));
            }
        }
        let mut keys: BTreeSet<String> = BTreeSet::new();
        if let Some(r) = self.row("entity", id)? {
            for d in &r.details {
                keys.insert(d.key.to_text());
            }
        }
        for d in schema::DETAILS.iter().filter(|d| d.table == t.as_str()) {
            keys.insert(d.id.to_owned());
        }
        for k in keys {
            let Ok(key) = DetailsKey::parse(&k) else {
                continue;
            };
            let shown = match &key {
                DetailsKey::Free(n) if crate::home::fields::reserved(t.as_str(), n) => continue,
                DetailsKey::Free(n) => crate::labels::free_detail_label(n),
                DetailsKey::Core(w) if w.as_str() == "installed_between" => {
                    "Estimated installation".into()
                }
                DetailsKey::Core(w) => schema::detail(w.as_str())
                    .map_or_else(|| label(w.as_str()), |d| d.label.to_owned()),
                DetailsKey::AddOn { entry, .. } => label(entry.as_str()),
            };
            if projected.as_ref() != Some(&k) {
                out.push((
                    shown,
                    Line::new("entity", id.clone(), Column::Details(key))?,
                ));
            }
        }
        Ok(out)
    }
}

fn event_json(o: &crate::due::Occurrence) -> Json {
    let mut m = Map::new();
    m.insert(
        "title".into(),
        json!(o.title.clone().unwrap_or_else(|| "busy".into())),
    );
    m.insert("day".into(), json!(o.day.to_text()));
    if let homefellow_protocol::EventStart::At(t) = &o.starts {
        m.insert(
            "time".into(),
            json!(format!("{:02}:{:02}", t.hour(), t.minute())),
        );
    }
    if let Some(end) = &o.ends {
        match end {
            homefellow_protocol::EventStart::At(e) => {
                let end_day = &e.to_text()[..10];
                if end_day == o.day.to_text() {
                    m.insert(
                        "ends".into(),
                        json!(format!("{:02}:{:02}", e.hour(), e.minute())),
                    );
                } else {
                    m.insert("ends".into(), json!(e.to_text()));
                }
            }
            homefellow_protocol::EventStart::Day(d) if *d > o.day => {
                m.insert("ends".into(), json!(d.to_text()));
            }
            _ => {}
        }
    }
    if let Some(p) = &o.place {
        m.insert("place".into(), json!(p));
    }
    // The calendar event's own notes: "Bring insurance card. Ask about sealants." Cut short in a list, so
    // they never crowd events out of an answer; `notes_more` says there's more on the event itself.
    if let Some(n) = &o.calendar_notes {
        let short: String = n.chars().take(LIST_NOTES).collect();
        if short.len() < n.len() {
            m.insert("notes".into(), json!(format!("{short}…")));
            m.insert("notes_more".into(), json!(true));
        } else {
            m.insert("notes".into(), json!(n));
        }
    }
    Json::Object(m)
}

/// Days from loose words: a date, or today, tomorrow, yesterday, this week, next week, this weekend, next
/// weekend, or a weekday's name (the next one from today on; "next friday" the one after). Weeks start on Monday.
fn loose_days(s: &str, today: FullDate) -> Option<(FullDate, FullDate)> {
    let s = s.trim().to_lowercase();
    const DAYS: [&str; 7] = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let (next, name) = match s.strip_prefix("next ") {
        Some(rest) => (true, rest.trim()),
        None => (false, s.strip_prefix("this ").unwrap_or(&s).trim()),
    };
    if let Some(i) = DAYS.iter().position(|d| *d == name) {
        let monday = rounds::week_of(today)?;
        let from_monday = rounds::days_between(monday, today);
        let mut ahead = (i64::try_from(i).ok()? - from_monday).rem_euclid(7);
        if next && ahead < 7 {
            ahead += 7;
        }
        let d = rounds::add_days(today, ahead)?;
        return Some((d, d));
    }
    if let Ok(d) = FullDate::parse(s.get(..10).unwrap_or(&s)) {
        return Some((d, d));
    }
    let plus = |n: i64| rounds::add_days(today, n);
    let monday = rounds::week_of(today)?;
    let week = |start: FullDate| Some((start, rounds::add_days(start, 6)?));
    match s.as_str() {
        "today" | "now" => Some((today, today)),
        "tomorrow" => Some((plus(1)?, plus(1)?)),
        "yesterday" => Some((plus(-1)?, plus(-1)?)),
        "this week" | "week" => week(monday),
        "next week" => week(rounds::add_days(monday, 7)?),
        "last week" => week(rounds::add_days(monday, -7)?),
        "this weekend" | "weekend" => {
            Some((rounds::add_days(monday, 5)?, rounds::add_days(monday, 6)?))
        }
        "next weekend" => Some((rounds::add_days(monday, 12)?, rounds::add_days(monday, 13)?)),
        "this month" | "month" => Some((today, plus(30)?)),
        _ => None,
    }
}

// ---- Things named in words -----------------------------------------------------------------------------------
//
// Most families never say who an event is for: "Nora dentist cleaning" is Nora's because it says so. An event or a
// to-do belongs to someone or something when it's tagged for them, or when its title, place or note names them
// (by their name or another name, as whole words); a provider's are also those tagged for, or naming, whoever it
// looks after only when they name the provider too. A to-do timed from an event belongs with that event's subject.
// Each result says how it was found. No list of words for a trade: which words a family uses is the model's to
// pass to `search`.

/// Text in the form names are matched in: plain, lower case, accents and punctuation gone, a possessive's "'s"
/// dropped, as whole words. Long text is cut at 400 words.
pub(crate) fn text_words(s: &str) -> Vec<String> {
    use unicode_normalization::char::is_combining_mark;
    use unicode_normalization::UnicodeNormalization;
    let bare: String = s
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    let mut out = Vec::new();
    for raw in bare.split(char::is_whitespace) {
        let raw = raw.trim_end_matches(|c: char| !c.is_alphanumeric());
        let raw = raw
            .strip_suffix("'s")
            .or_else(|| raw.strip_suffix("\u{2019}s"))
            .unwrap_or(raw);
        for w in raw
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            if out.len() >= 400 {
                return out;
            }
            out.push(w.to_owned());
        }
    }
    out
}

/// Whether `name` (its words) appears in `text` (its words) as whole words, in order and together: "Nora" in
/// "Nora dentist cleaning", never in "Noralee" or "Elnora".
pub(crate) fn names_in(text: &[String], name: &[String]) -> bool {
    !name.is_empty() && text.windows(name.len()).any(|w| w == name)
}

/// Someone or something, with the words it's known by.
pub(crate) struct Subject {
    /// It.
    pub id: RowId,
    /// Its name.
    pub name: String,
    /// Each of its names (its name and its other names), as words.
    names: Vec<Vec<String>>,
}

/// How an event or a to-do was found to be someone's.
fn found_by(tagged: bool, named: Option<&str>) -> String {
    match (tagged, named) {
        (true, _) => "tagged".into(),
        (false, Some(n)) => format!("its words name {n}"),
        (false, None) => "its words".into(),
    }
}

/// How a `who` filter on `whats_on` resolved.
enum WhoFilter {
    /// No filter, or an explicit household-wide word ("everyone", "all", "family").
    Everyone,
    /// One or more resolved household entities.
    Subjects(Vec<Subject>),
    /// Did not resolve to any household entity.
    Unmatched,
    /// A family relationship Homefellow doesn't record ("parents"): the family names who they mean.
    Relationship,
}

/// The answer to a `who` naming a relationship: ask for the names, keeping the filter.
fn relationship_note(who: &str) -> Answer {
    let who: String = who.chars().take(64).collect();
    Answer::note(&format!(
        "Homefellow doesn't record who {who:?} are. Ask the family which people they mean, then look again with their names in who."
    ))
}

/// Splits a name phrase on ` and ` or ` & ` (case-insensitive) without regex.
fn split_conjunctions(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = s;
    loop {
        let lower = rest.to_ascii_lowercase();
        let next = [" and ", " & "]
            .into_iter()
            .filter_map(|sep| lower.find(sep).map(|idx| (idx, sep.len())))
            .min_by_key(|(idx, _)| *idx);
        match next {
            Some((idx, len)) => {
                out.push(&rest[..idx]);
                rest = &rest[idx + len..];
            }
            None => {
                out.push(rest);
                break;
            }
        }
    }
    out
}

impl Store {
    /// All active people with a given `person.role` ("child", "adult", etc.), as `Subject`s.
    fn subjects_by_person_role(&self, role: &str) -> Result<Vec<Subject>> {
        let rows = self.query_rows(
            r#"SELECT e."id", e."name" FROM "entity" e
               JOIN "person" p ON p."entity" = e."id"
               WHERE e."gone" IS NOT 1 AND lower(p."role") = ?1
               ORDER BY e."name""#,
            &[Value::from(role)],
        )?;
        let mut out = Vec::new();
        for r in rows {
            let (Some(id), Some(name)) = (
                r.first().and_then(row_id_of),
                r.get(1).and_then(Value::as_text).map(str::to_owned),
            ) else {
                continue;
            };
            let mut names = vec![text_words(&name)];
            for o in self.other_names(&id)? {
                names.push(text_words(&o.name));
            }
            names.retain(|n| !n.is_empty());
            names.dedup();
            out.push(Subject { id, name, names });
        }
        Ok(out)
    }

    /// Resolves a `who` filter (single name, comma/`and`-separated list, or group word like `"kids"`/`"everyone"`).
    fn resolve_who_subjects(&self, raw: &str) -> Result<WhoFilter> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(WhoFilter::Everyone);
        }
        let low = trimmed.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "everyone" | "all" | "family" | "household" | "us" | "we" | "anyone"
        ) {
            return Ok(WhoFilter::Everyone);
        }
        if matches!(
            low.as_str(),
            "kids" | "children" | "the kids" | "the children" | "kid" | "child"
        ) {
            let kids = self.subjects_by_person_role("child")?;
            if !kids.is_empty() {
                return Ok(WhoFilter::Subjects(kids));
            }
        }
        // Adults are a role; parentage is never inferred from role, gender or who lives here.
        if matches!(low.as_str(), "parents" | "the parents" | "parent") {
            return Ok(WhoFilter::Relationship);
        }
        if matches!(
            low.as_str(),
            "adults" | "grown-ups" | "grownups" | "the adults"
        ) {
            let adults = self.subjects_by_person_role("adult")?;
            if !adults.is_empty() {
                return Ok(WhoFilter::Subjects(adults));
            }
        }
        // Check multi-name lists (",", ";", " and ", " & ") first: if at least 2 distinct
        // household entities resolve from the split, return them all; otherwise fall back to
        // single-entity matching (so names containing "&" like "Paws & Claws" still match cleanly).
        let mut parts: Vec<String> = Vec::new();
        for chunk in trimmed.split([',', ';']) {
            for sub in split_conjunctions(chunk) {
                let s = sub.trim();
                if !s.is_empty() {
                    parts.push(s.to_owned());
                }
            }
        }
        if parts.len() >= 2 {
            let mut subs = Vec::new();
            let mut seen = BTreeSet::new();
            for part in &parts {
                if let Some(found) = self.best_entity(part)?.filter(|f| f.score >= 60) {
                    if seen.insert(found.id.clone()) {
                        subs.push(self.subject(&found)?);
                    }
                }
            }
            if subs.len() >= 2 {
                return Ok(WhoFilter::Subjects(subs));
            }
        }
        if let Some(found) = self.best_entity(trimmed)?.filter(|f| f.score >= 60) {
            return Ok(WhoFilter::Subjects(vec![self.subject(&found)?]));
        }
        Ok(WhoFilter::Unmatched)
    }

    /// Someone or something's words, from its id.
    pub(crate) fn subject(&self, found: &Found) -> Result<Subject> {
        let mut names: Vec<Vec<String>> = vec![text_words(&found.name)];
        for o in self.other_names(&found.id)? {
            names.push(text_words(&o.name));
        }
        names.retain(|n| !n.is_empty());
        names.dedup();
        Ok(Subject {
            id: found.id.clone(),
            name: found.name.clone(),
            names,
        })
    }

    /// Whether some words name a subject (one of its names, as whole words), and by which name.
    fn words_name(&self, s: &Subject, words: &[String]) -> Option<String> {
        s.names
            .iter()
            .any(|n| names_in(words, n))
            .then(|| s.name.clone())
    }

    /// An event as a lookup gives it: its title, day, time and place, the family's note on it, and how it was
    /// found (when it was found for someone).
    fn event_answer(&self, o: &crate::due::Occurrence, how: &str) -> Result<Json> {
        let mut e = event_json(o);
        if let Json::Object(m) = &mut e {
            if let Some(note) = self
                .row("event", &o.event)?
                .and_then(|r| r.get("note").as_text().map(str::to_owned))
            {
                m.insert(
                    "note".into(),
                    json!(note.chars().take(300).collect::<String>()),
                );
            }
            if !how.is_empty() {
                m.insert("found_by".into(), json!(how));
            }
        }
        Ok(e)
    }

    /// An event's own words: its title, place and the family's note.
    fn event_words(&self, o: &crate::due::Occurrence) -> Result<Vec<String>> {
        let mut text = format!(
            "{} {}",
            o.title.as_deref().unwrap_or(""),
            o.place.as_deref().unwrap_or("")
        );
        if let Some(note) = self
            .row("event", &o.event)?
            .and_then(|r| r.get("note").as_text().map(str::to_owned))
        {
            text.push(' ');
            text.push_str(&note);
        }
        Ok(text_words(&text))
    }

    /// A subject's events with an occurrence between two days: tagged for it, or named in their words. Each with
    /// how it was found.
    pub(crate) fn events_for(
        &self,
        s: &Subject,
        from: FullDate,
        to: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Vec<(crate::due::Occurrence, String)>> {
        let tagged_for = |id: &RowId| -> Result<BTreeSet<RowId>> {
            let rows = self.query_rows(r#"SELECT "event" FROM "event_for" WHERE "entity" = ?1 AND "gone" IS NOT 1 LIMIT 2000"#, &[Value::from(id)])?;
            Ok(rows
                .iter()
                .filter_map(|r| r.first().and_then(row_id_of))
                .collect())
        };
        let tagged = tagged_for(&s.id)?;
        let mut out = Vec::new();
        for o in events.between(from, to)? {
            let words = self.event_words(&o)?;
            let named = self.words_name(s, &words);
            let is_tagged = tagged.contains(&o.event);
            if is_tagged || named.is_some() {
                out.push((o, found_by(is_tagged, named.as_deref())));
            }
            if out.len() >= crate::due::MAX_EVENTS {
                break;
            }
        }
        Ok(out)
    }

    /// A subject's open to-dos: tagged about it or for it, named in their title or note, or timed from one of its
    /// events. Each with how it was found.
    pub(crate) fn todos_for(
        &self,
        s: &Subject,
        today: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Vec<(DueTodo, String)>> {
        let mut out = Vec::new();
        for d in self
            .due_on(today, events)?
            .into_values()
            .filter(|d| d.open && !d.done && !d.about_gone)
        {
            let row = self.row("todo", &d.id)?;
            let note = row
                .as_ref()
                .and_then(|r| r.get("note").as_text().map(str::to_owned))
                .unwrap_or_default();
            let words = text_words(&format!("{} {note}", d.title));
            let how = if d.about.contains(&s.id) || d.who.as_ref() == Some(&s.id) {
                Some(found_by(true, None))
            } else if let Some(n) = self.words_name(s, &words) {
                Some(found_by(false, Some(&n)))
            } else {
                // Timed from an event that is the subject's: the present before Theo's birthday is about Theo.
                let event = row.as_ref().and_then(|r| {
                    r.get("before_event")
                        .as_text()
                        .and_then(|t| RowId::parse(t).ok())
                });
                match event.and_then(|e| self.row("event", &e).ok().flatten()) {
                    Some(ev) => {
                        let title = ev.get("title").as_text().unwrap_or("").to_owned();
                        let tagged = !self
                            .query_rows(r#"SELECT 1 FROM "event_for" WHERE "event" = ?1 AND "entity" = ?2 AND "gone" IS NOT 1"#, &[Value::text(&ev.id), Value::from(&s.id)])?
                            .is_empty();
                        let named = self.words_name(s, &text_words(&title));
                        (tagged || named.is_some())
                            .then(|| format!("timed from {title:?}, which is {}'s", s.name))
                    }
                    None => None,
                }
            };
            if let Some(how) = how {
                out.push((d, how));
            }
        }
        let mut list: Vec<DueTodo> = out.iter().map(|(d, _)| d.clone()).collect();
        crate::due::sort_due(&mut list);
        let mut sorted = Vec::new();
        for d in list {
            if let Some(i) = out.iter().position(|(x, _)| x.id == d.id) {
                sorted.push(out.swap_remove(i));
            }
        }
        Ok(sorted)
    }

    /// Events whose words hold every one of `words` (a search that names no one: "dentist", "book fair").
    fn events_with_words(
        &self,
        words: &[String],
        from: FullDate,
        to: FullDate,
        events: &dyn Occurrences,
    ) -> Result<Vec<crate::due::Occurrence>> {
        let mut out = Vec::new();
        for o in events.between(from, to)? {
            let w = self.event_words(&o)?;
            if words.iter().all(|q| w.iter().any(|x| loose_word(q, x))) {
                out.push(o);
                if out.len() >= 30 {
                    break;
                }
            }
        }
        Ok(out)
    }

    /// The `search` lookup: the calendar (the past month and the next three), the open to-dos, the notes and the
    /// home's names, for words. Says what it searched.
    fn lookup_search(
        &self,
        args: &Json,
        today: FullDate,
        events: &dyn Occurrences,
        unresolved: &mut BTreeSet<RowId>,
    ) -> Result<Answer> {
        let Some(q) = loose_arg(args, &["words", "query", "text", "what", "name"], true) else {
            return Ok(Answer::note("give some words to search for"));
        };
        // The words as the model gave them; which ones to give (and other words for the same thing) is the model's.
        let words: Vec<String> = search_words(&q)
            .into_iter()
            .filter(|w| w.chars().count() >= 2)
            .collect();
        if words.is_empty() {
            return Ok(Answer::note("give some words to search for"));
        }
        let from = rounds::add_days(today, -30).unwrap_or(today);
        let to = rounds::add_days(today, 370).unwrap_or(today);
        // A word that names someone stands for all their events and to-dos; the others narrow them.
        let filters = self.keyword_subjects(&words)?;
        let mut rest = filters.rest;
        let mut subject = filters
            .subject
            .as_ref()
            .map(|f| self.subject(f))
            .transpose()?;
        let mut candidates: Vec<(crate::due::Occurrence, String, Vec<String>)> = match &subject {
            Some(s) => self
                .events_for(s, from, to, events)?
                .into_iter()
                .map(|(o, how)| {
                    let w = self.event_words(&o).unwrap_or_default();
                    (o, how, w)
                })
                .collect(),
            None => Vec::new(),
        };
        // Nobody named, or the one named has no events: every word is a plain word over the whole calendar ("Bright
        // Smiles" in a place, where the provider's whole name never appears).
        if candidates.is_empty() {
            subject = subject.filter(|_| false);
            rest = words.clone();
            candidates = events
                .between(from, to)?
                .into_iter()
                .map(|o| {
                    let w = self.event_words(&o).unwrap_or_default();
                    (o, "its words".to_owned(), w)
                })
                .collect();
        }
        let alternatives: Vec<String> = rest;
        // Every word first; failing that, any one of them.
        let has = |text: &[String], need_all: bool| {
            let hit = |q: &String| text.iter().any(|x| loose_word(q, x));
            alternatives.is_empty()
                || if need_all {
                    alternatives.iter().all(hit)
                } else {
                    alternatives.iter().any(hit)
                }
        };
        let mut found_events: Vec<(crate::due::Occurrence, String)> = candidates
            .iter()
            .filter(|(_, _, w)| has(w, true))
            .map(|(o, h, _)| (o.clone(), h.clone()))
            .collect();
        if found_events.is_empty() {
            found_events = candidates
                .iter()
                .filter(|(_, _, w)| has(w, false))
                .map(|(o, h, _)| (o.clone(), h.clone()))
                .collect();
        }
        // Someone named, and nothing of theirs with those words: all of theirs, rather than nothing.
        let mut narrowed = true;
        if found_events.is_empty() && subject.is_some() {
            found_events = candidates
                .iter()
                .map(|(o, h, _)| (o.clone(), h.clone()))
                .collect();
            narrowed = false;
        }
        found_events.truncate(30);
        let todo_words = |d: &DueTodo| text_words(&d.title);
        let todo_pool: Vec<DueTodo> = match &subject {
            Some(s) => self
                .todos_for(s, today, events)?
                .into_iter()
                .map(|(d, _)| d)
                .collect(),
            None => self
                .due_on(today, events)?
                .into_values()
                .filter(|d| d.open && !d.done && !d.about_gone)
                .collect(),
        };
        let mut todos: Vec<DueTodo> = todo_pool
            .iter()
            .filter(|d| has(&todo_words(d), true))
            .cloned()
            .collect();
        if todos.is_empty() {
            todos = todo_pool
                .iter()
                .filter(|d| has(&todo_words(d), false))
                .cloned()
                .collect();
        }
        let mut notes = Vec::new();
        for r in self.shown_notes()? {
            let text = r.get(2).and_then(Value::as_text).unwrap_or("").to_owned();
            let w = text_words(&text);
            if words.iter().all(|q| w.iter().any(|x| loose_word(q, x))) {
                let about = r
                    .first()
                    .and_then(row_id_of)
                    .map(|e| self.entity_name(&e))
                    .transpose()?
                    .flatten()
                    .unwrap_or_default();
                notes.push(json!({ "about": about, "on": r.get(1).and_then(Value::as_text), "text": text.chars().take(200).collect::<String>() }));
                if notes.len() >= 6 {
                    break;
                }
            }
        }
        let mut items = Vec::new();
        for (o, how) in &found_events {
            let mut e = self.event_answer(o, how)?;
            let who = self.event_for_names(&o.event)?;
            if let (Json::Object(m), false) = (&mut e, who.is_empty()) {
                m.insert("for".into(), json!(who));
            }
            items.push(e);
        }
        let t = todos
            .iter()
            .take(10)
            .map(|d| due_json(self, d))
            .collect::<Result<Vec<_>>>()?;
        let mut list_items = Vec::new();
        let lists_on = !self.app_switched_off(App::Lists.key())?;
        let lists = if lists_on { self.lists()? } else { Vec::new() };
        for l in lists {
            let Some(view) = self.list(&l.id)? else {
                continue;
            };
            let list_words = text_words(&view.name);
            for item in &view.to_get {
                let mut w = text_words(&item.text);
                w.extend(list_words.iter().cloned());
                if words.iter().all(|q| w.iter().any(|x| loose_word(q, x))) {
                    list_items.push(json!({ "list": view.name, "item": item.text }));
                    if list_items.len() >= 10 {
                        break;
                    }
                }
            }
            if list_items.len() >= 10 {
                break;
            }
        }
        let mut searched = format!(
            "the calendar from {} through {}, the open to-dos{}",
            from.to_text(),
            to.to_text(),
            if lists_on {
                ", the notes and the shared lists"
            } else {
                " and the notes"
            }
        );
        if !narrowed {
            if let Some(s) = &subject {
                searched.push_str(&format!(
                    "; none of {}'s events have those words, so these are all of them",
                    s.name
                ));
            }
        }
        let mut result =
            json!({ "events": items, "todos": t, "notes": notes, "searched": searched });
        if !list_items.is_empty() {
            result["list_items"] = Json::Array(list_items.clone());
        }
        let mut truncated = false;
        if !filters.choices.is_empty() && !self.hides_private()? {
            let (choices, more) = self.household_choices(&filters.choices, unresolved)?;
            truncated = more;
            result["choices"] = choices;
            result["clarify"] = json!("Several household records match. A task or event for one does not identify which one was meant. Ask which one before choosing a record.");
        } else if items.is_empty() && t.is_empty() && notes.is_empty() && list_items.is_empty() {
            result["note"] = json!("nothing holds these words; try other words for the same thing, or say it isn't there and where you looked");
        }
        let matched = if list_items.is_empty() {
            format!(
                "{q} → {} events, {} to-dos, {} notes",
                items.len(),
                t.len(),
                notes.len()
            )
        } else {
            format!(
                "{q} → {} events, {} to-dos, {} notes, {} list items",
                items.len(),
                t.len(),
                notes.len(),
                list_items.len()
            )
        };
        Ok(Answer {
            matched: Some(matched),
            result,
            truncated,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lookup_is_described_once_and_briefly() {
        let mut names = BTreeSet::new();
        for l in LOOKUPS {
            assert!(names.insert(l.name), "{} twice", l.name);
            assert!(l.description.len() <= 320, "{}", l.name);
            assert!(l.args.iter().all(|a| a.description.len() <= 120));
        }
        assert_eq!(names.len(), 8);
        assert!(
            names.contains("whats_on") && !names.contains("events_between"),
            "the day tool is what the model is given"
        );
    }

    #[test]
    fn loose_days_and_args() {
        let today = FullDate::parse("2026-11-25").unwrap(); // a Wednesday
        let d = |s: &str| FullDate::parse(s).unwrap();
        // A weekday's name: the next from today on; "next" the one after.
        assert_eq!(
            loose_days("friday", today),
            Some((d("2026-11-27"), d("2026-11-27")))
        );
        assert_eq!(loose_days("Wednesday", today), Some((today, today)));
        assert_eq!(
            loose_days("tuesday", today),
            Some((d("2026-12-01"), d("2026-12-01")))
        );
        assert_eq!(
            loose_days("monday", today),
            Some((d("2026-11-30"), d("2026-11-30")))
        );
        assert_eq!(
            loose_days("next friday", today),
            Some((d("2026-12-04"), d("2026-12-04")))
        );
        assert_eq!(
            loose_days("this weekend", today),
            Some((d("2026-11-28"), d("2026-11-29")))
        );
        assert_eq!(
            loose_days("Next Week", today),
            Some((d("2026-11-30"), d("2026-12-06")))
        );
        assert_eq!(
            loose_days("2026-12-02T10:00", today),
            Some((d("2026-12-02"), d("2026-12-02")))
        );
        assert_eq!(loose_days("whenever", today), None);
        assert_eq!(
            loose_arg(&json!("Biscuit"), &["name"], true).as_deref(),
            Some("Biscuit")
        );
        assert_eq!(
            loose_arg(&json!({"entity": "Biscuit"}), &["name", "entity"], true).as_deref(),
            Some("Biscuit")
        );
        assert_eq!(
            loose_arg(&json!({"pet": "Biscuit"}), &["name"], true).as_deref(),
            Some("Biscuit")
        );
        assert_eq!(
            loose_arg(&json!({"pet": "Biscuit"}), &["name"], false),
            None
        );
        assert_eq!(loose_arg(&json!({"name": "  "}), &["name"], true), None);
        assert_eq!(loose_arg(&json!(null), &["name"], true), None);
        assert!(
            loose_arg(&json!({"name": "é".repeat(1000)}), &["name"], true)
                .unwrap()
                .len()
                <= MAX_ARG
        );
        // Whole words only: other forms of a word are the model's to pass.
        assert!(loose_word("groomer", "groomer"));
        assert!(!loose_word("grooming", "groomer"));
    }

    #[test]
    fn every_whole_date_gets_its_weekday_beside_it() {
        assert_eq!(
            weekday(FullDate::parse("2026-11-28").unwrap()),
            Some("Saturday")
        );
        assert_eq!(
            weekday(FullDate::parse("2026-11-24").unwrap()),
            Some("Tuesday")
        );
        let mut v = json!({ "day": "2026-11-28", "due": "the week of 2026-11-23", "events": [{ "on": "2026-10-03", "time": "09:00" }], "title": "2026-11-28 x" });
        with_weekdays(&mut v);
        assert_eq!(v["day_weekday"], "Saturday");
        assert_eq!(v["events"][0]["on_weekday"], "Saturday");
        assert_eq!(v["day"], "2026-11-28", "what was there stays");
        assert!(
            v.get("due_weekday").is_none() && v.get("title_weekday").is_none(),
            "only whole dates"
        );
    }

    #[test]
    fn answers_are_cut_to_fit() {
        let big = Answer {
            matched: Some("x".into()),
            result: json!({ "items": (0..500).map(|i| format!("item {i}")).collect::<Vec<_>>(), "text": "y".repeat(5000) }),
            truncated: false,
        };
        let a = fit(big);
        assert!(a.to_text().len() <= MAX_ANSWER);
        assert!(a.truncated);
        let nested = Answer {
            matched: None,
            result: json!([[["z".repeat(3000)]]]),
            truncated: false,
        };
        assert!(fit(nested).to_text().len() <= MAX_ANSWER);
        // Normal notes stay intact while excess list items are dropped first.
        let note_text = "Refill blood pressure prescription at Pinecrest Pharmacy before Dec 5.";
        let with_many_events = Answer {
            matched: Some("Grandma Mei".into()),
            result: json!({
                "notes": [{ "on": "2026-11-15", "text": note_text }],
                "events": (0..40).map(|i| json!({"title": format!("Event number {i}"), "day": "2026-12-01", "time": "10:00", "ends": "11:00", "place": "Community Center"})).collect::<Vec<_>>(),
            }),
            truncated: false,
        };
        let fitted = fit(with_many_events);
        assert!(fitted.to_text().len() <= MAX_ANSWER);
        assert_eq!(fitted.result["notes"][0]["text"], note_text);
        assert_eq!(masked("123456789"), "••••6789");
        assert_eq!(masked("4471"), "••••");
        assert_eq!(masked("12"), "••••");
    }

    #[test]
    fn fitting_a_page_cannot_turn_a_recorded_link_into_an_empty_list() {
        let details = (0..20)
            .map(|i| (format!("Detail {i}"), json!("x".repeat(180))))
            .collect::<Map<_, _>>();
        for (key, link) in [
            ("providers", "Paws & Claws (vet)"),
            ("looks_after", "Biscuit (vet)"),
        ] {
            let answer = fit(Answer {
                matched: None,
                result: json!({(key): [link], "details":details}),
                truncated: false,
            });
            assert!(answer.truncated);
            assert!(answer.to_text().len() <= MAX_ANSWER);
            assert_eq!(answer.result[key], json!([link]));
        }
    }

    #[test]
    fn long_calendar_invites_yield_to_events_and_complete_notes() {
        let mut events: Vec<_> = (0..10)
            .map(|i| json!({"title": format!("Event {i}"), "notes": "会議".repeat(95), "notes_more": true}))
            .collect();
        let short = "Bring a signed form and the original receipt to the front desk.";
        events.push(json!({"title": "Pick up", "notes": short}));
        let answer = fit(Answer {
            matched: None,
            result: json!({"events": events}),
            truncated: false,
        });
        assert!(answer.to_text().len() <= MAX_ANSWER);
        assert_eq!(answer.result["events"][10]["notes"], short);
        assert_eq!(answer.result["events"][0]["notes_more"], true);
        assert!(answer.truncated);
    }

    /// A household that tags nothing, as most do: names only in titles, places and notes.
    mod untagged {
        use super::*;
        use crate::calendar::NewEvent;
        use crate::home::NewEntity;
        use crate::save::{SaveOptions, Who};
        use crate::store::{Store, StoreOptions};
        use crate::todos::{NewTodo, Timing};
        use crate::StoredEvents;
        use homefellow_protocol::{EventStart, EventTime};

        struct Home {
            _dir: tempfile::TempDir,
            store: Store,
        }

        fn day(s: &str) -> FullDate {
            FullDate::parse(s).unwrap()
        }

        fn home() -> Home {
            let dir = tempfile::tempdir().unwrap();
            let mut s = Store::open(dir.path().join("h.sqlite"), StoreOptions::default()).unwrap();
            let o = SaveOptions::default();
            let by = RowId::random();
            let add = |s: &mut Store, v: Json| {
                s.add_entity(&by, &serde_json::from_value::<NewEntity>(v).unwrap(), &o)
                    .unwrap()
                    .id
            };
            let nora = add(
                &mut s,
                json!({"name": "Nora", "fields": {"type": "person", "role": "child"}}),
            );
            let theo = add(
                &mut s,
                json!({"name": "Theo", "fields": {"type": "person", "role": "child"}}),
            );
            let biscuit = add(
                &mut s,
                json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}),
            );
            let paws = add(
                &mut s,
                json!({"name": "Paws & Claws", "fields": {"type": "provider", "does": "vet"}}),
            );
            let smiles = add(
                &mut s,
                json!({"name": "Bright Smiles", "fields": {"type": "provider", "does": "dentist"}}),
            );
            s.add_use(&by, Some(&biscuit), &paws, "vet", &o).unwrap();
            s.add_use(&by, Some(&nora), &smiles, "dentist", &o).unwrap();
            s.add_use(&by, Some(&theo), &smiles, "dentist", &o).unwrap();
            let mut event = |title: &str, starts: &str, ends: &str| {
                let time = EventTime {
                    starts: Some(EventStart::parse(starts).unwrap()),
                    ends: Some(EventStart::parse(ends).unwrap()),
                    all_day: Some(!starts.contains('T')),
                    time_zone: Some("America/Chicago".into()),
                    repeats: None,
                };
                s.add_event(
                    Who::person(by.clone()),
                    &NewEvent {
                        title: title.into(),
                        time,
                        place: None,
                    },
                    &o,
                )
                .unwrap()
                .event
            };
            let cleaning = event(
                "Nora dentist cleaning",
                "2026-12-02T15:30",
                "2026-12-02T16:30",
            );
            event(
                "Biscuit vet checkup",
                "2026-11-30T09:30",
                "2026-11-30T10:00",
            );
            event("Noralee sleepover", "2026-12-05T18:00", "2026-12-05T21:00");
            event("Book fair", "2026-11-25T15:00", "2026-11-25T17:00");
            let birthday = event("Theo's birthday", "2026-12-10", "2026-12-11");
            s.set_event_note(
                &by,
                &cleaning,
                Some("Bring insurance card. Ask about sealants."),
                &o,
            )
            .unwrap();
            s.add_todo(
                &by,
                &NewTodo {
                    title: "Buy Theo's present".into(),
                    timing: Timing::BeforeEvent {
                        event: birthday.clone(),
                        occurrence: None,
                        days_before: 1,
                    },
                    ..Default::default()
                },
                &o,
            )
            .unwrap();
            s.add_todo(
                &by,
                &NewTodo {
                    title: "Order the cake".into(),
                    timing: Timing::BeforeEvent {
                        event: birthday,
                        occurrence: None,
                        days_before: 2,
                    },
                    ..Default::default()
                },
                &o,
            )
            .unwrap();
            s.add_todo(
                &by,
                &NewTodo {
                    title: "Return Noralee's jacket".into(),
                    ..Default::default()
                },
                &o,
            )
            .unwrap();
            Home {
                _dir: dir,
                store: s,
            }
        }

        const TODAY: &str = "2026-11-24";

        fn ask(h: &Home, name: &str, args: Json) -> Answer {
            h.store
                .lookup(name, &args, day(TODAY), &StoredEvents(&h.store))
                .unwrap()
        }

        fn titles(a: &Answer, list: &str) -> Vec<String> {
            a.result[list]
                .as_array()
                .map(|v| {
                    v.iter()
                        .map(|e| e["title"].as_str().unwrap_or("").to_owned())
                        .collect()
                })
                .unwrap_or_default()
        }

        #[test]
        fn whats_on_gives_a_days_events_and_the_to_dos_due_then() {
            let h = home();
            let tomorrow = ask(&h, "whats_on", json!({"when": "tomorrow"}));
            assert_eq!(titles(&tomorrow, "events"), ["Book fair"]);
            assert_eq!(tomorrow.result["days"], "Wednesday 2026-11-25");
            // The present is due the day before Theo's birthday: on December 9, with his birthday's week.
            let week = ask(&h, "whats_on", json!({"when": "2026-12-09"}));
            assert_eq!(titles(&week, "todos_due"), ["Buy Theo's present"]);
            // Someone's: by name.
            let nora = ask(&h, "whats_on", json!({"when": "next week", "who": "Nora"}));
            assert_eq!(titles(&nora, "events"), ["Nora dentist cleaning"]);
            // Nothing then: said plainly.
            let empty = ask(&h, "whats_on", json!({"when": "2026-11-26"}));
            assert!(empty.result["note"]
                .as_str()
                .unwrap()
                .starts_with("nothing on the calendar"));
            // A weekday by name; words it can't read get a note naming what it takes.
            assert_eq!(
                ask(&h, "whats_on", json!({"when": "monday"})).result["days"],
                "Monday 2026-11-30"
            );
            assert!(
                ask(&h, "whats_on", json!({"when": "soonish"})).result["note"]
                    .as_str()
                    .unwrap()
                    .contains("a weekday")
            );
        }
        #[test]
        fn someones_events_by_name_in_the_title_and_never_inside_another_word() {
            let h = home();
            let a = ask(
                &h,
                "events_between",
                json!({"from": "2026-11-23", "to": "2026-12-20", "about": "Nora"}),
            );
            assert_eq!(
                titles(&a, "events"),
                ["Nora dentist cleaning"],
                "not Noralee's sleepover"
            );
            assert_eq!(a.result["events"][0]["found_by"], "its words name Nora");
            let theo = ask(
                &h,
                "events_between",
                json!({"from": "2026-11-23", "to": "2026-12-20", "about": "Theo"}),
            );
            assert_eq!(titles(&theo, "events"), ["Theo's birthday"]);
        }

        #[test]
        fn provider_links_belong_to_the_named_subject() {
            let mut h = home();
            h.store
                .add_entity(
                    &RowId::random(),
                    &serde_json::from_value(json!({
                        "name": "Pepper", "fields": {"type": "animal", "kind": "dog"}
                    }))
                    .unwrap(),
                    &SaveOptions::default(),
                )
                .unwrap();
            let linked = ask(&h, "entity_page", json!({"name":"Biscuit"}));
            assert!(linked.result["providers"][0]
                .as_str()
                .unwrap()
                .contains("Paws & Claws"));
            let args = json!({"name": "Pepper"});
            let other = ask(&h, "entity_page", args.clone());
            assert!(!other.truncated);
            assert_eq!(
                other.result["provider_links"],
                "No provider is linked to this record."
            );
            assert!(other.result.get("providers").is_none());
            assert!(linked.result.get("provider_links").is_none());
            let outside = h
                .store
                .lookup_without_private("entity_page", &args, day(TODAY), &StoredEvents(&h.store))
                .unwrap();
            assert_eq!(
                outside.result["provider_links"],
                other.result["provider_links"]
            );
            assert!(outside.result.get("providers").is_none());
        }

        #[test]
        fn a_providers_events_are_those_naming_it() {
            let h = home();
            // "Nora dentist cleaning" never names Bright Smiles: without word lists for trades it isn't theirs, and
            // the search for the provider's name says what it searched; the model searches "dentist" instead.
            let a = ask(&h, "search", json!({"words": "Bright Smiles"}));
            assert!(titles(&a, "events").is_empty(), "{}", a.result);
            assert!(a.result["searched"]
                .as_str()
                .unwrap()
                .contains("the calendar from"));
            let a = ask(&h, "search", json!({"words": "dentist"}));
            assert_eq!(titles(&a, "events"), ["Nora dentist cleaning"]);
            // No word lists for a trade: "the vet" is found by the words the model gives search.
            let vet = ask(&h, "search", json!({"words": "Biscuit vet"}));
            assert_eq!(titles(&vet, "events"), ["Biscuit vet checkup"]);
        }

        #[test]
        fn nothing_in_the_days_asked_means_a_wider_look_that_says_where_it_looked() {
            let h = home();
            // Asked about today only: the checkup is days away, and is found by looking wider.
            let a = ask(
                &h,
                "events_between",
                json!({"from": "today", "about": "Biscuit"}),
            );
            assert_eq!(titles(&a, "events"), ["Biscuit vet checkup"]);
            assert!(
                a.result["note"]
                    .as_str()
                    .unwrap()
                    .contains("nothing for Biscuit from 2026-11-24 to 2026-11-24"),
                "{}",
                a.result
            );
            // Nothing at all: it says what it searched.
            let none = ask(
                &h,
                "events_between",
                json!({"from": "today", "about": "zebra"}),
            );
            assert_eq!(none.result["note"], "nothing for \"zebra\" from 2026-10-25 through 2027-02-24, tagged for them or named in their title, place or note; try search with other words for it");
            // Words that name no one: events holding them.
            let fair = ask(
                &h,
                "events_between",
                json!({"from": "2026-11-23", "to": "2026-12-20", "about": "book fair"}),
            );
            assert_eq!(titles(&fair, "events"), ["Book fair"]);
        }

        #[test]
        fn a_todo_timed_from_someones_event_is_theirs() {
            let h = home();
            let a = ask(&h, "todos", json!({"about": "Theo"}));
            let t = titles(&a, "todos");
            assert!(t.contains(&"Buy Theo's present".to_owned()), "{t:?}");
            assert!(
                t.contains(&"Order the cake".to_owned()),
                "timed from Theo's birthday: {t:?}"
            );
            assert!(!t.contains(&"Return Noralee's jacket".to_owned()));
            let nora = ask(&h, "todos", json!({"about": "Nora"}));
            assert!(titles(&nora, "todos").is_empty(), "Noralee isn't Nora");
            assert!(nora.result["note"]
                .as_str()
                .unwrap()
                .contains("no open to-dos for Nora"));
        }

        #[test]
        fn a_page_and_a_search_find_what_tags_would_have() {
            let h = home();
            let page = ask(&h, "entity_page", json!({"name": "Nora"}));
            assert_eq!(titles(&page, "events"), ["Nora dentist cleaning"]);
            let found = ask(
                &h,
                "search",
                json!({"words": "dentist appointment for Nora"}),
            );
            assert_eq!(
                titles(&found, "events"),
                ["Nora dentist cleaning"],
                "{}",
                found.result
            );
            assert!(found.result["searched"]
                .as_str()
                .unwrap()
                .contains("the calendar from 2026-10-25 through"));
            let card = ask(&h, "search", json!({"words": "insurance card"}));
            assert_eq!(
                titles(&card, "events"),
                ["Nora dentist cleaning"],
                "a note's words count"
            );
            assert_eq!(
                card.result["events"][0]["note"], "Bring insurance card. Ask about sealants.",
                "and the note is given"
            );
            let nora = ask(
                &h,
                "events_between",
                json!({"from": "2026-11-23", "to": "2026-12-20", "about": "Nora"}),
            );
            assert_eq!(
                nora.result["events"][0]["note"],
                "Bring insurance card. Ask about sealants."
            );
            // Several words, some not in the title: those matching any of them, when none matches all.
            let found = ask(&h, "search", json!({"words": "veterinarian vet checkup"}));
            assert_eq!(titles(&found, "events"), ["Biscuit vet checkup"]);
        }

        #[test]
        fn names_match_as_whole_words() {
            let w = |s: &str| text_words(s);
            assert!(names_in(&w("Nora dentist cleaning"), &w("Nora")));
            assert!(!names_in(&w("Noralee sleepover"), &w("Nora")));
            assert!(!names_in(&w("Elnora's recital"), &w("Nora")));
            assert!(names_in(&w("Theo's birthday"), &w("Theo")));
            assert!(names_in(
                &w("Pick up from Paws & Claws"),
                &w("Paws & Claws")
            ));
            assert!(!names_in(&w("Theodore's party"), &w("Theo")));
        }

        #[test]
        fn lookups_for_outside_the_household_leave_out_what_is_private() {
            let mut h = home();
            let (o, by) = (SaveOptions::default(), RowId::random());
            let biscuit = h.store.find("Biscuit", 1).unwrap()[0].id.clone();
            let party = h
                .store
                .add_todo(
                    &by,
                    &NewTodo {
                        title: "Plan Biscuit's surprise party".into(),
                        ..Default::default()
                    },
                    &o,
                )
                .unwrap()
                .id;
            let note = h
                .store
                .add_note(
                    &by,
                    &biscuit,
                    day("2026-11-20"),
                    "Surprise party gift hidden in the garage",
                    &o,
                )
                .unwrap()
                .id;
            for (table, id) in [("todo", &party), ("note", &note)] {
                h.store
                    .set_private(&Who::person(by.clone()), table, id, true, &o)
                    .unwrap();
            }
            let outside = |name: &str, args: Json| {
                h.store
                    .lookup_without_private(name, &args, day(TODAY), &StoredEvents(&h.store))
                    .unwrap()
                    .to_text()
            };
            let inside = |name: &str, args: Json| ask(&h, name, args).to_text();
            for (name, args) in [
                ("todos", json!({})),
                ("search", json!({"words": "surprise party"})),
                ("entity_page", json!({"name": "Biscuit"})),
                ("last_done", json!({"what": "surprise party"})),
            ] {
                // The question's own words come back in `matched`; the private things' other words don't.
                let private = |t: &str| t.contains("Plan Biscuit") || t.contains("garage");
                let all = inside(name, args.clone());
                assert!(private(&all), "{name}: the household sees it: {all}");
                let shared = outside(name, args.clone());
                assert!(!private(&shared), "{name}: {shared}");
                // The switch is put back: the household's own lookups still see everything.
                assert_eq!(inside(name, args), all, "{name}");
            }
            assert!(outside("todos", json!({})).contains("Return Noralee's jacket"));
        }

        #[test]
        fn lists_and_chores_lookups_respect_privacy() {
            let mut h = home();
            let o = SaveOptions::default();
            let who = Who::person(RowId::random());
            let nora = h.store.find("Nora", 1).unwrap()[0].id.clone();
            let groc = crate::family_lists::groceries_id();
            h.store
                .add_list_items(&who, &groc, &["Oat milk".into(), "Apples".into()], &o)
                .unwrap();
            let secret_list = h
                .store
                .add_list(&who, "Holiday Gifts", None, &o)
                .unwrap()
                .id;
            h.store
                .set_private(&who, "list", &secret_list, true, &o)
                .unwrap();
            h.store
                .add_list_items(&who, &secret_list, &["Lego train set".into()], &o)
                .unwrap();
            h.store
                .add_chore(
                    &who,
                    &crate::chores::NewChore {
                        title: "Feed Biscuit".into(),
                        icon: None,
                        days: 127,
                        stars: 1,
                        for_whom: vec![nora],
                    },
                    &o,
                )
                .unwrap();

            let all_lists = ask(&h, "lists", json!({})).to_text();
            assert!(all_lists.contains("Groceries") && all_lists.contains("Oat milk"));
            assert!(all_lists.contains("Holiday Gifts"));

            let one = ask(&h, "lists", json!({"list": "Groceries"})).to_text();
            assert!(one.contains("Apples") && one.contains("Oat milk"));

            let search_list = ask(&h, "search", json!({"words": "Oat milk"})).to_text();
            assert!(search_list.contains("Oat milk") && search_list.contains("Groceries"));

            let todos_child = ask(&h, "todos", json!({"about": "Nora"})).to_text();
            assert!(todos_child.contains("Feed Biscuit"));

            // Private list hidden on Family Screen / lookup_without_private
            let screen_lists = h
                .store
                .lookup_without_private("lists", &json!({}), day(TODAY), &StoredEvents(&h.store))
                .unwrap()
                .to_text();
            assert!(screen_lists.contains("Groceries"));
            assert!(!screen_lists.contains("Holiday Gifts"));
            let screen_search = h
                .store
                .lookup_without_private(
                    "search",
                    &json!({"words": "Lego train"}),
                    day(TODAY),
                    &StoredEvents(&h.store),
                )
                .unwrap()
                .to_text();
            assert!(
                !screen_search.contains("Lego train set")
                    && !screen_search.contains("Holiday Gifts")
            );
        }

        #[test]
        fn whats_on_supports_multi_who_kids_everyone_and_unmatched() {
            let mut h = home();
            let o = SaveOptions::default();
            let who = Who::person(RowId::random());
            let nora = h.store.find("Nora", 1).unwrap()[0].id.clone();
            h.store
                .add_chore(
                    &who,
                    &crate::chores::NewChore {
                        title: "Feed Biscuit".into(),
                        icon: None,
                        days: 127,
                        stars: 1,
                        for_whom: vec![nora],
                    },
                    &o,
                )
                .unwrap();

            // Comma-separated names union events across both people without silently emptying events
            let both = ask(
                &h,
                "whats_on",
                json!({"when": "this week", "who": "Nora, Sam"}),
            );
            let evs = both.result["events"].as_array().unwrap();
            assert!(!evs.is_empty(), "multi-who should union events: {both:?}");

            // "kids" resolves to child household members (includes Nora's chore today)
            let kids = ask(&h, "whats_on", json!({"when": "today", "who": "kids"}));
            let chores = kids.result["chores_today"].as_array().unwrap();
            assert_eq!(chores.len(), 1);
            assert_eq!(chores[0]["child"], "Nora");
            assert_eq!(chores[0]["title"], "Feed Biscuit");

            // "everyone" behaves as unfiltered
            let everyone = ask(
                &h,
                "whats_on",
                json!({"when": "tomorrow", "who": "everyone"}),
            );
            let unfiltered = ask(&h, "whats_on", json!({"when": "tomorrow"}));
            assert_eq!(everyone.result["events"], unfiltered.result["events"]);

            // Unmatched who does not silently leak unrelated chores and hints to omit who
            let unknown = ask(
                &h,
                "whats_on",
                json!({"when": "today", "who": "nonexistent_group_xyz"}),
            );
            assert!(unknown.result.get("chores_today").is_none());
            assert!(unknown.result["note"]
                .as_str()
                .unwrap_or("")
                .contains("omit who"));

            // todos(about=...) also resolves multi-name and "kids" consistently with whats_on
            let todos_kids = ask(&h, "todos", json!({"about": "kids"}));
            assert_eq!(
                todos_kids.result["chores_today"].as_array().unwrap().len(),
                1
            );
            let todos_multi = ask(&h, "todos", json!({"about": "Nora, Biscuit"}));
            assert!(todos_multi
                .matched
                .as_deref()
                .unwrap_or("")
                .contains("Nora, Biscuit"));
            assert_eq!(
                todos_multi.result["chores_today"].as_array().unwrap().len(),
                1
            );
        }

        #[test]
        fn parents_is_a_relationship_the_family_names_and_adults_stay_a_role() {
            let mut h = home();
            let o = SaveOptions::default();
            let by = RowId::random();
            let mut add = |v: Json| {
                h.store
                    .add_entity(&by, &serde_json::from_value::<NewEntity>(v).unwrap(), &o)
                    .unwrap()
                    .id
            };
            let rose = add(
                json!({"name":"Grandma Rose","fields":{"type":"person","role":"adult","lives_here":false}}),
            );
            add(json!({"name":"Ana","fields":{"type":"person","role":"adult"}}));
            let task = crate::todos::NewTodo {
                title: "Return books".into(),
                who: Some(rose),
                timing: crate::todos::Timing::On { due: day(TODAY) },
                ..Default::default()
            };
            h.store.add_todo(&by, &task, &o).unwrap();
            for who in ["parents", "the parents", "Parents"] {
                for (tool, args) in [
                    ("whats_on", json!({"when":"today","who":who})),
                    ("todos", json!({"about":who})),
                ] {
                    let a = ask(&h, tool, args);
                    let text = a.to_text();
                    assert!(!text.contains("Return books"), "{tool} {who}: {text}");
                    let note = a.result["note"].as_str().unwrap();
                    assert!(note.contains("which people they mean"), "{note}");
                    // Keep the filter: never suggest dropping it.
                    assert!(!note.contains("omit"), "{note}");
                    assert_eq!(a.result.as_object().unwrap().len(), 1, "{text}");
                }
            }
            // Adults are a role, named people are themselves: neither is a parent.
            for who in ["adults", "Grandma Rose"] {
                let a = ask(&h, "whats_on", json!({"when":"today","who":who}));
                assert!(a.to_text().contains("Return books"), "{who}");
            }
        }

        #[test]
        fn evidence_counts_shown_items_and_never_a_clarification() {
            let of = |result: Json| {
                Evidence::of(&Answer {
                    matched: None,
                    result,
                    truncated: false,
                })
            };
            assert_eq!(of(json!({"note":"nothing matches"})).rows, 0);
            let beside = of(json!({"note":"showing first 2 of 30 items","items":["Milk","Eggs"]}));
            assert!(beside.found && beside.rows == 2);
            let clarify = of(
                json!({"note":"Several records match.","choices":[{"name":"Biscuit"},{"name":"Biscuit"}]}),
            );
            assert!(!clarify.found && clarify.rows == 0 && clarify.opens == Opens::Nothing);
            let page = of(json!({"name":"Biscuit","type":"animal"}));
            assert!(page.found && page.rows == 1 && page.opens == Opens::Unsaid);
            assert!(!of(json!({"events":[],"todos_due":[]})).found);
            // Too long even after cutting: replaced whole, so nothing is shown.
            let huge = Answer {
                matched: None,
                result: json!({ "note_on": "2026-11-03", "note": "x".repeat(MAX_ANSWER * 2), "about": "Biscuit" }),
                truncated: false,
            };
            let (kept, replaced) = fit_whole(huge);
            assert!(!replaced && kept.to_text().len() <= MAX_ANSWER);
            let many: Map<String, Json> = (0..200)
                .map(|i| (format!("k{i:03}"), json!("x".repeat(30))))
                .collect();
            let many = Answer {
                matched: None,
                result: Json::Object(many),
                truncated: false,
            };
            let (gone, replaced) = fit_whole(many);
            assert!(replaced && gone.result["note"] == "too long to show");
        }

        #[test]
        fn lists_preview_caps_at_20_and_reports_remaining() {
            let mut h = home();
            let o = SaveOptions::default();
            let who = Who::person(RowId::random());
            let groc = crate::family_lists::groceries_id();
            let items: Vec<String> = (1..=23).map(|i| format!("Item {i:02}")).collect();
            h.store.add_list_items(&who, &groc, &items, &o).unwrap();

            let summary = ask(&h, "lists", json!({}));
            let lists = summary.result["lists"].as_array().unwrap();
            let groc_entry = lists.iter().find(|l| l["name"] == "Groceries").unwrap();
            assert_eq!(groc_entry["to_get"], 23);
            assert_eq!(groc_entry["items"].as_array().unwrap().len(), 20);
            assert_eq!(groc_entry["more"], 3);
            assert!(groc_entry["note"]
                .as_str()
                .unwrap_or("")
                .contains("lists(list=\"Groceries\")"));
        }
    }
}
