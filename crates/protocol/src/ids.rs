//! Ids (formats section 2): random ids, made-from ids, and the plain form of a name.

use std::fmt;

use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::value::{text_form, EventStart};
use crate::Error;

fn random_bytes() -> [u8; 16] {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    b
}

fn parse_hex16(s: &str) -> Result<[u8; 16], Error> {
    if s.len() != 32 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(Error::format(format!(
            "not 32 lower-case hex characters: {s:?}"
        )));
    }
    let mut out = [0u8; 16];
    hex::decode_to_slice(s, &mut out).expect("checked");
    Ok(out)
}

/// A random id that names one kind of thing, so a device id can't be passed where an entry id is meant.
macro_rules! random_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; 16]);

        impl $name {
            /// A new random id: 16 random bytes.
            pub fn random() -> Self {
                $name(random_bytes())
            }
            /// The id with these bytes.
            pub fn from_bytes(bytes: [u8; 16]) -> Self {
                $name(bytes)
            }
            /// Its 16 bytes.
            pub fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }
            /// Parses 32 lower-case hex characters.
            pub fn parse(s: &str) -> Result<Self, Error> {
                parse_hex16(s).map($name)
            }
            /// Writes 32 lower-case hex characters.
            pub fn to_text(&self) -> String {
                hex::encode(self.0)
            }
        }
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.to_text())
            }
        }
        text_form!($name);
    };
}

random_id!(
    /// A log entry's id.
    EntryId
);
random_id!(
    /// A device's id. A device restored from a backup takes a new one.
    DeviceId
);
random_id!(
    /// A household's id, the only thing about it the mailbox sees.
    HouseholdId
);

/// The id of a row in a shared table: 16 bytes in hex, random or made from its parts, or the word `household`
/// for the `household` table's one row.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowId(RowIdInner);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum RowIdInner {
    Bytes([u8; 16]),
    Household,
}

/// The table name and parts of a made-from id, joined with 0x1F, hashed, cut to 16 bytes.
fn made_from(table: &str, parts: &[&str]) -> RowId {
    let mut h = Sha256::new();
    h.update(table.as_bytes());
    for p in parts {
        h.update([0x1f]);
        h.update(p.as_bytes());
    }
    let digest = h.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    RowId(RowIdInner::Bytes(out))
}

impl RowId {
    /// The `household` table's one row.
    pub const HOUSEHOLD: RowId = RowId(RowIdInner::Household);

    /// A new random row id, for every row that isn't made from its parts.
    pub fn random() -> Self {
        RowId(RowIdInner::Bytes(random_bytes()))
    }
    /// The row id with these bytes.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        RowId(RowIdInner::Bytes(bytes))
    }
    /// Parses 32 lower-case hex characters, or `household`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        if s == "household" {
            return Ok(RowId::HOUSEHOLD);
        }
        parse_hex16(s).map(|b| RowId(RowIdInner::Bytes(b)))
    }
    /// Writes the id.
    pub fn to_text(&self) -> String {
        match &self.0 {
            RowIdInner::Bytes(b) => hex::encode(b),
            RowIdInner::Household => "household".to_owned(),
        }
    }

    // One constructor per table in formats section 2. Parts are written as their text forms, UTF-8.

    /// `entity_name`: the entity, and the name in its plain form.
    pub fn entity_name(entity: &RowId, name: &str) -> RowId {
        made_from("entity_name", &[&entity.to_text(), &plain_name(name)])
    }
    /// `event_for`: the event and the entity.
    pub fn event_for(event: &RowId, entity: &RowId) -> RowId {
        made_from("event_for", &[&event.to_text(), &entity.to_text()])
    }
    /// `todo_about`: the to-do and the entity.
    pub fn todo_about(todo: &RowId, entity: &RowId) -> RowId {
        made_from("todo_about", &[&todo.to_text(), &entity.to_text()])
    }
    /// `event_change`: the event and the occurrence's original start.
    pub fn event_change(event: &RowId, original_start: &EventStart) -> RowId {
        made_from(
            "event_change",
            &[&event.to_text(), &original_start.to_text()],
        )
    }
    /// `event_source`: the calendar and the calendar's own id for the event, exactly as the calendar gave it.
    pub fn event_source(calendar: &RowId, source_id: &str) -> RowId {
        made_from("event_source", &[&calendar.to_text(), source_id])
    }
    /// `file`: the SHA-256 of the file's contents. The part is that hash in lower-case hex.
    pub fn file(contents: &[u8]) -> RowId {
        // formats.md doesn't say whether the hash is a part as bytes or as hex; parts are text everywhere else.
        made_from("file", &[&hex::encode(Sha256::digest(contents))])
    }
    /// An event made by a rule: the rule's name and the row it's about.
    pub fn event_by_rule(rule: &str, about: &RowId) -> RowId {
        made_from("event", &[rule, &about.to_text()])
    }
    /// A to-do made by a rule: the rule's name and the row it's about.
    pub fn todo_by_rule(rule: &str, about: &RowId) -> RowId {
        made_from("todo", &[rule, &about.to_text()])
    }
}

impl fmt::Debug for RowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RowId({})", self.to_text())
    }
}
text_form!(RowId);

/// The plain form of a name: trimmed, NFKC, then lower-cased by Unicode's simple rule (the same in every language).
pub fn plain_name(name: &str) -> String {
    // Rust's char::to_lowercase is Unicode's full default mapping, which differs from the simple one only where
    // a character lower-cases to several (U+0130 "İ" becomes "i̇"); the simple rule keeps one character.
    let composed: String = name.trim().nfkc().collect();
    composed.chars().map(simple_lowercase).collect()
}

fn simple_lowercase(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        // Only U+0130 maps to more than one character; its simple lower-case mapping is "i".
        _ if c == '\u{130}' => 'i',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{FullDate, WallDateTime};

    fn row(s: &str) -> RowId {
        RowId::parse(s).unwrap()
    }

    #[test]
    fn random_ids_are_32_hex_and_round_trip() {
        let e = EntryId::random();
        assert_eq!(e.to_text().len(), 32);
        assert_eq!(EntryId::parse(&e.to_text()).unwrap(), e);
        assert_ne!(EntryId::random(), e);
        assert!(EntryId::parse("ABCDEF00112233445566778899aabbcc").is_err());
        assert!(DeviceId::parse("00").is_err());
        assert_eq!(row("household"), RowId::HOUSEHOLD);
        assert_eq!(
            serde_json::to_string(&RowId::HOUSEHOLD).unwrap(),
            "\"household\""
        );
    }

    #[test]
    fn made_from_ids_known_answers() {
        let eli = row("00000000000000000000000000000001");
        let event = row("00000000000000000000000000000021");
        let todo = row("00000000000000000000000000000031");
        let cal = row("00000000000000000000000000000041");
        let start =
            EventStart::At(WallDateTime::new(FullDate::new(2027, 1, 14).unwrap(), 9, 0).unwrap());
        let cases = [
            (
                RowId::entity_name(&eli, "  ELI "),
                "0809b649ab78912399e92e629e127e5c",
            ),
            (
                RowId::event_for(&event, &eli),
                "1250730383302234a0b68471d09b1ca8",
            ),
            (
                RowId::todo_about(&todo, &eli),
                "324f79e1b9024fee4b8824aebe30b197",
            ),
            (
                RowId::event_change(&event, &start),
                "80739ec8241fd27bf6f4878da03bc044",
            ),
            (
                RowId::event_source(&cal, "ABC-123@google.com"),
                "52408c0d8d1d0265d724cecca478ec3f",
            ),
            (
                RowId::file(b"photo bytes"),
                "bce1ebf72d9cd54da3dd4484996eada8",
            ),
            (
                RowId::event_by_rule("birthday", &eli),
                "4c4f3f3ee5111ca6af1a597ef5bbc714",
            ),
            (
                RowId::todo_by_rule("furnace.filter", &eli),
                "6b68a8e0723a0fa823af6da8d5bdb93b",
            ),
        ];
        for (got, want) in cases {
            assert_eq!(got.to_text(), want);
        }
    }

    #[test]
    fn made_from_id_is_sha256_of_parts_joined_with_1f() {
        let eli = row("00000000000000000000000000000001");
        let digest = Sha256::digest(b"entity_name\x1f00000000000000000000000000000001\x1feli");
        assert_eq!(
            RowId::entity_name(&eli, "Eli").to_text(),
            hex::encode(&digest[..16])
        );
    }

    #[test]
    fn same_name_written_differently_gives_the_same_row() {
        let eli = RowId::random();
        assert_eq!(
            RowId::entity_name(&eli, "Eli"),
            RowId::entity_name(&eli, " eli\t")
        );
        assert_ne!(
            RowId::entity_name(&eli, "Eli"),
            RowId::entity_name(&eli, "Elias")
        );
    }

    #[test]
    fn plain_form_known_answers() {
        assert_eq!(plain_name("  The Honda  "), "the honda");
        assert_eq!(plain_name("Ｂｉｓｃｕｉｔ"), "biscuit"); // full-width letters, NFKC
        assert_eq!(plain_name("ﬁdo"), "fido"); // the "ﬁ" ligature, NFKC
        assert_eq!(plain_name("Ze\u{301}"), "z\u{e9}"); // composed
        assert_eq!(plain_name("İstanbul"), "istanbul"); // simple rule: one character
        assert_eq!(plain_name("STRASSE ẞ"), "strasse ß");
        assert_eq!(plain_name("ΣΟΦΙΑ"), "σοφια"); // no final-sigma rule in the simple mapping
    }
}
