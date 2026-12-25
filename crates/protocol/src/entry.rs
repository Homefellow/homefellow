//! A log entry and its changes (formats section 6).

use std::collections::BTreeSet;

use serde::{de::Error as _, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value as Json;

use crate::canonical;
use crate::clock::{Clock, Hlc};
use crate::ids::{DeviceId, EntryId, RowId};
use crate::line::{Column, Line};
use crate::value::{check_nfc, nfc, Moment, Value};
use crate::{Error, RULES_VERSION};

/// A word from a list that a newer version may extend: known words are variants, unknown ones kept as text.
macro_rules! open_list {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $var:ident = $word:literal),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vdoc])* $var,)*
            /// A word this version doesn't know, kept as it came.
            Other(String),
        }
        impl $name {
            /// The word as stored.
            pub fn as_str(&self) -> &str {
                match self {
                    $($name::$var => $word,)*
                    $name::Other(s) => s,
                }
            }
            /// Refuses an `Other` that holds a known word (it would read back as that word) or isn't a list word.
            pub fn check(&self) -> Result<(), Error> {
                match self {
                    $name::Other(s) if !matches!($name::from_word(s), $name::Other(_)) || crate::value::ListWord::parse(s).is_err() => {
                        Err(Error::format(format!("not an unknown word: {s:?}")))
                    }
                    _ => Ok(()),
                }
            }
            /// The variant for a stored word.
            pub fn from_word(s: &str) -> Self {
                match s {
                    $($word => $name::$var,)*
                    other => $name::Other(other.to_owned()),
                }
            }
        }
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                Ok($name::from_word(&String::deserialize(d)?))
            }
        }
    };
}

open_list!(
    /// How an entry came about.
    Kind {
        /// A person added something.
        Add = "add",
        /// A person changed something.
        Edit = "edit",
        /// A person ticked a to-do.
        Done = "done",
        /// A person took back an earlier entry.
        Undo = "undo",
        /// Read from a calendar by the device that sends it.
        Calendar = "calendar",
        /// A device joined.
        Join = "join",
        /// A device was removed.
        Remove = "remove",
    }
);

open_list!(
    /// Who an entry is for. Only `household` in version 1.
    Audience {
        /// Everyone in the household.
        Household = "household",
    }
);

/// One value a log entry set: a line and its new value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The line it sets.
    pub line: Line,
    /// The new value; `Null` empties the line.
    pub value: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeWire {
    table: String,
    row: RowId,
    column: Column,
    value: Value,
}

impl Serialize for Change {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ChangeWire {
            table: self.line.table().to_owned(),
            row: self.line.row().clone(),
            column: self.line.column().clone(),
            value: self.value.clone(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Change {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = ChangeWire::deserialize(d)?;
        let line = Line::new(&w.table, w.row, w.column).map_err(D::Error::custom)?;
        Ok(Change {
            line,
            value: w.value,
        })
    }
}

impl Change {
    /// A change setting `line` to `value`.
    pub fn new(line: Line, value: impl Into<Value>) -> Self {
        Change {
            line,
            value: value.into(),
        }
    }
}

/// A log entry: one save, applied whole or not at all. Reading one from JSON, by any path, runs `Entry::check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Random.
    pub id: EntryId,
    /// How it came about.
    pub kind: Kind,
    /// The person (an entity id), or `None` for a calendar.
    pub by: Option<RowId>,
    /// `None` when a person did it directly; otherwise what did: a calendar, Ask, an app, a model.
    pub actor: Option<String>,
    /// Where it was made.
    pub device: DeviceId,
    /// This device's count of its own entries, from 1 with no gaps.
    pub number: u64,
    /// By the device's clock, for showing to people.
    pub at: Moment,
    /// Decides which change is newer.
    pub clock: Clock,
    /// For an undo, the entry it takes back.
    pub undoes: Option<EntryId>,
    /// The version of the rules a device must know to apply it.
    pub needs: u32,
    /// Who it's for.
    pub audience: Audience,
    /// 0 in version 1. Later a value typed by hand may outrank a model's reading.
    pub rank: i64,
    /// The values it set, in order.
    pub changes: Vec<Change>,
}

/// The fields as read, before `Entry::check` has passed them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryFields {
    id: EntryId,
    kind: Kind,
    by: Option<RowId>,
    actor: Option<String>,
    device: DeviceId,
    number: u64,
    at: Moment,
    clock: Clock,
    undoes: Option<EntryId>,
    needs: u32,
    audience: Audience,
    rank: i64,
    changes: Vec<Change>,
}

impl<'de> Deserialize<'de> for Entry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Entry::from_json_value(Json::deserialize(d)?).map_err(D::Error::custom)
    }
}

const ENTRY_FIELDS: [&str; 13] = [
    "actor", "at", "audience", "by", "changes", "clock", "device", "id", "kind", "needs", "number",
    "rank", "undoes",
];

impl Entry {
    /// Checks what the format says must hold inside one entry.
    pub fn check(&self) -> Result<(), Error> {
        if self.number == 0 {
            return Err(Error::format("entry numbers count from 1"));
        }
        if !canonical::is_safe_count(self.number) || !canonical::is_safe_integer(self.rank) {
            return Err(Error::format(
                "entry number or rank beyond ±9,007,199,254,740,991",
            ));
        }
        if self.needs == 0 {
            return Err(Error::format("needs is at least 1"));
        }
        // A rank above 0 would outrank every later edit for good; version 1 has no use for one.
        if crate::rules_cover(RULES_VERSION, self.needs) && self.rank != 0 {
            return Err(Error::format("an entry under these rules has rank 0"));
        }
        self.kind.check()?;
        self.audience.check()?;
        if self.clock.device() != self.device {
            return Err(Error::format(
                "an entry's clock names the device that made it",
            ));
        }
        if (self.kind == Kind::Undo) != self.undoes.is_some() {
            return Err(Error::format(
                "an undo names the entry it takes back, and only an undo does",
            ));
        }
        if self.kind == Kind::Undo && self.by.is_none() {
            return Err(Error::format(
                "an undo names the person taking the entry back",
            ));
        }
        if let Some(a) = &self.actor {
            if a.trim().is_empty() {
                return Err(Error::format("an actor, when given, is named"));
            }
            check_nfc(a)?;
        }
        // An add, an edit, a tick or a calendar reading that sets nothing isn't one.
        if self.changes.is_empty()
            && matches!(
                self.kind,
                Kind::Add | Kind::Edit | Kind::Done | Kind::Calendar
            )
        {
            return Err(Error::format("this kind of entry sets at least one line"));
        }
        // Everything built by hand is checked here, so what is sealed is exactly what is opened.
        for c in &self.changes {
            c.line.check()?;
            c.value.check()?;
            // A group line holds its group's whole object; no other line holds an object at all.
            match c.line.group() {
                Some(g) => g.check_value(&c.value)?,
                None if matches!(c.value, Value::Group(_)) => {
                    return Err(Error::format("only a group's line holds an object"));
                }
                None => {}
            }
        }
        // Two changes to one line in one entry would tie on every rule of section 7.
        let mut lines = BTreeSet::new();
        if !self.changes.iter().all(|c| lines.insert(&c.line)) {
            return Err(Error::format("an entry sets each line at most once"));
        }
        Ok(())
    }

    /// The entry as canonical JSON (RFC 8785): keys in order, no spaces. This is the form that is sealed.
    pub fn to_canonical_json(&self) -> Result<Vec<u8>, Error> {
        self.check()?;
        canonical::to_vec(self)
    }

    /// Parses an entry, insisting on every field of section 6 and no others, then checks it.
    pub fn from_json(text: &[u8]) -> Result<Entry, Error> {
        let json: Json = serde_json::from_slice(text)?;
        Self::from_json_value(json)
    }

    fn from_json_value(json: Json) -> Result<Entry, Error> {
        let Json::Object(map) = &json else {
            return Err(Error::format("an entry is an object"));
        };
        let keys: Vec<&str> = map.keys().map(String::as_str).collect();
        let mut want = ENTRY_FIELDS.to_vec();
        want.sort_unstable();
        let mut have = keys.clone();
        have.sort_unstable();
        if have != want {
            return Err(Error::format(format!(
                "an entry has exactly the fields {want:?}, got {have:?}"
            )));
        }
        let f: EntryFields = serde_json::from_value(json)?;
        let e = Entry {
            id: f.id,
            kind: f.kind,
            by: f.by,
            actor: f.actor,
            device: f.device,
            number: f.number,
            at: f.at,
            clock: f.clock,
            undoes: f.undoes,
            needs: f.needs,
            audience: f.audience,
            rank: f.rank,
            changes: f.changes,
        };
        e.check()?;
        Ok(e)
    }

    /// Whether this device's rules can apply it now. Otherwise it is held.
    pub fn is_applicable(&self) -> bool {
        crate::rules_cover(RULES_VERSION, self.needs)
    }

    /// The fields undo eligibility looks at.
    pub fn as_ref(&self) -> EntryRef<'_> {
        EntryRef {
            id: &self.id,
            kind: &self.kind,
            by: self.by.as_ref(),
            undoes: self.undoes.as_ref(),
        }
    }
}

/// The parts of an entry that decide whether an undo counts, for callers that keep entries as rows.
#[derive(Debug, Clone, Copy)]
pub struct EntryRef<'a> {
    /// The entry's id.
    pub id: &'a EntryId,
    /// Its kind.
    pub kind: &'a Kind,
    /// Its person.
    pub by: Option<&'a RowId>,
    /// For an undo, what it names.
    pub undoes: Option<&'a EntryId>,
}

/// An entry this version can't apply because it needs newer rules. It is kept as it came and applied after
/// an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldEntry {
    /// Its id.
    pub id: EntryId,
    /// The device that made it.
    pub device: DeviceId,
    /// That device's number for it.
    pub number: u64,
    /// Its clock: receiving it moves this device's clock all the same.
    pub clock: Clock,
    /// The rules version it needs.
    pub needs: u32,
    /// The entry as JSON (keys sorted, no spaces), to parse again once the app understands it.
    pub json: String,
}

/// An entry as received in a bundle: one this version applies, or one it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    /// Understood: apply it.
    Known(Entry),
    /// Needs newer rules: store it and wait.
    Held(HeldEntry),
}

impl Received {
    /// Reads one entry from a bundle. Only the fields every version keeps are required of a held entry.
    pub(crate) fn from_json_value(json: Json) -> Result<Received, Error> {
        let needs = json
            .get("needs")
            .and_then(Json::as_u64)
            .ok_or_else(|| Error::format("entry without needs"))?;
        let needs = u32::try_from(needs).map_err(|_| Error::format("needs too large"))?;
        if needs == 0 || crate::rules_cover(RULES_VERSION, needs) {
            return Entry::from_json_value(json).map(Received::Known);
        }
        let text = |k: &str| {
            json.get(k)
                .and_then(Json::as_str)
                .ok_or_else(|| Error::format(format!("held entry without {k}")))
        };
        let held = HeldEntry {
            id: EntryId::parse(text("id")?)?,
            device: DeviceId::parse(text("device")?)?,
            number: json
                .get("number")
                .and_then(Json::as_u64)
                .filter(|n| canonical::is_safe_count(*n))
                .ok_or_else(|| Error::format("held entry without a number in range"))?,
            clock: Clock::parse(text("clock")?)?,
            needs,
            // Not canonical: a newer version may write what this one can't canonicalise, such as a fraction.
            json: serde_json::to_string(&json)?,
        };
        if held.clock.device() != held.device || held.number == 0 {
            return Err(Error::format(
                "held entry's device, clock or number is wrong",
            ));
        }
        Ok(Received::Held(held))
    }

    /// The device that made it.
    pub fn device(&self) -> DeviceId {
        match self {
            Received::Known(e) => e.device,
            Received::Held(h) => h.device,
        }
    }
    /// That device's number for it.
    pub fn number(&self) -> u64 {
        match self {
            Received::Known(e) => e.number,
            Received::Held(h) => h.number,
        }
    }
    /// Its clock.
    pub fn clock(&self) -> Clock {
        match self {
            Received::Known(e) => e.clock,
            Received::Held(h) => h.clock,
        }
    }
}

impl From<Entry> for Received {
    fn from(e: Entry) -> Self {
        Received::Known(e)
    }
}

/// An entry being made on this device, before it has an id, a number and a clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    kind: Kind,
    by: Option<RowId>,
    actor: Option<String>,
    undoes: Option<EntryId>,
    changes: Vec<Change>,
}

impl NewEntry {
    /// A person added something.
    pub fn add(by: RowId, changes: Vec<Change>) -> Self {
        Self::new(Kind::Add, Some(by), changes)
    }
    /// A person changed something.
    pub fn edit(by: RowId, changes: Vec<Change>) -> Self {
        Self::new(Kind::Edit, Some(by), changes)
    }
    /// A person ticked a to-do.
    pub fn done(by: RowId, changes: Vec<Change>) -> Self {
        Self::new(Kind::Done, Some(by), changes)
    }
    /// A person takes back one of their own earlier entries.
    pub fn undo(by: RowId, undoes: EntryId) -> Self {
        NewEntry {
            undoes: Some(undoes),
            ..Self::new(Kind::Undo, Some(by), Vec::new())
        }
    }
    /// What a calendar said, sent by the device that sends that calendar. `actor` names the calendar.
    pub fn calendar(actor: &str, changes: Vec<Change>) -> Self {
        NewEntry {
            actor: Some(nfc(actor)),
            ..Self::new(Kind::Calendar, None, changes)
        }
    }
    /// Any other kind, such as `join` or `remove`.
    pub fn new(kind: Kind, by: Option<RowId>, changes: Vec<Change>) -> Self {
        NewEntry {
            kind,
            by,
            actor: None,
            undoes: None,
            changes,
        }
    }
    /// Says what made it when a person didn't do it directly: Ask, an app, a model.
    pub fn with_actor(mut self, actor: &str) -> Self {
        self.actor = Some(nfc(actor));
        self
    }

    /// Makes the entry: a new id, the device's next number, and a clock moved for `now`.
    pub fn finish(
        self,
        device: DeviceId,
        number: u64,
        clock: &mut Hlc,
        now: Moment,
    ) -> Result<Entry, Error> {
        // The clock moves only for an entry that is actually made.
        let before = *clock;
        let made = clock.make(now, device);
        let result = made.and_then(|c| {
            let e = Entry {
                id: EntryId::random(),
                kind: self.kind,
                by: self.by,
                actor: self.actor,
                device,
                number,
                at: now,
                clock: c,
                undoes: self.undoes,
                // Only a writer using new behavior raises the requirement.
                needs: 1,
                audience: Audience::Household,
                rank: 0,
                changes: self.changes,
            };
            e.check()?;
            Ok(e)
        });
        if result.is_err() {
            *clock = before;
        }
        result
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sam() -> RowId {
        RowId::parse("5a000000000000000000000000000001").unwrap()
    }
    pub(crate) fn sams_phone() -> DeviceId {
        DeviceId::parse("7f3a0000000000000000000000000001").unwrap()
    }

    /// The entry from formats section 6, with fixed ids.
    pub(crate) fn plate_entry(number: u64) -> Entry {
        let honda = RowId::parse("40000000000000000000000000000007").unwrap();
        Entry {
            id: EntryId::parse(&format!("e00000000000000000000000000000{number:02x}")).unwrap(),
            kind: Kind::Edit,
            by: Some(sam()),
            actor: None,
            device: sams_phone(),
            number,
            at: Moment::parse("2026-12-02T19:10:44.031Z").unwrap(),
            clock: Clock::new(0x019ab3f2c1d0, number as u16, sams_phone()).unwrap(),
            undoes: None,
            needs: 1,
            audience: Audience::Household,
            rank: 0,
            changes: vec![Change::new(
                Line::plain("vehicle", honda, "plate").unwrap(),
                "ABC 123",
            )],
        }
    }

    #[test]
    fn canonical_json_of_an_entry_known_answer() {
        let e = plate_entry(41);
        let text = String::from_utf8(e.to_canonical_json().unwrap()).unwrap();
        assert_eq!(
            text,
            concat!(
                r#"{"actor":null,"at":"2026-12-02T19:10:44.031Z","audience":"household","by":"5a000000000000000000000000000001","#,
                r#""changes":[{"column":"plate","row":"40000000000000000000000000000007","table":"vehicle","value":"ABC 123"}],"#,
                r#""clock":"019ab3f2c1d0-0029-7f3a0000000000000000000000000001","device":"7f3a0000000000000000000000000001","#,
                r#""id":"e0000000000000000000000000000029","kind":"edit","needs":1,"number":41,"rank":0,"undoes":null}"#
            )
        );
        assert_eq!(Entry::from_json(text.as_bytes()).unwrap(), e);
    }

    #[test]
    fn entries_refuse_missing_or_extra_fields_and_broken_rules() {
        let e = plate_entry(1);
        let mut json = serde_json::to_value(&e).unwrap();
        json.as_object_mut().unwrap().remove("actor");
        assert!(Entry::from_json(json.to_string().as_bytes()).is_err());
        let mut json = serde_json::to_value(&e).unwrap();
        json.as_object_mut()
            .unwrap()
            .insert("seen".into(), Json::Null);
        assert!(Entry::from_json(json.to_string().as_bytes()).is_err());

        let mut bad = e.clone();
        bad.clock = Clock::new(1, 0, DeviceId::random()).unwrap();
        assert!(bad.check().is_err());
        let mut bad = e.clone();
        bad.kind = Kind::Undo;
        assert!(bad.check().is_err());
        let mut bad = e.clone();
        bad.undoes = Some(EntryId::random());
        assert!(bad.check().is_err());
        let mut bad = e.clone();
        bad.changes.push(bad.changes[0].clone());
        assert!(bad.check().is_err());
        let mut bad = e;
        bad.number = 0;
        assert!(bad.check().is_err());
    }

    #[test]
    fn unknown_kinds_and_audiences_are_kept_as_text() {
        let mut e = plate_entry(1);
        e.kind = Kind::Other("reading".into());
        e.audience = Audience::Other("parents".into());
        let back = Entry::from_json(&e.to_canonical_json().unwrap()).unwrap();
        assert_eq!(back.kind.as_str(), "reading");
        assert_eq!(back.audience, Audience::Other("parents".into()));
        assert_eq!(Kind::from_word("done"), Kind::Done);
    }

    #[test]
    fn making_entries() {
        let mut hlc = Hlc::default();
        let now = Moment::parse("2026-12-02T19:10:44.031Z").unwrap();
        let line = Line::plain("todo", RowId::random(), "title").unwrap();
        let a = NewEntry::add(sam(), vec![Change::new(line, "Change the furnace filter")])
            .finish(sams_phone(), 1, &mut hlc, now)
            .unwrap();
        let u = NewEntry::undo(sam(), a.id)
            .finish(sams_phone(), 2, &mut hlc, now)
            .unwrap();
        assert!(u.clock > a.clock);
        assert_eq!(
            (a.needs, a.rank, &a.audience, a.at),
            (1, 0, &Audience::Household, now)
        );
        assert_eq!(u.undoes, Some(a.id));
        assert!(NewEntry::calendar("Family calendar", vec![])
            .finish(sams_phone(), 3, &mut hlc, now)
            .is_err());
        assert!(NewEntry::edit(sam(), vec![])
            .with_actor(" ")
            .finish(sams_phone(), 3, &mut hlc, now)
            .is_err());
        let title = Line::plain("event", RowId::random(), "title").unwrap();
        let c = NewEntry::calendar("Family calendar", vec![Change::new(title, "Dentist")])
            .finish(sams_phone(), 3, &mut hlc, now)
            .unwrap();
        assert_eq!(
            (c.by.as_ref(), c.actor.as_deref()),
            (None, Some("Family calendar"))
        );
        for e in [a, u, c] {
            assert_eq!(
                Entry::from_json(&e.to_canonical_json().unwrap()).unwrap(),
                e
            );
        }
    }

    #[test]
    fn an_entry_needing_newer_rules_is_held_as_it_came() {
        let mut json = serde_json::to_value(plate_entry(3)).unwrap();
        let o = json.as_object_mut().unwrap();
        o.insert("needs".into(), Json::from(2));
        o.insert("standing".into(), Json::from("suggested"));
        o.insert(
            "changes".into(),
            serde_json::json!([{"table": "vehicle", "value": 1.5}]),
        );
        let Received::Held(h) = Received::from_json_value(json.clone()).unwrap() else {
            panic!("not held")
        };
        assert_eq!((h.needs, h.number, h.device), (2, 3, sams_phone()));
        assert_eq!(h.json, serde_json::to_string(&json).unwrap());
        assert_eq!(serde_json::from_str::<Json>(&h.json).unwrap(), json);
    }

    #[test]
    fn advertised_rules_leave_the_entire_old_simulator_range_reserved() {
        let mut e = plate_entry(1);
        for needs in [1, 2, 500, 1000, 1001, 1002, u32::MAX] {
            e.needs = needs;
            let expected = matches!(needs, 1 | 1001);
            assert_eq!(e.is_applicable(), expected);
            let parsed = Received::from_json_value(serde_json::to_value(&e).unwrap()).unwrap();
            assert_eq!(matches!(parsed, Received::Known(_)), expected);
        }
        e.needs = 1001;
        e.rank = 1;
        assert!(e.check().is_err());
    }

    #[test]
    fn a_version_1_entry_with_a_rank_is_refused() {
        // The review's probe: rank 1 parsed as applicable and beat every later edit.
        let mut e = plate_entry(1);
        e.rank = 1;
        assert!(e.check().is_err());
        let json = serde_json::to_vec(&e).unwrap();
        assert!(Entry::from_json(&json).is_err());
        e.rank = i64::MIN;
        assert!(Entry::from_json(&serde_json::to_vec(&e).unwrap()).is_err());
        // A later version may use rank: such an entry is held, not refused.
        let mut json = serde_json::to_value(plate_entry(1)).unwrap();
        json["needs"] = 2.into();
        json["rank"] = 1.into();
        assert!(matches!(
            Received::from_json_value(json),
            Ok(Received::Held(_))
        ));
    }

    #[test]
    fn an_entry_that_passes_check_opens_byte_for_byte_the_same() {
        // The review's probe: text not in NFC passed `check`, then came back composed.
        let mut e = plate_entry(1);
        e.changes[0].value = Value::Text("e\u{301}".into());
        assert!(e.check().is_err());
        assert!(e.to_canonical_json().is_err());
        let mut e = plate_entry(1);
        e.changes[0].value =
            Value::Group([("a".to_string(), Value::Text("e\u{301}".into()))].into());
        assert!(e.check().is_err());
        let mut e = plate_entry(1);
        e.changes[0].line = Line::new(
            "vehicle",
            RowId::random(),
            Column::Details(crate::line::DetailsKey::Free("Shoe size".into())),
        )
        .unwrap();
        e.changes[0].value = Value::text("Ze\u{301}");
        let bytes = e.to_canonical_json().unwrap();
        let back = Entry::from_json(&bytes).unwrap();
        assert_eq!(back, e);
        assert_eq!(back.to_canonical_json().unwrap(), bytes);
    }

    #[test]
    fn values_built_by_hand_that_skip_their_constructors_are_refused() {
        let mut e = plate_entry(1);
        e.changes[0].line = Line::plain("vehicle", RowId::random(), "plate").unwrap();
        let bad_columns = [
            Column::Plain("Plate".into()),
            Column::Details(crate::line::DetailsKey::Free("e\u{301}".into())),
            Column::Details(crate::line::DetailsKey::Free(" ".into())),
        ];
        for c in bad_columns {
            assert!(c.check().is_err());
            assert!(Line::new("vehicle", RowId::random(), c).is_err());
        }
        // Lines read from JSON are checked too.
        assert!(serde_json::from_str::<Line>(
            r#"{"table":"Vehicle","row":"household","column":"plate"}"#
        )
        .is_err());
        // An "unknown" kind that is really a known word, or not a word at all, would read back differently.
        for k in [
            Kind::Other("add".into()),
            Kind::Other("Reading".into()),
            Kind::Other("".into()),
        ] {
            let mut e = plate_entry(1);
            e.kind = k;
            assert!(e.check().is_err());
        }
        let mut e = plate_entry(1);
        e.audience = Audience::Other("household".into());
        assert!(e.check().is_err());
        let mut e = plate_entry(1);
        e.changes[0].value = Value::Number(9_007_199_254_740_992);
        assert!(e.check().is_err());
        let mut e = plate_entry(1);
        e.number = 9_007_199_254_740_992;
        assert!(e.check().is_err());
    }

    #[test]
    fn a_refused_entry_does_not_move_the_clock() {
        let mut hlc = Hlc::default();
        let now = Moment::parse("2026-12-02T19:10:44.031Z").unwrap();
        let bad = Change::new(
            Line::plain("todo", RowId::random(), "title").unwrap(),
            Value::Number(i64::MAX),
        );
        assert!(NewEntry::add(sam(), vec![bad])
            .finish(sams_phone(), 1, &mut hlc, now)
            .is_err());
        assert_eq!(hlc, Hlc::default());
    }

    #[test]
    fn undo_without_by_is_refused() {
        let mut e = plate_entry(1);
        e.kind = Kind::Undo;
        e.undoes = Some(EntryId::random());
        e.changes.clear();
        e.by = None;
        assert!(e.check().is_err());
    }
}
