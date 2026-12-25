//! What words and columns are shown as. A list word's id is stored; its label is shown (formats section 1). Most
//! labels are the id with spaces and a capital; the few that aren't are listed here, in one place.

use crate::home::EntityType;
use crate::schema::{self, ColumnType};

/// A saved interval on a Household page or approval card. Keep calendar units intact.
pub(crate) fn interval(length: homefellow_protocol::Length) -> String {
    use homefellow_protocol::LengthUnit;
    let unit = match length.unit() {
        LengthUnit::Days => "day",
        LengthUnit::Weeks => "week",
        LengthUnit::Months => "month",
        LengthUnit::Years => "year",
    };
    match length.count() {
        1 => format!("Every {unit}"),
        n => format!("Every {n} {unit}s"),
    }
}

/// Labels that aren't the id with spaces and a capital, by id. Words and columns share it.
const LABELS: &[(&str, &str)] = &[
    ("vin", "VIN"),
    ("plug_in_hybrid", "Plug-in hybrid"),
    ("string", "String inverter"),
    ("does", "What they do"),
    ("for", "What for"),
    ("on", "Date"),
    ("lives_here", "Lives here"),
    ("shown_as", "Shown as"),
    ("gone_on", "Left on"),
    ("gone_why", "Why it left"),
];

/// What a list word or a column is shown as: `air_conditioner` is "Air conditioner".
pub fn label(id: &str) -> String {
    if let Some((_, l)) = LABELS.iter().find(|(i, _)| *i == id) {
        return (*l).to_owned();
    }
    let spaced = id.replace('_', " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Keep the family's wording and initials. A tool may have supplied a machine
/// identifier instead. Only its display label changes, never the saved key.
pub fn free_detail_label(name: &str) -> String {
    if name.contains('_')
        && name
            .split('_')
            .all(|part| !part.is_empty() && part.chars().all(char::is_alphanumeric))
    {
        label(name)
    } else {
        name.to_owned()
    }
}

/// What a stored word is shown as, for a column that takes one of `words`. A word this version doesn't know (from
/// a newer device, whose list has grown) is shown as "Other", and kept as it is (schema.md, "one of").
pub fn word_label(words: &[&str], w: &str) -> String {
    if words.contains(&w) {
        label(w)
    } else {
        label("other")
    }
}

/// The same, for a column named by its table and column; a column that isn't a list shows the word's label.
pub fn column_word_label(table: &str, column: &str, w: &str) -> String {
    match schema::table(table)
        .and_then(|t| t.column(column))
        .map(|c| c.ty)
    {
        Some(ColumnType::OneOf(words)) => word_label(words, w),
        _ => label(w),
    }
}

/// The reasons offered for an entity leaving, by type, with their labels: what "No longer here" offers to
/// pick. `gone_why` stays free text (schema.md); one of these words is shown by its label, anything else as
/// typed. Ids are never renamed.
const GONE_REASONS: &[(EntityType, &[(&str, &str)])] = &[
    (
        EntityType::Person,
        &[("moved_out", "Moved out"), ("passed_away", "Passed away")],
    ),
    (
        EntityType::Animal,
        &[("passed_away", "Passed away"), ("given_away", "Given away")],
    ),
    (
        EntityType::Vehicle,
        &[
            ("sold", "Sold"),
            ("given_away", "Given away"),
            ("replaced", "Replaced"),
            ("stopped_using", "Stopped using it"),
        ],
    ),
    (
        EntityType::Appliance,
        &[
            ("replaced", "Replaced"),
            ("sold", "Sold"),
            ("given_away", "Given away"),
            ("stopped_using", "Stopped using it"),
        ],
    ),
    (
        EntityType::Provider,
        &[
            ("stopped_using", "Stopped using them"),
            ("replaced", "Replaced"),
        ],
    ),
];

/// The reasons offered for an entity of a type leaving, in the order offered.
pub fn gone_reasons(t: EntityType) -> Vec<Choice> {
    GONE_REASONS
        .iter()
        .filter(|(ty, _)| *ty == t)
        .flat_map(|(_, list)| {
            list.iter().map(|(id, l)| Choice {
                id: (*id).to_owned(),
                label: (*l).to_owned(),
            })
        })
        .collect()
}

/// What a `gone_why` is shown as for an entity of a type, when it's one of the reasons offered for it.
pub fn gone_reason_label(t: EntityType, why: &str) -> Option<String> {
    GONE_REASONS
        .iter()
        .filter(|(ty, _)| *ty == t)
        .flat_map(|(_, list)| list.iter())
        .find(|(id, _)| *id == why)
        .map(|(_, l)| (*l).to_owned())
}

/// One choice in a list: its stored id and what it's shown as.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Choice {
    /// What's stored.
    pub id: String,
    /// What's shown.
    pub label: String,
}

/// The choices for a column that takes a word from a list, such as `animal.kind` or `provider.does`, in the
/// schema's order, or for a number column with numbers offered, such as `chores_reward.stars` (each id and label
/// the number written out: `"15"`). `None` if the column is neither.
pub fn choices(table: &str, column: &str) -> Option<Vec<Choice>> {
    match schema::table(table)?.column(column)?.ty {
        ColumnType::OneOf(words) => Some(
            words
                .iter()
                .map(|w| Choice {
                    id: (*w).to_owned(),
                    label: label(w),
                })
                .collect(),
        ),
        _ => schema::number_choices(table, column).map(|numbers| {
            numbers
                .iter()
                .map(|n| Choice {
                    id: n.to_string(),
                    label: n.to_string(),
                })
                .collect()
        }),
    }
}

/// The choices for a typed `details` entry that takes a word, such as `fuel`.
pub fn detail_choices(entry: &str) -> Option<Vec<Choice>> {
    match schema::detail(entry)?.ty {
        ColumnType::OneOf(words) => Some(
            words
                .iter()
                .map(|w| Choice {
                    id: (*w).to_owned(),
                    label: label(w),
                })
                .collect(),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_come_from_ids_or_the_list() {
        assert_eq!(label("air_conditioner"), "Air conditioner");
        assert_eq!(label("gone_from_its_calendar"), "Gone from its calendar");
        assert_eq!(label("vin"), "VIN");
        assert_eq!(label(""), "");
        let kinds = choices("animal", "kind").unwrap();
        assert_eq!(
            kinds[0],
            Choice {
                id: "dog".into(),
                label: "Dog".into()
            }
        );
        assert!(choices("animal", "breed").is_none());
        assert!(choices("nothing", "kind").is_none());
        assert_eq!(detail_choices("fuel").unwrap().len(), 4);
        assert!(detail_choices("filter_size").is_none());
    }

    #[test]
    fn reward_stars_are_offered_from_the_core() {
        let stars = choices("chores_reward", "stars").unwrap();
        let ids: Vec<&str> = stars.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["10", "15", "20", "30", "40", "60"]);
        assert!(stars.iter().all(|c| c.label == c.id));
        // Each is one the core takes.
        assert!(schema::REWARD_STAR_CHOICES
            .iter()
            .all(|n| (1..=crate::chores::MAX_REWARD_STARS).contains(n)));
        assert!(choices("chores_chore", "stars").is_none());
    }
}
