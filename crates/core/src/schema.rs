//! Every shared table in docs/schema.md, described as data. The door, the winner rule and the tables in SQLite
//! are all made from these descriptions, so no other module names a particular table, except where a rule is
//! about that table (to-dos' rounds).

use homefellow_protocol::{GroupKind, RowId};

/// How much of a date a column holds (formats section 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateForm {
    /// A whole day: `2018-05-09`.
    Full,
    /// A whole day, or month and day with the year left out: `--03-03`.
    YearOptional,
    /// A whole day, a year and month, or a year alone: `2022-06`, `2022`.
    DayOptional,
    /// Any of the four forms.
    Any,
}

/// The type of a column, or of a typed `details` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    /// Words, in composed form.
    Text,
    /// A whole number.
    Number,
    /// `true` or `false`.
    YesNo,
    /// A date, in the forms allowed.
    Date(DateForm),
    /// A moment in UTC, to the millisecond.
    Moment,
    /// An event's start or end: a date for an all-day event, else the time on the wall.
    EventStart,
    /// A length of time: `P8W`.
    Length,
    /// One word from a list. A local save refuses a word not in it; an entry from elsewhere keeps it.
    OneOf(&'static [&'static str]),
    /// The id of a row in another table.
    Ref(&'static str),
    /// Named values, each its own line (`details/…`).
    Details,
}

/// What a made-from id is made from (formats section 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeFrom {
    /// `entity_name`: the entity, and the name in its plain form.
    EntityName,
    /// `event_for`: the event and the entity.
    EventFor,
    /// `todo_about`: the to-do and the entity.
    TodoAbout,
    /// `event_change`: the event and the occurrence's original start.
    EventChange,
    /// `event_source`: the calendar and the calendar's own id for the event.
    EventSource,
    /// `file`: the SHA-256 of the file's contents, which is not a column, so the caller supplies the id.
    FileContents,
    /// `guided_answer`: the question's id, so two people answering it make one row.
    GuidedAnswer,
    /// `list_item`: the list and the item's words in their plain form, so "Milk" added on two phones is one row.
    ListItem,
    /// `chores_for`: the chore and the child.
    ChoresFor,
    /// `chores_done`: the chore, the child and the day, so a tick on two devices counts once.
    ChoresDone,
    /// `screen_calendar`: the device and the calendar.
    ScreenCalendar,
    /// `contacts_tag`: the address-book household and the tag in its canonical form, so the same tag added on two
    /// phones is one row.
    ContactsTag,
    /// `contacts_card_year`: the address-book household and the year, so a year's card on two phones is one row.
    ContactsCardYear,
    /// `photos_pick`: the collection and the photo's reference in its one form (`file:<id>`, `immich:<asset>`), so
    /// the same photo picked on two phones is one row.
    PhotosPick,
    /// `photos_vote`: the pick and the person, so a person's vote counts once however many phones they tap on.
    PhotosVote,
    /// `household_app`: the app's name, so independent toggles merge cleanly onto one row.
    HouseholdApp,
}

/// How a table's rows get their ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdKind {
    /// Random, made on the device that adds the row. A caller may supply one it made (a rule's event or to-do).
    Random,
    /// Made from named parts, so two devices adding the same thing make the same row.
    MadeFrom(MadeFrom),
    /// A detail table: the row's id is its entity's, in the column `entity`.
    Entity,
    /// The one row, `household`.
    Household,
}

/// One column of a shared table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnDesc {
    /// Its name.
    pub name: &'static str,
    /// Its type.
    pub ty: ColumnType,
    /// The group it travels in, if any: it is then written only as part of the group's line.
    pub group: Option<GroupKind>,
    /// What empty means, where it means something other than "nobody has said".
    pub empty_means: Option<&'static str>,
    /// Whether the row's made-from id is made from it, so it never changes after the add.
    pub part: bool,
}

/// One shared table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableDesc {
    /// Its name.
    pub name: &'static str,
    /// How its ids are made.
    pub id: IdKind,
    /// Its columns after the id, in schema order.
    pub columns: &'static [ColumnDesc],
    /// The line whose standing change makes a row there (formats section 4); `None` for a detail table, whose
    /// row is there when its entity is.
    pub anchor: Option<&'static str>,
}

const fn c(name: &'static str, ty: ColumnType) -> ColumnDesc {
    ColumnDesc {
        name,
        ty,
        group: None,
        empty_means: None,
        part: false,
    }
}
const fn g(name: &'static str, ty: ColumnType, group: GroupKind) -> ColumnDesc {
    ColumnDesc {
        name,
        ty,
        group: Some(group),
        empty_means: None,
        part: false,
    }
}
const fn part(name: &'static str, ty: ColumnType) -> ColumnDesc {
    ColumnDesc {
        name,
        ty,
        group: None,
        empty_means: None,
        part: true,
    }
}
const fn empty(name: &'static str, ty: ColumnType, means: &'static str) -> ColumnDesc {
    ColumnDesc {
        name,
        ty,
        group: None,
        empty_means: Some(means),
        part: false,
    }
}

use ColumnType::{Date, Details, EventStart, Length, Moment, Number, OneOf, Ref, Text, YesNo};
use GroupKind::{EntityLeft, EventChangeTime, EventTime, TodoTiming};

const GONE: ColumnDesc = c("gone", YesNo);
const LIST_STATE: &[&str] = &["unknown", "none", "complete"];
const ENTITY_TYPES: &[&str] = &["person", "animal", "vehicle", "appliance", "provider"];
/// `provider.does`, which `uses.for` shares.
const PROVIDER_DOES: &[&str] = &[
    "vet",
    "groomer",
    "doctor",
    "dentist",
    "school",
    "childcare",
    "insurer",
    "internet",
    "electricity",
    "gas",
    "water",
    "phone",
    "landscaping",
    "cleaning",
    "mechanic",
    "plumber",
    "electrician",
    "handyman",
    "heating_and_cooling",
    "other",
];
/// The colours a person or an animal can have: theirs everywhere the family looks, on the line beside their
/// events, the ring round their face and their chores. The shades are the app's; the words are stored.
pub const COLOURS: &[&str] = &[
    "teal", "violet", "orange", "blue", "rose", "brown", "green", "plum", "red", "slate",
];
/// A list's picture.
pub const LIST_ICONS: &[&str] = &["cart", "basket", "box", "bag", "gift", "home", "list"];
/// A chore's picture, which a child who can't read yet goes by.
pub const CHORE_PICTURES: &[&str] = &[
    "bed", "bowl", "dish", "music", "table", "shoe", "plant", "blocks", "basket", "tooth", "bin",
    "book", "star",
];
/// A reward's picture.
pub const REWARD_PICTURES: &[&str] = &["gift", "film", "star", "game", "book", "treat", "park"];
/// The stars to reach a reward offered when one is set, smallest first (`chores_reward.stars`). Any number from 1
/// to `chores::MAX_REWARD_STARS` is taken, so a reward set to another keeps it.
pub const REWARD_STAR_CHOICES: &[i64] = &[10, 15, 20, 30, 40, 60];
/// What a calendar is shown as: everything, its times only, or not at all.
const SHOWN_AS: &[&str] = &["everything", "busy_only", "off"];
/// `device_settings.events_edit`: who may add or change events on a family screen.
pub const EVENTS_EDIT: &[&str] = &["off", "code", "anyone"];
/// `device.type`: what kind of device it is, as it says itself (`family_screen::DeviceType`). Empty: unknown.
pub const DEVICE_TYPES: &[&str] = &["phone", "tablet", "computer", "frame"];
/// `household.weather_unit`: temperature scale for local weather.
pub const WEATHER_UNITS: &[&str] = &["f", "c"];
/// `household_app.app`: optional built-in household apps that a grown-up can turn on or off.
pub const HOUSEHOLD_APPS: &[&str] = crate::apps::KEYS;
/// `photos_collection.kind`: a set of picks, a year's holiday card, or what a family screen shows.
pub const PHOTO_COLLECTION_KINDS: &[&str] = &["collection", "holiday_card", "frame"];
const APPLIANCE_KINDS: &[&str] = &[
    "furnace",
    "air_conditioner",
    "water_heater",
    "fridge",
    "dishwasher",
    "oven",
    "washer",
    "dryer",
    "smoke_alarm",
    "solar_panels",
    "inverter",
    "home_battery",
    "other",
];

/// Every shared table in version 1, except `log` and `change`, which are the record itself.
pub const TABLES: &[TableDesc] = &[
    TableDesc {
        name: "household",
        id: IdKind::Household,
        anchor: Some("name"),
        columns: &[
            c("name", Text),
            c("time_zone", Text),
            c("address", Text),
            c("people_list", OneOf(LIST_STATE)),
            c("animals_list", OneOf(LIST_STATE)),
            c("vehicles_list", OneOf(LIST_STATE)),
            empty(
                "new_events_calendar",
                Ref("calendar"),
                "kept in Homefellow only",
            ),
            c("week_starts", OneOf(&["sunday", "monday"])),
            c("weather_place", Text),
            c("weather_lat", Text),
            c("weather_lon", Text),
            empty("weather_unit", OneOf(WEATHER_UNITS), "device default"),
        ],
    },
    // Optional built-in household apps (lists, chores, and future meals, routines, budget). Each app's row
    // id is deterministic (`made_from("household_app", &[app])`), so independent toggles merge cleanly and
    // turning an app off hides it without deleting its rows.
    TableDesc {
        name: "household_app",
        id: IdKind::MadeFrom(MadeFrom::HouseholdApp),
        anchor: Some("app"),
        columns: &[
            part("app", OneOf(HOUSEHOLD_APPS)),
            c("enabled", YesNo),
            GONE,
        ],
    },
    TableDesc {
        name: "entity",
        id: IdKind::Random,
        anchor: Some("type"),
        columns: &[
            c("type", OneOf(ENTITY_TYPES)),
            c("name", Text),
            c("picture", Text),
            c("details", Details),
            g("gone", YesNo, EntityLeft),
            g("gone_on", Date(DateForm::Any), EntityLeft),
            g("gone_why", Text, EntityLeft),
        ],
    },
    TableDesc {
        name: "person",
        id: IdKind::Entity,
        anchor: None,
        columns: &[
            c("birthday", Date(DateForm::YearOptional)),
            c("role", OneOf(&["adult", "child", "other"])),
            c("lives_here", YesNo),
            c("phone", Text),
            c("email", Text),
            c("colour", OneOf(COLOURS)),
        ],
    },
    TableDesc {
        name: "animal",
        id: IdKind::Entity,
        anchor: None,
        columns: &[
            c(
                "kind",
                OneOf(&["dog", "cat", "bird", "fish", "rabbit", "other"]),
            ),
            c("breed", Text),
            c("born", Date(DateForm::DayOptional)),
            c("colour", OneOf(COLOURS)),
        ],
    },
    TableDesc {
        name: "vehicle",
        id: IdKind::Entity,
        anchor: None,
        columns: &[
            c(
                "kind",
                OneOf(&["car", "motorcycle", "bicycle", "boat", "trailer", "other"]),
            ),
            c("make", Text),
            c("model", Text),
            c("year", Number),
            c("plate", Text),
            c("vin", Text),
            c("registration_expires", Date(DateForm::DayOptional)),
        ],
    },
    TableDesc {
        name: "appliance",
        id: IdKind::Entity,
        anchor: None,
        columns: &[
            c("kind", OneOf(APPLIANCE_KINDS)),
            c("make", Text),
            c("model", Text),
            c("serial", Text),
            c("location", Text),
            c("installed", Date(DateForm::DayOptional)),
            c("warranty_until", Date(DateForm::Full)),
        ],
    },
    TableDesc {
        name: "provider",
        id: IdKind::Entity,
        anchor: None,
        columns: &[
            c("does", OneOf(PROVIDER_DOES)),
            c("phone", Text),
            c("email", Text),
            c("website", Text),
            c("address", Text),
            c("account", Text),
        ],
    },
    TableDesc {
        name: "entity_name",
        id: IdKind::MadeFrom(MadeFrom::EntityName),
        anchor: Some("entity"),
        columns: &[part("entity", Ref("entity")), part("name", Text), GONE],
    },
    TableDesc {
        name: "uses",
        id: IdKind::Random,
        anchor: Some("provider"),
        columns: &[
            empty("entity", Ref("entity"), "the household as a whole"),
            c("provider", Ref("entity")),
            c("for", OneOf(PROVIDER_DOES)),
            GONE,
        ],
    },
    TableDesc {
        name: "service",
        id: IdKind::Random,
        anchor: Some("entity"),
        columns: &[
            c("entity", Ref("entity")),
            c("work", Text),
            c("on", Date(DateForm::DayOptional)),
            c("odometer", Text),
            c("note", Text),
            GONE,
        ],
    },
    TableDesc {
        name: "note",
        id: IdKind::Random,
        anchor: Some("text"),
        columns: &[
            c("entity", Ref("entity")),
            c("on", Date(DateForm::Full)),
            c("text", Text),
            c("by", Ref("entity")),
            empty("private", YesNo, "not private"),
            GONE,
        ],
    },
    TableDesc {
        name: "file",
        id: IdKind::MadeFrom(MadeFrom::FileContents),
        anchor: Some("kind"),
        columns: &[c("kind", Text), c("size", Number), GONE],
    },
    TableDesc {
        name: "guided_answer",
        id: IdKind::MadeFrom(MadeFrom::GuidedAnswer),
        anchor: Some("question"),
        columns: &[
            part("question", Text),
            c("answer", OneOf(&["none", "skipped"])),
            c("by", Ref("entity")),
            c("at", Moment),
            GONE,
        ],
    },
    TableDesc {
        name: "calendar",
        id: IdKind::Random,
        anchor: Some("name"),
        columns: &[
            c("name", Text),
            c("colour", Text),
            empty("whose", Ref("entity"), "shared"),
            c("account", Text),
            c("sent_by", Ref("device")),
            c("shown_as", OneOf(SHOWN_AS)),
            c("read_from", Date(DateForm::Full)),
            c("read_to", Date(DateForm::Full)),
            c("read_at", Moment),
            GONE,
        ],
    },
    TableDesc {
        name: "event",
        id: IdKind::Random,
        anchor: Some("time"),
        columns: &[
            c("title", Text),
            c(
                "kind",
                OneOf(&[
                    "appointment",
                    "practice",
                    "game",
                    "class",
                    "birthday",
                    "birthday_party",
                    "trip",
                    "other",
                ]),
            ),
            g("starts", EventStart, EventTime),
            g("ends", EventStart, EventTime),
            g("all_day", YesNo, EventTime),
            g("time_zone", Text, EventTime),
            g("repeats", Text, EventTime),
            c("place", Text),
            c("note", Text),
            // The calendar event's own notes, at most `calendar::MAX_NOTES` characters, and whether they were cut.
            c("calendar_notes", Text),
            c("calendar_notes_cut", YesNo),
            // schema.md gives the label "gone from its calendar"; its id here is that label in list-word form.
            c(
                "status",
                OneOf(&["confirmed", "cancelled", "gone_from_its_calendar"]),
            ),
            empty("calendar", Ref("calendar"), "Homefellow's own"),
            c("changed_at", Moment),
            c("made_by", Text),
            GONE,
        ],
    },
    TableDesc {
        name: "event_source",
        id: IdKind::MadeFrom(MadeFrom::EventSource),
        anchor: Some("event"),
        columns: &[
            c("event", Ref("event")),
            part("calendar", Ref("calendar")),
            part("source_id", Text),
            GONE,
        ],
    },
    TableDesc {
        name: "event_change",
        id: IdKind::MadeFrom(MadeFrom::EventChange),
        anchor: Some("event"),
        columns: &[
            part("event", Ref("event")),
            part("original_start", EventStart),
            c("what", OneOf(&["skipped", "moved", "changed"])),
            g("starts", EventStart, EventChangeTime),
            g("ends", EventStart, EventChangeTime),
            c("title", Text),
            c("place", Text),
            c("calendar_notes", Text),
            c("calendar_notes_cut", YesNo),
            GONE,
        ],
    },
    TableDesc {
        name: "event_for",
        id: IdKind::MadeFrom(MadeFrom::EventFor),
        anchor: Some("event"),
        columns: &[
            part("event", Ref("event")),
            part("entity", Ref("entity")),
            GONE,
        ],
    },
    TableDesc {
        name: "todo",
        id: IdKind::Random,
        anchor: Some("title"),
        columns: &[
            c("title", Text),
            empty("who", Ref("entity"), "anyone"),
            g("due", Date(DateForm::Full), TodoTiming),
            g("before_event", Ref("event"), TodoTiming),
            g("before_occurrence", EventStart, TodoTiming),
            g("before_todo", Ref("todo"), TodoTiming),
            g("days_before", Number, TodoTiming),
            g("repeats_every", Length, TodoTiming),
            g("first_due", Date(DateForm::Full), TodoTiming),
            g("appointment", Ref("event"), TodoTiming),
            c("shows_before", Length),
            c("status", OneOf(&["open", "not_needed"])),
            c("note", Text),
            c("made_by", Text),
            empty("private", YesNo, "not private"),
            GONE,
        ],
    },
    TableDesc {
        name: "todo_about",
        id: IdKind::MadeFrom(MadeFrom::TodoAbout),
        anchor: Some("todo"),
        columns: &[
            part("todo", Ref("todo")),
            part("entity", Ref("entity")),
            GONE,
        ],
    },
    TableDesc {
        name: "todo_done",
        id: IdKind::Random,
        anchor: Some("todo"),
        columns: &[
            c("todo", Ref("todo")),
            c("on", Date(DateForm::Full)),
            c("by", Ref("entity")),
            c("skipped", YesNo),
            GONE,
        ],
    },
    TableDesc {
        name: "device",
        id: IdKind::Random,
        anchor: Some("name"),
        columns: &[
            c("name", Text),
            c("person", Ref("entity")),
            c("adult", YesNo),
            c("signing_key", Text),
            c("sealing_key", Text),
            empty("added_by", Ref("device"), "the first device"),
            c("added_at", Moment),
            c("removed_at", Moment),
            c("rules_version", Number),
            c("app_version", Text),
            // Set only by the device itself, when it starts, joins or recovers (or says so later).
            empty("type", OneOf(DEVICE_TYPES), "unknown"),
        ],
    },
    // Shared lists: things to get or pack, with no dates. Each item is its own row.
    TableDesc {
        name: "list",
        id: IdKind::Random,
        anchor: Some("name"),
        columns: &[
            c("name", Text),
            c("icon", OneOf(LIST_ICONS)),
            empty("private", YesNo, "not private"),
            GONE,
        ],
    },
    TableDesc {
        name: "list_item",
        id: IdKind::MadeFrom(MadeFrom::ListItem),
        anchor: Some("list"),
        columns: &[
            part("list", Ref("list")),
            part("text", Text),
            empty("ticked", YesNo, "not ticked"),
            GONE,
        ],
    },
    // Chores, an add-on's own tables (docs/extensions.md): the children's, with stars, never totals.
    TableDesc {
        name: "chores_chore",
        id: IdKind::Random,
        anchor: Some("title"),
        columns: &[
            c("title", Text),
            c("icon", OneOf(CHORE_PICTURES)),
            c("days", Number),
            c("stars", Number),
            GONE,
        ],
    },
    TableDesc {
        name: "chores_for",
        id: IdKind::MadeFrom(MadeFrom::ChoresFor),
        anchor: Some("chore"),
        columns: &[
            part("chore", Ref("chores_chore")),
            part("child", Ref("entity")),
            GONE,
        ],
    },
    TableDesc {
        name: "chores_done",
        id: IdKind::MadeFrom(MadeFrom::ChoresDone),
        anchor: Some("chore"),
        columns: &[
            part("chore", Ref("chores_chore")),
            part("child", Ref("entity")),
            part("on", Date(DateForm::Full)),
            c("stars", Number),
            GONE,
        ],
    },
    TableDesc {
        name: "chores_reward",
        id: IdKind::Random,
        anchor: Some("title"),
        columns: &[
            c("title", Text),
            c("icon", OneOf(REWARD_PICTURES)),
            c("stars", Number),
            empty("child", Ref("entity"), "the family, together"),
            GONE,
        ],
    },
    TableDesc {
        name: "chores_given",
        id: IdKind::Random,
        anchor: Some("reward"),
        columns: &[
            c("reward", Ref("chores_reward")),
            c("on", Date(DateForm::Full)),
            c("stars", Number),
            GONE,
        ],
    },
    // A device's settings that others can see and set: whether it's the household's, shared, rather than a
    // person's; a shared device's name; and its family-screen layout. Its id is the device's id.
    TableDesc {
        name: "device_settings",
        id: IdKind::Random,
        anchor: Some("device"),
        columns: &[
            c("device", Ref("device")),
            empty("shared", YesNo, "a person's"),
            c("name", Text),
            empty(
                "family_screen",
                YesNo,
                "on for a shared device, off for a person's",
            ),
            empty("chores", YesNo, "shown"),
            empty("lists", YesNo, "shown"),
            empty("todos", YesNo, "shown"),
            empty("rests_after", Number, "5 minutes"),
            empty("night_from", Number, "9:00 pm"),
            empty("night_to", Number, "6:30 am"),
            empty("code", Text, "no grown-ups' code yet"),
            empty("events_edit", OneOf(EVENTS_EDIT), "with a grown-up's code"),
            empty("today_board", Text, "household default Today board"),
            // The household's always-on home hub (`limits::Role::Node`), and what a grown-up lets it write.
            empty("node", YesNo, "not an always-on hub"),
            empty("node_write_lists", YesNo, "off"),
            empty("node_write_calendars", YesNo, "off"),
            empty("node_write_todos", YesNo, "off"),
            empty("node_write_home", YesNo, "off"),
            GONE,
        ],
    },
    TableDesc {
        name: "screen_calendar",
        id: IdKind::MadeFrom(MadeFrom::ScreenCalendar),
        anchor: Some("device"),
        columns: &[
            part("device", Ref("device")),
            part("calendar", Ref("calendar")),
            c("shown_as", OneOf(SHOWN_AS)),
            GONE,
        ],
    },
    // The family address book (`crate::contacts`): one row per household or mailing unit, never needing a person
    // in Home. A manual add's id is random, so a rename never changes who it is; a CSV import's is made from the
    // label's plain form and the postal code (`contacts::import_id`), so two phones importing the same file make
    // the same rows.
    TableDesc {
        name: "contacts_household",
        id: IdKind::Random,
        anchor: Some("label"),
        columns: &[
            c("label", Text),
            c("greeting", Text),
            c("members", Text),
            empty("person", Ref("entity"), "a contact of its own"),
            c("street1", Text),
            c("street2", Text),
            c("city", Text),
            c("region", Text),
            c("postal_code", Text),
            empty("country", Text, "the household's own country"),
            c("phone", Text),
            c("email", Text),
            c("notes", Text),
            c("verified_on", Date(DateForm::Full)),
            GONE,
        ],
    },
    TableDesc {
        name: "contacts_tag",
        id: IdKind::MadeFrom(MadeFrom::ContactsTag),
        anchor: Some("household"),
        columns: &[
            part("household", Ref("contacts_household")),
            part("tag", Text),
            GONE,
        ],
    },
    TableDesc {
        name: "contacts_card_year",
        id: IdKind::MadeFrom(MadeFrom::ContactsCardYear),
        anchor: Some("household"),
        columns: &[
            part("household", Ref("contacts_household")),
            // Text, as every made-from part is read (`save::add_id`); four digits, 1900 to 2999.
            part("year", Text),
            empty("include", YesNo, "not on that year's list"),
            empty("sent_on", Date(DateForm::Full), "not sent yet"),
            empty("received_on", Date(DateForm::Full), "none received"),
            GONE,
        ],
    },
    // Shared photo picks (`crate::photos`): a collection ("2026 holiday card picks"), the photos picked into it and
    // who likes each. A pick's photo is a small proof (`photos::PHOTO_PICK_MAX_BYTES`) kept as a `file`, or a
    // reference to a photo kept elsewhere (`immich:<asset>`), so every phone can hold every pick.
    TableDesc {
        name: "photos_collection",
        id: IdKind::Random,
        anchor: Some("title"),
        columns: &[
            c("title", Text),
            c("kind", OneOf(PHOTO_COLLECTION_KINDS)),
            // Text: four digits, 1900 to 2999, as a card year is.
            c("year", Text),
            c("note", Text),
            empty("external_source", Text, "picked on the family's phones"),
            GONE,
        ],
    },
    TableDesc {
        name: "photos_pick",
        id: IdKind::MadeFrom(MadeFrom::PhotosPick),
        anchor: Some("collection"),
        columns: &[
            part("collection", Ref("photos_collection")),
            part("ref_key", Text),
            empty("file", Ref("file"), "no proof kept"),
            c("caption", Text),
            c("taken_on", Date(DateForm::Any)),
            GONE,
        ],
    },
    TableDesc {
        name: "photos_vote",
        id: IdKind::MadeFrom(MadeFrom::PhotosVote),
        anchor: Some("pick"),
        columns: &[
            part("pick", Ref("photos_pick")),
            part("person", Ref("entity")),
            GONE,
        ],
    },
];

/// A typed entry in an entity's `details` (schema.md, "Typed entries in `details`").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailDesc {
    /// Its id, stored after `details/`.
    pub id: &'static str,
    /// What it's shown as.
    pub label: &'static str,
    /// Its type. A date here is a full date.
    pub ty: ColumnType,
    /// The detail table whose `kind` says which entities it's for.
    pub table: &'static str,
    /// The kinds it's for.
    pub kinds: &'static [&'static str],
    /// A rule its value must keep beyond its type, if any: a count from 1 to 99.
    pub fits: Fits,
}

/// A rule a typed detail's value keeps beyond its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fits {
    /// Any value of its type.
    Any,
    /// A count of things in the house: 1 to 99.
    Count,
    /// Whole units greater than zero.
    Positive,
    /// A rough age: `installed_between_fits`.
    RoughAge,
}

impl Fits {
    /// Whether a value (not empty) keeps the rule.
    pub fn allows(self, v: &homefellow_protocol::Value) -> bool {
        match self {
            Fits::Any => true,
            Fits::Count => {
                matches!(v, homefellow_protocol::Value::Number(n) if (1..=99).contains(n))
            }
            Fits::Positive => matches!(v, homefellow_protocol::Value::Number(n) if *n > 0),
            Fits::RoughAge => installed_between_fits(v),
        }
    }
}

/// A rough age, as the years it was installed between: one of the three ranges asked ("2021/" under five
/// years, "2016/2021" five to ten, "/2016" more than ten), with a year from 1900 to 2100.
pub fn installed_between_fits(v: &homefellow_protocol::Value) -> bool {
    let homefellow_protocol::Value::Text(s) = v else {
        return false;
    };
    let year = |t: &str| {
        t.len() == 4
            && t.bytes().all(|b| b.is_ascii_digit())
            && t.parse::<u32>().is_ok_and(|y| (1900..=2100).contains(&y))
    };
    match s.split_once('/') {
        Some((a, "")) => year(a),
        Some(("", b)) => year(b),
        Some((a, b)) => {
            year(a) && year(b) && b.parse::<u32>().ok() == a.parse::<u32>().ok().map(|a| a + 5)
        }
        None => false,
    }
}

impl DetailDesc {
    /// The column classifying the record on which this field is available.
    pub(crate) fn kind_column(&self) -> &'static str {
        crate::home::EntityType::from_word(self.table).map_or("kind", |ty| ty.kind_column())
    }
}

/// The core's list of typed `details` entries. It ships with the app, and it grows.
pub const DETAILS: &[DetailDesc] = &[
    DetailDesc {
        id: "filter_size",
        label: "Filter size",
        ty: Text,
        table: "appliance",
        kinds: &["furnace", "air_conditioner"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "fuel",
        label: "Fuel",
        ty: OneOf(&["gas", "electric", "oil", "propane"]),
        table: "appliance",
        kinds: &["furnace", "water_heater", "oven", "dryer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "has_water_filter",
        label: "Has a water filter",
        ty: YesNo,
        table: "appliance",
        kinds: &["fridge"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "water_filter_model",
        label: "Water filter model",
        ty: Text,
        table: "appliance",
        kinds: &["fridge"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "dryer_venting",
        label: "Dryer venting",
        ty: OneOf(&["vented", "ventless"]),
        table: "appliance",
        kinds: &["dryer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "water_heater_type",
        label: "Water heater type",
        ty: OneOf(&["tank", "tankless"]),
        table: "appliance",
        kinds: &["water_heater"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "battery_type",
        label: "Battery type",
        ty: Text,
        table: "appliance",
        kinds: &["smoke_alarm"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "alarm_count",
        label: "How many",
        ty: Number,
        table: "appliance",
        kinds: &["smoke_alarm"],
        fits: Fits::Count,
    },
    DetailDesc {
        id: "installed_between",
        label: "Installed",
        ty: Text,
        table: "appliance",
        kinds: APPLIANCE_KINDS,
        fits: Fits::RoughAge,
    },
    DetailDesc {
        id: "microchip",
        label: "Microchip",
        ty: Text,
        table: "animal",
        kinds: &["dog", "cat"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "rabies_shot_due",
        label: "Rabies shot due",
        ty: Date(DateForm::Full),
        table: "animal",
        kinds: &["dog", "cat"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "licence_renews",
        label: "Licence renews",
        ty: Date(DateForm::Full),
        table: "animal",
        kinds: &["dog"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "inspection_due",
        label: "Inspection due",
        ty: Date(DateForm::Full),
        table: "vehicle",
        kinds: &["car", "motorcycle"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "oil_change_every",
        label: "Oil change every",
        ty: Length,
        table: "vehicle",
        kinds: &["car", "motorcycle"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "powertrain",
        label: "Powertrain",
        ty: OneOf(&[
            "gasoline",
            "diesel",
            "hybrid",
            "plug_in_hybrid",
            "electric",
            "other",
        ]),
        table: "vehicle",
        kinds: &["car"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "tire_size",
        label: "Tire size",
        ty: Text,
        table: "vehicle",
        kinds: &["car", "motorcycle", "bicycle", "trailer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "oil_grade",
        label: "Oil grade",
        ty: Text,
        table: "vehicle",
        kinds: &["car", "motorcycle"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "cabin_filter_model",
        label: "Cabin filter model",
        ty: Text,
        table: "vehicle",
        kinds: &["car"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "engine_filter_model",
        label: "Engine air filter model",
        ty: Text,
        table: "vehicle",
        kinds: &["car", "motorcycle"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "battery_size",
        label: "Battery size",
        ty: Text,
        table: "vehicle",
        kinds: &["car", "motorcycle"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "coverage_type",
        label: "Insurance type",
        ty: OneOf(&[
            "health_insurance",
            "car_insurance",
            "home_insurance",
            "renters_insurance",
            "dental_insurance",
            "vision_insurance",
            "pet_insurance",
            "life_insurance",
            "umbrella_insurance",
            "other",
        ]),
        table: "provider",
        kinds: &["insurer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "plan_name",
        label: "Plan name",
        ty: Text,
        table: "provider",
        kinds: &["insurer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "policy_renews",
        label: "Next renewal",
        ty: Date(DateForm::DayOptional),
        table: "provider",
        kinds: &["insurer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "insurance_agent",
        label: "Agent",
        ty: Text,
        table: "provider",
        kinds: &["insurer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "medical_specialty",
        label: "Type of doctor",
        ty: OneOf(&[
            "primary_care",
            "pediatrician",
            "family_medicine",
            "internal_medicine",
            "allergist",
            "cardiologist",
            "dermatologist",
            "eye_doctor",
            "obstetrics_and_gynecology",
            "orthopedics",
            "other",
        ]),
        table: "provider",
        kinds: &["doctor"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "dental_specialty",
        label: "Type of dentist",
        ty: OneOf(&[
            "general_dentist",
            "pediatric_dentist",
            "orthodontist",
            "oral_surgeon",
            "periodontist",
            "endodontist",
            "other",
        ]),
        table: "provider",
        kinds: &["dentist"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "practitioner_name",
        label: "Preferred practitioner",
        ty: Text,
        table: "provider",
        kinds: &["doctor", "dentist", "vet"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "practice_name",
        label: "Practice or clinic",
        ty: Text,
        table: "provider",
        kinds: &["doctor", "dentist", "vet"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "office_hours",
        label: "Office hours",
        ty: Text,
        table: "provider",
        kinds: &["doctor", "dentist", "vet", "insurer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "claims_phone",
        label: "Claims number",
        ty: Text,
        table: "provider",
        kinds: &["insurer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "roadside_phone",
        label: "Roadside assistance",
        ty: Text,
        table: "provider",
        kinds: &["insurer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "after_hours_phone",
        label: "After-hours phone",
        ty: Text,
        table: "provider",
        kinds: &["doctor", "dentist", "vet"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "service_advisor",
        label: "Service advisor",
        ty: Text,
        table: "provider",
        kinds: &["mechanic"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "preferred_groomer",
        label: "Preferred groomer",
        ty: Text,
        table: "provider",
        kinds: &["groomer"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "office_contact",
        label: "Office contact",
        ty: Text,
        table: "provider",
        kinds: &["school", "childcare"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "outage_phone",
        label: "Outage number",
        ty: Text,
        table: "provider",
        kinds: &["gas", "electricity", "water", "internet"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "care_instructions",
        label: "Grooming preferences",
        ty: Text,
        table: "animal",
        kinds: &["dog", "cat"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "food",
        label: "Usual food",
        ty: Text,
        table: "animal",
        kinds: &["dog", "cat", "bird", "fish", "rabbit", "other"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "water_filter_location",
        label: "Where the filter is",
        ty: Text,
        table: "appliance",
        kinds: &["fridge"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "panel_count",
        label: "Number of panels",
        ty: Number,
        table: "appliance",
        kinds: &["solar_panels"],
        fits: Fits::Positive,
    },
    DetailDesc {
        id: "system_size",
        label: "System size (kW)",
        ty: Text,
        table: "appliance",
        kinds: &["solar_panels"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "inverter_type",
        label: "Inverter type",
        ty: OneOf(&["string", "microinverter", "hybrid", "other"]),
        table: "appliance",
        kinds: &["inverter"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "storage_capacity",
        label: "Capacity (kWh)",
        ty: Text,
        table: "appliance",
        kinds: &["home_battery"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "monitoring_app",
        label: "Monitoring app",
        ty: Text,
        table: "appliance",
        kinds: &["solar_panels", "inverter", "home_battery"],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "circuit",
        label: "Breaker label",
        ty: Text,
        table: "appliance",
        kinds: &[
            "inverter",
            "home_battery",
            "oven",
            "dishwasher",
            "fridge",
            "washer",
            "dryer",
            "water_heater",
            "air_conditioner",
            "furnace",
        ],
        fits: Fits::Any,
    },
    DetailDesc {
        id: "filter_location",
        label: "Where the filter is",
        ty: Text,
        table: "appliance",
        kinds: &["air_conditioner", "furnace"],
        fits: Fits::Any,
    },
];

impl TableDesc {
    /// The column that holds the row's id: `id`, or `entity` for a detail table.
    pub fn key(&self) -> &'static str {
        match self.id {
            IdKind::Entity => "entity",
            _ => "id",
        }
    }
    /// A column by name.
    pub fn column(&self, name: &str) -> Option<&'static ColumnDesc> {
        self.columns.iter().find(|c| c.name == name)
    }
    /// Whether rows can be marked gone, and with which line: `gone`, or the `left` group for an entity.
    pub fn gone_line(&self) -> Option<GoneLine> {
        match self.column("gone")? {
            ColumnDesc { group: Some(g), .. } => Some(GoneLine::Group(*g)),
            _ => Some(GoneLine::Column),
        }
    }
    /// Whether rows have a `details` document.
    pub fn has_details(&self) -> bool {
        self.columns.iter().any(|c| c.ty == Details)
    }
    /// The groups this table has.
    pub fn groups(&self) -> Vec<GroupKind> {
        GroupKind::ALL
            .into_iter()
            .filter(|g| g.table() == self.name)
            .collect()
    }
    /// Whether this is a detail table, whose row follows its entity.
    pub fn is_detail(&self) -> bool {
        self.id == IdKind::Entity
    }
}

/// Where a table records that a row is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoneLine {
    /// A plain `gone` column.
    Column,
    /// A group with a `gone` member (`entity.left`).
    Group(GroupKind),
}

/// A shared table's description, by name.
pub fn table(name: &str) -> Option<&'static TableDesc> {
    TABLES.iter().find(|t| t.name == name)
}

/// The numbers offered for a number column that has a set of choices, such as `chores_reward.stars`. `None` for
/// any other column.
pub fn number_choices(table: &str, column: &str) -> Option<&'static [i64]> {
    match (table, column) {
        ("chores_reward", "stars") => Some(REWARD_STAR_CHOICES),
        _ => None,
    }
}

/// A typed `details` entry's description, by id.
pub fn detail(id: &str) -> Option<&'static DetailDesc> {
    DETAILS.iter().find(|d| d.id == id)
}

/// The detail tables, which follow their entity.
pub fn detail_tables() -> impl Iterator<Item = &'static TableDesc> {
    TABLES.iter().filter(|t| t.is_detail())
}

/// The id a made-from row must have, from its parts' values. `None` when an id can't be made from columns
/// (a file's) or a part is missing or of the wrong shape.
pub fn made_id(how: MadeFrom, part: impl Fn(&str) -> Option<String>) -> Option<RowId> {
    let row = |name: &str| part(name).and_then(|s| RowId::parse(&s).ok());
    match how {
        MadeFrom::EntityName => Some(RowId::entity_name(&row("entity")?, &part("name")?)),
        MadeFrom::EventFor => Some(RowId::event_for(&row("event")?, &row("entity")?)),
        MadeFrom::TodoAbout => Some(RowId::todo_about(&row("todo")?, &row("entity")?)),
        MadeFrom::EventChange => {
            let start = homefellow_protocol::EventStart::parse(&part("original_start")?).ok()?;
            Some(RowId::event_change(&row("event")?, &start))
        }
        MadeFrom::EventSource => Some(RowId::event_source(&row("calendar")?, &part("source_id")?)),
        MadeFrom::FileContents => None,
        MadeFrom::GuidedAnswer => Some(crate::questions::answer_id(&part("question")?)),
        MadeFrom::ListItem => Some(made_from(
            "list_item",
            &[
                &row("list")?.to_text(),
                &homefellow_protocol::plain_name(&part("text")?),
            ],
        )),
        MadeFrom::ChoresFor => Some(made_from(
            "chores_for",
            &[&row("chore")?.to_text(), &row("child")?.to_text()],
        )),
        MadeFrom::ChoresDone => {
            let on = homefellow_protocol::FullDate::parse(&part("on")?).ok()?;
            Some(made_from(
                "chores_done",
                &[
                    &row("chore")?.to_text(),
                    &row("child")?.to_text(),
                    &on.to_text(),
                ],
            ))
        }
        MadeFrom::ScreenCalendar => Some(made_from(
            "screen_calendar",
            &[&row("device")?.to_text(), &row("calendar")?.to_text()],
        )),
        // A tag or a year is stored only in its one form, so every device makes the same id from it.
        MadeFrom::ContactsTag => {
            let tag = part("tag")?;
            let tag = crate::contacts::canonical_tag(&tag).filter(|c| *c == tag)?;
            Some(crate::contacts::tag_id(&row("household")?, &tag))
        }
        MadeFrom::ContactsCardYear => {
            let year = part("year")?;
            let year = crate::contacts::card_year(&year).filter(|y| *y == year)?;
            Some(crate::contacts::card_year_id(&row("household")?, &year))
        }
        // A reference is stored only in its one form, so every device makes the same id from it.
        MadeFrom::PhotosPick => {
            let key = part("ref_key")?;
            crate::photos::ref_key(&key).filter(|k| *k == key)?;
            Some(crate::photos::pick_id(&row("collection")?, &key))
        }
        MadeFrom::PhotosVote => Some(crate::photos::vote_id(&row("pick")?, &row("person")?)),
        MadeFrom::HouseholdApp => Some(made_from("household_app", &[&part("app")?])),
    }
}

/// A made-from id (formats section 2): the first 16 bytes of the SHA-256 of the table's name and its parts, joined
/// with the byte 0x1F.
pub fn made_from(table: &str, parts: &[&str]) -> RowId {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(table.as_bytes());
    for p in parts {
        h.update([0x1f]);
        h.update(p.as_bytes());
    }
    let digest = h.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    RowId::from_bytes(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_version_1_shared_table_is_described() {
        let names: Vec<&str> = TABLES.iter().map(|t| t.name).collect();
        // schema.md: twenty-two shared tables, of which `log` and `change` are the record itself, and
        // `guided_answer` for answers to guided questions that aren't a row elsewhere.
        // Lists, chores, family screens, and household_app add ten; the address book three; photo picks three.
        // Completed work adds service.
        assert_eq!(names.len(), 38);
        for t in TABLES {
            if let Some(a) = t.anchor {
                assert!(
                    t.column(a).is_some() || t.groups().iter().any(|g| g.column() == a),
                    "{} anchor {a}",
                    t.name
                );
            }
            for g in t.groups() {
                let members: Vec<&str> = t
                    .columns
                    .iter()
                    .filter(|c| c.group == Some(g))
                    .map(|c| c.name)
                    .collect();
                let mut want = g.members().to_vec();
                let mut have = members.clone();
                want.sort_unstable();
                have.sort_unstable();
                assert_eq!(have, want, "{}", t.name);
            }
            for c in t.columns {
                if let OneOf(words) = c.ty {
                    assert!(words
                        .iter()
                        .all(|w| homefellow_protocol::ListWord::parse(w).is_ok()));
                }
                if let Ref(to) = c.ty {
                    assert!(table(to).is_some(), "{}.{} points at {to}", t.name, c.name);
                }
            }
        }
        // Formats section 4: the anchor of "every other table" is the first column after `id`.
        for t in TABLES {
            if let (Some(a), false) = (
                t.anchor,
                [
                    "entity",
                    "event",
                    "todo",
                    "uses",
                    "note",
                    "calendar",
                    "todo_done",
                ]
                .contains(&t.name),
            ) {
                assert_eq!(a, t.columns[0].name, "{}", t.name);
            }
        }
    }

    #[test]
    fn typed_details_point_at_real_kinds() {
        for d in DETAILS {
            let t = table(d.table).unwrap();
            let OneOf(kinds) = t.column(d.kind_column()).unwrap().ty else {
                panic!()
            };
            assert!(d.kinds.iter().all(|k| kinds.contains(k)), "{}", d.id);
        }
    }
}
