//! What a device may change, refused at its own door. A device either belongs to a person, and acts with that
//! person's powers (a grown-up's anything; a child's everything but setting chores and rewards, giving them, taking a
//! star back, making, renaming or removing lists and their items, changing the address book, making, changing or
//! removing photo collections, taking photos out of them, liking a photo as someone else, changing the role or
//! lives-here of a person already here or marking one gone, changing household settings, and ticking a chore
//! on any day but the household's today), or is the household's, shared, with no person. A shared device
//! ticks chores, adds to lists and ticks them, and says a to-do is done and by whom, with a grown-up's code
//! for taking a star back or giving a reward. A device can join as shared. A grown-up's phone can also
//! change that setting later (`device_settings.shared`). The family-screen layout is a separate setting
//! any device can turn on, and never changes what it may do.
//!
//! A third kind of device with no person is the household's always-on home hub (`homefellow-node`, "Home hub" in the
//! apps): it reads everything (it keeps backups, answers other devices' copies, serves lookups) and writes only what
//! a grown-up has let it, one kind at a time (`device_settings.node_write_lists`, `_calendars`, `_todos`, `_home`),
//! never removing anything and never touching devices' settings, a calendar another device sends (its calendars are
//! only those whose `sent_by` is the hub), the address book, photo picks, chores or the household's apps. Whether a
//! device is a hub is said when it joins (`Device::join_as_node`) and can be changed later from a grown-up's phone
//! (`device_settings.node`). These are guardrails against a buggy connector, not a
//! lock against the hub's computer: every member holds the household's key.
//!
//! **Who's a grown-up's comes first.** The signed member list says which devices are grown-ups', and nothing a
//! device's settings say (`shared`, `node`) can make a grown-up's phone anything less: a member writing
//! `device_settings.node = true` for a parent's phone changes nothing on that phone.
//!
//! These are refused on the device that would make the change. Every device takes another's entries as it takes
//! anyone's, as it does for a child's device: who belongs, and who is a grown-up's, is the only thing the signed
//! member list enforces everywhere.

use rusqlite::{Connection, OptionalExtension};

use homefellow_protocol::{Change, Kind, Moment, RowId, Value};

use crate::edits::Refusal;
use crate::error::{CoreError, Result};

/// The local setting a device that joined as the household's, shared, keeps, so it is one before a grown-up's phone
/// has said so in `device_settings`.
pub(crate) const SHARED_SETTING: &str = "device.shared";

/// The local setting a device that joined as the household's always-on home hub keeps, so it is one before a
/// grown-up's phone has said so in `device_settings`.
pub(crate) const NODE_SETTING: &str = "device.node";

/// What a device may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A grown-up's device.
    GrownUp,
    /// A child's device.
    Child,
    /// The household's, shared: no person.
    Shared,
    /// The household's always-on home hub: no person, reads everything, writes only what a grown-up lets it.
    Node,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::GrownUp => "grown_up",
            Role::Child => "child",
            Role::Shared => "shared",
            Role::Node => "node",
        }
    }
}

/// What a grown-up has let a home hub write, each off until said (`device_settings.node_write_*`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct NodeWrites {
    /// Adding to lists and ticking items (never removing one): `node_write_lists`.
    pub lists: bool,
    /// Calendar feeds' readings: the calendars the hub sends itself (`sent_by` the hub), their events and
    /// occurrences (never removing a calendar or an event, never another device's calendar): `node_write_calendars`.
    pub calendars: bool,
    /// Adding to-dos, changing them and saying they're done (never removing one): `node_write_todos`.
    pub todos: bool,
    /// The home's details (`entity.details`, never an entity's name, picture or whether it's gone) and notes
    /// (never removing one): `node_write_home`.
    pub home: bool,
}

/// How a save reached the door: directly, or through a typed function that checked something the door can't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Through {
    /// The door itself.
    Door,
    /// A shared device's grown-up's code was checked: taking a star back, giving a reward.
    ScreenCode,
    /// A shared device taking back what it did a moment ago.
    ScreenUndo,
    /// A shared device ticking a to-do, which may untie a repeating to-do from a future appointment.
    ScreenTick,
    /// A shared device adding an event when its settings allow anyone at it to.
    ScreenEvent,
}

/// This device's id as a row id.
pub(crate) fn me(conn: &Connection) -> Result<RowId> {
    Ok(RowId::from_bytes(
        *crate::store::load_state(conn)?.device.as_bytes(),
    ))
}

/// A yes/no a device's settings row says for `column`, if it says one.
fn said(conn: &Connection, device: &RowId, column: &str) -> Result<Option<bool>> {
    let said: Option<Option<i64>> = conn
        .query_row(
            &format!(
                r#"SELECT {} FROM "device_settings" WHERE "id" = ?1 AND "gone" IS NOT 1"#,
                crate::sql::q(column)
            ),
            [device.to_text()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(said.flatten().map(|v| v == 1))
}

/// Whether this device keeps the local setting `name`.
fn has_local(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "setting" WHERE "name" = ?1)"#,
        [name],
        |r| r.get(0),
    )?)
}

/// Whether a device is the household's, shared: as its settings say once a grown-up's phone has said; before
/// that, for this device, as it joined.
pub(crate) fn is_shared(conn: &Connection, device: &RowId) -> Result<bool> {
    if let Some(v) = said(conn, device, "shared")? {
        return Ok(v);
    }
    if *device == me(conn)? {
        return has_local(conn, SHARED_SETTING);
    }
    Ok(false)
}

/// Whether a device is the household's always-on home hub: as its settings say once a grown-up's phone has said;
/// before that, for this device, as it joined (`Device::join_as_node`).
pub(crate) fn is_node(conn: &Connection, device: &RowId) -> Result<bool> {
    if let Some(v) = said(conn, device, "node")? {
        return Ok(v);
    }
    if *device == me(conn)? {
        return has_local(conn, NODE_SETTING);
    }
    Ok(false)
}

/// What a grown-up has let a home hub write, as its settings say (each off until said).
pub(crate) fn node_writes(conn: &Connection, device: &RowId) -> Result<NodeWrites> {
    Ok(NodeWrites {
        lists: said(conn, device, "node_write_lists")? == Some(true),
        calendars: said(conn, device, "node_write_calendars")? == Some(true),
        todos: said(conn, device, "node_write_todos")? == Some(true),
        home: said(conn, device, "node_write_home")? == Some(true),
    })
}

/// Whether a device is a grown-up's, as the signed member list says (a device not on it isn't); with no member
/// list stored, as the `device` row says; `None` when neither says.
pub(crate) fn is_adult(conn: &Connection, device: &RowId) -> Result<Option<bool>> {
    if let Some(json) = conn
        .query_row(
            r#"SELECT "value" FROM "setting" WHERE "name" = 'sync.members'"#,
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        if let Ok(list) = serde_json::from_str::<homefellow_protocol::MemberList>(&json) {
            return Ok(Some(
                homefellow_protocol::DeviceId::parse(&device.to_text())
                    .ok()
                    .and_then(|id| list.get(&id))
                    .is_some_and(|m| m.adult),
            ));
        }
    }
    let adult: Option<Option<i64>> = conn
        .query_row(
            r#"SELECT "adult" FROM "device" WHERE "id" = ?1"#,
            [device.to_text()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(adult.flatten().map(|v| v != 0))
}

/// What this device may do. A grown-up's device, as the signed member list says, first and whatever its settings
/// say (falling back to the `device` row when no member list is stored); else the household's home hub; else
/// shared; else a child's (failing closed to `Child` when a household exists without this device's role yet).
pub fn role(conn: &Connection) -> Result<Role> {
    let me = me(conn)?;
    let adult = is_adult(conn, &me)?;
    if adult == Some(true) {
        return Ok(Role::GrownUp);
    }
    if is_node(conn, &me)? {
        return Ok(Role::Node);
    }
    if is_shared(conn, &me)? {
        return Ok(Role::Shared);
    }
    if adult == Some(false) {
        return Ok(Role::Child);
    }
    Ok(if has_local(conn, "sync.household")? {
        Role::Child
    } else {
        Role::GrownUp
    })
}

fn is(c: &Change, v: &Value) -> bool {
    &c.value == v
}

/// A device's own family-screen settings that its person may set on it: the layout and what it shows.
const OWN_SCREEN_SETTINGS: &[&str] = &[
    "device",
    "family_screen",
    "chores",
    "lists",
    "todos",
    "events_edit",
    "rests_after",
    "night_from",
    "night_to",
    "today_board",
];

/// Refuses what this device may not change. `now` is the moment of the save, for the household's today.
pub(crate) fn check(
    conn: &Connection,
    kind: &Kind,
    changes: &[Change],
    through: Through,
    now: Moment,
) -> Result<()> {
    if matches!(kind, Kind::Join | Kind::Remove) {
        return Ok(());
    }
    let me_id = me(conn)?;
    // Any device (grown-up, child, shared screen, or home hub) may advertise its own rules_version,
    // app_version and type on its own `device` row so the household knows when every member supports a newer version.
    if !changes.is_empty()
        && changes.iter().all(|c| {
            c.line.table() == "device"
                && c.line.row() == &me_id
                && matches!(
                    c.line.column().to_text().as_str(),
                    "rules_version" | "app_version" | "type"
                )
        })
    {
        return Ok(());
    }
    match role(conn)? {
        Role::GrownUp => Ok(()),
        Role::Child => check_child(conn, &me_id, changes, now),
        Role::Shared => check_shared(&me_id, kind, changes, through),
        Role::Node => check_node(conn, &me_id, kind, changes),
    }
}

/// Whether a change is part of making the Groceries list, which anyone's first item does.
fn makes_groceries(c: &Change, changes: &[Change]) -> bool {
    let id = crate::family_lists::groceries_id();
    let adding = changes.iter().any(|o| {
        o.line.table() == "list"
            && *o.line.row() == id
            && o.line.column().to_text() == "gone"
            && is(o, &Value::Bool(false))
    });
    c.line.table() == "list"
        && *c.line.row() == id
        && adding
        && match c.line.column().to_text().as_str() {
            "name" => is(c, &Value::text(crate::family_lists::GROCERIES)),
            "icon" => is(c, &Value::text("cart")),
            "gone" => is(c, &Value::Bool(false)),
            _ => false,
        }
}

/// Whether a `screen_calendar` change is for this device itself (either being added with `device == me`, or
/// changing/clearing an existing row whose `device` is `me`).
fn own_screen_calendar(
    conn: &Connection,
    me: &RowId,
    row: &RowId,
    changes: &[Change],
) -> Result<bool> {
    if let Some(dev_change) = changes.iter().find(|o| {
        o.line.table() == "screen_calendar"
            && o.line.row() == row
            && o.line.column().to_text() == "device"
    }) {
        return Ok(dev_change.value == Value::from(me));
    }
    let dev: Option<String> = conn
        .query_row(
            r#"SELECT "device" FROM "screen_calendar" WHERE "id" = ?1"#,
            [row.to_text()],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(dev.as_deref() == Some(me.to_text().as_str()))
}

/// Whether a `calendar` change is to a calendar this device sends: one being added with `sent_by` this device, or
/// one already here whose `sent_by` is this device and stays so. A calendar another device sends (a parent's phone's)
/// is never this device's to change, nor to take over by writing its own id into `sent_by`.
fn own_calendar(conn: &Connection, me: &RowId, row: &RowId, changes: &[Change]) -> Result<bool> {
    let me_text = me.to_text();
    let mine = |v: Option<&str>| v == Some(me_text.as_str());
    let stored: Option<Option<String>> = conn
        .query_row(
            r#"SELECT "sent_by" FROM "calendar" WHERE "id" = ?1"#,
            [row.to_text()],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(sent_by) = &stored {
        if !mine(sent_by.as_deref()) {
            return Ok(false);
        }
    }
    let given = changes.iter().find(|o| {
        o.line.table() == "calendar"
            && o.line.row() == row
            && o.line.column().to_text() == "sent_by"
    });
    Ok(match given {
        Some(c) => mine(c.value.as_text()),
        // Not here yet and not said whose: not this device's.
        None => stored.is_some(),
    })
}

/// Whether a `photos_vote` change is this device's person's own like: being added with `person` theirs, or an
/// existing like whose `person` is theirs.
fn own_vote(conn: &Connection, me: &RowId, row: &RowId, changes: &[Change]) -> Result<bool> {
    let person: Option<String> = conn
        .query_row(
            r#"SELECT "person" FROM "device" WHERE "id" = ?1"#,
            [me.to_text()],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let Some(person) = person else {
        return Ok(false);
    };
    if let Some(given) = changes.iter().find(|o| {
        o.line.table() == "photos_vote"
            && o.line.row() == row
            && o.line.column().to_text() == "person"
    }) {
        return Ok(given.value.as_text() == Some(person.as_str()));
    }
    let theirs: Option<String> = conn
        .query_row(
            r#"SELECT "person" FROM "photos_vote" WHERE "id" = ?1"#,
            [row.to_text()],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(theirs.as_deref() == Some(person.as_str()))
}

/// The household's today at `now`, as `YYYY-MM-DD`, when the household has said its zone.
pub(crate) fn household_today(conn: &Connection, now: Moment) -> Result<Option<String>> {
    let (_, zone, known) = crate::agenda::household_zone(conn)?;
    if !known {
        return Ok(None);
    }
    Ok(crate::repeats::wall_text(&zone, now.as_millis()).map(|t| t.chars().take(10).collect()))
}

/// Whether a change sets a person already here (not one added in this same save) to something other than what
/// they have now.
fn changes_person_here(conn: &Connection, c: &Change) -> Result<bool> {
    let ty: Option<Option<String>> = conn
        .query_row(
            r#"SELECT "type" FROM "entity" WHERE "id" = ?1"#,
            [c.line.row().to_text()],
            |r| r.get(0),
        )
        .optional()?;
    if ty.flatten().as_deref() != Some("person") {
        return Ok(false);
    }
    let now = crate::apply::winner_value(conn, &crate::apply::line_key(&c.line))?;
    Ok(match now {
        Some(v) => v != c.value,
        None => !c.value.is_null(),
    })
}

/// The household row holds the answers to setup questions and the calendar
/// destination alongside settings that only a grown-up can change. Check
/// each field independently so an answer cannot carry a settings edit.
pub fn child_can_set_household_field(column: &str) -> bool {
    matches!(
        column,
        "people_list" | "animals_list" | "vehicles_list" | "new_events_calendar"
    )
}

fn check_child(conn: &Connection, me: &RowId, changes: &[Change], now: Moment) -> Result<()> {
    let refuse = || Err(CoreError::Refused(Refusal::ChildsDevice));
    // Worked out once, only when a tick needs it.
    let mut today: Option<Option<String>> = None;
    for c in changes {
        let column = c.line.column().to_text();
        if makes_groceries(c, changes) {
            continue;
        }
        match c.line.table() {
            // A child may turn their own device's family-screen layout on, and choose what it shows (never marking
            // their own settings row gone).
            "device_settings"
                if c.line.row() == me
                    && (OWN_SCREEN_SETTINGS.contains(&column.as_str())
                        || (column == "gone" && is(c, &Value::Bool(false)))) => {}
            "screen_calendar" if own_screen_calendar(conn, me, c.line.row(), changes)? => {}
            "chores_chore" | "chores_for" | "chores_reward" | "chores_given"
            | "device_settings" | "screen_calendar" | "list" | "household_app" => return refuse(),
            "household" if !child_can_set_household_field(&column) => return refuse(),
            // The address book is a grown-up's to manage (and import into); a child's phone only reads it.
            "contacts_household" | "contacts_tag" | "contacts_card_year" => return refuse(),
            // Photo picks: a child adds photos and likes them as themselves; making, changing and removing a
            // collection, and taking a photo out of one, are a grown-up's.
            "photos_collection" => return refuse(),
            "photos_pick" if column == "gone" && !is(c, &Value::Bool(false)) => return refuse(),
            "photos_vote" if !own_vote(conn, me, c.line.row(), changes)? => return refuse(),
            // Who's a grown-up, and who lives here, are a grown-up's to say: a child's device gives a person it
            // adds a role, and changes neither (nor marks them no longer here) for anyone already here.
            "person"
                if matches!(column.as_str(), "role" | "lives_here")
                    && changes_person_here(conn, c)? =>
            {
                return refuse()
            }
            "entity" if column == "left" && changes_person_here(conn, c)? => return refuse(),
            // A chore is ticked on the household's today: the chart has no other day.
            "chores_done" if column == "on" => {
                let today = match &today {
                    Some(t) => t.clone(),
                    None => {
                        let t = household_today(conn, now)?;
                        today = Some(t.clone());
                        t
                    }
                };
                if today.is_some_and(|t| c.value.as_text() != Some(t.as_str())) {
                    return refuse();
                }
            }
            // Taking a star back, and removing an item, are a grown-up's.
            "chores_done" | "list_item" if column == "gone" && !is(c, &Value::Bool(false)) => {
                return refuse()
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_shared(me: &RowId, kind: &Kind, changes: &[Change], through: Through) -> Result<()> {
    let refuse = || Err(CoreError::Refused(Refusal::NotOnAScreen));
    if !matches!(kind, Kind::Add | Kind::Edit | Kind::Done) {
        return refuse();
    }
    let undoing = through == Through::ScreenUndo;
    for c in changes {
        let column = c.line.column().to_text();
        if makes_groceries(c, changes) {
            continue;
        }
        let ok = match (c.line.table(), column.as_str()) {
            ("list_item", "list" | "text" | "ticked") => true,
            // Removing an item is a person's, except what this device added a moment ago.
            ("list_item", "gone") => is(c, &Value::Bool(false)) || undoing,
            ("todo_done", "todo" | "on" | "by") => true,
            ("todo_done", "skipped") => !is(c, &Value::Bool(true)),
            ("todo_done", "gone") => is(c, &Value::Bool(false)) || undoing,
            // Ticking a repeating to-do before its appointment unties the appointment in the same entry.
            ("todo", "timing") => *kind == Kind::Done && through == Through::ScreenTick,
            ("chores_done", "chore" | "child" | "on" | "stars") => true,
            // Taking a star back needs a grown-up's code, or is this device's own tick of a moment ago.
            ("chores_done", "gone") => {
                is(c, &Value::Bool(false)) || undoing || through == Through::ScreenCode
            }
            ("chores_given", _) => through == Through::ScreenCode,
            // Adding, editing or removing Homefellow-owned events on a shared screen: governed by
            // `device_settings.events_edit` (`code` needs the grown-ups' code; `anyone` allows adding new events
            // freely via `ScreenEvent`, with edits/removals still requiring the code and 10s undo allowed).
            ("event", "title" | "time" | "place" | "status" | "kind" | "note") => {
                through == Through::ScreenCode
                    || (*kind == Kind::Add && through == Through::ScreenEvent)
            }
            ("event", "gone") => {
                through == Through::ScreenCode
                    || (is(c, &Value::Bool(false))
                        && *kind == Kind::Add
                        && through == Through::ScreenEvent)
                    || undoing
            }
            ("event_for", "event" | "entity") => {
                through == Through::ScreenCode
                    || (*kind == Kind::Add && through == Through::ScreenEvent)
            }
            ("event_for", "gone") => {
                through == Through::ScreenCode
                    || (is(c, &Value::Bool(false))
                        && *kind == Kind::Add
                        && through == Through::ScreenEvent)
                    || undoing
            }
            // Customizing this shared screen's own Today Bento layout, with a grown-up's code.
            ("device_settings", "device" | "today_board") => {
                through == Through::ScreenCode && c.line.row() == me
            }
            ("device_settings", "gone") => {
                through == Through::ScreenCode && c.line.row() == me && is(c, &Value::Bool(false))
            }
            _ => false,
        };
        if !ok {
            return refuse();
        }
    }
    Ok(())
}

/// A home hub writes only what a grown-up has let it ([`NodeWrites`]), and never removes anything: devices'
/// settings, screens' calendars, the household's apps, chores, the address book and photo picks are never its, and
/// of calendars only those it sends itself (`calendar.sent_by` is the hub).
fn check_node(conn: &Connection, me: &RowId, kind: &Kind, changes: &[Change]) -> Result<()> {
    let refuse = || Err(CoreError::Refused(Refusal::ChildsDevice));
    let may = node_writes(conn, me)?;
    for c in changes {
        let column = c.line.column().to_text();
        let not_removing = column != "gone" || is(c, &Value::Bool(false));
        let ok = match c.line.table() {
            // Adding to a list and ticking items; the Groceries list itself with its first item.
            "list_item" => may.lists && not_removing,
            "list" => may.lists && makes_groceries(c, changes),
            // A calendar feed's reading: its calendar, its events and their occurrences (an occurrence that's no
            // longer in the feed goes; an event gone from its calendar is said so, never removed). Only a calendar
            // the hub sends itself: never a phone's, nor taking one over through `sent_by`.
            "calendar" => {
                may.calendars
                    && *kind == Kind::Calendar
                    && not_removing
                    && own_calendar(conn, me, c.line.row(), changes)?
            }
            "event" | "event_source" | "event_for" => {
                may.calendars && *kind == Kind::Calendar && not_removing
            }
            "event_change" => may.calendars && *kind == Kind::Calendar,
            "todo" | "todo_done" => may.todos && not_removing,
            // The home's typed and free details, and notes.
            "entity" => may.home && column.starts_with("details/"),
            "note" => may.home && not_removing,
            _ => false,
        };
        if !ok {
            return refuse();
        }
    }
    Ok(())
}
