//! Each device's settings that the household can see and set (`device_settings`, its id the device's): whether it's
//! the household's, shared, rather than a person's; a shared device's name; and its family-screen layout, which any
//! device can turn on (a shared one has it on unless said otherwise), with what it shows, when it rests and sleeps,
//! the calendars it shows, and the grown-ups' code a shared device asks for.
//!
//! What a shared device may change is in `limits`. What it shows is filtered by the core before it's read:
//! busy-only calendars stay busy only, its own calendar choices apply, private to-dos and notes never reach its
//! reads, and the home's pages, notes, search, history and Ask aren't read on it at all. A person's device in the
//! family-screen layout keeps that person's powers and reads.
//!
//! Every device holds the whole household, a shared one included: the private things are in its copy, sealed with
//! the household's key like everything else. They are never shown on a shared device; they aren't kept from it.

use homefellow_protocol::{EntryId, Kind, RowId, Value};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::edits::{refuse, short_text, Done, Refusal};
use crate::error::{CoreError, Result};
use crate::events::EventEdit;
use crate::home::{row_id_of, text_of};
use crate::limits::{NodeWrites, Role, Through};
use crate::save::{SaveOptions, Who, Write};
use crate::store::Store;

/// How long after doing something a shared device can take it back without a grown-up, in milliseconds: the five
/// seconds its Undo shows, and a little more for a slow tap.
pub const SCREEN_UNDO_MS: i64 = 10_000;
/// Wrong codes in a row before the device makes the next try wait.
pub const CODE_TRIES: u32 = 5;
/// The first wait after too many wrong codes, in seconds; it doubles with each wrong code after, to an hour.
pub const CODE_WAIT_SECONDS: u64 = 60;
/// Minutes a family screen can wait before resting, at most.
pub const MAX_REST_MINUTES: i64 = 120;
/// The minutes in a day: night times are minutes after midnight, below this.
pub const MINUTES_IN_A_DAY: i64 = 24 * 60;

pub(crate) const CODE_WRONG: &str = "screen.code_wrong";
pub(crate) const CODE_WAIT_UNTIL: &str = "screen.code_wait_until";

/// Whether this device is showing the family screen: either it is a shared device, or its own `family_screen`
/// layout is turned on. Private items are hidden and per-screen calendar visibility applies.
pub(crate) fn on_family_screen(conn: &rusqlite::Connection) -> Result<bool> {
    match crate::limits::role(conn)? {
        Role::Shared => return Ok(true),
        // A home hub has no screen: what it reads is for backups, lookups and its API, never a layout.
        Role::Node => return Ok(false),
        Role::GrownUp | Role::Child => {}
    }
    let me = crate::limits::me(conn)?;
    let layout: Option<Option<i64>> = conn
        .query_row(
            r#"SELECT "family_screen" FROM "device_settings" WHERE "id" = ?1 AND "gone" IS NOT 1"#,
            [me.to_text()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(layout.flatten() == Some(1))
}

/// A calendar as one device's family screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreenCalendar {
    /// The calendar.
    pub calendar: RowId,
    /// Its name.
    pub name: Option<String>,
    /// Its colour.
    pub colour: Option<String>,
    /// What its sending phone shares: everything, busy only or off.
    pub shared_as: String,
    /// What this device's settings choose, if anything.
    pub chosen: Option<String>,
    /// What it shows: the less of the two.
    pub shown_as: String,
}

/// One device's settings, with the defaults for what nobody has set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceSettings {
    /// The device.
    pub device: RowId,
    /// Whether it's the household's, shared, rather than a person's.
    pub shared: bool,
    /// Its name: a shared device's own ("The kitchen screen"), else its device row's ("Nora's iPad").
    pub name: String,
    /// Whether it shows the family-screen layout.
    pub family_screen: bool,
    /// Whether that layout shows chores and stars.
    pub chores: bool,
    /// Whether it shows lists.
    pub lists: bool,
    /// Whether it shows to-dos due today.
    pub todos: bool,
    /// Minutes untouched before it rests.
    pub rests_after: i64,
    /// When night starts, in minutes after midnight.
    pub night_from: i64,
    /// When night ends, in minutes after midnight.
    pub night_to: i64,
    /// Whether a grown-ups' code is set. The code itself is kept only as a hash, never shown.
    pub code_set: bool,
    /// Who may add or change events on this family screen: `off`, `code` (default), or `anyone`.
    pub events_edit: String,
    /// Whether it's the household's always-on home hub.
    pub node: bool,
    /// What a grown-up has let it write, if it's a hub.
    pub node_writes: NodeWrites,
    /// Each calendar, as its family screen shows it.
    pub calendars: Vec<ScreenCalendar>,
}

/// Whether a device is the household's always-on home hub, and what a grown-up has let it write.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct NodeSettings {
    /// The household's always-on home hub (`device_settings.node`, or before a grown-up's phone has said, for this
    /// device, its own joining as one).
    pub node: bool,
    /// What it may write (`device_settings.node_write_*`), each off until a grown-up says.
    pub node_writes: NodeWrites,
}

/// A change to whether a device is the household's home hub and what it may write: each field left out stays as
/// it is. A grown-up's to make.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeSettingsChange {
    /// The household's always-on home hub, or not. Never a grown-up's device.
    #[serde(default)]
    pub node: Option<bool>,
    /// It may add to lists and tick items.
    #[serde(default)]
    pub write_lists: Option<bool>,
    /// It may take its calendar feeds' readings.
    #[serde(default)]
    pub write_calendars: Option<bool>,
    /// It may add to-dos, change them and say they're done.
    #[serde(default)]
    pub write_todos: Option<bool>,
    /// It may set the home's details and add or change notes.
    #[serde(default)]
    pub write_home: Option<bool>,
}

/// A change to a device's settings: each field left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceSettingsChange {
    /// The household's, shared (a grown-up's to say), or a person's.
    #[serde(default)]
    pub shared: Option<bool>,
    /// A shared device's name.
    #[serde(default)]
    pub name: Option<String>,
    /// The family-screen layout, on or off.
    #[serde(default)]
    pub family_screen: Option<bool>,
    /// Whether it shows chores and stars.
    #[serde(default)]
    pub chores: Option<bool>,
    /// Whether it shows lists.
    #[serde(default)]
    pub lists: Option<bool>,
    /// Whether it shows to-dos due today.
    #[serde(default)]
    pub todos: Option<bool>,
    /// Minutes untouched before it rests, 1 to 120.
    #[serde(default)]
    pub rests_after: Option<i64>,
    /// When night starts, in minutes after midnight.
    #[serde(default)]
    pub night_from: Option<i64>,
    /// When night ends, in minutes after midnight.
    #[serde(default)]
    pub night_to: Option<i64>,
    /// Who may add or change events on this family screen: `off`, `code`, or `anyone`.
    #[serde(default)]
    pub events_edit: Option<String>,
}

/// What kind of device it is, as the device itself says when it starts, joins or recovers (`device.type`). A device
/// that never said (one from before devices said) is `Unknown`. A family screen is for tablets and frames, never a
/// phone or a computer: turning it on for one is refused.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceType {
    /// A phone.
    Phone,
    /// A tablet: an iPad, an Android tablet.
    Tablet,
    /// A computer: a Mac, a desktop.
    Computer,
    /// A picture frame or wall display.
    Frame,
    /// Not said.
    #[default]
    Unknown,
}

impl DeviceType {
    /// Its word, as kept and as the apps send it.
    pub fn as_str(self) -> &'static str {
        match self {
            DeviceType::Phone => "phone",
            DeviceType::Tablet => "tablet",
            DeviceType::Computer => "computer",
            DeviceType::Frame => "frame",
            DeviceType::Unknown => "unknown",
        }
    }

    /// From its word; `None` for a word that isn't one.
    pub fn from_word(word: &str) -> Option<DeviceType> {
        Some(match word {
            "phone" => DeviceType::Phone,
            "tablet" => DeviceType::Tablet,
            "computer" => DeviceType::Computer,
            "frame" => DeviceType::Frame,
            "unknown" => DeviceType::Unknown,
            _ => return None,
        })
    }

    /// As a `device.type` line: empty for unknown.
    pub(crate) fn value(self) -> Value {
        match self {
            DeviceType::Unknown => Value::Null,
            t => Value::text(t.as_str()),
        }
    }

    /// From a `device.type` line: anything else is unknown.
    pub(crate) fn of(v: &Value) -> DeviceType {
        v.as_text()
            .and_then(DeviceType::from_word)
            .unwrap_or_default()
    }

    /// Whether it may show the family screen: never a phone or a computer. Unknown may, so a device from before
    /// devices said their kind keeps working.
    pub fn may_show_family_screen(self) -> bool {
        !matches!(self, DeviceType::Phone | DeviceType::Computer)
    }
}

/// The defaults nobody has set: five minutes to rest, night from 9 pm to 6:30 am, events gated by code.
const DEFAULT_REST: i64 = 5;
const DEFAULT_NIGHT_FROM: i64 = 21 * 60;
const DEFAULT_NIGHT_TO: i64 = 6 * 60 + 30;
pub const DEFAULT_EVENTS_EDIT: &str = "code";

fn yes_or(v: &Value, default: bool) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => *n == 1,
        _ => default,
    }
}

fn num_or(v: &Value, default: i64) -> i64 {
    match v {
        Value::Number(n) => *n,
        _ => default,
    }
}

/// The code as kept: `s1:` a random salt and the SHA-256 of the salt and the code, in hex. Four digits are
/// quickly guessed by anyone holding the household's data; the code keeps a screen's taps from a child, nothing
/// more.
fn hash_code(salt: &[u8; 16], code: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt);
    h.update(code.as_bytes());
    format!("s1:{}:{}", hex::encode(salt), hex::encode(h.finalize()))
}

fn code_matches(kept: &str, code: &str) -> bool {
    let mut parts = kept.split(':');
    let (Some("s1"), Some(salt), Some(_), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let Ok(salt) = hex::decode(salt) else {
        return false;
    };
    let Ok(salt) = <[u8; 16]>::try_from(salt.as_slice()) else {
        return false;
    };
    let made = hash_code(&salt, code);
    // The same length always; compared whole.
    made.len() == kept.len()
        && made
            .bytes()
            .zip(kept.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

fn four_digits(code: &str) -> Result<()> {
    if code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit()) {
        Ok(())
    } else {
        refuse(Refusal::OutOfRange { field: "code" })
    }
}

impl Store {
    /// What this device may do.
    pub fn role(&self) -> Result<Role> {
        crate::limits::role(&self.conn)
    }

    /// Whether this device is showing the family screen: shared device OR its own `family_screen` layout is on.
    pub fn on_family_screen(&self) -> Result<bool> {
        on_family_screen(&self.conn)
    }

    /// Whether what's private (to-dos, notes and lists marked so) is left out of what this read gives: on a family
    /// screen, and while a lookup is answered for someone outside the household
    /// ([`Store::lookup_without_private`]).
    pub fn hides_private(&self) -> Result<bool> {
        Ok(self.hide_private.get() || self.on_family_screen()?)
    }

    /// Further restrict private lookups for a whole turn, including tools
    /// that read the home while preparing a proposal. Nested scopes preserve
    /// the outer restriction, even on early return. Device roles still apply.
    pub fn with_private_hidden<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        struct Restore<'a>(&'a mut Store, bool);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.0.hide_private.set(self.1);
            }
        }
        let before = self.hide_private.replace(true);
        let scope = Restore(self, before);
        run(scope.0)
    }

    /// Refuses a read a shared device never makes (`Refused(NotOnAScreen)`): the home's pages and notes, search,
    /// history and Ask. A home hub reads all of them.
    pub fn refuse_on_screen(&self) -> Result<()> {
        if self.role()? == Role::Shared {
            refuse(Refusal::NotOnAScreen)
        } else {
            Ok(())
        }
    }

    /// What kind of device it is, as it said itself; unknown if it never said.
    pub fn device_type(&self, device: &RowId) -> Result<DeviceType> {
        Ok(self
            .row("device", device)?
            .map(|r| DeviceType::of(r.get("type")))
            .unwrap_or_default())
    }

    /// Whether a device is the household's, shared.
    pub fn device_is_shared(&self, device: &RowId) -> Result<bool> {
        crate::limits::is_shared(&self.conn, device)
    }

    /// One device's settings, with the defaults for what nobody has set.
    pub fn device_settings(&self, device: &RowId) -> Result<DeviceSettings> {
        let row = self
            .row("device_settings", device)?
            .filter(|r| !crate::home::is_gone(r));
        let dev = self.row("device", device)?;
        let get = |c: &str| {
            row.as_ref()
                .map(|r| r.get(c).clone())
                .unwrap_or(Value::Null)
        };
        let shared = self.device_is_shared(device)?;
        let node = self.node_settings(device)?;
        let name = text_of(&get("name"))
            .or_else(|| dev.as_ref().and_then(|d| text_of(d.get("name"))))
            .unwrap_or_else(|| "A device".into());
        let chosen: std::collections::BTreeMap<String, String> = self
            .query_rows(r#"SELECT "calendar", "shown_as" FROM "screen_calendar" WHERE "device" = ?1 AND "gone" IS NOT 1"#, &[Value::from(device)])?
            .iter()
            .filter_map(|r| Some((r.first().and_then(text_of)?, r.get(1).and_then(text_of)?)))
            .collect();
        let rank = |s: &str| match s {
            "everything" => 0,
            "busy_only" => 1,
            _ => 2,
        };
        let mut calendars = Vec::new();
        for c in self.query_rows(r#"SELECT "id", "name", "colour", "shown_as" FROM "calendar" WHERE "gone" IS NOT 1 ORDER BY "name", "id""#, &[])? {
            let (Some(id), Some(cal)) = (c.first().and_then(text_of), c.first().and_then(row_id_of)) else { continue };
            let shared_as = c.get(3).and_then(text_of).unwrap_or_else(|| "everything".into());
            let pick = chosen.get(&id).cloned();
            let shown_as = match &pick {
                Some(p) if rank(p) > rank(&shared_as) => p.clone(),
                _ => shared_as.clone(),
            };
            calendars.push(ScreenCalendar { calendar: cal, name: c.get(1).and_then(text_of), colour: c.get(2).and_then(text_of), shared_as, chosen: pick, shown_as });
        }
        Ok(DeviceSettings {
            device: device.clone(),
            shared,
            name,
            family_screen: yes_or(&get("family_screen"), shared),
            chores: yes_or(&get("chores"), true),
            lists: yes_or(&get("lists"), true),
            todos: yes_or(&get("todos"), true),
            rests_after: num_or(&get("rests_after"), DEFAULT_REST),
            night_from: num_or(&get("night_from"), DEFAULT_NIGHT_FROM),
            night_to: num_or(&get("night_to"), DEFAULT_NIGHT_TO),
            code_set: text_of(&get("code")).is_some(),
            events_edit: text_of(&get("events_edit"))
                .filter(|s| crate::schema::EVENTS_EDIT.contains(&s.as_str()))
                .unwrap_or_else(|| DEFAULT_EVENTS_EDIT.into()),
            node: node.node,
            node_writes: node.node_writes,
            calendars,
        })
    }

    /// The writes still allowed on this joined hub. A connector must check
    /// again on the write connection after waiting in the device queue.
    pub fn active_node_writes(&self) -> Result<Option<NodeWrites>> {
        if !self.device_access()?.active_node() {
            return Ok(None);
        }
        let me = RowId::from_bytes(*self.device_id()?.as_bytes());
        Ok(Some(crate::limits::node_writes(&self.conn, &me)?))
    }

    /// Whether a device is the household's always-on home hub, and what it may write.
    pub fn node_settings(&self, device: &RowId) -> Result<NodeSettings> {
        Ok(NodeSettings {
            node: crate::limits::is_node(&self.conn, device)?,
            node_writes: crate::limits::node_writes(&self.conn, device)?,
        })
    }

    /// Says whether a device is the household's always-on home hub and what it may write, from a grown-up's
    /// device only: refused on a child's (`ChildsDevice`), a shared one (`NotOnAScreen`) and a hub itself
    /// (`ChildsDevice`). A grown-up's device is never made a hub (`NotA`), and it wouldn't be one anyway: who's a
    /// grown-up's comes first.
    pub fn set_node_settings(
        &mut self,
        who: &Who,
        device: &RowId,
        change: &NodeSettingsChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(device.clone(), &saved));
        }
        match self.role()? {
            Role::GrownUp => {}
            Role::Shared => return refuse(Refusal::NotOnAScreen),
            Role::Child | Role::Node => return refuse(Refusal::ChildsDevice),
        }
        if change.node == Some(true) && crate::limits::is_adult(&self.conn, device)? == Some(true) {
            return refuse(Refusal::NotA {
                id: device.to_text(),
                wanted: "device that isn't a grown-up's",
            });
        }
        let mut values: Vec<(&str, Value)> = Vec::new();
        for (column, v) in [
            ("node", change.node),
            ("node_write_lists", change.write_lists),
            ("node_write_calendars", change.write_calendars),
            ("node_write_todos", change.write_todos),
            ("node_write_home", change.write_home),
        ] {
            if let Some(b) = v {
                values.push((column, Value::Bool(b)));
            }
        }
        self.write_device_settings(who, device, values, opts)
    }

    /// This device's own settings: whether it's shared, and its family-screen layout.
    pub fn this_device_settings(&self) -> Result<DeviceSettings> {
        let me = crate::limits::me(&self.conn)?;
        self.device_settings(&me)
    }

    /// Sets a device's settings. Whether it's shared, a shared device's name and another device's settings are a
    /// grown-up's to set; a person's own device may turn its family-screen layout on and choose what it shows. A
    /// device can't make itself shared, nor a grown-up's device be made shared.
    pub fn set_device_settings(
        &mut self,
        who: &Who,
        device: &RowId,
        change: &DeviceSettingsChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let me = crate::limits::me(&self.conn)?;
        if change.shared.is_some() {
            if *device == me {
                return refuse(Refusal::NotA {
                    id: device.to_text(),
                    wanted: "another device",
                });
            }
            let adult = self.query_rows(
                r#"SELECT "adult" FROM "device" WHERE "id" = ?1"#,
                &[Value::from(device)],
            )?;
            if change.shared == Some(true)
                && matches!(
                    adult.first().and_then(|r| r.first()),
                    Some(Value::Number(1))
                )
            {
                return refuse(Refusal::NotA {
                    id: device.to_text(),
                    wanted: "device that isn't a grown-up's",
                });
            }
        }
        // A family screen is for tablets and frames: never turned on for a phone or a computer, directly or by
        // making it shared (a shared device shows it unless said otherwise).
        if change.family_screen.is_some() || change.shared == Some(true) {
            let kind = self.device_type(device)?;
            if !kind.may_show_family_screen() {
                let stored = self
                    .row("device_settings", device)?
                    .filter(|r| !crate::home::is_gone(r))
                    .map(|r| r.get("family_screen").clone())
                    .unwrap_or(Value::Null);
                let shared = match change.shared {
                    Some(b) => b,
                    None => self.device_is_shared(device)?,
                };
                let on = match change.family_screen {
                    Some(b) => b,
                    None => yes_or(&stored, shared),
                };
                if on {
                    return refuse(Refusal::NotA {
                        id: device.to_text(),
                        wanted: "tablet or frame",
                    });
                }
            }
        }
        let mut values: Vec<(&str, Value)> = Vec::new();
        if let Some(b) = change.shared {
            values.push(("shared", Value::Bool(b)));
        }
        if let Some(n) = &change.name {
            values.push(("name", short_text("name", n)?));
        }
        for (field, v) in [
            ("family_screen", change.family_screen),
            ("chores", change.chores),
            ("lists", change.lists),
            ("todos", change.todos),
        ] {
            if let Some(b) = v {
                values.push((field, Value::Bool(b)));
            }
        }
        if let Some(m) = change.rests_after {
            if !(1..=MAX_REST_MINUTES).contains(&m) {
                return refuse(Refusal::OutOfRange {
                    field: "rests_after",
                });
            }
            values.push(("rests_after", Value::Number(m)));
        }
        for (field, v) in [
            ("night_from", change.night_from),
            ("night_to", change.night_to),
        ] {
            if let Some(m) = v {
                if !(0..MINUTES_IN_A_DAY).contains(&m) {
                    return refuse(Refusal::OutOfRange { field });
                }
                values.push((field, Value::Number(m)));
            }
        }
        if let Some(policy) = &change.events_edit {
            values.push(("events_edit", Value::text(policy)));
        }
        self.write_device_settings(who, device, values, opts)
    }

    /// Writes a device's settings row, making it the first time.
    fn write_device_settings(
        &mut self,
        who: &Who,
        device: &RowId,
        mut values: Vec<(&str, Value)>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let there = self.live("device_settings", device)?;
        if values.is_empty() {
            return Ok(Done::nothing(device.clone()));
        }
        let write = if there {
            Write::set("device_settings", device.clone(), values)
        } else {
            values.insert(0, ("device", Value::from(device)));
            Write::add_with_id("device_settings", device.clone(), values)
        };
        let saved = self.save_with(
            who.clone(),
            if there { Kind::Edit } else { Kind::Add },
            vec![write],
            opts,
        )?;
        Ok(Done::from_saved(device.clone(), &saved))
    }

    /// What a device's family screen shows of one calendar: everything, busy only or off; `None` goes back to what
    /// its phone shares. It never shows more than that.
    pub fn set_screen_calendar(
        &mut self,
        who: &Who,
        device: &RowId,
        calendar: &RowId,
        shown_as: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if !self.live("calendar", calendar)? {
            return refuse(Refusal::NotThere {
                table: "calendar",
                id: calendar.to_text(),
            });
        }
        let id =
            crate::schema::made_from("screen_calendar", &[&device.to_text(), &calendar.to_text()]);
        let write = match (shown_as, self.live("screen_calendar", &id)?) {
            (Some(s), _) => Write::add_with_id(
                "screen_calendar",
                id.clone(),
                [
                    ("device", Value::from(device)),
                    ("calendar", Value::from(calendar)),
                    ("shown_as", Value::text(s)),
                ],
            ),
            (None, true) => Write::gone("screen_calendar", id.clone()),
            (None, false) => return Ok(Done::nothing(id)),
        };
        let saved = self.save_with(who.clone(), Kind::Edit, vec![write], opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Sets a shared device's grown-ups' code (four digits), kept only as a salted hash; `None` removes it. A
    /// grown-up's.
    pub fn set_screen_code(
        &mut self,
        who: &Who,
        device: &RowId,
        code: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let value = match code {
            Some(c) => {
                four_digits(c)?;
                let salt: [u8; 16] = *homefellow_protocol::DeviceId::random().as_bytes();
                Value::text(&hash_code(&salt, c))
            }
            None => Value::Null,
        };
        let done = self.write_device_settings(who, device, vec![("code", value)], opts)?;
        if *device == crate::limits::me(&self.conn)? {
            self.local_remove(CODE_WRONG)?;
            self.local_remove(CODE_WAIT_UNTIL)?;
        }
        Ok(done)
    }

    /// Checks a grown-ups' code on this shared device. After five wrong in a row, the 5th wrong try and any try
    /// during the wait return `CodeWait`; the wait starts at a minute and doubles with each further wrong one, to
    /// an hour. A right one starts the count again. If no code is set, returns `NoScreenCode` without counting.
    pub fn check_screen_code(&mut self, code: &str) -> Result<()> {
        if self.role()? != Role::Shared {
            return refuse(Refusal::NotOnAScreen);
        }
        let me = crate::limits::me(&self.conn)?;
        let kept: Option<String> = self
            .conn
            .query_row(
                r#"SELECT "code" FROM "device_settings" WHERE "id" = ?1 AND "gone" IS NOT 1"#,
                [me.to_text()],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let Some(kept) = kept else {
            return refuse(Refusal::NoScreenCode);
        };
        let now = self.now().as_millis();
        if let Some(until) = self
            .local_get(CODE_WAIT_UNTIL)?
            .and_then(|s| s.parse::<i64>().ok())
        {
            if until > now {
                let seconds = u64::try_from((until - now + 999) / 1000).unwrap_or(1);
                return refuse(Refusal::CodeWait { seconds });
            }
        }
        let right = four_digits(code).is_ok() && code_matches(&kept, code);
        if right {
            self.local_remove(CODE_WRONG)?;
            self.local_remove(CODE_WAIT_UNTIL)?;
            return Ok(());
        }
        let wrong = self
            .local_get(CODE_WRONG)?
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
            .saturating_add(1);
        self.local_set(CODE_WRONG, &wrong.to_string())?;
        if wrong >= CODE_TRIES {
            let doublings = (wrong - CODE_TRIES).min(6);
            let wait = (CODE_WAIT_SECONDS << doublings).min(3600);
            self.local_set(
                CODE_WAIT_UNTIL,
                &now.saturating_add(i64::try_from(wait * 1000).unwrap_or(i64::MAX))
                    .to_string(),
            )?;
            return refuse(Refusal::CodeWait { seconds: wait });
        }
        refuse(Refusal::WrongCode)
    }

    /// Marks a to-do, a note or a list private (never shown on a family screen), or not. The built-in Groceries
    /// list cannot be marked private.
    pub fn set_private(
        &mut self,
        who: &Who,
        table: &str,
        id: &RowId,
        private: bool,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let table = match table {
            "todo" => "todo",
            "note" => "note",
            "list" => return self.edit_list(who, id, None, None, Some(private), opts),
            _ => {
                return refuse(Refusal::NotA {
                    id: id.to_text(),
                    wanted: "to-do, note or list",
                })
            }
        };
        if !self.live(table, id)? {
            return refuse(Refusal::NotThere {
                table,
                id: id.to_text(),
            });
        }
        let value = if private {
            Value::Bool(true)
        } else {
            Value::Null
        };
        let saved = self.save_with(
            who.clone(),
            Kind::Edit,
            vec![Write::set(table, id.clone(), [("private", value)])],
            opts,
        )?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// On a screen, with a grown-up's code: takes a star back.
    pub fn take_back_star_with_code(
        &mut self,
        code: &str,
        tick: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.change_chart(
            &Who::actor("screen"),
            crate::chores::ChartChange::TakeBack(tick, None),
            Some(code),
            opts,
        )
    }

    /// On a screen, with a grown-up's code: marks a reward given.
    pub fn give_reward_with_code(
        &mut self,
        code: &str,
        reward: &RowId,
        on: homefellow_protocol::FullDate,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.change_chart(
            &Who::actor("screen"),
            crate::chores::ChartChange::Give(reward, None, on),
            Some(code),
            opts,
        )
    }

    /// On a shared screen: adds a Homefellow-owned event according to `device_settings.events_edit`:
    /// `off` refuses (`NotOnAScreen`); `code` requires the grown-ups' 4-digit code (`NeedsCode` when absent);
    /// `anyone` allows adding without a code (and verifies the code if one is given).
    pub fn add_event_on_screen(
        &mut self,
        new: &crate::NewEvent,
        family: &crate::EventFamily,
        code: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<crate::EventAdded> {
        if self.role()? != Role::Shared {
            return refuse(Refusal::NotOnAScreen);
        }
        if self.repeated(opts)?.is_some() {
            return self.add_event_through(
                Who::actor("screen"),
                new,
                family,
                opts,
                Through::ScreenCode,
            );
        }
        let policy = self.this_device_settings()?.events_edit;
        let through = match policy.as_str() {
            "off" => return refuse(Refusal::NotOnAScreen),
            "code" => {
                let Some(code) = code else {
                    return refuse(Refusal::NeedsCode);
                };
                self.check_screen_code(code)?;
                Through::ScreenCode
            }
            "anyone" => {
                if let Some(code) = code {
                    self.check_screen_code(code)?;
                    Through::ScreenCode
                } else {
                    Through::ScreenEvent
                }
            }
            _ => return refuse(Refusal::NotOnAScreen),
        };
        self.add_event_through(Who::actor("screen"), new, family, opts, through)
    }

    /// A screen can only edit an owned event's public details or its assignments, remove it,
    /// or replace assignments on a calendar event. A family note or kind needs a person.
    pub fn edit_event_on_screen(
        &mut self,
        code: Option<&str>,
        event: &RowId,
        edit: EventEdit<'_>,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let allowed = match edit {
            EventEdit::Change { change, .. } => change.note.is_keep(),
            EventEdit::Remove | EventEdit::For(_) => true,
            EventEdit::Kind(_) | EventEdit::Note(_) => false,
        };
        if !allowed || self.role()? != Role::Shared {
            return refuse(Refusal::NotOnAScreen);
        }
        let Some(code) = code else {
            return refuse(Refusal::NeedsCode);
        };
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(event.clone(), &saved));
        }
        if self.this_device_settings()?.events_edit == "off" {
            return refuse(Refusal::NotOnAScreen);
        }
        self.check_screen_code(code)?;
        self.edit_event_through(
            Who::actor("screen"),
            event,
            edit,
            revision,
            opts,
            Through::ScreenCode,
        )
    }

    /// Changes a Homefellow-owned event and optionally who it's for in the same entry.
    pub fn change_own_event_with_code(
        &mut self,
        code: &str,
        event: &RowId,
        change: &crate::OwnEventChange,
        whom: Option<&[RowId]>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event_on_screen(
            Some(code),
            event,
            EventEdit::Change { change, whom },
            None,
            opts,
        )
    }

    /// Removes a Homefellow-owned event from a shared screen.
    pub fn remove_own_event_with_code(
        &mut self,
        code: &str,
        event: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event_on_screen(Some(code), event, EventEdit::Remove, None, opts)
    }

    /// Replaces who any event is for on a shared screen.
    pub fn set_event_for_with_code(
        &mut self,
        code: &str,
        event: &RowId,
        whom: &[RowId],
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_event_on_screen(Some(code), event, EventEdit::For(whom), None, opts)
    }

    /// On a screen: takes back what it did a moment ago (within `SCREEN_UNDO_MS`), with the opposite change,
    /// since a screen makes no undo entries: an item it added goes, one it ticked comes back, a chore or a to-do
    /// it ticked is unticked. Anything older, or not this screen's, is `TooLateToUndo`.
    pub fn undo_on_screen(&mut self, entry: &EntryId, opts: &SaveOptions) -> Result<Done> {
        if self.role()? != Role::Shared {
            return refuse(Refusal::NotOnAScreen);
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(
                saved.ids.first().cloned().unwrap_or(RowId::HOUSEHOLD),
                &saved,
            ));
        }
        let me = self.device_id()?;
        let Some(e) = self.entry(entry)? else {
            return refuse(Refusal::TooLateToUndo);
        };
        let age = self.now().as_millis().saturating_sub(e.at.as_millis());
        // Tolerate a small backward clock step (e.g. NTP adjustment) while still capping age at SCREEN_UNDO_MS.
        if e.device != me || !(-SCREEN_UNDO_MS..=SCREEN_UNDO_MS).contains(&age) {
            return refuse(Refusal::TooLateToUndo);
        }
        let mut writes = Vec::new();
        let mut first = None;
        for c in &e.changes {
            let row = c.line.row().clone();
            let column = c.line.column().to_text();
            let table = c.line.table();
            let w = match (table, column.as_str(), &c.value) {
                ("list_item", "gone", Value::Bool(false))
                | ("chores_done", "gone", Value::Bool(false))
                | ("todo_done", "gone", Value::Bool(false))
                | ("event", "gone", Value::Bool(false))
                | ("event_for", "gone", Value::Bool(false)) => {
                    if self.live(table, &row)? {
                        Some(Write::gone(table, row.clone()))
                    } else {
                        None
                    }
                }
                ("list_item", "ticked", Value::Bool(t))
                    if !e
                        .changes
                        .iter()
                        .any(|o| o.line.row() == &row && o.line.column().to_text() == "gone") =>
                {
                    if self.live("list_item", &row)? {
                        Some(Write::set(
                            "list_item",
                            row.clone(),
                            [("ticked", Value::Bool(!t))],
                        ))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(w) = w {
                first.get_or_insert(row);
                writes.push(w);
            }
        }
        let Some(first) = first else {
            return refuse(Refusal::TooLateToUndo);
        };
        let who = Who {
            by: e.by.clone(),
            actor: Some(format!("screen:undo:{}", entry.to_text())),
        };
        let saved = match self.save_through(who, Kind::Edit, writes, opts, Through::ScreenUndo) {
            Ok(s) => s,
            // Someone else's change since: the row isn't there to change back.
            Err(CoreError::RowNotThere { .. }) => return refuse(Refusal::TooLateToUndo),
            Err(e) => return Err(e),
        };
        Ok(Done::from_saved(first, &saved))
    }
}
