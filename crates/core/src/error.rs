use std::fmt;

use homefellow_protocol::{DeviceId, EntryId};

use crate::calendar::ReadingProblem;

/// Why the core refused or failed. Every refusal is its own variant, so a caller can tell them apart.
#[derive(Debug)]
pub enum CoreError {
    /// The database failed underneath.
    Sql(rusqlite::Error),
    /// The protocol crate refused something: an entry that wouldn't pass `Entry::check`, or a clock with
    /// nowhere left to go.
    Protocol(homefellow_protocol::Error),
    /// A table that isn't one of the shared tables.
    UnknownTable(String),
    /// A column the table doesn't have, or a column name that isn't one.
    UnknownColumn { table: String, column: String },
    /// A column that isn't written on its own: the id, a detail table's `entity`, the `details` document, or a
    /// member of a group (write the whole group).
    NotWritable { table: String, column: String },
    /// A value of the wrong type for its column.
    WrongType { table: String, column: String },
    /// A word that isn't in the column's list.
    UnknownWord {
        table: String,
        column: String,
        word: String,
    },
    /// A value that should be another row's id and isn't one.
    BadReference { table: String, column: String },
    /// A change to a part a made-from id is made from.
    MadeFromPartChanged { table: String, column: String },
    /// An add to a made-from table without all the parts its id is made from.
    MissingPart { table: String, column: String },
    /// A supplied id that isn't the one the parts make.
    WrongMadeFromId { table: String },
    /// An add that needs its id given: a detail table's (its entity's) or a file's (from its contents).
    IdRequired { table: String },
    /// An add that sets `gone` itself; every add writes it as no.
    AddSetsGone { table: String },
    /// `gone` on a table that has none.
    NoGone { table: String },
    /// A save with no writes, or a write with no values.
    EmptyWrite,
    /// An add that doesn't set its table's anchor line, so the row would never be there.
    AddWithoutAnchor { table: String },
    /// An actor given with no name.
    EmptyActor,
    /// A `Set` or `Gone` on a row that isn't there (and isn't added in the same save).
    RowNotThere { table: String, row: String },
    /// A detail-table row for an entity that isn't there.
    NoEntity { table: String, row: String },
    /// A detail-table row for an entity of another type: a `vehicle` row under a person.
    WrongEntityType { table: String, entity_type: String },
    /// An event whose `time` has nothing in it.
    EmptyEventTime,
    /// A to-do timing schema.md doesn't allow.
    BadTiming(TimingProblem),
    /// A calendar reading said to be by a person; it's by nobody, with the calendar as its actor.
    CalendarByPerson,
    /// A save by no person and no actor.
    NoWho,
    /// Two writes to one line in one save.
    TwoWritesToOneLine {
        table: String,
        row: String,
        column: String,
    },
    /// A `details` entry on a table that has no `details`.
    NoDetails { table: String },
    /// A typed `details` entry that isn't on the list (or an add-on's, which version 1 has none of).
    UnknownDetailsEntry { key: String },
    /// A typed `details` entry for a kind of entity it isn't for.
    DetailsWrongKind { key: String, kind: String },
    /// A typed `details` entry's value of the right type that its rule doesn't allow: a smoke alarm count of 0,
    /// a rough age that isn't one of the ranges asked.
    DetailOutOfRange { key: String },
    /// A to-do timed from itself, directly or through others.
    TimingLoop { todo: String },
    /// A kind of entry `save` doesn't make: an undo (use `undo`) or a word this version doesn't know.
    BadKind(String),
    /// Another entry already has this device's number.
    NumberTaken { device: DeviceId, number: u64 },
    /// An entry this device doesn't hold.
    UnknownEntry(EntryId),
    /// The store was last opened by a build that knows newer rules than this one.
    RulesVersionLower { stored: u32, build: u32 },
    /// The store's SQLite schema version (`PRAGMA user_version`) is newer than this build understands.
    SchemaTooNew { stored: i64, build: i64 },
    /// A save token that's empty or longer than 256 bytes, or one used before for a save that wasn't an undo.
    BadToken,
    /// A local write with a name that's empty, too long or starts with `sync.`, or a value over 64 KB.
    BadLocalWrite,
    /// An entry said to need rules this store doesn't know (or version 0).
    NeedsUnknownRules { needs: u32, known: u32 },
    /// A query that isn't a read-only `SELECT`, `WITH` or `VALUES`.
    NotReadOnly,
    /// A query with more than one statement.
    NotOneStatement,
    /// A calendar reading that isn't one the core takes: too big, a date that isn't one, an event listed twice.
    BadReading(ReadingProblem),
    /// A reading for a calendar that another device sends; only the device named in its `sent_by` sends it.
    CalendarSentByAnother { calendar: String },
    /// A reading naming a household calendar that isn't there.
    UnknownCalendar { calendar: String },
    /// A save on this device setting a line that formats section 12 gives to someone else: a calendar's
    /// `sent_by` to another device, an event's `calendar` or calendar line (`title`, `time`, `place`,
    /// `status`) by anyone but its calendar's sender and the add that first makes it, or an `event_source` row
    /// for a calendar this device doesn't send.
    NotYoursToSet {
        table: String,
        row: String,
        column: String,
    },
    /// Marking written an event this device never meant to write to a calendar.
    NoWriteIntent { event: String },
    /// An event added in Homefellow with no title, a time without both ends, or one that ends before it starts.
    BadNewEvent,
    /// An agenda for a range that's empty, backwards or longer than `agenda::MAX_AGENDA_DAYS`.
    BadAgendaRange,
    /// A save on a device that has been removed from the household: nothing it saves could reach anyone.
    DeviceRemoved,
    /// A save on a device that has the household but not its keys (restored from a backup): it must be invited
    /// again first.
    DeviceNeedsInvite,
    /// A device's own calendar given with a key that's empty or too long, or too many of them.
    BadLocalCalendar,
    /// A device's own calendar that this device already reads into another household calendar it sends.
    LocalCalendarTaken { calendar: String },
    /// Linking a device's own calendar to a household calendar this device sends: its reading says which.
    CalendarSentHere { calendar: String },
    /// A first reading of a calendar that looks like one the household has (same name and account) that another
    /// device sends: the app asks whether it's that calendar (link it) or a different one (read with
    /// `confirmed_new`).
    LooksLikeCalendar { calendar: String },
    /// A typed function for the home, to-dos or guided questions refused (`edits::Refusal`).
    Refused(crate::edits::Refusal),
    /// A copy of the household (formats section 15) that isn't one this device takes: not a copy, another
    /// household's, signed by a device that doesn't belong, sealed for someone else, cut short or changed.
    BadCopy(homefellow_protocol::Error),
    /// A failure injected by a test, inside a transaction.
    #[cfg(test)]
    Injected,
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use CoreError::*;
        match self {
            Sql(e) => write!(f, "database: {e}"),
            Protocol(e) => write!(f, "{e}"),
            UnknownTable(t) => write!(f, "no shared table {t:?}"),
            UnknownColumn { table, column } => write!(f, "{table} has no column {column:?}"),
            NotWritable { table, column } => write!(f, "{table}.{column} isn't written on its own"),
            WrongType { table, column } => write!(f, "wrong type of value for {table}.{column}"),
            UnknownWord { table, column, word } => write!(f, "{word:?} isn't a word for {table}.{column}"),
            BadReference { table, column } => write!(f, "{table}.{column} needs a row's id"),
            MadeFromPartChanged { table, column } => write!(f, "{table}.{column} is part of the row's id and can't change"),
            MissingPart { table, column } => write!(f, "adding to {table} needs {column}"),
            WrongMadeFromId { table } => write!(f, "that id isn't the one {table}'s parts make"),
            IdRequired { table } => write!(f, "adding to {table} needs its id"),
            AddSetsGone { table } => write!(f, "an add to {table} writes gone as no itself"),
            NoGone { table } => write!(f, "{table} rows can't be marked gone"),
            EmptyWrite => f.write_str("a save or write with nothing in it"),
            AddWithoutAnchor { table } => write!(f, "an add to {table} must set what makes its row there"),
            EmptyActor => f.write_str("an actor needs a name"),
            RowNotThere { table, row } => write!(f, "{table} {row} isn't there"),
            NoEntity { table, row } => write!(f, "{table} {row} has no entity"),
            WrongEntityType { table, entity_type } => write!(f, "a {entity_type} has no {table} row"),
            EmptyEventTime => f.write_str("an event's time can't be empty"),
            BadTiming(p) => write!(f, "a to-do timing schema.md doesn't allow: {p:?}"),
            CalendarByPerson => f.write_str("a calendar reading is by nobody"),
            NoWho => f.write_str("a save is by a person or an actor"),
            TwoWritesToOneLine { table, row, column } => write!(f, "two writes to {table} {row} {column} in one save"),
            NoDetails { table } => write!(f, "{table} has no details"),
            UnknownDetailsEntry { key } => write!(f, "no typed details entry {key:?}"),
            DetailsWrongKind { key, kind } => write!(f, "{key:?} isn't for a {kind}"),
            DetailOutOfRange { key } => write!(f, "{key:?} doesn't allow that value"),
            TimingLoop { todo } => write!(f, "to-do {todo} would be timed from itself"),
            BadKind(k) => write!(f, "save doesn't make entries of kind {k:?}"),
            NumberTaken { device, number } => write!(f, "{device} already has an entry numbered {number}"),
            UnknownEntry(id) => write!(f, "no entry {id}"),
            RulesVersionLower { stored, build } => write!(f, "store knows rules {stored}, this build only {build}"),
            SchemaTooNew { stored, build } => write!(f, "store schema is version {stored}, this build only reads up to {build}; update Homefellow"),
            BadToken => f.write_str("a save token is 1 to 256 bytes, and names one kind of save"),
            BadLocalWrite => f.write_str("a local write's name is 1 to 128 bytes, not starting sync., and its value at most 64 KB"),
            NeedsUnknownRules { needs, known } => write!(f, "an entry needing rules {needs}; this store knows {known}"),
            NotReadOnly => f.write_str("only a read-only SELECT, WITH or VALUES is a query"),
            NotOneStatement => f.write_str("a query is one statement"),
            BadReading(p) => write!(f, "a calendar reading the core doesn't take: {p:?}"),
            CalendarSentByAnother { calendar } => write!(f, "calendar {calendar} is sent by another device"),
            UnknownCalendar { calendar } => write!(f, "no calendar {calendar}"),
            NotYoursToSet { table, row, column } => write!(f, "{table} {row} {column} isn't this device's to set"),
            NoWriteIntent { event } => write!(f, "event {event} wasn't to be written to a calendar"),
            BadNewEvent => f.write_str("an event needs a title and a time with both ends, ending no earlier than it starts"),
            BadAgendaRange => f.write_str("an agenda's range runs forwards, for at most 400 days"),
            DeviceRemoved => f.write_str("this device was removed from the household; nothing it saves could reach anyone"),
            DeviceNeedsInvite => f.write_str("this device needs to be invited again before it can save"),
            BadLocalCalendar => f.write_str("a device's calendar needs a key of 1 to 1024 bytes"),
            LocalCalendarTaken { calendar } => write!(f, "that calendar on this device is already calendar {calendar}"),
            CalendarSentHere { calendar } => write!(f, "calendar {calendar} is sent by this device"),
            LooksLikeCalendar { calendar } => write!(f, "this looks like calendar {calendar}, which another device sends"),
            Refused(r) => write!(f, "{r}"),
            BadCopy(e) => write!(f, "not a copy this device takes: {e}"),
            #[cfg(test)]
            Injected => f.write_str("injected failure"),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        CoreError::Sql(e)
    }
}

impl From<homefellow_protocol::Error> for CoreError {
    fn from(e: homefellow_protocol::Error) -> Self {
        CoreError::Protocol(e)
    }
}

/// What's wrong with a to-do's timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingProblem {
    /// More than one of `due`, `before_event`, `before_todo` and `repeats_every` is filled.
    MoreThanOneWay,
    /// `days_before` without `before_event` or `before_todo`, or a negative one.
    DaysBefore,
    /// `before_occurrence` without `before_event`.
    OccurrenceWithoutEvent,
    /// `first_due` or `appointment` without `repeats_every`.
    NotRepeating,
}

/// The core's result.
pub type Result<T, E = CoreError> = std::result::Result<T, E>;
