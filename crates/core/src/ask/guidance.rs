//! The guidance: the short system prompt every model call starts with, from `guidance.txt`, with today's date, the
//! household's zone and people handed in; and the chat's earlier questions and answers as plain text, given with the
//! question rather than in the guidance.
//!
//! The guidance stays the same, word for word, for every question in a household on a day: a model server that keeps
//! what it read last (Ollama does) then reads only what's new. Earlier turns in the guidance made every question
//! after a chat's first read all of it again, 25 to 40 s of a 27B model on a Mac. The library sends a model only the
//! messages since the latest question, so earlier turns reach it with the question, newest first while they fit
//! their share of the context, and are the first thing cut.

use homefellow_protocol::{FullDate, RowId};

use crate::error::Result;
use crate::store::Store;

const TEMPLATE: &str = include_str!("guidance.txt");
/// The guidance for a small model on the device: the few rules that matter, plainly, with short examples.
const SMALL_TEMPLATE: &str = include_str!("guidance_small.txt");

static FULL_OVERRIDE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
static SMALL_OVERRIDE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Runtime override for the full guidance template (used by `hf-bench` prompt experiments; unused by the app).
pub fn set_guidance_override(text: Option<String>) {
    if let Ok(mut g) = FULL_OVERRIDE.lock() {
        *g = text;
    }
}

/// Runtime override for the small-model guidance template (used by `hf-bench` prompt experiments).
pub fn set_small_guidance_override(text: Option<String>) {
    if let Ok(mut g) = SMALL_OVERRIDE.lock() {
        *g = text;
    }
}

/// Currently active full guidance template (built-in or runtime override).
pub fn active_guidance_full() -> String {
    FULL_OVERRIDE
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| TEMPLATE.to_owned())
}

/// Currently active small-model guidance template (built-in or runtime override).
pub fn active_guidance_small() -> String {
    SMALL_OVERRIDE
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| SMALL_TEMPLATE.to_owned())
}

/// Whether the small model on the device gets its own guidance (as shipped: yes); off only to measure against.
pub static SMALL_GUIDANCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// Forces the small-model guidance even on remote (`AtAddress`) benchmark runs (used by `hf-bench --sim-tier phone`).
pub static FORCE_SMALL_GUIDANCE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The most bytes the earlier turns take in the guidance: about 500 tokens of a 4,000-token context.
pub const MAX_EARLIER_BYTES: usize = 2000;
/// The most earlier turns given, however short.
const MAX_EARLIER_TURNS: usize = 3;
/// The most names listed for people, and for everything else.
const MAX_NAMES: usize = 28;
/// The longest an earlier question or answer is when given, in characters.
const MAX_EARLIER_LINE: usize = 300;

/// What the guidance is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// "the Riveras", or "a family" when the household has no name yet.
    pub household: String,
    /// The household's today.
    pub today: FullDate,
    /// "America/Chicago", or "not set".
    pub zone: String,
    /// The people, by name, each with what's recorded: "Sam (grown-up, the one asking)", "Nora (child, 9, birthday
    /// May 9)".
    pub people: Vec<String>,
    /// The name of the person asking (this device's), when it's known.
    pub asking: Option<String>,
    /// Whether this device is a shared Family Screen (read-only, private items hidden).
    pub shared_screen: bool,
    /// Pets, cars, things at home and those who help, by name.
    pub things: Vec<String>,
}

impl Context {
    /// Reads the household's name, zone, people and things from the shared tables.
    pub fn read(store: &Store, today: FullDate, asking: Option<&RowId>) -> Result<Context> {
        let household = store.household()?;
        let lists = store.home_lists()?;
        // Each with what it is, as the app shows it ("Mia (child)", "Biscuit (dog)", "Paws & Claws (vet)"), so who's a
        // child or which is the vet is in front of the model, not a lookup away.
        let names = |v: &[crate::home::EntitySummary]| {
            let mut counts = std::collections::BTreeMap::new();
            for record in v {
                if let Some(label) = record
                    .kind_label
                    .as_deref()
                    .filter(|k| !k.is_empty() && record.kind.as_deref() != Some("other"))
                {
                    *counts.entry(label).or_insert(0usize) += 1;
                }
            }
            v.iter()
                .filter_map(|e| {
                    // A bare kind is not a default record. Let the page tool
                    // disambiguate peers instead of preselecting a name.
                    if let Some(kind) = e.kind_label.as_deref() {
                        if let Some(count) = counts.get_mut(kind) {
                            if *count == 0 {
                                return None;
                            }
                            if *count > 1 {
                                let group = format!("{kind} ({} records, ask which one)", *count);
                                *count = 0;
                                return Some(group);
                            }
                        }
                    }
                    // A label the name already says ("the furnace") is left out.
                    Some(
                        match e.kind_label.as_deref().map(str::trim).filter(|l| {
                            !l.is_empty() && !e.name.to_lowercase().contains(&l.to_lowercase())
                        }) {
                            Some(label) => format!("{} ({})", e.name, label.to_lowercase()),
                            None => e.name.clone(),
                        },
                    )
                })
                .collect::<Vec<_>>()
        };
        let mut things = names(&lists.animals);
        things.extend(names(&lists.vehicles));
        things.extend(names(&lists.appliances));
        things.extend(names(&lists.providers));
        Ok(Context {
            household: household
                .as_ref()
                .and_then(|h| h.name.clone())
                .unwrap_or_else(|| "a family".into()),
            today,
            zone: household
                .and_then(|h| h.time_zone)
                .unwrap_or_else(|| "not set".into()),
            people: lists
                .people
                .iter()
                .map(|p| person_line(store, p, today, asking))
                .collect(),
            asking: asking
                .and_then(|id| lists.people.iter().find(|p| &p.id == id))
                .map(|p| p.name.clone()),
            shared_screen: store.role()? == crate::limits::Role::Shared || store.hides_private()?,
            things,
        })
    }
}

/// "Tuesday, November 24, 2026".
pub fn long_day(d: FullDate) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let month = MONTHS
        .get((d.month() as usize).wrapping_sub(1))
        .copied()
        .unwrap_or("");
    let weekday = i16::try_from(d.year())
        .ok()
        .and_then(|y| jiff::civil::Date::new(y, d.month() as i8, d.day() as i8).ok())
        .map(|j| match j.weekday() {
            jiff::civil::Weekday::Monday => "Monday",
            jiff::civil::Weekday::Tuesday => "Tuesday",
            jiff::civil::Weekday::Wednesday => "Wednesday",
            jiff::civil::Weekday::Thursday => "Thursday",
            jiff::civil::Weekday::Friday => "Friday",
            jiff::civil::Weekday::Saturday => "Saturday",
            jiff::civil::Weekday::Sunday => "Sunday",
        });
    match weekday {
        Some(w) => format!("{w}, {month} {}, {} ({})", d.day(), d.year(), d.to_text()),
        None => d.to_text(),
    }
}

/// "Wednesday 2026-11-25, Thursday 2026-11-26, …": the fourteen days after today, so no model counts days.
fn next_days(today: FullDate) -> String {
    let Ok(y) = i16::try_from(today.year()) else {
        return String::new();
    };
    let Ok(start) = jiff::civil::Date::new(y, today.month() as i8, today.day() as i8) else {
        return String::new();
    };
    (1..=14)
        .filter_map(|n| start.checked_add(jiff::Span::new().days(n)).ok())
        .filter_map(|d| {
            let full = FullDate::new(
                u32::try_from(d.year()).ok()?,
                d.month() as u32,
                d.day() as u32,
            )
            .ok()?;
            Some(format!(
                "{} {}",
                crate::lookups::weekday(full)?,
                full.to_text()
            ))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// One person as the guidance gives them: what they are, their age and birthday when the birthday is recorded, and
/// whether they're the one asking. Only what's recorded; nothing worked out from a name.
fn person_line(
    store: &Store,
    p: &crate::home::EntitySummary,
    today: FullDate,
    asking: Option<&RowId>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(label) = p
        .kind_label
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        parts.push(label.to_lowercase());
    }
    let birthday = store
        .entity_page(&p.id, today, &crate::occurrences::CalendarEvents(store))
        .ok()
        .flatten()
        .and_then(|page| {
            page.columns
                .into_iter()
                .chain(page.typed)
                .find(|s| s.id == "birthday")
        })
        .and_then(|s| s.value.as_text().map(str::to_owned));
    if let Some(b) = birthday {
        if let Ok(full) = FullDate::parse(&b) {
            let mut age = i64::from(today.year()) - i64::from(full.year());
            if (today.month(), today.day()) < (full.month(), full.day()) {
                age -= 1;
            }
            if (0..130).contains(&age) {
                parts.push(age.to_string());
            }
            parts.push(format!("birthday {}", month_day(full.month(), full.day())));
        }
    }
    if asking == Some(&p.id) {
        parts.push("the one asking".into());
    }
    if parts.is_empty() {
        p.name.clone()
    } else {
        format!("{} ({})", p.name, parts.join(", "))
    }
}

/// "May 9".
fn month_day(month: u32, day: u32) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    format!(
        "{} {day}",
        MONTHS
            .get((month as usize).wrapping_sub(1))
            .copied()
            .unwrap_or("")
    )
}

fn listed(names: &[String]) -> String {
    if names.is_empty() {
        return "none added yet".into();
    }
    let mut out: Vec<String> = names.iter().take(MAX_NAMES).map(|n| cut(n, 60)).collect();
    if names.len() > MAX_NAMES {
        out.push(format!("and {} more", names.len() - MAX_NAMES));
    }
    out.join(", ")
}

/// At most `max` characters, with "…" when cut.
pub(super) fn cut(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

/// The full guidance filled in, as a model at an address gets it.
#[cfg(test)]
pub fn prompt(context: &Context) -> String {
    fill(TEMPLATE, context)
}

/// The system prompt for a model: a small model on the device gets the short guidance.
pub fn prompt_for(context: &Context, on_device: bool) -> String {
    let use_small = FORCE_SMALL_GUIDANCE.load(std::sync::atomic::Ordering::Relaxed)
        || (on_device && SMALL_GUIDANCE.load(std::sync::atomic::Ordering::Relaxed));
    if use_small {
        fill(&active_guidance_small(), context)
    } else {
        fill(&active_guidance_full(), context)
    }
}

fn fill(template: &str, context: &Context) -> String {
    let base: String = if context.shared_screen {
        // Family Screens omit all write tools; strip write-tool guidance/examples so small models
        // never hallucinate unavailable write tool calls.
        template
            .lines()
            .filter(|line| {
                let t = line.trim_start();
                !t.starts_with("- Writes (")
                    && !t.contains("list_write(")
                    && !t.contains("todo_write(")
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        template.to_owned()
    };
    base.replace("{household}", &cut(&context.household, 60))
        .replace("{today}", &long_day(context.today))
        .replace("{zone}", &cut(&context.zone, 60))
        .replace("{people}", &listed(&context.people))
        .replace(
            "{asking}",
            &if context.shared_screen {
                " This is the shared Family Screen: private items are hidden and changes cannot be made from this device — politely decline any request to add, edit, skip, mark, or delete things directly in plain text without calling tools.".to_owned()
            } else {
                context.asking.as_deref().map_or_else(String::new, |n| {
                    format!(" You're talking with {}.", cut(n, 60))
                })
            },
        )
        .replace("{things}", &listed(&context.things))
        .replace("{days}", &next_days(context.today))
}

/// The question as the model first gets it: the earlier turns that fit, oldest of them first, then the question.
/// `earlier` is every earlier (question, answer) in the chat, oldest first. With none, the question alone.
pub fn with_earlier(question: &str, earlier: &[(String, String)]) -> String {
    let mut kept = Vec::new();
    let mut used = 0usize;
    for (q, a) in earlier.iter().rev().take(MAX_EARLIER_TURNS) {
        let turn = format!(
            "Q: {}\nA: {}\n",
            cut(q, MAX_EARLIER_LINE),
            cut(a, MAX_EARLIER_LINE)
        );
        if used.saturating_add(turn.len()) > MAX_EARLIER_BYTES {
            break;
        }
        used += turn.len();
        kept.push(turn);
    }
    if kept.is_empty() {
        return question.to_owned();
    }
    let mut text =
        String::from("Earlier in this chat (look things up again rather than trusting these):\n");
    for turn in kept.iter().rev() {
        text.push_str(turn);
    }
    text.push_str("\nThe question now: ");
    text.push_str(question);
    text
}
