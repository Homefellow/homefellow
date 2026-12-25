//! Lines, groups and details keys (formats section 3).

use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::ids::RowId;
use crate::value::{nfc, text_form, Date, EventStart, FullDate, Length, ListWord, Value};
use crate::Error;

fn check_name(s: &str, what: &str) -> Result<(), Error> {
    ListWord::parse(s)
        .map(|_| ())
        .map_err(|_| Error::format(format!("not a {what} name: {s:?}")))
}

/// What a change names: one column (or group, or details entry) of one row of one table.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "LineWire")]
pub struct Line {
    table: String,
    row: RowId,
    column: Column,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineWire {
    table: String,
    row: RowId,
    column: Column,
}

impl TryFrom<LineWire> for Line {
    type Error = Error;
    fn try_from(w: LineWire) -> Result<Self, Error> {
        Line::new(&w.table, w.row, w.column)
    }
}

impl Line {
    /// A line. The table name is lower case with underscores, like `vehicle` or an add-on's `chores_chore`.
    pub fn new(table: &str, row: RowId, column: Column) -> Result<Self, Error> {
        let line = Line {
            table: table.to_owned(),
            row,
            column,
        };
        line.check()?;
        Ok(line)
    }

    /// Checks the line: a table name in the right form, a valid column, and not a member of one of the four
    /// groups written as its own line (`todo` / `due` is refused: only `todo` / `timing` is a line).
    pub fn check(&self) -> Result<(), Error> {
        check_name(&self.table, "table")?;
        self.column.check()?;
        if let Column::Plain(c) = &self.column {
            if let Some(g) = GroupKind::ALL
                .into_iter()
                .find(|g| g.table() == self.table && g.members().contains(&c.as_str()))
            {
                return Err(Error::format(format!(
                    "`{c}` travels inside `{}.{}`, not as a line of its own",
                    g.table(),
                    g.column()
                )));
            }
        }
        Ok(())
    }
    /// A line naming a plain column (or a group by its name).
    pub fn plain(table: &str, row: RowId, column: &str) -> Result<Self, Error> {
        Line::new(table, row, Column::plain(column)?)
    }
    /// The table's name.
    pub fn table(&self) -> &str {
        &self.table
    }
    /// The row's id.
    pub fn row(&self) -> &RowId {
        &self.row
    }
    /// The column.
    pub fn column(&self) -> &Column {
        &self.column
    }
    /// The group this line is, if it is one of the four in formats section 3.
    pub fn group(&self) -> Option<GroupKind> {
        GroupKind::ALL
            .into_iter()
            .find(|g| g.table() == self.table && self.column == Column::Plain(g.column().into()))
    }
}

/// A line's column: a plain column (a group is named by its group's name), or one entry in `details`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Column {
    /// `plate`, `title`, `timing`.
    Plain(String),
    /// `details/` and the entry's key.
    Details(DetailsKey),
}

impl Column {
    /// A plain column name: lower case, digits and underscores.
    pub fn plain(name: &str) -> Result<Self, Error> {
        check_name(name, "column")?;
        Ok(Column::Plain(name.to_owned()))
    }
    /// Checks a column built by hand: a plain name in the right form, or a valid details key.
    pub fn check(&self) -> Result<(), Error> {
        match self {
            Column::Plain(c) => check_name(c, "column"),
            Column::Details(k) => k.check(),
        }
    }
    /// Parses `plate` or `details/…`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        match s.strip_prefix("details/") {
            Some(key) => Ok(Column::Details(DetailsKey::parse(key)?)),
            None => Column::plain(s),
        }
    }
    /// Writes the column as it appears in `change.column`.
    pub fn to_text(&self) -> String {
        match self {
            Column::Plain(c) => c.clone(),
            Column::Details(k) => format!("details/{}", k.to_text()),
        }
    }
}
text_form!(Column);

/// The key of one entry in an entity's `details`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DetailsKey {
    /// Typed, from the core's list: `filter_size`.
    Core(ListWord),
    /// Typed, from an add-on: `meals:diet`.
    AddOn { addon: ListWord, entry: ListWord },
    /// Free-form, the name as typed (NFC): `free:Shoe size`.
    Free(String),
}

impl DetailsKey {
    /// A free-form entry's key. The name is kept as typed, in NFC, and can't be empty.
    pub fn free(name: &str) -> Result<Self, Error> {
        if name.trim().is_empty() {
            return Err(Error::format("a free-form details name can't be empty"));
        }
        Ok(DetailsKey::Free(nfc(name)))
    }
    /// Checks a key built by hand, so that it reads back as itself: a free-form name is non-empty and in NFC,
    /// and no add-on is called `free`.
    pub fn check(&self) -> Result<(), Error> {
        match self {
            DetailsKey::Free(name) => {
                if name.trim().is_empty() {
                    return Err(Error::format("a free-form details name can't be empty"));
                }
                crate::value::check_nfc(name)
            }
            // Its key would read back as a free-form one.
            DetailsKey::AddOn { addon, .. } if addon.as_str() == "free" => Err(Error::format(
                "no add-on is called `free`: `free:` means a free-form entry",
            )),
            // List words hold no `:`, so a core id and an add-on's ids always read back as themselves.
            DetailsKey::Core(_) | DetailsKey::AddOn { .. } => Ok(()),
        }
    }
    /// Parses the key after `details/`. A free-form name must already be in NFC.
    pub fn parse(s: &str) -> Result<Self, Error> {
        // An add-on can't be called `free`: `free:` always means a free-form entry.
        if let Some(name) = s.strip_prefix("free:") {
            let key = DetailsKey::Free(name.to_owned());
            key.check()?;
            return Ok(key);
        }
        match s.split_once(':') {
            Some((addon, entry)) => Ok(DetailsKey::AddOn {
                addon: ListWord::parse(addon)?,
                entry: ListWord::parse(entry)?,
            }),
            None => Ok(DetailsKey::Core(ListWord::parse(s)?)),
        }
    }
    /// Writes the key.
    pub fn to_text(&self) -> String {
        match self {
            DetailsKey::Core(id) => id.as_str().to_owned(),
            DetailsKey::AddOn { addon, entry } => format!("{}:{}", addon.as_str(), entry.as_str()),
            DetailsKey::Free(name) => format!("free:{name}"),
        }
    }
}

impl fmt::Display for DetailsKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text())
    }
}

/// The four groups: columns that are saved together and win together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupKind {
    /// `todo.timing`
    TodoTiming,
    /// `event.time`
    EventTime,
    /// `event_change.time`
    EventChangeTime,
    /// `entity.left`
    EntityLeft,
}

impl GroupKind {
    /// Every group.
    pub const ALL: [GroupKind; 4] = [
        GroupKind::TodoTiming,
        GroupKind::EventTime,
        GroupKind::EventChangeTime,
        GroupKind::EntityLeft,
    ];

    /// The table it belongs to.
    pub fn table(&self) -> &'static str {
        match self {
            GroupKind::TodoTiming => "todo",
            GroupKind::EventTime => "event",
            GroupKind::EventChangeTime => "event_change",
            GroupKind::EntityLeft => "entity",
        }
    }
    /// The group's name, which is its line's column.
    pub fn column(&self) -> &'static str {
        match self {
            GroupKind::TodoTiming => "timing",
            GroupKind::EventTime | GroupKind::EventChangeTime => "time",
            GroupKind::EntityLeft => "left",
        }
    }
    /// Checks a value for this group: an object with exactly its members, each of the right type, or `null`
    /// (the line emptied).
    pub fn check_value(&self, v: &Value) -> Result<(), Error> {
        if v.is_null() {
            return Ok(());
        }
        match self {
            GroupKind::TodoTiming => TodoTiming::from_value(v).map(|_| ()),
            GroupKind::EventTime => EventTime::from_value(v).map(|_| ()),
            GroupKind::EventChangeTime => EventChangeTime::from_value(v).map(|_| ()),
            GroupKind::EntityLeft => EntityLeft::from_value(v).map(|_| ()),
        }
    }
    /// Its members, every one of which is present in the group's value.
    pub fn members(&self) -> &'static [&'static str] {
        match self {
            GroupKind::TodoTiming => TodoTiming::MEMBERS,
            GroupKind::EventTime => EventTime::MEMBERS,
            GroupKind::EventChangeTime => EventChangeTime::MEMBERS,
            GroupKind::EntityLeft => EntityLeft::MEMBERS,
        }
    }
}

/// Reads a group's value, insisting on exactly its members.
fn group_from_value<T: DeserializeOwned>(v: &Value, members: &[&str]) -> Result<T, Error> {
    let Value::Group(map) = v else {
        return Err(Error::format("a group's value is an object"));
    };
    let mut have: Vec<&str> = map.keys().map(String::as_str).collect();
    let mut want = members.to_vec();
    have.sort_unstable();
    want.sort_unstable();
    if have != want {
        return Err(Error::format(format!(
            "a group needs exactly the members {want:?}, got {have:?}"
        )));
    }
    Ok(serde_json::from_value(v.to_json())?)
}

fn group_to_value<T: Serialize>(t: &T) -> Value {
    // Built directly, not parsed, so text not in NFC survives here and is refused by `Entry::check`.
    match serde_json::to_value(t) {
        Ok(serde_json::Value::Object(m)) => {
            Value::Group(m.into_iter().map(|(k, v)| (k, json_member(v))).collect())
        }
        _ => Value::Null,
    }
}

fn json_member(v: serde_json::Value) -> Value {
    match v {
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(n) => n.as_i64().map(Value::Number).unwrap_or(Value::Null),
        serde_json::Value::String(s) => Value::Text(s),
        _ => Value::Null,
    }
}

macro_rules! group {
    ($(#[$doc:meta])* $name:ident { $($(#[$fdoc:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub struct $name {
            $($(#[$fdoc])* pub $field: Option<$ty>,)*
        }
        impl $name {
            /// Its members, in the order formats section 3 lists them.
            pub const MEMBERS: &'static [&'static str] = &[$(stringify!($field)),*];
            /// The group as one value: an object with every member, `null` for the empty ones.
            pub fn to_value(&self) -> Value {
                group_to_value(self)
            }
            /// Reads the group from its value, which must have every member and no others.
            pub fn from_value(v: &Value) -> Result<Self, Error> {
                group_from_value(v, Self::MEMBERS)
            }
        }
    };
}

group!(
    /// `todo.timing`: when a to-do is due.
    TodoTiming {
        /// Due on a date.
        due: FullDate,
        /// Timed from an event.
        before_event: RowId,
        /// For a repeating event, which occurrence.
        before_occurrence: EventStart,
        /// Timed from another to-do's due date.
        before_todo: RowId,
        /// With `before_event` or `before_todo`.
        days_before: i64,
        /// Repeats from when it was last done.
        repeats_every: Length,
        /// With `repeats_every`: when it's first due if it has never been done.
        first_due: FullDate,
        /// For a repeating to-do, the event booked for this time round.
        appointment: RowId,
    }
);

group!(
    /// `event.time`: when an event is.
    EventTime {
        /// A wall-clock time, or a date if all day.
        starts: EventStart,
        /// For an all-day event, the day after the last day.
        ends: EventStart,
        /// Whether it's all day.
        all_day: bool,
        /// The zone its wall-clock times are in, such as `America/Chicago`.
        time_zone: String,
        /// The repeat pattern, in the calendar standard's form.
        repeats: String,
    }
);

group!(
    /// `event_change.time`: when a moved occurrence now is.
    EventChangeTime {
        /// Its new start.
        starts: EventStart,
        /// Its new end.
        ends: EventStart,
    }
);

group!(
    /// `entity.left`: whether and when an entity stopped being part of the household.
    EntityLeft {
        /// No longer part of the household.
        gone: bool,
        /// When it left, if known; may leave out the year or the day.
        gone_on: Date,
        /// Why, such as "sold".
        gone_why: String,
    }
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{LengthUnit, WallDateTime};

    #[test]
    fn columns_and_details_keys_round_trip() {
        for s in [
            "plate",
            "timing",
            "details/filter_size",
            "details/meals:diet",
            "details/free:Shoe size",
            "details/free:a:b",
        ] {
            assert_eq!(Column::parse(s).unwrap().to_text(), s);
        }
        assert_eq!(
            Column::parse("details/meals:diet").unwrap(),
            Column::Details(DetailsKey::AddOn {
                addon: ListWord::parse("meals").unwrap(),
                entry: ListWord::parse("diet").unwrap()
            })
        );
        assert_eq!(
            Column::parse("details/free:Shoe size").unwrap(),
            Column::Details(DetailsKey::Free("Shoe size".into()))
        );
        for s in [
            "Plate",
            "details/",
            "details/Filter size",
            "details/free:",
            "details/free: ",
            "details/meals:",
            "details/:diet",
            "gone on",
        ] {
            assert!(Column::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn lines_serialise_as_table_row_column() {
        let line = Line::plain(
            "vehicle",
            RowId::parse("00000000000000000000000000000007").unwrap(),
            "plate",
        )
        .unwrap();
        let json = serde_json::to_string(&line).unwrap();
        assert_eq!(
            json,
            r#"{"table":"vehicle","row":"00000000000000000000000000000007","column":"plate"}"#
        );
        assert_eq!(serde_json::from_str::<Line>(&json).unwrap(), line);
        assert!(Line::plain("Vehicle", RowId::random(), "plate").is_err());
    }

    #[test]
    fn groups_are_recognised_by_table_and_column() {
        let r = RowId::random();
        assert_eq!(
            Line::plain("todo", r.clone(), "timing").unwrap().group(),
            Some(GroupKind::TodoTiming)
        );
        assert_eq!(
            Line::plain("event", r.clone(), "time").unwrap().group(),
            Some(GroupKind::EventTime)
        );
        assert_eq!(
            Line::plain("event_change", r.clone(), "time")
                .unwrap()
                .group(),
            Some(GroupKind::EventChangeTime)
        );
        assert_eq!(
            Line::plain("entity", r.clone(), "left").unwrap().group(),
            Some(GroupKind::EntityLeft)
        );
        assert_eq!(Line::plain("todo", r, "time").unwrap().group(), None);
    }

    #[test]
    fn event_time_known_answer_from_formats() {
        let t = EventTime {
            starts: Some(EventStart::At(
                WallDateTime::parse("2027-01-15T09:00").unwrap(),
            )),
            ends: Some(EventStart::At(
                WallDateTime::parse("2027-01-15T10:00").unwrap(),
            )),
            all_day: Some(false),
            time_zone: Some("America/Chicago".into()),
            repeats: None,
        };
        let text = t.to_value().to_json_text().unwrap();
        assert_eq!(
            text,
            r#"{"all_day":false,"ends":"2027-01-15T10:00","repeats":null,"starts":"2027-01-15T09:00","time_zone":"America/Chicago"}"#
        );
        assert_eq!(
            EventTime::from_value(&Value::parse(&text).unwrap()).unwrap(),
            t
        );
    }

    #[test]
    fn every_group_round_trips_with_every_member_present() {
        let timing = TodoTiming {
            repeats_every: Some(Length::new(8, LengthUnit::Weeks).unwrap()),
            first_due: Some(FullDate::new(2027, 2, 1).unwrap()),
            ..Default::default()
        };
        let v = timing.to_value();
        let Value::Group(m) = &v else { panic!() };
        assert_eq!(m.len(), 8);
        assert_eq!(TodoTiming::from_value(&v).unwrap(), timing);

        let left = EntityLeft {
            gone: Some(true),
            gone_on: Some(Date::parse("2022-06").unwrap()),
            gone_why: Some("sold".into()),
        };
        assert_eq!(EntityLeft::from_value(&left.to_value()).unwrap(), left);
        let ch = EventChangeTime::default();
        assert_eq!(
            ch.to_value().to_json_text().unwrap(),
            r#"{"ends":null,"starts":null}"#
        );
        assert_eq!(EventChangeTime::from_value(&ch.to_value()).unwrap(), ch);
    }

    #[test]
    fn groups_refuse_missing_or_extra_members_and_bad_types() {
        assert!(EventChangeTime::from_value(&Value::parse(r#"{"starts":null}"#).unwrap()).is_err());
        assert!(EventChangeTime::from_value(
            &Value::parse(r#"{"starts":null,"ends":null,"x":1}"#).unwrap()
        )
        .is_err());
        assert!(EventChangeTime::from_value(
            &Value::parse(r#"{"starts":"soon","ends":null}"#).unwrap()
        )
        .is_err());
        assert!(EventChangeTime::from_value(&Value::Null).is_err());
    }

    #[test]
    fn every_checked_details_key_reads_back_as_itself_and_no_two_collide() {
        // Every combination of a spread of awkward words and names, in every variant.
        let words = [
            "a",
            "free",
            "diet",
            "filter_size",
            "free_x",
            "x1",
            "meals",
            "z",
        ];
        let names = [
            "Shoe size",
            "free",
            "a:b",
            "free:x",
            "details/x",
            "Zé",
            " padded ",
            ":",
            "日本",
            "x\ty",
        ];
        let mut keys = Vec::new();
        for w in words {
            keys.push(DetailsKey::Core(ListWord::parse(w).unwrap()));
            for e in words {
                keys.push(DetailsKey::AddOn {
                    addon: ListWord::parse(w).unwrap(),
                    entry: ListWord::parse(e).unwrap(),
                });
            }
        }
        for n in names {
            keys.push(DetailsKey::Free(n.to_string()));
            keys.push(DetailsKey::Free(format!("{n}{n}")));
        }
        let mut seen = std::collections::BTreeMap::new();
        let mut passed = 0;
        for k in keys {
            if k.check().is_err() {
                continue;
            }
            passed += 1;
            let column = Column::Details(k.clone()).to_text();
            assert_eq!(
                Column::parse(&column).unwrap(),
                Column::Details(k.clone()),
                "{column}"
            );
            if let Some(other) = seen.insert(column.clone(), k.clone()) {
                panic!("{other:?} and {k:?} both write {column}");
            }
        }
        assert!(passed > 70);
        // The one combination that would read back differently is the one `check` refuses.
        let free_addon = DetailsKey::AddOn {
            addon: ListWord::parse("free").unwrap(),
            entry: ListWord::parse("diet").unwrap(),
        };
        assert!(free_addon.check().is_err());
    }

    #[test]
    fn a_group_member_is_never_a_line_of_its_own() {
        for g in GroupKind::ALL {
            for m in g.members() {
                assert!(
                    Line::plain(g.table(), RowId::random(), m).is_err(),
                    "{}.{m}",
                    g.table()
                );
                let json = format!(
                    r#"{{"table":"{}","row":"household","column":"{m}"}}"#,
                    g.table()
                );
                assert!(serde_json::from_str::<Line>(&json).is_err(), "{json}");
            }
            assert!(Line::plain(g.table(), RowId::random(), g.column()).is_ok());
        }
        // The same names on other tables are ordinary columns.
        assert!(Line::plain("note", RowId::random(), "gone").is_ok());
        assert!(Line::plain("calendar", RowId::random(), "starts").is_ok());
    }
}
