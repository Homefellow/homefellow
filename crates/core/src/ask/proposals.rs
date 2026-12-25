//! Ask V1 write proposal engine (ADR 008): domain-grouped write tools that validate against Homefellow's
//! real `Store` schema, pick-lists, and role/privacy rules without mutating SQLite during inference.
//!
//! Confirmed (or auto-applied additive) proposals commit strictly through `Store::save` with
//! `Who { by: Some(person_id), actor: Some("ask") }`, preserving both full provenance and native
//! cross-device `Store::undo_with`.

mod chart;
mod completion;
mod lists;
mod review;
mod selection;

use homefellow_protocol::{EntryId, EventStart, EventTime, FullDate, Length, RowId, Value};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value as Json};

use crate::apps::App;
use crate::calendar::NewEvent;
use crate::contacts::{canonical_tag, card_year, CardYearChange, ContactChange, NewContact};
use crate::due::Occurrences;
use crate::edits::{Done, Field};
use crate::error::{CoreError, Result};
use crate::events::{EventEdit, EventFamily, OwnEventChange};
use crate::home::installation::{
    estimate_words, installation_date, installation_key, legacy_installation,
};
use crate::home::{EntityChange, NewEntity};
use crate::limits::Role;
use crate::lookups::{ArgDesc, LookupDesc};
use crate::occurrences::CalendarEvents;
use crate::rounds;
use crate::save::{SaveOptions, Who};
use crate::store::Store;
use crate::todos::{NewTodo, Timing, TodoChange};

const fn arg(name: &'static str, description: &'static str, required: bool) -> ArgDesc {
    ArgDesc {
        name,
        description,
        required,
    }
}

/// The 5 V1 domain-grouped write tools exposed to Ask alongside read-only `LOOKUPS`.
/// Kept intentionally compact so all 13 read+write schemas fit comfortably inside a 4K on-device context.
pub const WRITE_TOOLS: &[LookupDesc] = &[
    LookupDesc {
        name: "calendar_write",
        description: "Add, update or remove a Homefellow event. Repeating events can only be changed as a whole series.",
        args: &[
            arg("op", "add, update, or remove", true),
            arg("title", "event title (existing title for update/remove)", true),
            arg("starts", "YYYY-MM-DD or YYYY-MM-DDTHH:MM", false),
            arg("ends", "YYYY-MM-DD or YYYY-MM-DDTHH:MM", false),
            arg("match_date", "YYYY-MM-DD of existing occurrence to update/remove when multiple share a title", false),
            arg("place", "location", false),
            arg("who", "comma-separated names", false),
            arg("notes", "notes or new_title", false),
        ],
    },
    LookupDesc {
        name: "todo_write",
        description: "Propose adding, completing/ticking, skipping, updating, or removing a to-do or kid chore, or adding/giving a chore reward.",
        args: &[
            arg("op", "add, add_chore, complete, skip, update, remove, add_reward, or give_reward", true),
            arg("title", "to-do, chore, or reward title", true),
            arg("kind", "for completion, todo or chore", false),
            arg("who", "person, child name(s), or \"family\" (for rewards)", false),
            arg("about", "who/what it's about", false),
            arg("due", "YYYY-MM-DD, today, or tomorrow", false),
            arg("repeats", "P1W, P6W, P3M, P1Y, or \"chore\"", false),
            arg("stars", "stars for add_chore (1-3) or add_reward (1-100)", false),
            arg("notes", "optional note", false),
        ],
    },
    LookupDesc {
        name: "list_write",
        description: "ONLY call when asked to create or edit a shared list (to read a list, call lists). Propose creating a list (pass items in the same call when given), adding/removing items (comma-separated), ticking/unticking, or clearing ticked.",
        args: &[
            arg("op", "create_list, add_items, tick, untick, remove_items, or clear_ticked", true),
            arg("list", "list name (defaults to Groceries)", false),
            arg("items", "comma-separated items (also accepted by create_list)", false),
        ],
    },
    LookupDesc {
        name: "home_write",
        description: "Propose adding/updating/marking gone a person, pet, vehicle, appliance or provider, setting/removing an entity detail (pass text=\"Key: Value\"), linking/unlinking a provider (pass name=\"household\" or subject, provider=\"<provider name>\", role=\"...\"; you may chain add_entity + link_provider in one turn), or adding/editing/removing a note.",
        args: &[
            arg("op", "add_entity, update_entity, mark_gone, set_detail, remove_detail, link_provider, unlink_provider, add_note, update_note, remove_note", true),
            arg("name", "Use the subject as given by the user or open page. Never guess a name for a generic label. Use \"household\" for household-wide links.", true),
            arg("entity_type", "person, animal, vehicle, appliance, or provider", false),
            arg("provider", "provider name (for link_provider / unlink_provider)", false),
            arg("role", "role/kind/provider type (adult, child, dog, cat, vet, dentist, landscaping, etc.)", false),
            arg("phone", "provider phone number (for add_entity/update_entity)", false),
            arg("make", "vehicle or appliance make/brand (e.g. Bosch, Honda)", false),
            arg("model", "vehicle or appliance model (e.g. SHP78CM5N, CR-V)", false),
            arg("match_text", "Exact words from the existing note to update or remove. Required when there are multiple notes. Use text for the replacement.", false),
            arg("text", "note text, provider name, or detail \"Key: Value\" (or key for remove_detail). Oil change every accepts a time interval such as 6 months. Distance targets and standalone mileage have no structured field. Offer a note instead.", false),
            arg("fields_json", "JSON for built-in fields (birthday, year, plate, serial, location, email, address). Use account for a provider policy or member number and vin for a vehicle. For appliance installation use installed (YYYY, YYYY-MM or YYYY-MM-DD). Never invent a date from an estimate.", false),
        ],
    },
    LookupDesc {
        name: "contact_write",
        description: "Propose adding, updating, or removing an Address Book contact, or marking a year's holiday card status.",
        args: &[
            arg("op", "add, update, remove, or mark_card", true),
            arg("label", "household or contact name — keep couples/families in one entry (e.g. \"The Smiths\")", true),
            arg("street1", "street address", false),
            arg("city", "city, state, postal code or city", false),
            arg("phone", "phone number", false),
            arg("email", "email address", false),
            arg("tags", "comma-separated tags (holiday_cards, family)", false),
            arg("year", "4-digit year for mark_card (defaults to current year)", false),
            arg("card_status", "for mark_card: sent, received, include, or exclude (comma-separated)", false),
        ],
    },
];

/// Returns `true` if `name` is one of Ask's V1 write proposal tools.
pub fn is_write_tool(name: &str) -> bool {
    WRITE_TOOLS.iter().any(|t| t.name == name)
}

/// Which Homefellow domain a proposal belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalDomain {
    Calendar,
    Todo,
    List,
    Home,
    Contact,
}

impl ProposalDomain {
    /// Canonical lowercase name matching `AskChangesPolicy::domain_overrides`.
    pub const fn as_str(self) -> &'static str {
        match self {
            ProposalDomain::Calendar => "calendar",
            ProposalDomain::Todo => "todo",
            ProposalDomain::List => "list",
            ProposalDomain::Home => "home",
            ProposalDomain::Contact => "contact",
        }
    }
}

/// Lifecycle state of an in-chat Draft Action Card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ProposalStatus {
    /// Waiting for the user to tap Confirm, Edit, or Cancel.
    Pending,
    /// Committed through `Store::save`; `entry_id` can be passed to `ask_undo_proposal`.
    Applied {
        entry_id: String,
        #[serde(default)]
        auto: bool,
    },
    /// User dismissed / cancelled the draft card.
    Dismissed,
    /// Previously applied proposal was reversed via `Store::undo_with`.
    Undone,
}

/// One labeled key-value row displayed on a Draft Action Card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalField {
    pub label: String,
    pub value: String,
}

/// A validated, human-readable write proposal attached to an Ask response.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ActionProposal {
    /// Stable ID within the chat message (e.g. `"prop_1"`).
    pub id: String,
    /// Household domain (`calendar`, `todo`, `list`, `home`, `contact`).
    pub domain: ProposalDomain,
    /// Operation (`add`, `update`, `remove`, `complete`, `add_items`, `add_entity`, `add_note`, ...).
    pub op: String,
    /// Whether this is a pure addition. The changes policy also checks the domain and role.
    pub is_additive: bool,
    /// Short verb label for the primary Sun confirm button (e.g. `"Add event"`, `"Add 3 items"`).
    pub confirm_label: String,
    /// Headline shown on the Draft Action Card.
    pub title: String,
    /// Clean human-readable rows (resolved names, formatted dates with weekdays, items, etc.).
    #[serde(default)]
    pub details: Vec<ProposalField>,
    /// Validated, normalized arguments ready for `commit_proposal` (and editable from the Edit sheet).
    pub payload: Json,
    /// Current card status (`pending`, `applied`, `dismissed`, `undone`).
    pub status: ProposalStatus,
}

fn field(label: &str, value: impl Into<String>) -> ProposalField {
    ProposalField {
        label: label.to_owned(),
        value: value.into(),
    }
}

fn str_arg(args: &Json, keys: &[&str]) -> Option<String> {
    let Json::Object(m) = args else {
        return None;
    };
    for k in keys {
        if let Some(v) = m.get(*k) {
            match v {
                Json::String(s) => {
                    let t = s.trim();
                    if !t.is_empty() {
                        return Some(t.to_owned());
                    }
                }
                Json::Number(n) => return Some(n.to_string()),
                _ => {}
            }
        }
    }
    None
}

fn split_list_arg(args: &Json, keys: &[&str]) -> Vec<String> {
    let Json::Object(m) = args else {
        return Vec::new();
    };
    for k in keys {
        if let Some(v) = m.get(*k) {
            match v {
                Json::Array(arr) => {
                    let items: Vec<String> = arr
                        .iter()
                        .filter_map(|x| x.as_str().map(|s| s.trim().to_owned()))
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !items.is_empty() {
                        return items;
                    }
                }
                Json::String(s) => {
                    let items: Vec<String> = s
                        .split([',', '\n', ';'])
                        .map(|p| p.trim().to_owned())
                        .filter(|p| !p.is_empty())
                        .collect();
                    if !items.is_empty() {
                        return items;
                    }
                }
                _ => {}
            }
        }
    }
    Vec::new()
}

fn parse_loose_date(raw: &str, today: FullDate) -> Option<FullDate> {
    let s = raw.trim();
    s.get(..10)
        .and_then(|prefix| FullDate::parse(prefix).ok())
        .or_else(|| parse_day(s, today))
}

/// Parse the whole day argument. A malformed tool time must never fall back
/// to its date prefix and turn into an all-day proposal.
fn parse_day(s: &str, today: FullDate) -> Option<FullDate> {
    if let Ok(d) = FullDate::parse(s) {
        return Some(d);
    }
    match s.to_ascii_lowercase().as_str() {
        "today" => Some(today),
        "tomorrow" => rounds::add_days(today, 1),
        "yesterday" => rounds::add_days(today, -1),
        other => {
            const DAYS: [&str; 7] = [
                "monday",
                "tuesday",
                "wednesday",
                "thursday",
                "friday",
                "saturday",
                "sunday",
            ];
            let (next, name) = match other.strip_prefix("next ") {
                Some(r) => (true, r.trim()),
                None => (false, other.strip_prefix("this ").unwrap_or(other).trim()),
            };
            let target = DAYS.iter().position(|d| *d == name)?;
            let cur = rounds::weekday(today) as usize;
            let mut delta = (target + 7 - cur) % 7;
            if next && delta == 0 {
                delta = 7;
            } else if next {
                delta += 7;
            }
            rounds::add_days(today, i64::try_from(delta).ok()?)
        }
    }
}

fn parse_event_start(raw: &str, today: FullDate) -> Option<EventStart> {
    let s = raw.trim();
    if let Ok(es) = EventStart::parse(s) {
        return Some(es);
    }
    if let Some((day, time)) = s.rsplit_once(' ') {
        if let Some(date) = parse_day(day.trim(), today) {
            return EventStart::parse(&format!("{}T{time}", date.to_text())).ok();
        }
    }
    parse_day(s, today).map(EventStart::Day)
}

fn event_bound(
    args: &Json,
    keys: &[&str],
    today: FullDate,
) -> std::result::Result<Option<EventStart>, &'static str> {
    let mut result = None;
    for key in keys {
        let value = &args[*key];
        if value.is_null() {
            continue;
        }
        let time = value
            .as_str()
            .and_then(|raw| parse_event_start(raw, today))
            .ok_or("use YYYY-MM-DD or YYYY-MM-DDTHH:MM for event times")?;
        if result.is_some_and(|other| other != time) {
            return Err("give one value for each end of the event");
        }
        result = Some(time);
    }
    Ok(result)
}

fn check_event_range(
    args: &Json,
    start: EventStart,
    end: EventStart,
) -> std::result::Result<(), &'static str> {
    let all_day = match &args["all_day"] {
        Json::Null => matches!(start, EventStart::Day(_)),
        Json::Bool(flag) => *flag,
        _ => return Err("use true or false for all_day"),
    };
    if !crate::calendar::valid_event_range(start, end, all_day) {
        return Err("use dates for all-day events or times for timed events, with the end no earlier than the start");
    }
    Ok(())
}

fn added_range(
    args: &Json,
    today: FullDate,
) -> std::result::Result<(EventStart, EventStart), &'static str> {
    let start = event_bound(args, &["starts", "start", "date", "when"], today)?
        .ok_or("give starts (YYYY-MM-DD or YYYY-MM-DDTHH:MM)")?;
    let end =
        event_bound(args, &["ends", "end"], today)?.unwrap_or_else(|| default_end_for(&start));
    check_event_range(args, start, end)?;
    Ok((start, end))
}

fn default_end_for(start: &EventStart) -> EventStart {
    match start {
        EventStart::Day(d) => EventStart::Day(*d),
        EventStart::At(t) => {
            let date_str = &t.to_text()[..10];
            let mins = t.hour() * 60 + t.minute() + 60;
            if mins < 24 * 60 {
                let h = mins / 60;
                let m = mins % 60;
                EventStart::parse(&format!("{date_str}T{h:02}:{m:02}")).unwrap_or(*start)
            } else {
                EventStart::parse(&format!("{date_str}T23:59")).unwrap_or(*start)
            }
        }
    }
}

fn friendly_date(d: FullDate) -> String {
    const NAMES: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    let wd = NAMES
        .get(rounds::weekday(d) as usize)
        .copied()
        .unwrap_or("");
    format!("{wd}, {}", d.to_text())
}

fn friendly_event_start(s: &EventStart) -> String {
    match s {
        EventStart::Day(d) => format!("{} (all day)", friendly_date(*d)),
        EventStart::At(t) => {
            let date_str = &t.to_text()[..10];
            let day_s = FullDate::parse(date_str)
                .map(friendly_date)
                .unwrap_or_else(|_| date_str.to_owned());
            let h24 = t.hour();
            let (h12, ampm) = match h24 {
                0 => (12, "am"),
                1..=11 => (h24, "am"),
                12 => (12, "pm"),
                _ => (h24 - 12, "pm"),
            };
            format!("{day_s} at {h12}:{:02} {ampm}", t.minute())
        }
    }
}

/// All-day ranges exclude the end. A single day can also be stored
/// with equal bounds, including on the last representable date.
fn last_day(first: FullDate, until: FullDate) -> Option<FullDate> {
    match until.cmp(&first) {
        std::cmp::Ordering::Less => None,
        std::cmp::Ordering::Equal => Some(first),
        std::cmp::Ordering::Greater => rounds::add_days(until, -1),
    }
}

/// Show the last day a person will see in the calendar. An all-day
/// range ends at the start of the following day. One day needs no range.
fn event_end_detail(details: &mut Vec<ProposalField>, start: EventStart, end: EventStart) {
    let text = match (start, end) {
        (EventStart::Day(first), EventStart::Day(until)) => {
            let Some(last) = last_day(first, until).filter(|d| *d > first) else {
                details.retain(|f| f.label != "Ends");
                return;
            };
            friendly_date(last)
        }
        _ => friendly_event_start(&end),
    };
    set_detail(details, "Ends", text);
}

fn set_detail(details: &mut Vec<ProposalField>, label: &str, value: String) {
    if let Some(line) = details.iter_mut().find(|f| f.label == label) {
        line.value = value;
    } else {
        details.push(field(label, value));
    }
}

impl ActionProposal {
    fn all_day_bounds(&self) -> Option<(FullDate, FullDate)> {
        let date = |key: &str| FullDate::parse(self.payload[key].as_str()?).ok();
        Some((date("starts")?, date("ends")?))
    }

    /// Older pending cards omitted the last day or showed the exclusive end.
    /// Rebuild the display from the original dates without changing the stored chat.
    pub(super) fn for_display(mut self) -> Self {
        if self.domain == ProposalDomain::Calendar
            && self.status == ProposalStatus::Pending
            && matches!(self.op.as_str(), "add" | "update")
        {
            if let Some((first, until)) = self.all_day_bounds() {
                event_end_detail(
                    &mut self.details,
                    EventStart::Day(first),
                    EventStart::Day(until),
                );
            }
        }
        self
    }
}

fn matching_entity(store: &Store, name: &str) -> Result<Option<crate::Found>> {
    Ok(store
        .best_entity(name)?
        .filter(|f| f.score >= 80 || fuzzy_match_score(name, &f.name) >= 70))
}

fn resolve_entity_by_name(store: &Store, name: &str) -> Result<Option<(RowId, String)>> {
    Ok(matching_entity(store, name)?.map(|f| (f.id, f.name)))
}

fn resolve_many_entities(
    store: &Store,
    names: &[String],
) -> Result<(Vec<RowId>, Vec<String>, Vec<String>)> {
    let mut ids = Vec::new();
    let mut labels = Vec::new();
    let mut missing = Vec::new();
    for n in names {
        if let Some((id, label)) = resolve_entity_by_name(store, n)? {
            if !ids.contains(&id) {
                ids.push(id);
                labels.push(label);
            }
        } else {
            missing.push(n.clone());
        }
    }
    Ok((ids, labels, missing))
}

fn household_zone(store: &Store) -> String {
    store
        .household()
        .ok()
        .flatten()
        .and_then(|h| h.time_zone)
        .unwrap_or_else(|| "UTC".to_owned())
}

fn fuzzy_tokens(s: &str) -> Vec<String> {
    s.replace(['\u{2019}', '\u{2018}'], "'")
        .to_ascii_lowercase()
        .split_whitespace()
        .filter_map(|raw| {
            let trimmed = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '\'');
            let stem = trimmed.strip_suffix("'s").unwrap_or(trimmed);
            let clean: String = stem.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            if clean.is_empty() {
                None
            } else {
                Some(clean)
            }
        })
        .collect()
}

fn fuzzy_match_score(needle: &str, hay: &str) -> usize {
    let nl = needle.trim().to_ascii_lowercase();
    let hl = hay.trim().to_ascii_lowercase();
    if nl.is_empty() || hl.is_empty() {
        return 0;
    }
    if nl == hl {
        return 100;
    }
    if hl.contains(&nl) {
        return 80;
    }
    let nw = fuzzy_tokens(&nl);
    let hw = fuzzy_tokens(&hl);
    if nw.is_empty() || hw.is_empty() {
        return 0;
    }
    let hits = nw
        .iter()
        .filter(|w| hw.iter().any(|h| h == *w || h.contains(w.as_str())))
        .count();
    if hits == nw.len() {
        70
    } else if hits > 0 {
        hits * 20
    } else {
        0
    }
}

fn canonical_provider_role(raw: &str) -> Option<&'static str> {
    let s = raw.trim().to_ascii_lowercase();
    Some(match s.as_str() {
        "vet" | "veterinarian" | "animal hospital" | "cat clinic" | "pet clinic"
        | "veterinary clinic" | "veterinary" => "vet",
        "groomer" | "grooming" | "pet groomer" | "dog groomer" | "pet grooming" => "groomer",
        "doctor" | "pediatrician" | "clinic" | "cardiologist" | "physician" | "md" => "doctor",
        "dentist" | "dental" | "orthodontist" | "orthodontics" => "dentist",
        "school" | "elementary" | "middle school" | "high school" => "school",
        "childcare" | "daycare" | "preschool" | "babysitter" | "sitter" => "childcare",
        "insurer" | "insurance" | "home insurance" | "auto insurance" => "insurer",
        "internet" | "fiber" | "wifi" | "isp" | "cable" => "internet",
        "electricity" | "electric" | "power" => "electricity",
        "gas" | "natural gas" => "gas",
        "water" => "water",
        "phone" | "mobile" | "cell" => "phone",
        "landscaping" | "landscaper" | "lawn" | "lawn care" | "lawn service" | "yard" | "snow"
        | "snow removal" | "plowing" => "landscaping",
        "cleaning" | "cleaners" | "housekeeping" | "maid" => "cleaning",
        "mechanic" | "auto" | "auto repair" | "tire" | "car service" => "mechanic",
        "plumber" | "plumbing" => "plumber",
        "electrician" | "electrical" => "electrician",
        "handyman" | "repairs" => "handyman",
        "heating_and_cooling"
        | "heating and cooling"
        | "hvac"
        | "heating"
        | "cooling"
        | "air conditioning"
        | "furnace" => "heating_and_cooling",
        "other" => "other",
        _ => return None,
    })
}

const CLARIFY_ROLE: &str = "Clarify the provider's job. Use Other only if the person chooses it.";

fn provider_role(args: &Json) -> std::result::Result<Option<&'static str>, String> {
    let mut role = None;
    for value in ["role", "kind", "does"].iter().filter_map(|k| args.get(*k)) {
        let word = value
            .as_str()
            .and_then(canonical_provider_role)
            .ok_or(CLARIFY_ROLE)?;
        if role.is_some_and(|prior| prior != word) {
            return Err(CLARIFY_ROLE.into());
        }
        role = Some(word);
    }
    Ok(role)
}

fn provider_fields(args: &Json, fields: &mut Map<String, Json>) -> std::result::Result<(), String> {
    for key in ["phone", "email", "website", "address", "account"] {
        if let Some(v) = str_arg(args, &[key]) {
            fields.entry(key.to_owned()).or_insert(json!(v));
        }
    }
    if let Some(role) = provider_role(args)? {
        if fields
            .get("does")
            .is_some_and(|v| v.as_str().and_then(canonical_provider_role) != Some(role))
        {
            return Err(CLARIFY_ROLE.into());
        }
        fields.insert("does".into(), json!(role));
    }
    Ok(())
}

// Older drafts retained only a guessed classification. Require a fresh review
// before applying one, while leaving already saved records and Undo alone.
fn checked_provider_role(p: &Json, value: &Json) -> Result<&'static str> {
    let role = value.as_str().and_then(canonical_provider_role);
    role.filter(|word| value == *word && p["checked_role"] == *word)
        .ok_or(CoreError::Refused(crate::edits::Refusal::RecordChanged))
}

/// Maps free-text animal kinds or breed phrases to `schema.rs`'s `animal.kind` `OneOf` values.
fn canonical_animal_kind(raw: &str) -> &'static str {
    let low = raw.to_ascii_lowercase();
    let words: Vec<&str> = low
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.iter().any(|w| {
        matches!(
            *w,
            "dog"
                | "puppy"
                | "pup"
                | "hound"
                | "terrier"
                | "retriever"
                | "shepherd"
                | "poodle"
                | "beagle"
                | "bulldog"
                | "corgi"
                | "husky"
                | "labrador"
                | "dachshund"
                | "spaniel"
                | "chihuahua"
                | "boxer"
                | "mutt"
        )
    }) {
        "dog"
    } else if words.iter().any(|w| {
        matches!(
            *w,
            "cat"
                | "kitten"
                | "kitty"
                | "tabby"
                | "feline"
                | "siamese"
                | "calico"
                | "tuxedo"
                | "persian"
        )
    }) {
        "cat"
    } else if words.iter().any(|w| {
        matches!(
            *w,
            "bird" | "parrot" | "parakeet" | "canary" | "cockatiel" | "budgie" | "finch"
        )
    }) {
        "bird"
    } else if words.iter().any(|w| {
        matches!(
            *w,
            "fish" | "goldfish" | "betta" | "guppy" | "koi" | "tetra"
        )
    }) {
        "fish"
    } else if words
        .iter()
        .any(|w| matches!(*w, "rabbit" | "bunny" | "hare"))
    {
        "rabbit"
    } else {
        "other"
    }
}

fn is_bare_animal_kind(low: &str) -> bool {
    matches!(
        low.trim(),
        "dog"
            | "puppy"
            | "cat"
            | "kitten"
            | "bird"
            | "fish"
            | "rabbit"
            | "bunny"
            | "pet"
            | "animal"
            | "other"
    )
}

/// Match structured tool keys such as "Filter Size" to "filter_size".
fn normalized_field_key(raw: &str) -> String {
    let norm: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    norm.split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

/// Unify structured aliases before validation, card construction and Auto-add.
/// A protected identifier belongs in its own column even when the model used
/// the detail tool. Never merge two different values by map iteration order.
fn home_fields(
    table: &str,
    fields: &mut Map<String, Json>,
    detail: &mut Option<(String, String)>,
) -> std::result::Result<(), String> {
    use crate::home::fields::{column, protected};
    use crate::schema::ColumnType;
    let mut input: Vec<_> = std::mem::take(fields).into_iter().collect();
    if let Some((key, value)) = detail.take_if(|(key, _)| column(table, key).is_some()) {
        input.push((key, json!(value)));
    }
    for (key, value) in input {
        let Some(id) = column(table, &key) else {
            if protected(&key).is_some() {
                return Err("Put a protected number on its provider or vehicle page.".into());
            }
            fields.insert(key, value);
            continue;
        };
        let kind = crate::schema::table(table)
            .and_then(|t| t.column(id))
            .map(|c| c.ty);
        let value = match (kind, value) {
            (Some(ColumnType::Number), Json::String(s)) => {
                json!(s.trim().parse::<i64>().map_err(|_| "Use a whole number.")?)
            }
            (Some(ColumnType::YesNo), Json::String(s)) => json!(yes_no(&s)?),
            (Some(ColumnType::OneOf(_)), Json::String(s))
                if table == "provider" && id == "does" =>
            {
                json!(canonical_provider_role(&s).ok_or(CLARIFY_ROLE)?)
            }
            (Some(ColumnType::OneOf(_)), Json::String(s)) => json!(normalized_field_key(&s)),
            (Some(ColumnType::Text), Json::Number(n)) if !matches!(id, "account" | "vin") => {
                json!(n.to_string())
            }
            (_, v) => v,
        };
        if let Some(ty) = kind {
            let invalid = || {
                format!(
                    "Check the value for {} before proposing this change.",
                    crate::labels::label(id)
                )
            };
            let typed = serde_json::from_value::<Value>(value.clone()).map_err(|_| invalid())?;
            crate::save::check_type(ty, &typed, table, id).map_err(|_| invalid())?;
        }
        if fields.get(id).is_some_and(|prior| prior != &value) {
            return Err(format!(
                "Conflicting values for {id}. Clarify which one to save."
            ));
        }
        fields.insert(id.to_owned(), value);
    }
    if let Some((key, _)) = detail {
        if protected(key).is_some() {
            return Err("Put a protected number on its provider or vehicle page.".into());
        }
        if let Some(id) = crate::home::fields::detail(table, key) {
            *key = id.to_owned();
        }
    }
    Ok(())
}

fn yes_no(value: &str) -> std::result::Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" => Ok(true),
        "false" | "no" => Ok(false),
        _ => Err("Clarify whether this is yes or no.".into()),
    }
}

/// Accept a single structured time value from the detail tool. No approximate
/// conversions, mixed units or inferring time from a distance.
fn detail_interval(raw: &str) -> Option<Length> {
    use homefellow_protocol::LengthUnit;
    let raw = raw.trim();
    if let Ok(length) = Length::parse(raw) {
        return Some(length);
    }
    let lower = raw.to_ascii_lowercase();
    let mut words = lower.split_whitespace().peekable();
    let every = words.next_if_eq(&"every").is_some();
    let first = words.next()?;
    let (count, unit) = match words.next() {
        Some(unit) if first.bytes().all(|b| b.is_ascii_digit()) => (first.parse().ok()?, unit),
        None if every && !first.ends_with('s') => (1, first),
        _ => return None,
    };
    if words.next().is_some() {
        return None;
    }
    let unit = match unit {
        "day" | "days" => LengthUnit::Days,
        "week" | "weeks" => LengthUnit::Weeks,
        "month" | "months" => LengthUnit::Months,
        "year" | "years" => LengthUnit::Years,
        _ => return None,
    };
    Length::new(count, unit).ok()
}

/// The detail tool carries text even for a boolean or count. Keep model
/// numbers and other text verbatim and validate choices before showing a card.
fn detail_value(key: &str, raw: &str) -> std::result::Result<Value, String> {
    use crate::schema::ColumnType;
    let Some(spec) = crate::schema::detail(key) else {
        return Ok(Value::text(raw));
    };
    let value = match spec.ty {
        ColumnType::YesNo => Value::Bool(yes_no(raw)?),
        ColumnType::Length => Value::text(&detail_interval(raw)
            .ok_or("Give one positive interval in days, weeks, months or years. For mileage, offer a note.")?
            .to_text()),
        ColumnType::Number => {
            Value::number(raw.trim().parse().map_err(|_| "Use a whole number.")?)
                .map_err(|_| "Invalid number.")?
        }
        ColumnType::OneOf(words) => {
            let value = normalized_field_key(raw);
            if !words.contains(&value.as_str()) {
                return Err(format!("Choose one of {}.", words.join(", ")));
            }
            Value::text(&value)
        }
        _ => Value::text(raw),
    };
    if !spec.fits.allows(&value)
        || crate::save::check_type(spec.ty, &value, spec.table, key).is_err()
    {
        return Err(format!(
            "Invalid value for {}. Check the value before proposing this change.",
            spec.label
        ));
    }
    Ok(value)
}

/// Extract typed details without admitting arbitrary fields into an add.
fn take_home_details(
    table: &str,
    fields: &mut Map<String, Json>,
) -> std::result::Result<Map<String, Json>, String> {
    let mut details = Map::new();
    let keys: Vec<_> = fields.keys().cloned().collect();
    for key in keys {
        if let Some(id) = crate::home::fields::detail(table, &key) {
            let text = match fields.remove(&key) {
                Some(Json::String(s)) if !s.trim().is_empty() => s,
                Some(v @ (Json::Bool(_) | Json::Number(_))) => v.to_string(),
                _ => return Err("Supply a detail value or use remove_detail.".into()),
            };
            if details
                .insert(id.into(), json!(detail_value(id, &text)?))
                .is_some()
            {
                return Err("Clarify the duplicate detail.".into());
            }
        }
    }
    Ok(details)
}

fn canonical_core_detail_key(raw: &str) -> Option<String> {
    let collapsed = normalized_field_key(raw);
    if crate::schema::detail(&collapsed).is_some() {
        Some(collapsed)
    } else {
        None
    }
}

fn detail_key(name: &str) -> Result<String> {
    match canonical_core_detail_key(name) {
        Some(key) => Ok(key),
        None => Ok(homefellow_protocol::DetailsKey::free(name.trim())?.to_text()),
    }
}

/// Tool payloads keep their keys. Only the card uses the household vocabulary.
fn detail_label(name: &str) -> String {
    canonical_core_detail_key(name)
        .and_then(|key| crate::schema::detail(&key))
        .map_or_else(
            || crate::labels::free_detail_label(name),
            |d| d.label.to_owned(),
        )
}

fn detail_field(name: &str, value: &str) -> ProposalField {
    use crate::schema::ColumnType;
    let spec = canonical_core_detail_key(name)
        .as_deref()
        .and_then(crate::schema::detail);
    let shown = match spec {
        Some(d) if d.id == "installed_between" => estimate_words(value),
        Some(d) => match d.ty {
            ColumnType::Length => detail_interval(value).map(crate::labels::interval),
            ColumnType::OneOf(words) => Some(crate::labels::word_label(
                words,
                &normalized_field_key(value),
            )),
            ColumnType::YesNo => yes_no(value)
                .ok()
                .map(|yes| if yes { "Yes" } else { "No" }.to_owned()),
            _ => None,
        },
        None => None,
    };
    field(&detail_label(name), shown.as_deref().unwrap_or(value))
}

fn home_field(table: &str, key: &str, value: &Json) -> ProposalField {
    let text = match value {
        Json::Null => "Remove".into(),
        Json::String(s) if matches!(key, "account" | "vin") => crate::lookups::masked(s),
        Json::String(s)
            if matches!(
                crate::schema::table(table)
                    .and_then(|t| t.column(key))
                    .map(|c| c.ty),
                Some(crate::schema::ColumnType::OneOf(_))
            ) =>
        {
            crate::labels::column_word_label(table, key, s)
        }
        Json::String(s) => s.clone(),
        other => other.to_string(),
    };
    if key == "account" {
        field("Account, policy or member number", text)
    } else {
        field(&crate::labels::label(key), text)
    }
}

/// An installation is a change to the page, even when the model proposed an
/// extra detail. Normalize before classifying the card for Auto-add.
fn installation_fields(
    fields: &mut Map<String, Json>,
    detail: Option<&str>,
) -> std::result::Result<(), String> {
    let keys: Vec<_> = fields
        .keys()
        .filter(|k| installation_key(k))
        .cloned()
        .collect();
    let mut installed = None;
    for value in keys
        .iter()
        .filter_map(|k| fields.remove(k))
        .chain(detail.map(|s| json!(s)))
    {
        let value = if value.is_null() {
            Json::Null
        } else {
            let raw = match value {
                Json::String(s) => s,
                Json::Number(n) => n.to_string(),
                _ => String::new(),
            };
            let date = installation_date(&raw).ok_or(
                "Use YYYY, YYYY-MM or YYYY-MM-DD for installed. Ask for clarification if unknown.",
            )?;
            json!(date.to_text())
        };
        if installed
            .as_ref()
            .is_some_and(|existing| existing != &value)
        {
            return Err("Conflicting installation dates. Clarify which one to save.".into());
        }
        installed = Some(value);
    }
    if let Some(value) = installed {
        fields.insert("installed".into(), value);
    }
    Ok(())
}

/// Lookups show friendly headings. A follow-up using that heading must edit the
/// original key, never create a second detail or bypass the overwrite check.
fn saved_detail_name(row: &crate::store::Row, name: &str) -> std::result::Result<String, String> {
    if canonical_core_detail_key(name).is_some() || row.detail(&format!("free:{name}")).is_some() {
        return Ok(name.to_owned());
    }
    let heading = crate::labels::free_detail_label(name);
    let mut matches = row.details.iter().filter_map(|d| {
        let homefellow_protocol::DetailsKey::Free(key) = &d.key else {
            return None;
        };
        crate::labels::free_detail_label(key)
            .eq_ignore_ascii_case(&heading)
            .then_some(key)
    });
    let first = matches.next();
    if matches.next().is_some() {
        return Err("Multiple details have that label. Clarify which detail to change.".into());
    }
    Ok(first.cloned().unwrap_or_else(|| name.to_owned()))
}

/// Both detail tools must test the same key the typed writer will use, including Unicode normalization.
fn detail_proposal(
    row: &crate::store::Row,
    id: String,
    entity: &RowId,
    label: &str,
    name: &str,
    value: &str,
) -> Result<ActionProposal> {
    let key = detail_key(name)?;
    let shown = detail_field(name, value);
    let is_additive = row.detail(&key).is_none();
    Ok(ActionProposal {
        id,
        domain: ProposalDomain::Home,
        op: "set_detail".into(),
        is_additive,
        confirm_label: "Save detail".into(),
        title: format!("{label}: {}", shown.label),
        details: vec![field("On", label), shown],
        payload: json!({
            "entity_id": entity.to_text(),
            "entity_name": label,
            "core_key": (!key.starts_with("free:")).then_some(key),
            "detail_name": name,
            "detail_value": value,
        }),
        status: ProposalStatus::Pending,
    })
}

/// Validates a write tool call from the model and constructs a Draft Action Card (`ActionProposal`),
/// WITHOUT mutating SQLite.
///
/// Returns `Ok(Ok(proposal))` when ready, `Ok(Err(note))` when the model needs to fix or clarify
/// its arguments, or `Err(CoreError)` on hard privacy/role violations.
pub fn propose(
    store: &Store,
    tool_name: &str,
    args: &Json,
    today: FullDate,
    id: String,
) -> Result<std::result::Result<ActionProposal, String>> {
    propose_with_pending(store, tool_name, args, today, id, &[])
}

/// Like [`propose`], also aware of earlier `Pending` proposals in the same turn so multi-step
/// onboarding (e.g. `add_entity` + `link_provider`) works seamlessly in `ConfirmAll` mode.
pub fn propose_with_pending(
    store: &Store,
    tool_name: &str,
    args: &Json,
    today: FullDate,
    id: String,
    pending: &[ActionProposal],
) -> Result<std::result::Result<ActionProposal, String>> {
    propose_for_turn(
        store,
        tool_name,
        args,
        today,
        id,
        pending,
        &mut Default::default(),
    )
}

pub(super) fn propose_for_turn(
    store: &Store,
    tool_name: &str,
    args: &Json,
    today: FullDate,
    id: String,
    pending: &[ActionProposal],
    unresolved_lists: &mut std::collections::BTreeSet<RowId>,
) -> Result<std::result::Result<ActionProposal, String>> {
    store.refuse_on_screen()?;
    if store.hides_private()? {
        return crate::edits::refuse(crate::edits::Refusal::NotOnAScreen);
    }
    let role = store.role()?;
    let mut proposed = match tool_name {
        "calendar_write" => propose_calendar(store, args, today, id, role),
        "todo_write" => propose_todo(store, args, today, id),
        "list_write" if store.app_switched_off(App::Lists.key())? => {
            Ok(Err("Lists is turned off in this household.".into()))
        }
        "list_write" => propose_list(store, args, id, role, unresolved_lists),
        "home_write" => {
            let mut result = propose_home(store, args, today, id, role, pending)?;
            if let Ok(card) = &mut result {
                if guarded_home_edit(card) {
                    let target = home_card_target(&card.payload)?;
                    card.payload["edit_revision"] = json!(store.edit_revision(&target)?);
                    card.payload["edit_subject"] =
                        json!(str_arg(args, &["name", "entity", "about"]));
                }
            }
            Ok(result)
        }
        "contact_write" if store.app_switched_off(App::Contacts.key())? => {
            Ok(Err("Address book is turned off in this household.".into()))
        }
        "contact_write" => propose_contact(store, args, today, id, role),
        other => Ok(Err(format!("unknown write tool {other:?}"))),
    }?;
    if let Ok(card) = &mut proposed {
        card.remember_selection(store, args)?;
    }
    Ok(proposed)
}

fn event_time(store: &Store, event: &RowId) -> Result<EventTime> {
    crate::calendar::value_of(&store.conn, "event", event, "time")?
        .and_then(|value| EventTime::from_value(&value).ok())
        .ok_or(CoreError::Refused(crate::edits::Refusal::BadEventTime))
}

/// Old cards and cards drafted before a change on another device must never silently expand to a series.
fn checked_event_time(store: &Store, event: &RowId, payload: &Json) -> Result<EventTime> {
    let current = event_time(store, event)?;
    if current.repeats != str_arg(payload, &["series_rule"]) {
        return crate::edits::refuse(crate::edits::Refusal::BadRepeat);
    }
    Ok(current)
}

/// Resolve a partial move for the preview and for edits made on the card itself.
/// The event writer takes a complete time group, including the zone and repeat pattern.
fn moved_time(
    store: &Store,
    current: &EventTime,
    args: &Json,
    today: FullDate,
) -> std::result::Result<Option<EventTime>, &'static str> {
    let start = event_bound(
        args,
        &["starts", "start", "new_date", "date", "when"],
        today,
    )?;
    let end = event_bound(args, &["ends", "end"], today)?;
    if start.is_none() && end.is_none() {
        return Ok(None);
    }
    let starts = start
        .or(current.starts)
        .ok_or("give a valid start date or time")?;
    let ends = match end {
        Some(end) => end,
        None => {
            let zone = current
                .time_zone
                .clone()
                .unwrap_or_else(|| household_zone(store));
            crate::repeats::zone(&zone)
                .and_then(|z| crate::repeats::end_after_move(current, starts, &z))
                .ok_or("give both starts and ends when changing between timed and all-day events")?
        }
    };
    check_event_range(args, starts, ends)?;
    Ok(Some(EventTime {
        starts: Some(starts),
        ends: Some(ends),
        all_day: Some(matches!(starts, EventStart::Day(_))),
        ..current.clone()
    }))
}

fn propose_calendar(
    store: &Store,
    args: &Json,
    today: FullDate,
    id: String,
    _role: Role,
) -> Result<std::result::Result<ActionProposal, String>> {
    let Some(op) = str_arg(args, &["op", "action"]).map(|s| s.to_ascii_lowercase()) else {
        return Ok(Err("give op: add, update, or remove".into()));
    };
    let Some(title) = str_arg(args, &["title", "event", "name"]) else {
        return Ok(Err("give the event title".into()));
    };
    match op.as_str() {
        "add" | "create" => {
            let (starts, ends) = match added_range(args, today) {
                Ok(range) => range,
                Err(message) => return Ok(Err(message.into())),
            };
            let all_day = matches!(starts, EventStart::Day(_));
            let place = str_arg(args, &["place", "location"]);
            let notes = str_arg(args, &["notes", "note"]);
            let repeats = str_arg(args, &["repeats", "rrule"]);
            let who_names = split_list_arg(args, &["who", "for", "people"]);
            let (who_ids, who_labels, _) = resolve_many_entities(store, &who_names)?;

            let mut details = vec![field("When", friendly_event_start(&starts))];
            event_end_detail(&mut details, starts, ends);
            if let Some(p) = &place {
                details.push(field("Place", p.clone()));
            }
            if !who_labels.is_empty() {
                details.push(field("For", who_labels.join(", ")));
            }
            if let Some(r) = &repeats {
                details.push(field("Repeats", r.clone()));
            }
            if let Some(n) = &notes {
                details.push(field("Notes", n.clone()));
            }

            let payload = json!({
                "title": title,
                "starts": starts.to_text(),
                "ends": ends.to_text(),
                "all_day": all_day,
                "time_zone": household_zone(store),
                "place": place,
                "notes": notes,
                "repeats": repeats,
                "who_ids": who_ids.iter().map(RowId::to_text).collect::<Vec<_>>(),
                "who_labels": who_labels,
            });

            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Calendar,
                op: "add".into(),
                is_additive: true,
                confirm_label: "Add event".into(),
                title,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "update" | "move" | "edit" | "remove" | "delete" | "cancel" => {
            let is_remove = matches!(op.as_str(), "remove" | "delete" | "cancel");
            let from = rounds::add_days(today, -30).unwrap_or(today);
            let to = rounds::add_days(today, 120).unwrap_or(today);
            let match_keys: &[&str] = if is_remove {
                &["match_date", "old_date", "starts", "start", "date", "when"]
            } else {
                &["match_date", "old_date"]
            };
            let match_day = match event_bound(args, match_keys, today) {
                Ok(Some(EventStart::Day(d))) => Some(d),
                Ok(Some(EventStart::At(t))) => Some(t.date()),
                Ok(None) => None,
                Err(message) => return Ok(Err(message.into())),
            };
            let occs = CalendarEvents(store).between(from, to)?;
            let best = occs
                .iter()
                .filter_map(|o| {
                    let t = o.title.as_deref()?;
                    let sc = fuzzy_match_score(&title, t);
                    if sc == 0 || match_day.is_some_and(|day| o.day != day) {
                        return None;
                    }
                    Some((sc, o))
                })
                .max_by_key(|(sc, o)| (*sc, o.day >= today, std::cmp::Reverse(o.day)));

            let Some((_, occ)) = best else {
                return Ok(Err(format!(
                    "no upcoming event matching {title:?}; check whats_on or search first"
                )));
            };
            if selection::on_day(&occs, occ.day, &title).is_none() {
                return Ok(Err(format!(
                    "more than one event matching {title:?} on that date; check whats_on first"
                )));
            }
            let existing_title = occ.title.clone().unwrap_or_else(|| title.clone());
            // Verify it's a Homefellow-owned event (external calendar events cannot be edited here).
            if let Some(row) = store.row("event", &occ.event)? {
                if row.get("calendar").as_text().is_some() {
                    return Ok(Err(format!(
                        "{existing_title:?} comes from an external calendar and must be changed in that calendar app"
                    )));
                }
            }

            let current = event_time(store, &occ.event)?;
            let series = current.repeats.is_some();
            if series && match_day.is_some() {
                return Ok(Err("Ask cannot change just one occurrence of a repeating event. Leave the series unchanged.".into()));
            }
            let mut details = Vec::new();
            if series {
                details.push(field("Applies to", "All occurrences in this series"));
            }
            let start = current.starts.unwrap_or(occ.starts);
            details.push(field(
                if series { "Series starts" } else { "Current" },
                friendly_event_start(&start),
            ));
            if is_remove {
                details.push(field(
                    "Action",
                    if series {
                        "Remove entire series"
                    } else {
                        "Remove from calendar"
                    },
                ));
                let payload = json!({
                    "event_id": occ.event.to_text(),
                    "edit_day": occ.day.to_text(),
                    "title": existing_title,
                    "series_rule": current.repeats,
                });
                return Ok(Ok(ActionProposal {
                    id,
                    domain: ProposalDomain::Calendar,
                    op: "remove".into(),
                    is_additive: false,
                    confirm_label: if series {
                        "Remove entire series"
                    } else {
                        "Remove event"
                    }
                    .into(),
                    title: existing_title,
                    details,
                    payload,
                    status: ProposalStatus::Pending,
                }));
            }

            let new_title = str_arg(args, &["new_title"]);
            let time = match moved_time(store, &current, args, today) {
                Ok(time) => time,
                Err(message) => return Ok(Err(message.into())),
            };
            let new_starts = time.as_ref().and_then(|t| t.starts);
            let new_ends = time.as_ref().and_then(|t| t.ends);
            let new_place = str_arg(args, &["place", "location"]);
            let new_notes = str_arg(args, &["notes", "note"]);
            let new_repeats = str_arg(args, &["repeats", "rrule"]);
            let who_names = split_list_arg(args, &["who", "for", "people"]);
            let (who_ids, who_labels, _) = if who_names.is_empty() {
                (Vec::new(), Vec::new(), Vec::new())
            } else {
                resolve_many_entities(store, &who_names)?
            };

            if new_title.is_none()
                && new_starts.is_none()
                && new_place.is_none()
                && new_notes.is_none()
                && new_repeats.is_none()
                && who_ids.is_empty()
            {
                return Ok(Err(
                    "give at least one change for op=update (starts, new_title, place, notes, or who)".into(),
                ));
            }

            if let Some(nt) = &new_title {
                details.push(field("New title", nt.clone()));
            }
            if let Some(ns) = &new_starts {
                details.push(field("New time", friendly_event_start(ns)));
            }
            if let (Some(start), Some(end)) = (new_starts, new_ends) {
                event_end_detail(&mut details, start, end);
            }
            if let Some(rule) = &new_repeats {
                details.push(field("Repeats", rule.clone()));
            }
            if let Some(np) = &new_place {
                details.push(field("Place", np.clone()));
            }
            if !who_labels.is_empty() {
                details.push(field("For", who_labels.join(", ")));
            }
            if let Some(nn) = &new_notes {
                details.push(field("Notes", nn.clone()));
            }

            let payload = json!({
                "event_id": occ.event.to_text(),
                    "edit_day": occ.day.to_text(),
                "title": new_title.clone().unwrap_or_else(|| existing_title.clone()),
                "new_title": new_title,
                "starts": new_starts.as_ref().map(EventStart::to_text),
                "ends": new_ends.as_ref().map(EventStart::to_text),
                "all_day": new_starts.as_ref().map(|s| matches!(s, EventStart::Day(_))),
                "time_zone": current.time_zone,
                "series_rule": current.repeats,
                "place": new_place,
                "notes": new_notes,
                "repeats": new_repeats,
                "who_ids": if who_ids.is_empty() { Json::Null } else { json!(who_ids.iter().map(RowId::to_text).collect::<Vec<_>>()) },
            });

            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Calendar,
                op: "update".into(),
                is_additive: false,
                confirm_label: if series {
                    "Update entire series"
                } else {
                    "Update event"
                }
                .into(),
                title: new_title.unwrap_or(existing_title),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        other => Ok(Err(format!(
            "unknown calendar_write op {other:?}; use add, update, or remove"
        ))),
    }
}

/// Optional tool arguments distinguish omission from a failed lookup.
/// Check every supplied alias before making a card eligible for Auto Add.
fn task_due(args: &Json, today: FullDate) -> std::result::Result<Option<FullDate>, &'static str> {
    let mut due = None;
    for key in ["due", "date", "when"] {
        if args[key].is_null() {
            continue;
        }
        let raw = args[key]
            .as_str()
            .map(str::trim)
            .ok_or("use a date for due")?;
        if raw.is_empty() {
            continue;
        }
        let day = parse_day(raw, today)
            .ok_or("could not read due date; use YYYY-MM-DD, today, or tomorrow")?;
        if due.is_some_and(|other| other != day) {
            return Err("give one due date");
        }
        due = Some(day);
    }
    Ok(due)
}

fn task_assignee(
    store: &Store,
    args: &Json,
) -> Result<std::result::Result<Option<crate::Found>, &'static str>> {
    let mut who: Option<crate::Found> = None;
    for key in ["who", "assigned"] {
        if args[key].is_null() {
            continue;
        }
        let Some(raw) = args[key].as_str().map(str::trim) else {
            return Ok(Err("give one person for who"));
        };
        if raw.is_empty() {
            continue;
        }
        let Some(found) = matching_entity(store, raw)?
            .filter(|hit| !hit.gone && hit.entity_type == crate::home::EntityType::Person)
        else {
            return Ok(Err(
                "check the household and specify one matching person for who",
            ));
        };
        if who.as_ref().is_some_and(|other| other.id != found.id) {
            return Ok(Err("give one assignee"));
        }
        who = Some(found);
    }
    Ok(Ok(who))
}

fn propose_todo(
    store: &Store,
    args: &Json,
    today: FullDate,
    id: String,
) -> Result<std::result::Result<ActionProposal, String>> {
    let Some(op) = str_arg(args, &["op", "action"]).map(|s| s.to_ascii_lowercase()) else {
        return Ok(Err(
            "give op: add, add_chore, complete, update, or remove".into()
        ));
    };
    let Some(title) = str_arg(args, &["title", "todo", "chore", "name"]) else {
        return Ok(Err("give the to-do or chore title".into()));
    };
    if matches!(op.as_str(), "complete" | "done" | "tick") {
        return completion::propose(store, args, today, id, title);
    }
    let kind = str_arg(args, &["kind"]);
    let is_chore = matches!(op.as_str(), "add_chore" | "create_chore")
        || kind
            .as_deref()
            .is_some_and(|k| k.eq_ignore_ascii_case("chore"))
        || str_arg(args, &["repeats"])
            .as_deref()
            .is_some_and(|r| r.eq_ignore_ascii_case("chore"));

    let chores_off = store.app_switched_off(App::Chores.key())?;
    let reward = matches!(
        op.as_str(),
        "add_reward" | "set_reward" | "give_reward" | "redeem_reward"
    );
    if chores_off && (is_chore || reward) {
        return Ok(Err("Chores is turned off in this household.".into()));
    }

    if is_chore || reward {
        return chart::propose(store, args, today, id, &op, &title);
    }

    let (due, assignee) = if matches!(
        op.as_str(),
        "add" | "create" | "update" | "edit" | "reschedule"
    ) {
        let due = match task_due(args, today) {
            Ok(due) => due,
            Err(message) => return Ok(Err(message.into())),
        };
        let who = match task_assignee(store, args)? {
            Ok(who) => who.map(|person| (person.id, person.name)),
            Err(message) => return Ok(Err(message.into())),
        };
        (due, who)
    } else {
        (None, None)
    };

    match op.as_str() {
        "add" | "create" => {
            let repeats = match str_arg(args, &["repeats", "every"]) {
                Some(raw) => match Length::parse(&raw) {
                    Ok(_) => Some(raw),
                    Err(_) => {
                        return Ok(Err(format!(
                        "invalid repeat interval {raw:?}; use ISO length like P1W, P6W, P3M, P1Y"
                    )))
                    }
                },
                None => None,
            };
            let about_names = split_list_arg(args, &["about"]);
            let (about_ids, about_labels, missing) = resolve_many_entities(store, &about_names)?;
            if !missing.is_empty() {
                return Ok(Err("check the household and identify every subject in about".into()));
            }
            let notes = str_arg(args, &["notes", "note"]);

            let mut details = Vec::new();
            if let Some((_, wn)) = &assignee {
                details.push(field("Assigned to", wn.clone()));
            }
            if let Some(d) = due {
                details.push(field("Due", friendly_date(d)));
            }
            if let Some(r) = &repeats {
                details.push(field("Repeats", r.clone()));
            }
            if !about_labels.is_empty() {
                details.push(field("About", about_labels.join(", ")));
            }
            if let Some(n) = &notes {
                details.push(field("Notes", n.clone()));
            }

            let payload = json!({
                "kind": "todo",
                "title": title,
                "who_id": assignee.as_ref().map(|(id, _)| id.to_text()),
                "about_ids": about_ids.iter().map(RowId::to_text).collect::<Vec<_>>(),
                "due": due.map(|d| d.to_text()),
                "repeats": repeats,
                "notes": notes,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Todo,
                op: "add".into(),
                is_additive: true,
                confirm_label: "Add to-do".into(),
                title,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "update" | "edit" | "reschedule" | "remove" | "delete" => {
            let is_remove = matches!(op.as_str(), "remove" | "delete");

            let Some(td) = selection::todo(store, &title)? else {
                return Ok(Err(format!(
                    "need one open to-do matching {title:?}; check todos first"
                )));
            };

            if is_remove {
                let details = vec![field("Action", "Remove to-do")];
                let payload = json!({
                    "kind": "todo",
                    "todo_id": td.id.to_text(),
                    "title": td.title,
                });
                return Ok(Ok(ActionProposal {
                    id,
                    domain: ProposalDomain::Todo,
                    op: "remove".into(),
                    is_additive: false,
                    confirm_label: "Remove to-do".into(),
                    title: td.title,
                    details,
                    payload,
                    status: ProposalStatus::Pending,
                }));
            }

            // op = update / reschedule
            let new_title = str_arg(args, &["new_title"]);
            let new_due = due;
            let new_who = assignee;
            let new_notes = str_arg(args, &["notes", "note"]);
            if new_title.is_none() && new_due.is_none() && new_who.is_none() && new_notes.is_none()
            {
                return Ok(Err(
                    "give at least one change for op=update (due, who, new_title, or notes)".into(),
                ));
            }
            let mut details = Vec::new();
            if let Some(nt) = &new_title {
                details.push(field("New title", nt.clone()));
            }
            if let Some(d) = new_due {
                details.push(field("New due date", friendly_date(d)));
            }
            if let Some((_, wn)) = &new_who {
                details.push(field("Assigned to", wn.clone()));
            }
            if let Some(n) = &new_notes {
                details.push(field("Notes", n.clone()));
            }
            let payload = json!({
                "kind": "todo",
                "todo_id": td.id.to_text(),
                "title": new_title.clone().unwrap_or_else(|| td.title.clone()),
                "new_title": new_title,
                "due": new_due.map(|d| d.to_text()),
                "who_id": new_who.map(|(id, _)| id.to_text()),
                "notes": new_notes,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Todo,
                op: "update".into(),
                is_additive: false,
                confirm_label: "Update to-do".into(),
                title: new_title.unwrap_or(td.title),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "skip" => {
            let Some(td) = selection::todo(store, &title)? else {
                return Ok(Err(format!(
                    "need one open to-do matching {title:?}; check todos first"
                )));
            };
            if !td.repeats() {
                return Ok(Err(format!(
                    "{:?} does not repeat, so it cannot be skipped (use complete or remove)",
                    td.title
                )));
            }
            let details = vec![
                field("Action", "Skip this round"),
                field("Date", friendly_date(today)),
            ];
            let payload = json!({
                "kind": "todo",
                "todo_id": td.id.to_text(),
                "title": td.title,
                "on": today.to_text(),
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Todo,
                op: "skip".into(),
                is_additive: false,
                confirm_label: "Skip round".into(),
                title: td.title.clone(),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        other => Ok(Err(format!(
            "unknown todo_write op {other:?}; use add, add_chore, complete, skip, update, remove, add_reward, or give_reward"
        ))),
    }
}

// A tied best score is a request for clarification, never a choice by row order.
fn unique_match<T>(
    values: impl IntoIterator<Item = T>,
    name: &str,
    label: impl Fn(&T) -> &str,
) -> Option<T> {
    let mut best = None;
    let mut score = 0;
    for value in values {
        let next = fuzzy_match_score(name, label(&value));
        if next > score {
            score = next;
            best = Some(value);
        } else if next == score {
            best = None;
        }
    }
    best
}

fn propose_list(
    store: &Store,
    args: &Json,
    id: String,
    role: Role,
    unresolved: &mut std::collections::BTreeSet<RowId>,
) -> Result<std::result::Result<ActionProposal, String>> {
    let Some(op) = str_arg(args, &["op", "action"]).map(|s| s.to_ascii_lowercase()) else {
        return Ok(Err(
            "give op: create_list, add_items, tick, untick, remove_items, or clear_ticked".into(),
        ));
    };
    let list_name_arg = str_arg(args, &["list", "name"]);

    let all = store.lists()?;
    if matches!(op.as_str(), "create_list" | "create" | "new_list") {
        if role != Role::GrownUp {
            return Ok(Err("only a grown-up can create a new list".into()));
        }
        let Some(name) = list_name_arg else {
            return Ok(Err("give the new list name (in list)".into()));
        };
        let plain_new = homefellow_protocol::plain_name(&name);
        if let Some(existing) = all
            .iter()
            .find(|l| homefellow_protocol::plain_name(&l.name) == plain_new)
        {
            if let Err(note) = crate::family_lists::resolve_list(&all, &name, unresolved) {
                return Ok(Err(note));
            }
            return Ok(Err(format!(
                "a list called {:?} already exists. Use lists to read it or list_write with add_items to add items.",
                existing.name
            )));
        }
        let initial_items = split_list_arg(args, &["items", "item"]);
        let mut details = vec![field("List", name.clone())];
        if !initial_items.is_empty() {
            details.push(field("Items", initial_items.join(", ")));
        }
        let payload = json!({
            "list_name": name,
            "items": initial_items,
        });
        return Ok(Ok(ActionProposal {
            id,
            domain: ProposalDomain::List,
            op: "create_list".into(),
            is_additive: true,
            confirm_label: "Create list".into(),
            title: name,
            details,
            payload,
            status: ProposalStatus::Pending,
        }));
    }

    let chosen = match list_name_arg.as_deref() {
        Some(name) => match crate::family_lists::resolve_list(&all, name, unresolved) {
            Ok(found) => found,
            Err(note) => return Ok(Err(note)),
        },
        None if args.get("list").is_some() || args.get("name").is_some() => {
            return Ok(Err("Give a list name or omit it for Groceries.".into()));
        }
        None => all.iter().find(|list| list.groceries),
    };
    let Some(target) = chosen else {
        return Ok(Err("No matching list found. Check Lists first.".into()));
    };
    let list_id = target.id.clone();
    let list_name = target.name.clone();
    let default_has_namesake = list_name_arg
        .is_none()
        .then(|| lists::has_namesake(&all, &list_name));
    let list_label = if default_has_namesake == Some(true) {
        format!("{list_name} (built-in)")
    } else {
        list_name.clone()
    };
    match op.as_str() {
        "add_items" | "add" => {
            let items = split_list_arg(args, &["items", "item", "text"]);
            if items.is_empty() {
                return Ok(Err("give at least one item to add (in items)".into()));
            }
            let confirm_label = lists::add_label(items.len());
            let details = vec![
                field("List", list_label),
                field("Items", items.join(", ")),
            ];
            let payload = json!({
                "list_id": list_id.to_text(),
                "list_private": target.private,
                "list_query": list_name_arg,
                "default_has_namesake": default_has_namesake,
                "list_name": list_name,
                "items": items,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::List,
                op: "add_items".into(),
                is_additive: true,
                confirm_label,
                title: format!("Add to {list_name}"),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "tick" | "check" | "untick" | "uncheck" | "remove_items" | "remove" => {
            let is_remove = matches!(op.as_str(), "remove_items" | "remove");
            let is_untick = matches!(op.as_str(), "untick" | "uncheck");
            if is_remove && role != Role::GrownUp {
                return Ok(Err("only a grown-up can remove items from a list".into()));
            }
            let wanted = split_list_arg(args, &["items", "item", "text"]);
            if wanted.is_empty() {
                return Ok(Err("give at least one item name (in items)".into()));
            }
            let Some(view) = store.list(&list_id)? else {
                return Ok(Err(format!("list {list_name:?} is not available")));
            };
            let pool = if is_untick { &view.ticked } else { &view.to_get };
            let mut matched_ids = Vec::new();
            let mut matched_names = Vec::new();
            for w in &wanted {
                if let Some(item) = unique_match(pool.iter(), w, |item| &item.text) {
                    if !matched_ids.contains(&item.id) {
                        matched_ids.push(item.id.clone());
                        matched_names.push(item.text.clone());
                    }
                }
            }
            if matched_ids.is_empty() {
                return Ok(Err(format!(
                    "none of {} found on {list_name}",
                    wanted.join(", ")
                )));
            }
            let canonical_op = if is_remove {
                "remove_items"
            } else if is_untick {
                "untick"
            } else {
                "tick"
            };
            let confirm_label = if is_remove {
                "Remove items".into()
            } else if is_untick {
                "Untick items".into()
            } else {
                "Tick off".into()
            };
            let details = vec![
                field("List", list_label),
                field("Items", matched_names.join(", ")),
            ];
            let payload = json!({
                "list_id": list_id.to_text(),
                "list_private": target.private,
                "list_query": list_name_arg,
                "default_has_namesake": default_has_namesake,
                "list_name": list_name,
                "item_ids": matched_ids.iter().map(RowId::to_text).collect::<Vec<_>>(),
                "items": matched_names,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::List,
                op: canonical_op.into(),
                is_additive: false,
                confirm_label,
                title: list_name,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "clear_ticked" => {
            if role != Role::GrownUp {
                return Ok(Err("only a grown-up can clear ticked items".into()));
            }
            let Some(view) = store.list(&list_id)? else {
                return Ok(Err("no matching list found".into()));
            };
            if view.ticked.is_empty() {
                return Ok(Err("there are no ticked items to clear".into()));
            }
            let items: Vec<_> = view.ticked.iter().map(|item| item.text.as_str()).collect();
            let details = vec![field("List", list_label), field("Action", "Clear all ticked items"), field("Items", items.join(", "))];
            let payload = json!({
                "list_id": list_id.to_text(),
                "list_private": target.private,
                "list_query": list_name_arg,
                "default_has_namesake": default_has_namesake, "list_name": list_name,
                "items": items, "item_ids": view.ticked.iter().map(|item| item.id.to_text()).collect::<Vec<_>>(),
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::List,
                op: "clear_ticked".into(),
                is_additive: false,
                confirm_label: "Clear ticked".into(),
                title: list_name,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        other => Ok(Err(format!(
            "unknown list_write op {other:?}; use create_list, add_items, tick, untick, remove_items, or clear_ticked"
        ))),
    }
}

/// A malformed object must not turn a multi-field edit into a successful
/// partial save (or an empty, name-only addition).
fn parse_fields_json(args: &Json) -> Option<Map<String, Json>> {
    match args.get("fields_json").or_else(|| args.get("fields")) {
        None | Some(Json::Null) => Some(Map::new()),
        Some(Json::Object(fields)) => Some(fields.clone()),
        Some(Json::String(raw)) if raw.trim().is_empty() => Some(Map::new()),
        Some(Json::String(raw)) => serde_json::from_str(raw).ok(),
        _ => None,
    }
}

impl ActionProposal {
    // Check the original card even if a client tries to change its target
    // kind. Approval can happen after another adult changes the app switch.
    fn check_app(&self, store: &Store) -> Result<()> {
        let app = match self.domain {
            ProposalDomain::List => App::Lists,
            ProposalDomain::Contact => App::Contacts,
            ProposalDomain::Todo
                if matches!(self.op.as_str(), "add_reward" | "give_reward")
                    || str_arg(&self.payload, &["kind"]).as_deref() == Some("chore") =>
            {
                App::Chores
            }
            _ => return Ok(()),
        };
        if store.app_switched_off(app.key())? {
            return crate::edits::refuse(crate::edits::Refusal::RecordChanged);
        }
        Ok(())
    }
}

#[cfg(any(feature = "agent", target_os = "ios", target_os = "wasi"))]
impl ActionProposal {
    fn home_targets(&self) -> impl Iterator<Item = RowId> + '_ {
        ["entity_id", "subject_id", "provider_id"]
            .into_iter()
            .filter_map(|key| {
                self.payload
                    .get(key)?
                    .as_str()
                    .and_then(|v| RowId::parse(v).ok())
            })
    }

    /// Resolving a tied page by trying a more specific name in the same
    /// model turn is not user confirmation. Unrelated drafts can proceed.
    pub fn unresolved_page(&self, unresolved: &std::collections::BTreeSet<RowId>) -> bool {
        self.domain == ProposalDomain::Home
            && self.home_targets().any(|id| unresolved.contains(&id))
    }

    pub(super) fn unresolved_list(&self, unresolved: &std::collections::BTreeSet<RowId>) -> bool {
        self.domain == ProposalDomain::List
            && self.payload["list_id"]
                .as_str()
                .and_then(|s| RowId::parse(s).ok())
                .is_some_and(|id| unresolved.contains(&id))
    }

    /// An exact tool argument can still be a model's guess. With Auto Add
    /// on, review additions to a page when several items share its kind.
    pub fn needs_target_check(&self, store: &Store) -> Result<bool> {
        if self.domain == ProposalDomain::List && self.op == "add_items" {
            let name = self.payload["list_name"].as_str().unwrap_or_default();
            let plain = homefellow_protocol::plain_name(name);
            let exact = self.payload["list_query"]
                .as_str()
                .is_none_or(|query| homefellow_protocol::plain_name(query) == plain);
            return Ok(!exact || lists::has_namesake(&store.lists()?, name));
        }
        if self.domain != ProposalDomain::Home
            || !matches!(
                self.op.as_str(),
                "set_detail" | "add_note" | "link_provider"
            )
        {
            return Ok(false);
        }
        let home = store.home_lists()?;
        let groups = [
            &home.animals,
            &home.vehicles,
            &home.appliances,
            &home.providers,
        ];
        Ok(self.home_targets().any(|id| {
            if home.people.iter().any(|person| person.id == id) {
                return false;
            }
            groups
                .iter()
                .find_map(|records| {
                    let item = records.iter().find(|row| row.id == id)?;
                    Some(
                        records
                            .iter()
                            .any(|row| row.id != id && row.kind == item.kind),
                    )
                })
                .unwrap_or(true)
        }))
    }
}

/// Changes need a single, unambiguous target. The card should distinguish
/// similarly named appliances, vehicles and policies even after clarification.
fn household_target(store: &Store, name: &str) -> Result<Option<(RowId, String)>> {
    let Some(hit) = store.household_edit_target(name)? else {
        return Ok(None);
    };
    let context = match hit.entity_type {
        crate::home::EntityType::Provider => {
            let focus = store.provider_focuses()?.remove(&hit.id).map(|f| f.label);
            focus
                .into_iter()
                .chain(
                    store
                        .provider_subjects(&hit.id)?
                        .into_iter()
                        .map(|j| j.other_name)
                        .take(3),
                )
                .collect::<Vec<_>>()
                .join(", ")
        }
        crate::home::EntityType::Appliance => store
            .row("appliance", &hit.id)?
            .and_then(|r| r.get("location").as_text().map(str::to_owned))
            .unwrap_or_default(),
        crate::home::EntityType::Vehicle => store
            .row("vehicle", &hit.id)?
            .and_then(|r| match r.get("year") {
                Value::Number(y) => Some(y.to_string()),
                _ => None,
            })
            .unwrap_or_default(),
        _ => String::new(),
    };
    let label = if context.is_empty() || hit.name.contains(&context) {
        hit.name
    } else {
        format!("{} ({context})", hit.name)
    };
    Ok(Some((hit.id, label)))
}

fn household_scope(query: &str) -> bool {
    query.eq_ignore_ascii_case("household") || query.eq_ignore_ascii_case("home")
}

// A malformed or contradictory selector cannot disappear behind another alias.
fn provider_selector<'a>(args: &'a Json, keys: &[&str]) -> Option<&'a str> {
    let mut supplied = keys.iter().filter_map(|key| args.get(*key));
    let first = supplied.next()?.as_str()?.trim();
    (!first.is_empty()
        && supplied.all(|v| {
            v.as_str()
                .is_some_and(|s| first.eq_ignore_ascii_case(s.trim()))
        }))
    .then_some(first)
}

struct ProviderTarget {
    id: RowId,
    label: String,
    does: Option<String>,
}

fn provider_target(
    store: &Store,
    query: &str,
    pending: &[ActionProposal],
) -> Result<Option<ProviderTarget>> {
    if household_scope(query) {
        return Ok(None);
    }
    let words = crate::search::search_words(query);
    let mut drafts = pending.iter().filter(|card| {
        card.domain == ProposalDomain::Home
            && card.op == "add_entity"
            && card.status == ProposalStatus::Pending
            && card.payload["fields"]["type"] == "provider"
            && card.payload["name"]
                .as_str()
                .is_some_and(|n| crate::search::search_words(n) == words)
    });
    if let Some(card) = drafts.next() {
        if words.is_empty()
            || drafts.next().is_some()
            || store
                .find(query, 2)?
                .iter()
                .any(|hit| !hit.gone && hit.score >= 80)
        {
            return Ok(None);
        }
        let Some(id) = card.payload["new_provider_id"]
            .as_str()
            .and_then(|s| RowId::parse(s).ok())
        else {
            return Ok(None);
        };
        return Ok(Some(ProviderTarget {
            id,
            label: card.title.clone(),
            does: card.payload["fields"]["does"].as_str().map(str::to_owned),
        }));
    }
    let Some((id, label)) = household_target(store, query)? else {
        return Ok(None);
    };
    if !store.live("entity", &id)? || store.entity_type(&id)? != Some(crate::EntityType::Provider) {
        return Ok(None);
    }
    let does = store
        .row("provider", &id)?
        .and_then(|row| row.get("does").as_text().map(str::to_owned));
    Ok(Some(ProviderTarget { id, label, does }))
}

// Use the same grouped relationships as the page. Only an unambiguous
// live job can supply an omitted role, regardless of the directory category.
fn provider_job(
    store: &Store,
    provider: &RowId,
    subject: Option<&RowId>,
    role: Option<&str>,
) -> Result<Option<crate::home::Job>> {
    let mut matches = store
        .provider_subjects(provider)?
        .into_iter()
        .filter(|job| {
            job.other.as_ref() == subject && role.is_none_or(|r| job.job.as_deref() == Some(r))
        });
    Ok(matches.next().filter(|_| matches.next().is_none()))
}

fn provider_changed() -> CoreError {
    CoreError::Refused(crate::edits::Refusal::RecordChanged)
}

fn save_provider_link(
    store: &mut Store,
    by: &RowId,
    p: &Json,
    unlink: bool,
    opts: &SaveOptions,
) -> Result<Done> {
    if store.conn.is_autocommit() {
        return crate::save::edit_group(store, |store| {
            save_provider_link(store, by, p, unlink, opts)
        });
    }
    let id = |key: &str| {
        RowId::parse(p[key].as_str().ok_or_else(provider_changed)?).map_err(|_| provider_changed())
    };
    if let Some(saved) = store.repeated(opts)? {
        let result = if unlink {
            id("use_id")?
        } else {
            saved.ids.first().cloned().ok_or_else(provider_changed)?
        };
        return Ok(Done::from_saved(result, &saved));
    }
    let query = p["subject_query"].as_str().ok_or_else(provider_changed)?;
    let subject = if household_scope(query) {
        if p.get("subject_id") != Some(&Json::Null) {
            return Err(provider_changed());
        }
        None
    } else {
        let subject = id("subject_id")?;
        if !store
            .household_edit_target(query)?
            .is_some_and(|hit| hit.id == subject && !hit.gone)
        {
            return Err(provider_changed());
        }
        Some(subject)
    };
    let provider = id("provider_id")?;
    let query = p["provider_query"].as_str().ok_or_else(provider_changed)?;
    let target = provider_target(store, query, &[])?.ok_or_else(provider_changed)?;
    if target.id != provider || subject.as_ref() == Some(&provider) {
        return Err(provider_changed());
    }
    let role = checked_provider_role(p, &p["role"])?;
    let implicit = p["role_inferred"].as_bool().ok_or_else(provider_changed)?;
    if !unlink {
        if implicit && target.does.as_deref() != Some(role) {
            return Err(provider_changed());
        }
        if let Some(existing) = store.find_use(subject.as_ref(), &provider, role)? {
            return store.unchanged_returning(existing.clone(), &[existing], opts);
        }
        return store.add_use(by, subject.as_ref(), &provider, role, opts);
    }
    let selected = id("use_id")?;
    let current = provider_job(
        store,
        &provider,
        subject.as_ref(),
        (!implicit).then_some(role),
    )?;
    if !current.is_some_and(|job| job.id == selected && job.job.as_deref() == Some(role))
        || p["use_revision"] != store.row_revision("uses", &selected)?
    {
        return Err(provider_changed());
    }
    store.remove_use(by, &selected, opts)
}

fn propose_home(
    store: &Store,
    args: &Json,
    today: FullDate,
    id: String,
    role: Role,
    pending: &[ActionProposal],
) -> Result<std::result::Result<ActionProposal, String>> {
    let Some(op) = str_arg(args, &["op", "action"]).map(|s| s.to_ascii_lowercase()) else {
        return Ok(Err(
            "give op: add_entity, update_entity, mark_gone, link_provider, unlink_provider, add_note, update_note, or remove_note".into(),
        ));
    };
    let Some(name) = str_arg(args, &["name", "entity", "about"]) else {
        return Ok(Err("give the entity name".into()));
    };

    match op.as_str() {
        "add_entity" | "create_entity" | "add" => {
            let raw_etype = str_arg(args, &["entity_type", "type"])
                .unwrap_or_else(|| "person".into())
                .to_ascii_lowercase();
            let (etype, inferred_kind): (String, Option<&'static str>) = match raw_etype.as_str() {
                "pet" => ("animal".into(), None),
                "dog" | "puppy" => ("animal".into(), Some("dog")),
                "cat" | "kitten" => ("animal".into(), Some("cat")),
                "bird" => ("animal".into(), Some("bird")),
                "fish" => ("animal".into(), Some("fish")),
                "rabbit" | "bunny" => ("animal".into(), Some("rabbit")),
                "car" | "suv" | "truck" | "van" | "minivan" | "sedan" | "wagon" | "crossover"
                | "ev" => ("vehicle".into(), Some("car")),
                "motorcycle" | "motorbike" => ("vehicle".into(), Some("motorcycle")),
                "bike" | "bicycle" => ("vehicle".into(), Some("bicycle")),
                "boat" => ("vehicle".into(), Some("boat")),
                "trailer" => ("vehicle".into(), Some("trailer")),
                "furnace" => ("appliance".into(), Some("furnace")),
                "ac" | "air_conditioner" | "air conditioner" | "hvac" => {
                    ("appliance".into(), Some("air_conditioner"))
                }
                "boiler" => return Ok(Err("Clarify what the boiler heats. Use appliance with kind other for a named boiler.".into())),
                "water_heater" | "water heater" => {
                    ("appliance".into(), Some("water_heater"))
                }
                "fridge" | "refrigerator" => ("appliance".into(), Some("fridge")),
                "dishwasher" => ("appliance".into(), Some("dishwasher")),
                "oven" | "stove" | "range" => ("appliance".into(), Some("oven")),
                "washer" | "washing machine" => ("appliance".into(), Some("washer")),
                "dryer" => ("appliance".into(), Some("dryer")),
                "smoke_alarm" | "smoke alarm" | "smoke detector" => {
                    ("appliance".into(), Some("smoke_alarm"))
                }
                _ => (raw_etype, None),
            };
            let Some(mut fields) = parse_fields_json(args) else {
                return Ok(Err("Give fields_json as one JSON object with the fields to add.".into()));
            };
            fields.insert("type".into(), json!(etype));
            if let Some(k) = inferred_kind {
                fields.entry("kind").or_insert(json!(k));
            }
            if let Some(r) = str_arg(args, &["role", "kind", "does"]) {
                let r_low = r.to_ascii_lowercase();
                match etype.as_str() {
                    "person" => {
                        fields.entry("role").or_insert(json!(r_low));
                    }
                    "animal" => {
                        let k = canonical_animal_kind(&r_low);
                        fields.entry("kind").or_insert(json!(k));
                        if !is_bare_animal_kind(&r_low) {
                            fields.entry("breed").or_insert(json!(r.trim()));
                        }
                    }
                    "vehicle" | "appliance" => {
                        fields.entry("kind").or_insert(json!(r_low));
                    }
                    _ => {}
                }
            }
            if etype == "provider" {
                if let Err(note) = provider_fields(args, &mut fields) {
                    return Ok(Err(note));
                }
            } else if matches!(etype.as_str(), "appliance" | "vehicle") {
                for key in ["make", "model", "serial", "location", "plate", "vin"] {
                    if let Some(v) = str_arg(args, &[key]) {
                        fields.entry(key.to_owned()).or_insert(json!(v));
                    }
                }
            } else if etype == "animal" {
                for key in ["breed", "microchip"] {
                    if let Some(v) = str_arg(args, &[key]) {
                        fields.entry(key.to_owned()).or_insert(json!(v));
                    }
                }
                if let Some(raw_kind) = fields.get("kind").and_then(Json::as_str).map(str::to_owned) {
                    fields.insert("kind".into(), json!(canonical_animal_kind(&raw_kind)));
                } else {
                    let hint = fields
                        .get("breed")
                        .and_then(Json::as_str)
                        .map(str::to_owned)
                        .or_else(|| str_arg(args, &["text"]));
                    if let Some(h) = hint {
                        let k = canonical_animal_kind(&h);
                        if k != "other" {
                            fields.insert("kind".into(), json!(k));
                        }
                    }
                }
            }
            if etype == "appliance" {
                if let Err(note) = installation_fields(&mut fields, None) {
                    return Ok(Err(note));
                }
            }
            if let Err(note) = home_fields(&etype, &mut fields, &mut None) {
                return Ok(Err(note));
            }
            let added = match take_home_details(&etype, &mut fields) {
                Ok(added) => added,
                Err(note) => return Ok(Err(note)),
            };
            for spec in added.keys().filter_map(|key| crate::schema::detail(key)) {
                if fields.get(spec.kind_column()).and_then(Json::as_str)
                    .is_some_and(|k| !spec.kinds.contains(&k)) {
                    return Ok(Err(format!("{} does not apply to this item.", spec.label)));
                }
            }
            // Validate against real NewEntity deserialization right away!
            let check_val = json!({ "name": name, "fields": fields });
            if let Err(e) = serde_json::from_value::<NewEntity>(check_val) {
                return Ok(Err(format!(
                    "invalid fields for {etype} {name:?}: {e}"
                )));
            }
            let type_label = match etype.as_str() {
                "person" => "person",
                "animal" => "pet",
                "vehicle" => "vehicle",
                "appliance" => "appliance",
                "provider" => "provider",
                _ => "item",
            };
            let mut details = vec![field("Type", type_label)];
            for (k, v) in &fields {
                if k == "type" {
                    continue;
                }
                details.push(home_field(&etype, k, v));
            }
            let mut payload = json!({"name": name, "fields": fields});
            if etype == "provider" && fields.get("does").is_some_and(Json::is_string) {
                payload["checked_role"] = fields["does"].clone();
            }
            if !added.is_empty() {
                for (key, v) in &added {
                    let text = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
                    details.push(detail_field(key, &text));
                }
                payload["details"] = Json::Object(added);
            }
            if etype == "provider" {
                // A chained link must wait for this particular addition. Reuse
                // its proposed ID on repeated calls so turn deduplication holds.
                let prior = pending.iter().find(|card| {
                    card.domain == ProposalDomain::Home && card.op == "add_entity"
                        && card.payload["name"] == payload["name"]
                        && card.payload["fields"] == payload["fields"]
                        && card.payload["details"] == payload["details"]
                });
                payload["new_provider_id"] = prior.and_then(|card| card.payload.get("new_provider_id"))
                    .cloned().unwrap_or_else(|| json!(RowId::random().to_text()));
            }
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Home,
                op: "add_entity".into(),
                is_additive: !fields.contains_key("account") && !fields.contains_key("vin"),
                confirm_label: format!("Add {type_label}"),
                title: name,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "update_entity" | "update" | "set_detail" | "update_detail" => {
            let Some((ent_id, ent_name)) = household_target(store, &name)? else {
                return Ok(Err(format!("could not identify one record for {name:?}. Check entity_page and clarify which record to change")));
            };
            let Some(entity) = store.row("entity", &ent_id)? else {
                return Ok(Err("That page is no longer available.".into()));
            };
            let existing_type = entity.get("type").as_text().unwrap_or_default();
            let detail_only = matches!(op.as_str(), "set_detail" | "update_detail");
            let Some(mut fields) = parse_fields_json(args) else {
                return Ok(Err("Give fields_json as one JSON object with the fields to change.".into()));
            };
            if detail_only && !fields.is_empty() {
                return Ok(Err("Use update_entity to change fields and a detail together.".into()));
            }
            if !detail_only && existing_type == "provider" {
                if let Err(note) = provider_fields(args, &mut fields) {
                    return Ok(Err(note));
                }
            } else if !detail_only && matches!(existing_type, "appliance" | "vehicle") {
                for key in ["make", "model", "serial", "location", "plate", "vin"] {
                    if let Some(v) = str_arg(args, &[key]) {
                        fields.entry(key.to_owned()).or_insert(json!(v));
                    }
                }
            }
            let mut detail = str_arg(args, &["detail_name", "key", "field"])
                .zip(str_arg(args, &["detail_value", "value"]).or_else(||
                    args.get("value").and_then(Json::as_bool).map(|b| b.to_string())))
                .or_else(|| str_arg(args, &["text"]).and_then(|t| {
                    t.split_once(':').map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
                }))
                .filter(|(k, v)| !k.is_empty() && !v.is_empty());
            if detail_only && detail.is_none() {
                return Ok(Err("give detail as text=\"Key: Value\"".into()));
            }
            if existing_type == "appliance" {
                let date = detail.take_if(|(k, v)| installation_key(k)
                    || (normalized_field_key(k) == "installed_between" && installation_date(v).is_some()));
                if let Err(note) = installation_fields(&mut fields, date.as_ref().map(|(_, v)| v.as_str())) {
                    return Ok(Err(note));
                }
                if let Some((_, range)) = detail.as_ref().filter(|(k, _)| normalized_field_key(k) == "installed_between") {
                    if !crate::schema::installed_between_fits(&Value::text(range)) {
                        return Ok(Err("For a known installation year use installed in fields_json.".into()));
                    }
                    if fields.contains_key("installed")
                        || legacy_installation(&entity).is_some()
                        || store.row("appliance", &ent_id)?.is_some_and(|r| !r.get("installed").is_null()) {
                        return Ok(Err("An installation date takes precedence over an estimate. Clarify which date to save.".into()));
                    }
                }
            }
            if let Err(note) = home_fields(existing_type, &mut fields, &mut detail) {
                return Ok(Err(note));
            }
            let extra = match take_home_details(existing_type, &mut fields) {
                Ok(extra) => extra,
                Err(note) => return Ok(Err(note)),
            };
            for (key, v) in extra {
                if detail.is_some() {
                    return Ok(Err("Change one named detail at a time.".into()));
                }
                detail = Some((key, v.as_str().map_or_else(|| v.to_string(), str::to_owned)));
            }
            if let Some((name, value)) = &mut detail {
                if let Some(spec) = canonical_core_detail_key(name).as_deref().and_then(crate::schema::detail) {
                    if spec.table != existing_type {
                        return Ok(Err("That detail belongs to a different type of record.".into()));
                    }
                    let row = store.row(existing_type, &ent_id)?;
                    let kind = fields.get(spec.kind_column()).and_then(Json::as_str)
                        .or_else(|| row.as_ref()?.get(spec.kind_column()).as_text());
                    if kind.is_some_and(|k| !spec.kinds.contains(&k)) {
                        return Ok(Err("That detail does not apply to this item.".into()));
                    }
                    match detail_value(spec.id, value) {
                        Ok(Value::Text(canonical)) => *value = canonical,
                        Ok(_) => (),
                        Err(note) => return Ok(Err(note)),
                    }
                }
                *name = match saved_detail_name(&entity, name) {
                    Ok(saved) => saved,
                    Err(note) => return Ok(Err(note)),
                };
            }
            let (detail_name, detail_value) = detail.unzip();
            let new_name = if detail_only { None } else { str_arg(args, &["new_name"]) };
            if role == Role::Child
                && existing_type == "person"
                && (fields.contains_key("role") || fields.contains_key("lives_here"))
            {
                return Ok(Err("a child's device cannot change person role settings".into()));
            }
            if fields.is_empty() && detail_name.is_none() && new_name.is_none() {
                return Ok(Err(
                    "give fields_json, detail_name + detail_value, or new_name for op=update_entity".into(),
                ));
            }
            // If the model used op=update_entity strictly to set a single entity detail (e.g.
            // text="filter size: 20x25x4"), normalize to set_detail so typed schema details like
            // `filter_size` / `water_filter_model` route through `Store::set_detail` consistently.
            if fields.is_empty() && new_name.is_none() {
                if let (Some(dn), Some(dv)) = (detail_name.as_ref(), detail_value.as_ref()) {
                    return detail_proposal(&entity, id, &ent_id, &ent_name, dn, dv).map(Ok);
                }
            }
            let mut details = Vec::new();
            if let Some(nn) = &new_name {
                details.push(field("New name", nn.clone()));
            }
            let typed_fields = if !fields.is_empty() {
                fields.insert("type".into(), json!(existing_type));
                if let Err(e) = serde_json::from_value::<EntityChange>(json!({ "fields": fields })) {
                    return Ok(Err(format!("invalid field update for {ent_name:?}: {e}")));
                }
                for (k, v) in &fields {
                    if k != "type" {
                        // One protected slot per provider. Make a replacement explicit even
                        // if the family called the old and new numbers different things.
                        if matches!(k.as_str(), "account" | "vin") {
                            if let Some(old) = store.row(existing_type, &ent_id)?
                                .as_ref().and_then(|row| row.get(k).as_text()) {
                                let label = if k == "vin" { "Replace saved VIN" } else { "Replace saved number" };
                                details.push(field(label, crate::lookups::masked(old)));
                            }
                        }
                        details.push(home_field(existing_type, k, v));
                    }
                }
                Some(Json::Object(fields))
            } else {
                None
            };
            if let (Some(dn), Some(dv)) = (&detail_name, &detail_value) {
                details.push(detail_field(dn, dv));
            }
            let mut payload = json!({
                "entity_id": ent_id.to_text(),
                "entity_name": ent_name,
                "new_name": new_name,
                "fields": typed_fields,
                "detail_name": detail_name,
                "detail_value": detail_value,
            });
            if existing_type == "provider" && payload["fields"]["does"].is_string() {
                payload["checked_role"] = payload["fields"]["does"].clone();
            }
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Home,
                op: "update_entity".into(),
                is_additive: false,
                confirm_label: "Update page".into(),
                title: ent_name,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "mark_gone" => {
            if role != Role::GrownUp {
                return Ok(Err("only a grown-up can mark something gone".into()));
            }
            let Some((ent_id, ent_name)) = household_target(store, &name)? else {
                return Ok(Err(format!("could not identify one record for {name:?}. Check entity_page and clarify which record to change")));
            };
            let reasons = ["text", "why", "reason"];
            if reasons.iter().any(|key| {
                args[*key].as_str().map(str::trim) == Some(crate::deleting::ADDED_BY_MISTAKE)
            }) {
                return Ok(Err("That reason is reserved for deletion. Use a different reason for leaving.".into()));
            }
            let why = str_arg(args, &reasons);
            let mut details = vec![field("Action", "Mark as no longer part of household")];
            if let Some(w) = &why {
                details.push(field("Reason", w.clone()));
            }
            let payload = json!({
                "entity_id": ent_id.to_text(),
                "entity_name": ent_name,
                "why": why,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Home,
                op: "mark_gone".into(),
                is_additive: false,
                confirm_label: "Mark gone".into(),
                title: ent_name,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "link_provider" | "unlink_provider" => {
            let _snapshot = store.household_snapshot()?;
            let is_unlink = op == "unlink_provider";
            let (Some(first), Some(second)) = (
                provider_selector(args, &["name", "entity", "about", "subject"]),
                provider_selector(args, &["provider", "provider_name", "text"]),
            ) else {
                return Ok(Err("Name one provider and a subject. Say home or household explicitly for a household job.".into()));
            };
            let pending = if is_unlink { &[][..] } else { pending };
            let (raw_subject, raw_provider, target) = if let Some(target) = provider_target(store, second, pending)? {
                (first, second, target)
            } else if let Some(target) = provider_target(store, first, pending)? {
                // A swapped pair still needs an explicit, uniquely resolved subject.
                (second, first, target)
            } else {
                return Ok(Err("Identify one provider. Check entity_page before linking.".into()));
            };
            let subject = if household_scope(raw_subject) {
                None
            } else {
                let Some((id, label)) = household_target(store, raw_subject)? else {
                    return Ok(Err(format!("Clarify who or what {raw_subject:?} refers to.")));
                };
                if id == target.id || !store.live("entity", &id)? {
                    return Ok(Err("Choose a different active subject or explicitly say household.".into()));
                }
                Some((id, label))
            };
            let ProviderTarget { id: provider, label: resolved_prov, does: inferred_does } = target;
            let requested = match provider_role(args) {
                Ok(role) => role,
                Err(note) => return Ok(Err(note)),
            };
            let selected = if is_unlink {
                let Some(job) = provider_job(store, &provider, subject.as_ref().map(|(id, _)| id), requested)? else {
                    return Ok(Err("Identify one linked job to remove. Check entity_page and clarify the role.".into()));
                };
                Some(job)
            } else {
                None
            };
            let role_word = match &selected {
                Some(job) => job.job.as_deref().filter(|r| canonical_provider_role(r) == Some(*r)),
                None => requested.or_else(|| inferred_does.as_deref().and_then(canonical_provider_role)),
            };
            let Some(role_word) = role_word else {
                return Ok(Err(CLARIFY_ROLE.into()));
            };
            let subject_label = subject
                .as_ref()
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| "Household".into());
            let details = vec![
                field("For", subject_label.clone()),
                field("Provider", resolved_prov.clone()),
                field("Role", role_word),
            ];
            let mut payload = json!({
                "subject_id": subject.map(|(id, _)| id.to_text()),
                "subject_query": raw_subject,
                "provider_id": provider.to_text(),
                "provider_query": raw_provider,
                "role_inferred": requested.is_none(),
                "provider_name": resolved_prov,
                "role": role_word,
                "checked_role": role_word,
            });
            if let Some(job) = selected {
                payload["use_id"] = json!(job.id.to_text());
                payload["use_revision"] = json!(store.row_revision("uses", &job.id)?);
            }
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Home,
                op: op.clone(),
                is_additive: !is_unlink,
                confirm_label: if is_unlink {
                    "Unlink provider"
                } else {
                    "Link provider"
                }
                .into(),
                title: format!("{resolved_prov} ({subject_label})"),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "add_note" => {
            let Some((ent_id, ent_name)) = household_target(store, &name)? else {
                return Ok(Err(format!("could not identify one record for {name:?}. Check entity_page and clarify which record to change")));
            };
            let Some(text) = str_arg(args, &["text", "note", "notes"]) else {
                return Ok(Err("give the note text (in text)".into()));
            };
            let on = str_arg(args, &["on", "date"])
                .and_then(|s| parse_loose_date(&s, today))
                .unwrap_or(today);
            let details = vec![
                field("On", ent_name.clone()),
                field("Date", friendly_date(on)),
                field("Note", text.clone()),
            ];
            let payload = json!({
                "entity_id": ent_id.to_text(),
                "entity_name": ent_name,
                "on": on.to_text(),
                "text": text,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Home,
                op: "add_note".into(),
                is_additive: true,
                confirm_label: "Save note".into(),
                title: format!("Note on {ent_name}"),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "update_note" | "remove_note" => {
            let is_remove = op == "remove_note";
            let Some((ent_id, ent_name)) = household_target(store, &name)? else {
                return Ok(Err(format!("could not identify one record for {name:?}. Check entity_page and clarify which record to change")));
            };
            let notes = store.notes(&ent_id)?;
            // Replacement text is never evidence of which existing note to overwrite.
            let query = str_arg(args, if is_remove { &["match_text", "text", "note"] } else { &["match_text"] });
            let mut matches = notes.iter().filter(|n| {
                query.as_ref().is_none_or(|q| n.text.to_lowercase().contains(&q.to_lowercase()))
            });
            let Some(note) = matches.next() else {
                return Ok(Err(format!("no matching visible note on {ent_name}")));
            };
            if matches.next().is_some() {
                return Ok(Err(format!("more than one note matches on {ent_name}. Clarify which note and supply match_text")));
            }
            if is_remove {
                let details = vec![
                    field("On", ent_name.clone()),
                    field("Note", note.text.clone()),
                ];
                let payload = json!({
                    "note_id": note.id.to_text(),
                    "note_revision": note.edit_revision,
                    "entity_id": ent_id.to_text(),
                    "match_text": query,
                    "entity_name": ent_name,
                });
                return Ok(Ok(ActionProposal {
                    id,
                    domain: ProposalDomain::Home,
                    op: "remove_note".into(),
                    is_additive: false,
                    confirm_label: "Remove note".into(),
                    title: format!("Remove note on {ent_name}"),
                    details,
                    payload,
                    status: ProposalStatus::Pending,
                }));
            }
            let Some(new_text) = str_arg(args, &["text", "new_text"]) else {
                return Ok(Err("give updated note text (in text)".into()));
            };
            let details = vec![
                field("On", ent_name.clone()),
                field("Current", note.text.clone()),
                field("Updated", new_text.clone()),
            ];
            let payload = json!({
                "note_id": note.id.to_text(),
                "note_revision": note.edit_revision,
                "entity_id": ent_id.to_text(),
                "match_text": query,
                "entity_name": ent_name,
                "text": new_text,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Home,
                op: "update_note".into(),
                is_additive: false,
                confirm_label: "Update note".into(),
                title: format!("Update note on {ent_name}"),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "remove_detail" | "delete_detail" => {
            let Some((ent_id, ent_name)) = household_target(store, &name)? else {
                return Ok(Err(format!("could not identify one record for {name:?}. Check entity_page and clarify which record to change")));
            };
            let Some(raw_key) = str_arg(args, &["detail_name", "key", "field", "text"]) else {
                return Ok(Err("give the detail name to remove (in text)".into()));
            };
            let key_clean = raw_key.split(':').next().unwrap_or(&raw_key).trim();
            let Some(entity) = store.row("entity", &ent_id)? else {
                return Ok(Err("That page is no longer available.".into()));
            };
            if entity.get("type").as_text() == Some("appliance") && installation_key(key_clean) {
                return Ok(Err("Installed is a built-in date. To clear it, use update_entity with installed set to null in fields_json.".into()));
            }
            let table = entity.get("type").as_text().unwrap_or_default();
            if let Some(column) = crate::home::fields::column(table, key_clean) {
                return Ok(Err(format!("Use update_entity to clear the built-in {column} field.")));
            }
            let key_clean = crate::home::fields::detail(table, key_clean).unwrap_or(key_clean);
            let key_clean = match saved_detail_name(&entity, key_clean) {
                Ok(saved) => saved,
                Err(note) => return Ok(Err(note)),
            };
            let detail_key = detail_key(&key_clean)?;
            let heading = detail_label(&key_clean);
            let details = vec![
                field("On", ent_name.clone()),
                field("Remove detail", heading.clone()),
            ];
            let payload = json!({
                "entity_id": ent_id.to_text(),
                "entity_name": ent_name,
                "detail_key": detail_key,
                "detail_name": key_clean,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Home,
                op: "remove_detail".into(),
                is_additive: false,
                confirm_label: "Remove detail".into(),
                title: format!("Remove {heading} on {ent_name}"),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        other => Ok(Err(format!(
            "unknown home_write op {other:?}; use add_entity, update_entity, mark_gone, set_detail, remove_detail, link_provider, unlink_provider, add_note, update_note, or remove_note"
        ))),
    }
}

fn propose_contact(
    store: &Store,
    args: &Json,
    today: FullDate,
    id: String,
    role: Role,
) -> Result<std::result::Result<ActionProposal, String>> {
    if role != Role::GrownUp {
        return Ok(Err("only a grown-up can change the address book".into()));
    }
    let Some(op) = str_arg(args, &["op", "action"]).map(|s| s.to_ascii_lowercase()) else {
        return Ok(Err("give op: add, update, remove, or mark_card".into()));
    };
    let Some(label) = str_arg(args, &["label", "name"]) else {
        return Ok(Err("give the contact label (e.g. \"The Millers\")".into()));
    };
    let greeting = str_arg(args, &["greeting"]);
    let members = str_arg(args, &["members"]);
    let street1 = str_arg(args, &["street1", "street", "address"]);
    let city = str_arg(args, &["city"]);
    let region = str_arg(args, &["region", "state"]);
    let postal_code = str_arg(args, &["postal_code", "zip"]);
    let phone = str_arg(args, &["phone"]);
    let email = str_arg(args, &["email"]);
    let notes = str_arg(args, &["notes", "note"]);
    let tags: Vec<String> = split_list_arg(args, &["tags", "tag"])
        .into_iter()
        .filter_map(|t| canonical_tag(&t))
        .collect();

    match op.as_str() {
        "add" | "create" => {
            let mut details = Vec::new();
            let addr: Vec<&str> = [
                street1.as_deref(),
                city.as_deref(),
                region.as_deref(),
                postal_code.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !addr.is_empty() {
                details.push(field("Address", addr.join(", ")));
            }
            if let Some(p) = &phone {
                details.push(field("Phone", p.clone()));
            }
            if let Some(e) = &email {
                details.push(field("Email", e.clone()));
            }
            if !tags.is_empty() {
                details.push(field("Tags", tags.join(", ")));
            }
            let payload = json!({
                "label": label,
                "greeting": greeting,
                "members": members,
                "street1": street1,
                "city": city,
                "region": region,
                "postal_code": postal_code,
                "phone": phone,
                "email": email,
                "notes": notes,
                "tags": tags,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Contact,
                op: "add".into(),
                is_additive: true,
                confirm_label: "Add contact".into(),
                title: label,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "update" | "edit" | "remove" | "delete" => {
            let is_remove = matches!(op.as_str(), "remove" | "delete");
            let Some(contact) = selection::contact(store, &label)? else {
                return Ok(Err(format!(
                    "need one contact matching {label:?}; check address_book first"
                )));
            };
            if is_remove {
                let details = vec![field("Action", "Remove from address book")];
                let payload = json!({
                    "contact_id": contact.id.to_text(),
                    "label": contact.label,
                });
                return Ok(Ok(ActionProposal {
                    id,
                    domain: ProposalDomain::Contact,
                    op: "remove".into(),
                    is_additive: false,
                    confirm_label: "Remove contact".into(),
                    title: contact.label,
                    details,
                    payload,
                    status: ProposalStatus::Pending,
                }));
            }
            let mut details = Vec::new();
            let addr: Vec<&str> = [
                street1.as_deref(),
                city.as_deref(),
                region.as_deref(),
                postal_code.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !addr.is_empty() {
                details.push(field("Address", addr.join(", ")));
            }
            if let Some(p) = &phone {
                details.push(field("Phone", p.clone()));
            }
            if let Some(e) = &email {
                details.push(field("Email", e.clone()));
            }
            if let Some(n) = &notes {
                details.push(field("Notes", n.clone()));
            }
            if !tags.is_empty() {
                details.push(field("Tags", tags.join(", ")));
            }
            if details.is_empty() && greeting.is_none() && members.is_none() {
                return Ok(Err(
                    "give at least one field to update on the contact".into()
                ));
            }
            let payload = json!({
                "contact_id": contact.id.to_text(),
                "label": contact.label,
                "greeting": greeting,
                "members": members,
                "street1": street1,
                "city": city,
                "region": region,
                "postal_code": postal_code,
                "phone": phone,
                "email": email,
                "notes": notes,
                "tags": tags,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Contact,
                op: "update".into(),
                is_additive: false,
                confirm_label: "Update contact".into(),
                title: contact.label,
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        "mark_card" | "set_card" | "card" => {
            let Some(contact) = selection::contact(store, &label)? else {
                return Ok(Err(format!(
                    "need one contact matching {label:?}; check address_book first"
                )));
            };
            let raw_year = str_arg(args, &["year"]).unwrap_or_else(|| today.year().to_string());
            let Some(year) = card_year(&raw_year) else {
                return Ok(Err(format!(
                    "invalid card year {raw_year:?}; use a 4-digit year like 2026"
                )));
            };
            let statuses = split_list_arg(args, &["card_status", "status", "notes"]);
            let mut include: Option<bool> = None;
            let mut sent_on: Option<String> = None;
            let mut received_on: Option<String> = None;
            for raw in &statuses {
                match raw.to_ascii_lowercase().as_str() {
                    "sent" | "mailed" => {
                        include = Some(true);
                        sent_on = Some(today.to_text());
                    }
                    "received" | "got" => {
                        received_on = Some(today.to_text());
                    }
                    "include" | "included" | "on_list" | "yes" => {
                        include = Some(true);
                    }
                    "exclude" | "excluded" | "skip" | "no" => {
                        include = Some(false);
                    }
                    _ => {}
                }
            }
            if include.is_none() && sent_on.is_none() && received_on.is_none() {
                return Ok(Err(
                    "give card_status: sent, received, include, or exclude".into()
                ));
            }
            let mut summary_parts = Vec::new();
            if sent_on.is_some() {
                summary_parts.push("Sent");
            }
            if received_on.is_some() {
                summary_parts.push("Received");
            }
            if sent_on.is_none() && include == Some(true) {
                summary_parts.push("Included");
            }
            if include == Some(false) {
                summary_parts.push("Excluded");
            }
            let details = vec![
                field("Year", year.clone()),
                field("Card", summary_parts.join(", ")),
            ];
            let payload = json!({
                "contact_id": contact.id.to_text(),
                "label": contact.label,
                "year": year,
                "include": include,
                "sent_on": sent_on,
                "received_on": received_on,
            });
            Ok(Ok(ActionProposal {
                id,
                domain: ProposalDomain::Contact,
                op: "mark_card".into(),
                is_additive: store
                    .contact_get(&contact.id)?
                    .is_some_and(|c| !c.card_years.iter().any(|card| card.year == year)),
                confirm_label: "Update card".into(),
                title: format!("{} ({} card)", contact.label, year),
                details,
                payload,
                status: ProposalStatus::Pending,
            }))
        }
        other => Ok(Err(format!(
            "unknown contact_write op {other:?}; use add, update, remove, or mark_card"
        ))),
    }
}

fn guarded_home_edit(card: &ActionProposal) -> bool {
    card.domain == ProposalDomain::Home
        && matches!(
            card.op.as_str(),
            "update_entity"
                | "set_detail"
                | "remove_detail"
                | "mark_gone"
                | "add_note"
                | "update_note"
                | "remove_note"
        )
}

fn home_card_target(payload: &Json) -> Result<RowId> {
    RowId::parse(payload["entity_id"].as_str().unwrap_or_default())
        .map_err(|_| CoreError::Refused(crate::edits::Refusal::RecordChanged))
}

/// Commit the reviewed change through the household save path with Ask provenance.
/// An edited card is returned only if the underlying save succeeds.
pub fn commit_proposal(
    store: &mut Store,
    by: &RowId,
    proposal: &mut ActionProposal,
    edited_payload: Option<&Json>,
    today: FullDate,
    opts: &SaveOptions,
) -> Result<Done> {
    store.refuse_on_screen()?;
    if store.hides_private()? {
        return crate::edits::refuse(crate::edits::Refusal::NotOnAScreen);
    }
    proposal.check_app(store)?;
    if let Some(saved) = proposal.check_selection(store, opts)? {
        return Ok(saved);
    }
    if guarded_home_edit(proposal) {
        let id = home_card_target(&proposal.payload)?;
        if let Some(saved) = store.repeated(opts)? {
            let result = if let Some(note) = proposal.payload["note_id"].as_str() {
                RowId::parse(note).unwrap_or(id)
            } else {
                saved.ids.first().cloned().unwrap_or(id)
            };
            return Ok(Done::from_saved(result, &saved));
        }
        let subject = proposal.payload["edit_subject"]
            .as_str()
            .unwrap_or_default();
        if proposal.payload["edit_revision"].as_str() != Some(&store.edit_revision(&id)?)
            || household_target(store, subject)?.is_none_or(|(target, _)| target != id)
        {
            return crate::edits::refuse(crate::edits::Refusal::RecordChanged);
        }
        if matches!(proposal.op.as_str(), "update_note" | "remove_note") {
            let query = proposal.payload["match_text"].as_str();
            let notes = store.notes(&id)?;
            let mut matches = notes.iter().filter(|n| {
                query.is_none_or(|q| n.text.to_lowercase().contains(&q.to_lowercase()))
            });
            if !matches.next().is_some_and(|n| {
                proposal.payload["note_id"] == n.id.to_text()
                    && proposal.payload["note_revision"] == n.edit_revision
            }) || matches.next().is_some()
            {
                return crate::edits::refuse(crate::edits::Refusal::RecordChanged);
            }
        }
    }

    let mut reviewed = proposal.clone();
    reviewed.apply_review(edited_payload)?;
    let prev = store.ask_actor.replace(true);
    let res = commit_proposal_inner(store, by, &mut reviewed, today, opts);
    store.ask_actor.set(prev);
    let done = res?;
    *proposal = reviewed;
    Ok(done)
}

fn commit_proposal_inner(
    store: &mut Store,
    by: &RowId,
    proposal: &mut ActionProposal,
    today: FullDate,
    opts: &SaveOptions,
) -> Result<Done> {
    let who = Who {
        by: Some(by.clone()),
        actor: Some("ask".to_owned()),
    };
    let p = &proposal.payload;

    let done = match (proposal.domain, proposal.op.as_str()) {
        (ProposalDomain::Calendar, "add") => {
            let title = str_arg(p, &["title"]).unwrap_or_else(|| proposal.title.clone());
            let (starts, ends) = added_range(p, today)
                .map_err(|_| CoreError::Refused(crate::edits::Refusal::BadEventTime))?;
            event_end_detail(&mut proposal.details, starts, ends);
            let all_day = matches!(starts, EventStart::Day(_));
            let tz = str_arg(p, &["time_zone"]).unwrap_or_else(|| household_zone(store));
            let repeats = str_arg(p, &["repeats"]);
            let place = str_arg(p, &["place"]);
            let notes = str_arg(p, &["notes"]);
            let mut who_ids = Vec::new();
            if let Some(arr) = p.get("who_ids").and_then(Json::as_array) {
                for v in arr {
                    if let Some(s) = v.as_str() {
                        if let Ok(rid) = RowId::parse(s) {
                            who_ids.push(rid);
                        }
                    }
                }
            }
            let added = store.add_event_with(
                who.clone(),
                &NewEvent {
                    title,
                    time: EventTime {
                        starts: Some(starts),
                        ends: Some(ends),
                        all_day: Some(all_day),
                        time_zone: Some(tz),
                        repeats,
                    },
                    place,
                },
                &EventFamily {
                    for_whom: who_ids,
                    note: notes,
                    ..Default::default()
                },
                opts,
            )?;
            Done::from_saved(added.event, &added.saved)
        }
        (ProposalDomain::Calendar, "update") => {
            let event_id =
                RowId::parse(p.get("event_id").and_then(Json::as_str).unwrap_or_default())
                    .map_err(|_| {
                        CoreError::Refused(crate::edits::Refusal::NotThere {
                            table: "event",
                            id: String::new(),
                        })
                    })?;
            let current = checked_event_time(store, &event_id, p)?;
            let new_title = str_arg(p, &["new_title"]);
            let time = moved_time(store, &current, p, today)
                .map_err(|_| CoreError::Refused(crate::edits::Refusal::BadEventTime))?;
            if let Some(EventTime {
                starts: Some(start),
                ends: Some(end),
                ..
            }) = &time
            {
                event_end_detail(&mut proposal.details, *start, *end);
            }
            let change = OwnEventChange {
                title: new_title.map_or(Field::Keep, Field::Set),
                time,
                place: str_arg(p, &["place"]).map_or(Field::Keep, Field::Set),
                repeats: str_arg(p, &["repeats"]).map_or(Field::Keep, Field::Set),
                note: str_arg(p, &["notes"]).map_or(Field::Keep, Field::Set),
            };
            let whom: Option<Vec<RowId>> = p.get("who_ids").and_then(Json::as_array).map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().and_then(|s| RowId::parse(s).ok()))
                    .collect()
            });
            store.edit_event_through(
                who,
                &event_id,
                EventEdit::Change {
                    change: &change,
                    whom: whom.as_deref(),
                },
                p["edit_revision"].as_str(),
                opts,
                crate::limits::Through::Door,
            )?
        }
        (ProposalDomain::Calendar, "remove") => {
            let event_id =
                RowId::parse(p.get("event_id").and_then(Json::as_str).unwrap_or_default())
                    .map_err(|_| {
                        CoreError::Refused(crate::edits::Refusal::NotThere {
                            table: "event",
                            id: String::new(),
                        })
                    })?;
            checked_event_time(store, &event_id, p)?;
            store.edit_event_through(
                who.clone(),
                &event_id,
                EventEdit::Remove,
                p["edit_revision"].as_str(),
                opts,
                crate::limits::Through::Door,
            )?
        }
        (ProposalDomain::Todo, "complete") => completion::save(store, &who, proposal, opts)?,
        (ProposalDomain::Todo, _) if p["kind"] == "chore" || p["kind"] == "reward" => {
            chart::save(store, &who, proposal, opts)?
        }
        (ProposalDomain::Todo, "add") => {
            let title = str_arg(p, &["title"]).unwrap_or_else(|| proposal.title.clone());
            let who_id = str_arg(p, &["who_id"]).and_then(|s| RowId::parse(&s).ok());
            let about: Vec<RowId> = p
                .get("about_ids")
                .and_then(Json::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().and_then(|s| RowId::parse(s).ok()))
                        .collect()
                })
                .unwrap_or_default();
            let due = str_arg(p, &["due"]).and_then(|s| FullDate::parse(&s).ok());
            let timing = if let Some(rep) = str_arg(p, &["repeats"]) {
                let every = Length::parse(&rep).map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::Blank { field: "repeats" })
                })?;
                Timing::Repeats {
                    every,
                    first_due: due.or(Some(today)),
                }
            } else if let Some(d) = due {
                Timing::On { due: d }
            } else {
                Timing::None
            };
            store.add_todo(
                by,
                &NewTodo {
                    title,
                    who: who_id,
                    about,
                    timing,
                    note: str_arg(p, &["notes"]),
                    ..Default::default()
                },
                opts,
            )?
        }
        (ProposalDomain::Todo, "update") => {
            let todo_id = RowId::parse(str_arg(p, &["todo_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "todo",
                        id: String::new(),
                    })
                })?;
            let change = TodoChange {
                title: str_arg(p, &["new_title"]).map_or(Field::Keep, Field::Set),
                who: str_arg(p, &["who_id"])
                    .and_then(|s| RowId::parse(&s).ok())
                    .map_or(Field::Keep, Field::Set),
                note: str_arg(p, &["notes"]).map_or(Field::Keep, Field::Set),
                timing: str_arg(p, &["due"])
                    .and_then(|s| FullDate::parse(&s).ok())
                    .map(|due| Timing::On { due }),
                ..Default::default()
            };
            store.change_todo(by, &todo_id, &change, opts)?
        }
        (ProposalDomain::Todo, "skip") => {
            let todo_id = RowId::parse(str_arg(p, &["todo_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "todo",
                        id: String::new(),
                    })
                })?;
            let on = str_arg(p, &["on"])
                .and_then(|s| FullDate::parse(&s).ok())
                .unwrap_or(today);
            store.skip(by, &todo_id, on, opts)?
        }
        (ProposalDomain::Todo, "remove") => {
            let todo_id = RowId::parse(str_arg(p, &["todo_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "todo",
                        id: String::new(),
                    })
                })?;
            store.remove_todo(by, &todo_id, opts)?
        }
        (ProposalDomain::List, _) => lists::save(store, &who, proposal, opts)?,
        (ProposalDomain::Home, "add_entity") => {
            let mut new = p.clone();
            let mut with = crate::home::AddedWith::default();
            if p["fields"]["type"] == "provider" {
                if let Some(saved) = store.repeated(opts)? {
                    let id = saved.ids.first().cloned().ok_or_else(provider_changed)?;
                    return Ok(Done::from_saved(id, &saved));
                }
                let object = new.as_object_mut().ok_or_else(provider_changed)?;
                if !p["fields"]["does"].is_null() {
                    checked_provider_role(p, &p["fields"]["does"])?;
                    object.remove("checked_role");
                }
                if let Some(raw) = object.remove("new_provider_id") {
                    with.id = Some(
                        RowId::parse(raw.as_str().ok_or_else(provider_changed)?)
                            .map_err(|_| provider_changed())?,
                    );
                }
            }
            if let Some(details) = new.as_object_mut().and_then(|o| o.remove("details")) {
                with.details = serde_json::from_value(details).map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::Blank { field: "details" })
                })?;
            }
            let new_ent: NewEntity = serde_json::from_value(new)
                .map_err(|_| CoreError::Refused(crate::edits::Refusal::Blank { field: "name" }))?;
            store.add_entity_with(by, &new_ent, &with, opts)?
        }
        (ProposalDomain::Home, "update_entity") => {
            let ent_id = RowId::parse(str_arg(p, &["entity_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "entity",
                        id: String::new(),
                    })
                })?;
            if p["fields"]["type"] == "provider" && !p["fields"]["does"].is_null() {
                checked_provider_role(p, &p["fields"]["does"])?;
            }
            let mut ch_map = Map::new();
            if let Some(name) = str_arg(p, &["new_name"]) {
                ch_map.insert("name".into(), json!(name));
            }
            if let Some(fields) = p.get("fields").filter(|v| v.is_object()) {
                ch_map.insert("fields".into(), fields.clone());
            }
            let change: EntityChange =
                serde_json::from_value(Json::Object(ch_map)).map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::Blank { field: "fields" })
                })?;
            let key = str_arg(p, &["detail_name"])
                .map(|name| detail_key(&name))
                .transpose()?;
            let value = str_arg(p, &["detail_value"]).unwrap_or_default();
            let typed = key
                .as_deref()
                .map(|k| detail_value(k, &value))
                .transpose()
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::OutOfRange { field: "detail" })
                })?;
            store.change_entity_with_detail(
                by,
                &ent_id,
                &change,
                key.as_deref().zip(typed.as_ref()),
                opts,
            )?
        }
        (ProposalDomain::Home, "set_detail") => {
            let ent_id = RowId::parse(str_arg(p, &["entity_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "entity",
                        id: String::new(),
                    })
                })?;
            let dn = str_arg(p, &["detail_name"]).unwrap_or_default();
            let dv = str_arg(p, &["detail_value"]).unwrap_or_default();
            if let Some(ck) = str_arg(p, &["core_key"]).or_else(|| canonical_core_detail_key(&dn)) {
                let value = detail_value(&ck, &dv).map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::OutOfRange { field: "detail" })
                })?;
                store.set_detail(by, &ent_id, &ck, &value, opts)?
            } else {
                store.set_free_detail(by, &ent_id, &dn, &dv, opts)?
            }
        }
        (ProposalDomain::Home, "remove_detail") => {
            let ent_id = RowId::parse(str_arg(p, &["entity_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "entity",
                        id: String::new(),
                    })
                })?;
            let key = str_arg(p, &["detail_key"]).unwrap_or_default();
            store.remove_detail(by, &ent_id, &key, opts)?
        }
        (ProposalDomain::Home, "mark_gone") => {
            let ent_id = RowId::parse(str_arg(p, &["entity_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "entity",
                        id: String::new(),
                    })
                })?;
            let why = str_arg(p, &["why"]);
            store.mark_gone(by, &ent_id, Some(today.into()), why.as_deref(), opts)?
        }
        (ProposalDomain::Home, "link_provider" | "unlink_provider") => {
            save_provider_link(store, by, p, proposal.op == "unlink_provider", opts)?
        }
        (ProposalDomain::Home, "add_note") => {
            let ent_id = RowId::parse(str_arg(p, &["entity_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "entity",
                        id: String::new(),
                    })
                })?;
            let on = str_arg(p, &["on"])
                .and_then(|s| FullDate::parse(&s).ok())
                .unwrap_or(today);
            let text = str_arg(p, &["text"]).unwrap_or_default();
            store.add_note(by, &ent_id, on, &text, opts)?
        }
        (ProposalDomain::Home, "update_note") => {
            let note_id = RowId::parse(str_arg(p, &["note_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "note",
                        id: String::new(),
                    })
                })?;
            let text = str_arg(p, &["text"]).unwrap_or_default();
            store.edit_note(
                by,
                &note_id,
                crate::home::NoteChange {
                    revision: p["note_revision"].as_str(),
                    text: Some(&text),
                    ..Default::default()
                },
                opts,
            )?
        }
        (ProposalDomain::Home, "remove_note") => {
            let note_id = RowId::parse(str_arg(p, &["note_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "note",
                        id: String::new(),
                    })
                })?;
            store.remove_note_if(
                by,
                &note_id,
                p["note_revision"].as_str().unwrap_or_default(),
                opts,
            )?
        }
        (ProposalDomain::Contact, "add") => {
            let new_c = NewContact {
                label: str_arg(p, &["label"]).unwrap_or_else(|| proposal.title.clone()),
                greeting: str_arg(p, &["greeting"]),
                members: str_arg(p, &["members"]),
                street1: str_arg(p, &["street1"]),
                city: str_arg(p, &["city"]),
                region: str_arg(p, &["region"]),
                postal_code: str_arg(p, &["postal_code"]),
                phone: str_arg(p, &["phone"]),
                email: str_arg(p, &["email"]),
                notes: str_arg(p, &["notes"]),
                tags: split_list_arg(p, &["tags"]),
                ..Default::default()
            };
            store.add_contact(by, &new_c, opts)?
        }
        (ProposalDomain::Contact, "update") => {
            let cid = RowId::parse(str_arg(p, &["contact_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "contacts_household",
                        id: String::new(),
                    })
                })?;
            let change = ContactChange {
                label: str_arg(p, &["new_label"]).map_or(Field::Keep, Field::Set),
                greeting: str_arg(p, &["greeting"]).map_or(Field::Keep, Field::Set),
                members: str_arg(p, &["members"]).map_or(Field::Keep, Field::Set),
                street1: str_arg(p, &["street1"]).map_or(Field::Keep, Field::Set),
                city: str_arg(p, &["city"]).map_or(Field::Keep, Field::Set),
                region: str_arg(p, &["region"]).map_or(Field::Keep, Field::Set),
                postal_code: str_arg(p, &["postal_code"]).map_or(Field::Keep, Field::Set),
                phone: str_arg(p, &["phone"]).map_or(Field::Keep, Field::Set),
                email: str_arg(p, &["email"]).map_or(Field::Keep, Field::Set),
                notes: str_arg(p, &["notes"]).map_or(Field::Keep, Field::Set),
                ..Default::default()
            };
            let tags = split_list_arg(p, &["tags"]);
            store.change_contact_with_tags(
                by,
                &cid,
                &change,
                (!tags.is_empty()).then_some(tags.as_slice()),
                opts,
            )?
        }
        (ProposalDomain::Contact, "remove") => {
            let cid = RowId::parse(str_arg(p, &["contact_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "contacts_household",
                        id: String::new(),
                    })
                })?;
            store.remove_contact(by, &cid, opts)?
        }
        (ProposalDomain::Contact, "mark_card") => {
            let cid = RowId::parse(str_arg(p, &["contact_id"]).as_deref().unwrap_or_default())
                .map_err(|_| {
                    CoreError::Refused(crate::edits::Refusal::NotThere {
                        table: "contacts_household",
                        id: String::new(),
                    })
                })?;
            let year = str_arg(p, &["year"]).unwrap_or_else(|| today.year().to_string());
            let change = CardYearChange {
                include: p
                    .get("include")
                    .and_then(Json::as_bool)
                    .map_or(Field::Keep, Field::Set),
                sent_on: str_arg(p, &["sent_on"])
                    .and_then(|s| FullDate::parse(&s).ok())
                    .map_or(Field::Keep, Field::Set),
                received_on: str_arg(p, &["received_on"])
                    .and_then(|s| FullDate::parse(&s).ok())
                    .map_or(Field::Keep, Field::Set),
            };
            store.set_card_year(by, &cid, &year, &change, opts)?
        }
        _ => {
            return Err(CoreError::Refused(crate::edits::Refusal::Blank {
                field: "op",
            }))
        }
    };

    Ok(done)
}

/// Reverses a previously applied Ask proposal via Homefellow's native `Store::undo_with`.
pub fn undo_applied_proposal(
    store: &mut Store,
    by: &RowId,
    entry_id_str: &str,
    opts: &SaveOptions,
) -> Result<EntryId> {
    let entry_id = EntryId::parse(entry_id_str).map_err(|_| {
        CoreError::Refused(crate::edits::Refusal::NotThere {
            table: "log",
            id: entry_id_str.to_owned(),
        })
    })?;
    let entry = store.undo_with(entry_id, by.clone(), opts)?;
    Ok(entry.id)
}
