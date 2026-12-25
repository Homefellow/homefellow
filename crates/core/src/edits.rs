//! What the typed functions for the home and to-dos share: a field to change, what a change did, and their
//! refusals.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use homefellow_protocol::{EntryId, RowId, Value};

use crate::error::{CoreError, Result};
use crate::save::Saved;

/// The longest a name, a title or a short field may be, in bytes.
pub const MAX_SHORT_TEXT: usize = 1024;
/// The longest a note or a free-form detail's value may be, in bytes.
pub const MAX_LONG_TEXT: usize = 8 * 1024;

/// One field in an edit: left as it is, set, or emptied. In JSON, a missing member keeps, `null` empties and a
/// value sets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Field<T> {
    /// Left as it is.
    #[default]
    Keep,
    /// Set to this.
    Set(T),
    /// Emptied.
    Clear,
}

impl<T> Field<T> {
    /// Whether it changes anything.
    pub fn is_keep(&self) -> bool {
        matches!(self, Field::Keep)
    }
    /// The value it sets, if it sets one.
    pub fn set_value(&self) -> Option<&T> {
        match self {
            Field::Set(v) => Some(v),
            _ => None,
        }
    }
}

impl<T> From<Option<T>> for Field<T> {
    fn from(v: Option<T>) -> Self {
        match v {
            Some(v) => Field::Set(v),
            None => Field::Clear,
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Ok(Option::<T>::deserialize(d)?.into())
    }
}

impl<T: Serialize> Serialize for Field<T> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Field::Set(v) => s.serialize_some(v),
            // A kept field is skipped by its struct; on its own it reads as null.
            Field::Keep | Field::Clear => s.serialize_none(),
        }
    }
}

/// A patch member that can be omitted, but must have a value when present.
/// Pair with `serde(default)` so that only an absent member means "keep".
pub(crate) fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// What a typed change did: the row it was about (the one added, for an add), and the entry it recorded, to
/// undo it with. `entry` is `None` when nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Done {
    /// The row added or changed.
    pub id: RowId,
    /// The entry recorded, if anything changed.
    pub entry: Option<EntryId>,
    /// True when this was a save with a token already used, so nothing more was saved.
    pub repeated: bool,
}

impl Done {
    pub(crate) fn from_saved(id: RowId, saved: &Saved) -> Done {
        Done {
            id,
            entry: saved.entry.as_ref().map(|e| e.id),
            repeated: saved.repeated,
        }
    }
    pub(crate) fn nothing(id: RowId) -> Done {
        Done {
            id,
            entry: None,
            repeated: false,
        }
    }
}

/// Why a typed function for the home or to-dos refused. Each refusal is its own variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The saved record no longer matches the editor's snapshot.
    RecordChanged,
    /// A name or a title that's empty or only spaces.
    Blank { field: &'static str },
    /// Text longer than its field allows.
    TooLong { field: &'static str, max: usize },
    /// A row this needs that isn't there: an entity, a to-do, an event, a tick, a note.
    NotThere { table: &'static str, id: String },
    /// An entity of another type than this needs: `who` must be a person, a `uses` provider a provider.
    NotA { id: String, wanted: &'static str },
    /// Fields for one type of entity given for an entity of another type.
    FieldsForAnotherType {
        wanted: &'static str,
        given: &'static str,
    },
    /// A to-do timed from itself, directly or through others.
    TimedFromItself,
    /// Something only a repeating to-do has: skipping, an appointment.
    NotRepeating,
    /// A repeating to-do added with neither a first day (`first_due`) nor the last time it was done
    /// (`last_done`): it would have no day at all until first ticked.
    RepeatsUndated,
    /// A time zone that isn't a zone's name.
    BadTimeZone,
    /// More items than one save takes.
    TooMany { what: &'static str, max: usize },
    /// A guided question that isn't on the list.
    UnknownQuestion(String),
    /// An answer of the wrong sort for its question.
    AnswerDoesntFit { question: String },
    /// A morning hour or minute that isn't one.
    BadTimeOfDay,
    /// "None" for a list that has entities in it: "No pets" while Biscuit is in the home.
    ListNotEmpty { list: &'static str },
    /// A chain of to-dos timed from each other longer than formats section 13 allows.
    ChainTooLong { max: usize },
    /// A timing or appointment pointing at an event that's cancelled, gone from its calendar, or removed.
    EventEnded,
    /// An occurrence named on an event that doesn't repeat.
    NotARepeatingEvent,
    /// Who a guided question's provider is for, among entities the question isn't about.
    NotForThisQuestion,
    /// An event's time without both ends, ends of the wrong form, an end before the start, or a bad zone.
    BadEventTime,
    /// A repeat pattern this core doesn't work out.
    BadRepeat,
    /// A typed change naming a field it doesn't have.
    UnknownField { field: String },
    /// A typed change that isn't JSON of its shape (a wrong type, a missing required field).
    Unreadable { why: String },
    /// A change on a device whose person hasn't been said yet (joined or recovered first): say who it is with
    /// `Device::set_device_person`.
    NoPerson,
    /// Saying whose a device is when it already has a different person, without saying it's a change.
    PersonAlreadySet,
    /// Merging a person into themselves: two people are needed.
    MergeWithItself,
    /// A tick would be copied without proof of the original earning.
    ChoreOriginUnknown,
    /// Deleting someone whose phone is in the household, or the person deleting: "Someone moving out" is their way
    /// out, not a mistake.
    PersonCantBeDeleted,
    /// Deleting on a child's phone, which doesn't manage what's in the household; and, on any child's device,
    /// setting chores or rewards, giving one, taking a star back, or making, renaming or removing lists and
    /// their items.
    ChildsDevice,
    /// Anything a family screen may not do: it ticks chores, adds to lists and ticks them, and says a to-do is
    /// done and by whom. Everything else needs a phone.
    NotOnAScreen,
    /// Something a family screen does only with a grown-up's code: taking a star back, giving a reward.
    NeedsCode,
    /// A grown-up's code that isn't the one set for this screen.
    WrongCode,
    /// No grown-up's code is set for this screen yet.
    NoScreenCode,
    /// Too many wrong codes in a row: try again after this many seconds.
    CodeWait { seconds: u64 },
    /// Taking back on a screen what it did more than a moment ago, or something it didn't do.
    TooLateToUndo,
    /// A number outside what its field allows: stars, days of the week, minutes.
    OutOfRange { field: &'static str },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Blank { field } => write!(f, "{field} can't be empty"),
            Refusal::TooLong { field, max } => write!(f, "{field} is longer than {max} bytes"),
            Refusal::RecordChanged => write!(f, "this record changed; reopen it before editing"),
            Refusal::NotThere { table, id } => write!(f, "no {table} {id}"),
            Refusal::PersonCantBeDeleted => write!(
                f,
                "someone with a phone in the household, or the one deleting, can't be deleted"
            ),
            Refusal::ChildsDevice => write!(f, "a child's phone can't do that"),
            Refusal::NotOnAScreen => {
                write!(f, "a shared device can't do that; it needs a person's")
            }
            Refusal::NeedsCode => write!(f, "that needs a grown-up's code on a family screen"),
            Refusal::WrongCode => write!(f, "that isn't the grown-ups' code"),
            Refusal::NoScreenCode => write!(f, "no grown-ups' code is set for this screen"),
            Refusal::CodeWait { seconds } => {
                write!(f, "too many wrong codes; try again in {seconds} seconds")
            }
            Refusal::TooLateToUndo => write!(
                f,
                "only what this screen did a moment ago can be taken back here"
            ),
            Refusal::OutOfRange { field } => write!(f, "{field} is out of range"),
            Refusal::NotA { id, wanted } => write!(f, "{id} isn't a {wanted}"),
            Refusal::FieldsForAnotherType { wanted, given } => {
                write!(f, "{given} fields for a {wanted}")
            }
            Refusal::TimedFromItself => f.write_str("a to-do can't be timed from itself"),
            Refusal::NotRepeating => f.write_str("only a repeating to-do has that"),
            Refusal::RepeatsUndated => {
                f.write_str("a repeating to-do needs a first day or the last time it was done")
            }
            Refusal::BadTimeZone => f.write_str("not a time zone's name"),
            Refusal::TooMany { what, max } => write!(f, "more than {max} {what}"),
            Refusal::UnknownQuestion(q) => write!(f, "no guided question {q:?}"),
            Refusal::AnswerDoesntFit { question } => {
                write!(f, "that answer doesn't fit question {question:?}")
            }
            Refusal::BadTimeOfDay => f.write_str("an hour is 0 to 23 and a minute 0 to 59"),
            Refusal::ListNotEmpty { list } => write!(f, "{list} has entities in it"),
            Refusal::ChainTooLong { max } => {
                write!(f, "to-dos can be timed from each other at most {max} deep")
            }
            Refusal::EventEnded => f.write_str("that event is cancelled or gone"),
            Refusal::NotARepeatingEvent => f.write_str("that event doesn't repeat"),
            Refusal::NotForThisQuestion => f.write_str("not one this question is about"),
            Refusal::BadEventTime => f.write_str(
                "an event's time needs both ends, in one form, ending no earlier than it starts",
            ),
            Refusal::BadRepeat => f.write_str("a repeat pattern this core doesn't work out"),
            Refusal::UnknownField { field } => write!(f, "no field {field:?}"),
            Refusal::Unreadable { why } => write!(f, "not readable: {why}"),
            Refusal::NoPerson => f.write_str("this device hasn't said whose it is yet"),
            Refusal::PersonAlreadySet => f.write_str("this device already says whose it is"),
            Refusal::ChoreOriginUnknown => f.write_str(
                "These people are still separate. We couldn't verify where some chore stars came from. Let your devices catch up, then review the chore chart.",
            ),
            Refusal::MergeWithItself => f.write_str("merging needs two people"),
        }
    }
}

impl std::error::Error for Refusal {}

/// Reads a typed change (or any of the typed layer's inputs) from JSON. A field it doesn't have is
/// `Refused(UnknownField)`; anything else that doesn't read is `Refused(Unreadable)`. Every such struct denies
/// unknown fields, so a misspelt field is never quietly ignored.
pub fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T> {
    serde_json::from_str(text).map_err(|e| {
        let message = e.to_string();
        let unknown = message
            .strip_prefix("unknown field `")
            .and_then(|rest| rest.split('`').next())
            .map(|f| f.chars().take(128).collect::<String>());
        CoreError::Refused(match unknown {
            Some(field) => Refusal::UnknownField { field },
            None => Refusal::Unreadable {
                why: message.chars().take(256).collect(),
            },
        })
    })
}

pub(crate) fn refuse<T>(r: Refusal) -> Result<T> {
    Err(CoreError::Refused(r))
}

/// Text for a short field: not blank (when required), within the limit, in composed form.
pub(crate) fn short_text(field: &'static str, s: &str) -> Result<Value> {
    text_within(field, s, MAX_SHORT_TEXT)
}

/// Text within a limit, not blank.
pub(crate) fn text_within(field: &'static str, s: &str, max: usize) -> Result<Value> {
    let v = Value::text(s.trim());
    match v.as_text() {
        Some("") => refuse(Refusal::Blank { field }),
        Some(t) if t.len() > max => refuse(Refusal::TooLong { field, max }),
        _ => Ok(v),
    }
}

/// A field's value for the door: `None` to keep, `Null` to empty.
pub(crate) fn field_value<T>(
    field: &Field<T>,
    to: impl Fn(&T) -> Result<Value>,
) -> Result<Option<Value>> {
    Ok(match field {
        Field::Keep => None,
        Field::Clear => Some(Value::Null),
        Field::Set(v) => Some(to(v)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, Deserialize, Serialize, PartialEq)]
    struct Edit {
        #[serde(default, skip_serializing_if = "Field::is_keep")]
        name: Field<String>,
        #[serde(default, skip_serializing_if = "Field::is_keep")]
        phone: Field<String>,
    }

    #[test]
    fn a_field_keeps_when_missing_empties_on_null_and_sets_on_a_value() {
        let e: Edit = serde_json::from_str(r#"{"name":"Jo","phone":null}"#).unwrap();
        assert_eq!(
            e,
            Edit {
                name: Field::Set("Jo".into()),
                phone: Field::Clear
            }
        );
        let e: Edit = serde_json::from_str("{}").unwrap();
        assert_eq!(e, Edit::default());
        let back = serde_json::to_string(&Edit {
            name: Field::Set("Jo".into()),
            phone: Field::Clear,
        })
        .unwrap();
        assert_eq!(back, r#"{"name":"Jo","phone":null}"#);
    }

    #[test]
    fn text_is_trimmed_composed_and_bounded() {
        assert_eq!(
            short_text("name", "  Jose\u{301} ").unwrap(),
            Value::text("José")
        );
        assert!(matches!(
            short_text("name", "   "),
            Err(CoreError::Refused(Refusal::Blank { .. }))
        ));
        assert!(matches!(
            short_text("name", &"x".repeat(MAX_SHORT_TEXT + 1)),
            Err(CoreError::Refused(Refusal::TooLong { .. }))
        ));
        assert!(short_text("name", &"x".repeat(MAX_SHORT_TEXT)).is_ok());
    }
}
