//! Which device sends a calendar, and how (formats section 12, sync.md section 7): a device that has a
//! calendar it doesn't send can be told which of its own calendars that is, so it writes the events Homefellow
//! adds there; another device takes over sending a calendar by naming itself; and what a calendar is shown as
//! is the sending device's own setting, which the shared row only reports.

use rusqlite::{params, Connection, OptionalExtension};

use homefellow_protocol::Moment;
use serde::{Deserialize, Serialize};

use homefellow_protocol::value::nfc;
use homefellow_protocol::{Kind, RowId, Value};

use crate::calendar::{set_setting, setting, value_of, MAX_ID, MAX_TEXT};
use crate::device::Device;
use crate::error::{CoreError, Result};
use crate::save::{record_extras, repeated_save, save_in, SaveOptions, Saved, Who, Write};
use crate::store::{load_state, Store};
use crate::SyncResult;

/// Local settings: this device's own calendar for a household calendar, both ways (shared with calendar.rs).
pub(crate) const KEY_TO_ID: &str = "calendar.key.";
pub(crate) const ID_TO_KEY: &str = "calendar.id.";
/// The local setting holding what one of this device's own calendars is shown as, by its key.
const SHOWN: &str = "calendar.shown.";
/// The most of its own calendars a device may offer for matching at once.
pub const MAX_LOCAL_CALENDARS: usize = 1000;

/// What a calendar is shown as: the sending device's own setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShownAs {
    /// Everything is sent.
    Everything,
    /// Only times are sent: no titles or places.
    BusyOnly,
    /// Nothing is sent, and nothing is marked gone.
    Off,
}

impl ShownAs {
    /// The word stored in `calendar.shown_as`.
    pub fn word(self) -> &'static str {
        match self {
            ShownAs::Everything => "everything",
            ShownAs::BusyOnly => "busy_only",
            ShownAs::Off => "off",
        }
    }

    /// The one of the two that sends less.
    pub fn stricter(self, other: ShownAs) -> ShownAs {
        let rank = |s: ShownAs| match s {
            ShownAs::Everything => 0,
            ShownAs::BusyOnly => 1,
            ShownAs::Off => 2,
        };
        if rank(other) > rank(self) {
            other
        } else {
            self
        }
    }

    // An unknown setting (including one from a newer client) must not
    // widen sharing. Only a calendar with no setting gets the V1 default.
    fn stored(w: &str) -> Self {
        Self::from_word(w).unwrap_or(Self::Off)
    }

    pub(crate) fn from_word(w: &str) -> Option<ShownAs> {
        match w {
            "everything" => Some(ShownAs::Everything),
            "busy_only" => Some(ShownAs::BusyOnly),
            "off" => Some(ShownAs::Off),
            _ => None,
        }
    }
}

/// One of this device's own calendars, as the app lists them to find which household calendar each is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalCalendar {
    /// Its key on this device (EventKit's calendar identifier).
    pub key: String,
    /// Its name.
    pub name: String,
    /// Where it's from: iCloud, Google.
    #[serde(default)]
    pub account: Option<String>,
}

/// A household calendar and the one of this device's own calendars that's likely the same, for the app to
/// confirm before linking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CalendarMatch {
    /// The household's calendar.
    pub calendar: RowId,
    /// The key of this device's own calendar.
    pub key: String,
    /// A recovered device may resume its own person's calendar from this sender.
    /// Absence means the family can still explicitly link or take over the calendar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restore_from: Option<String>,
}

/// A household calendar as this device sees it, for the calendar's page and the choices on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CalendarInfo {
    /// The household's calendar.
    pub id: RowId,
    /// Its name.
    pub name: Option<String>,
    /// Its colour.
    pub colour: Option<String>,
    /// Whose it is; none: shared.
    pub whose: Option<RowId>,
    /// Where it's from: iCloud, Google.
    pub account: Option<String>,
    /// The device that sends it.
    pub sent_by: Option<String>,
    /// Whether this device sends it.
    pub sent_here: bool,
    /// Whether the device that sends it has been removed from the household, so another should take over.
    pub sender_removed: bool,
    /// What the sending device reports it's shown as.
    pub shown_as: Option<ShownAs>,
    /// The range the sending device last read, and when.
    pub read_from: Option<String>,
    /// The end of that range.
    pub read_to: Option<String>,
    /// When it was last read.
    pub read_at: Option<String>,
    /// This device's own calendar for it, if it has one: the one it reads, or the one it was told is the same.
    pub key: Option<String>,
}

fn opt_text(v: Option<Value>) -> Option<String> {
    match v {
        Some(Value::Text(s)) => Some(s),
        _ => None,
    }
}

fn check_key(key: &str) -> Result<String> {
    let key = nfc(key);
    if key.is_empty() || key.len() > MAX_ID {
        return Err(CoreError::BadLocalCalendar);
    }
    Ok(key)
}

/// Whether a household calendar is there and not gone.
fn calendar_there(conn: &Connection, calendar: &RowId) -> Result<bool> {
    Ok(conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "calendar" WHERE "id" = ?1 AND "gone" IS NOT 1)"#,
        [calendar.to_text()],
        |r| r.get(0),
    )?)
}

fn sends(conn: &Connection, calendar: &RowId, me: &str) -> Result<bool> {
    Ok(opt_text(value_of(conn, "calendar", calendar, "sent_by")?).as_deref() == Some(me))
}

/// What one of this device's own calendars is shown as: its setting, else everything.
pub(crate) fn shown_as_of(conn: &Connection, key: &str) -> Result<ShownAs> {
    Ok(stored_shown(conn, key)?.unwrap_or(ShownAs::Everything))
}

fn stored_shown(conn: &Connection, key: &str) -> Result<Option<ShownAs>> {
    Ok(setting(conn, &format!("{SHOWN}{key}"))?
        .as_deref()
        .map(ShownAs::stored))
}

/// What a reading of this device's calendar `key` is shown as, when the reading may be of household calendar
/// `known` under a key that has changed: the stricter of the setting for `key` and for the key `known` was last
/// read or linked under, so a new key never quietly makes a calendar "everything".
pub(crate) fn shown_for_reading(
    conn: &Connection,
    key: &str,
    known: Option<&RowId>,
) -> Result<ShownAs> {
    let mut shown = shown_as_of(conn, key)?;
    if let Some(c) = known {
        if let Some(old) = setting(conn, &format!("{ID_TO_KEY}{}", c.to_text()))? {
            shown = shown.stricter(shown_as_of(conn, &old)?);
        }
    }
    Ok(shown)
}

/// Points this device's own calendar `key` at household calendar `calendar`, both ways, forgetting what
/// either pointed at before. What the calendar was shown as under its old key comes with it (the stricter of
/// the two settings, if the new key has one too).
pub(crate) fn map_key(conn: &Connection, calendar: &RowId, key: &str) -> Result<()> {
    let id = calendar.to_text();
    if let Some(old_key) = setting(conn, &format!("{ID_TO_KEY}{id}"))? {
        conn.execute(
            r#"DELETE FROM "setting" WHERE "name" = ?1"#,
            [format!("{KEY_TO_ID}{old_key}")],
        )?;
        if old_key != key {
            if let Some(old) = stored_shown(conn, &old_key)? {
                let merged = stored_shown(conn, key)?.map_or(old, |new| new.stricter(old));
                set_setting(conn, &format!("{SHOWN}{key}"), merged.word())?;
            }
        }
    }
    if let Some(old_id) = setting(conn, &format!("{KEY_TO_ID}{key}"))? {
        conn.execute(
            r#"DELETE FROM "setting" WHERE "name" = ?1"#,
            [format!("{ID_TO_KEY}{old_id}")],
        )?;
    }
    set_setting(conn, &format!("{KEY_TO_ID}{key}"), &id)?;
    set_setting(conn, &format!("{ID_TO_KEY}{id}"), key)
}

/// Two calendars' names and accounts, compared trimmed and in composed form.
fn same_name(a: (Option<String>, Option<String>), b: (Option<String>, Option<String>)) -> bool {
    let plain = |s: Option<String>| s.map(|s| nfc(s.trim()));
    let (an, aa) = a;
    let (bn, ba) = b;
    an.is_some() && plain(an) == plain(bn) && plain(aa) == plain(ba)
}

fn name_and_account(
    conn: &Connection,
    calendar: &RowId,
) -> Result<(Option<String>, Option<String>)> {
    Ok((
        opt_text(value_of(conn, "calendar", calendar, "name")?),
        opt_text(value_of(conn, "calendar", calendar, "account")?),
    ))
}

/// Whether two household calendars look the same: the same name and account.
pub(crate) fn looks_alike(conn: &Connection, a: &RowId, b: &RowId) -> Result<bool> {
    Ok(same_name(
        name_and_account(conn, a)?,
        name_and_account(conn, b)?,
    ))
}

/// A calendar another device sends that looks like the one a phone is reading for the first time (same name
/// and account), the first in the order of their ids.
pub(crate) fn look_alike_sent_elsewhere(
    conn: &Connection,
    name: &str,
    account: Option<&str>,
    me: &str,
) -> Result<Option<RowId>> {
    let ids: Vec<String> = conn
        .prepare(r#"SELECT "id" FROM "calendar" WHERE "gone" IS NOT 1 ORDER BY "id""#)?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        let Ok(c) = RowId::parse(&id) else { continue };
        if sends(conn, &c, me)? || opt_text(value_of(conn, "calendar", &c, "sent_by")?).is_none() {
            continue;
        }
        if same_name(
            name_and_account(conn, &c)?,
            (Some(name.to_owned()), account.map(str::to_owned)),
        ) {
            return Ok(Some(c));
        }
    }
    Ok(None)
}

/// Repairs a shared calendar doubled by this device reading its own copy as a new one: `doubled` (sent here)
/// into `calendar` (sent by another device). Every write is this device's, as `doubled`'s sender.
fn merge_into(conn: &Connection, doubled: &RowId, calendar: &RowId, now: Moment) -> Result<()> {
    use crate::calendar::{is_there, save_chunks, text_value};
    let (y, x) = (doubled.to_text(), calendar.to_text());
    let who = Who::actor(&format!("calendar:{y}"));
    let on = |c: &str| -> Result<Vec<RowId>> {
        Ok(conn
            .prepare(r#"SELECT "id" FROM "event" WHERE "calendar" = ?1 ORDER BY "id""#)?
            .query_map([c], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter_map(|s| RowId::parse(&s).ok())
            .collect())
    };
    let theirs = on(&x)?;
    let mut free: std::collections::BTreeSet<RowId> = theirs.iter().cloned().collect();
    let title_start = |e: &RowId| -> Result<(Option<String>, Option<String>)> {
        let starts = value_of(conn, "event", e, "time")?
            .and_then(|v| homefellow_protocol::EventTime::from_value(&v).ok())
            .and_then(|t| t.starts)
            .map(|t| t.to_text());
        Ok((text_value(value_of(conn, "event", e, "title")?), starts))
    };
    let (mut lines, mut adds, mut edits) = (Vec::new(), Vec::new(), Vec::new());
    for ey in on(&y)? {
        // The calendar's own ids this device read for it, and the link each carried.
        let reads: Vec<(String, Option<String>)> = conn
            .prepare(r#"SELECT "source_id", "link" FROM "calendar_read" WHERE "calendar" = ?1 AND "source_id" IN (SELECT "source_id" FROM "event_source" WHERE "event" = ?2 AND "calendar" = ?1) ORDER BY "source_id""#)?
            .query_map(params![y, ey.to_text()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let by_link = reads
            .iter()
            .filter_map(|(_, l)| l.as_deref().and_then(crate::calendar::link_event))
            .find(|e| free.contains(e));
        let by_source = || -> Result<Option<RowId>> {
            for (sid, _) in &reads {
                let row = RowId::event_source(calendar, sid);
                if is_there(conn, "event_source", &row)? {
                    if let Some(e) = text_value(value_of(conn, "event_source", &row, "event")?)
                        .and_then(|s| RowId::parse(&s).ok())
                        .filter(|e| free.contains(e))
                    {
                        return Ok(Some(e));
                    }
                }
            }
            Ok(None)
        };
        let found = match by_link {
            Some(e) => Some(e),
            None => match by_source()? {
                Some(e) => Some(e),
                None => {
                    let want = title_start(&ey)?;
                    let mut hit = None;
                    for e in &free {
                        if title_start(e)? == want {
                            hit = Some(e.clone());
                            break;
                        }
                    }
                    hit
                }
            },
        };
        // An event this device met by its link is the household's own event: it stays, and comes back onto the
        // first calendar when that calendar's sender next reads it.
        if reads
            .iter()
            .any(|(_, l)| l.as_deref().and_then(crate::calendar::link_event).as_ref() == Some(&ey))
        {
            continue;
        }
        lines.push(Write::set(
            "event",
            ey.clone(),
            [("status", Value::text("gone_from_its_calendar"))],
        ));
        let Some(ex) = found else { continue };
        free.remove(&ex);
        // Who it's for.
        let fors: Vec<String> = conn.prepare(r#"SELECT "entity" FROM "event_for" WHERE "event" = ?1 AND "gone" IS NOT 1 ORDER BY "entity""#)?.query_map([ey.to_text()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for entity in fors {
            let row = RowId::event_for(&ex, &RowId::parse(&entity)?);
            if !conn.query_row(
                r#"SELECT EXISTS (SELECT 1 FROM "event_for" WHERE "id" = ?1 AND "gone" IS NOT 1)"#,
                [row.to_text()],
                |r| r.get::<_, bool>(0),
            )? {
                adds.push(Write::add(
                    "event_for",
                    [
                        ("event", Value::text(&ex.to_text())),
                        ("entity", Value::text(&entity)),
                    ],
                ));
            }
        }
        // The family's own lines, where the merged event has none.
        let mut family = Vec::new();
        for c in ["kind", "note"] {
            if let (Some(v), None) = (
                value_of(conn, "event", &ey, c)?.filter(|v| !v.is_null()),
                value_of(conn, "event", &ex, c)?.filter(|v| !v.is_null()),
            ) {
                family.push((c, v));
            }
        }
        if !family.is_empty() {
            edits.push(Write::set("event", ex.clone(), family));
        }
        // To-dos timed from it, or booked with it.
        let todos: Vec<String> = conn.prepare(r#"SELECT "id" FROM "todo" WHERE "before_event" = ?1 OR "appointment" = ?1 ORDER BY "id""#)?.query_map([ey.to_text()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for todo in todos {
            let todo = RowId::parse(&todo)?;
            if let Some(Value::Group(mut m)) = value_of(conn, "todo", &todo, "timing")? {
                for k in ["before_event", "appointment"] {
                    if m.get(k) == Some(&Value::text(&ey.to_text())) {
                        m.insert(k.to_owned(), Value::text(&ex.to_text()));
                    }
                }
                edits.push(Write::set("todo", todo, [("timing", Value::Group(m))]));
            }
        }
    }
    let mut entries = Vec::new();
    save_chunks(conn, &who, lines, now, &mut entries)?;
    if !adds.is_empty() {
        crate::save::save_in(conn, &who, Kind::Add, adds, None, now)?;
    }
    edits.push(Write::gone("calendar", doubled.clone()));
    crate::save::save_in(conn, &who, Kind::Edit, edits, None, now)?;
    conn.execute(r#"DELETE FROM "calendar_read" WHERE "calendar" = ?1"#, [&y])?;
    conn.execute(
        r#"DELETE FROM "setting" WHERE "name" = ?1"#,
        [format!("{}{y}", crate::calendar::PASS)],
    )?;
    Ok(())
}

/// Automatic recovery is narrower than an explicit takeover. Check the same
/// condition both when offering a match and inside the transaction that accepts it.
fn restoration_sender(
    conn: &Connection,
    me: &str,
    calendar: &RowId,
    key: &str,
) -> Result<Option<String>> {
    if shown_as_of(conn, key)? == ShownAs::Off {
        return Ok(None);
    }
    Ok(conn
        .query_row(
            r#"SELECT sender.id FROM calendar c
           JOIN device sender ON sender.id = c.sent_by
           JOIN device mine ON mine.id = ?1 AND mine.person = sender.person
           WHERE c.id = ?2 AND sender.id <> mine.id AND c.gone IS NOT 1
             AND c.shown_as IN ('everything', 'busy_only')"#,
            [me, &calendar.to_text()],
            |row| row.get(0),
        )
        .optional()?)
}

/// Refuses a key this device already reads into another household calendar that it sends.
fn key_free_for(conn: &Connection, calendar: &RowId, key: &str, me: &str) -> Result<()> {
    if let Some(other) =
        setting(conn, &format!("{KEY_TO_ID}{key}"))?.and_then(|s| RowId::parse(&s).ok())
    {
        if other != *calendar && calendar_there(conn, &other)? && sends(conn, &other, me)? {
            return Err(CoreError::LocalCalendarTaken {
                calendar: other.to_text(),
            });
        }
    }
    Ok(())
}

impl Store {
    /// Every household calendar that's there and not gone, as this device sees it, in the order of their names.
    pub fn calendars(&self) -> Result<Vec<CalendarInfo>> {
        let me = load_state(&self.conn)?.device.to_text();
        let rows: Vec<[Option<String>; 9]> = self
            .conn
            .prepare(r#"SELECT "id", "name", "colour", "whose", "account", "sent_by", "shown_as", "read_from", "read_to" FROM "calendar" WHERE "gone" IS NOT 1 ORDER BY "name", "id""#)?
            .query_map([], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?]))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for [id, name, colour, whose, account, sent_by, shown_as, read_from, read_to] in rows {
            let Some(id) = id.and_then(|s| RowId::parse(&s).ok()) else {
                continue;
            };
            let sender_removed = match &sent_by {
                Some(d) => self.conn.query_row(r#"SELECT EXISTS (SELECT 1 FROM "device" WHERE "id" = ?1 AND "removed_at" IS NOT NULL)"#, [d], |r| r.get(0))?,
                None => false,
            };
            out.push(CalendarInfo {
                read_at: opt_text(value_of(&self.conn, "calendar", &id, "read_at")?),
                key: setting(&self.conn, &format!("{ID_TO_KEY}{}", id.to_text()))?,
                sent_here: sent_by.as_deref() == Some(me.as_str()),
                id,
                name,
                colour,
                whose: whose.and_then(|s| RowId::parse(&s).ok()),
                account,
                sent_by,
                sender_removed,
                shown_as: shown_as.as_deref().map(ShownAs::stored),
                read_from,
                read_to,
            });
        }
        Ok(out)
    }

    /// For each household calendar this device doesn't send and hasn't been told about, the one of its own
    /// calendars that's likely the same: the same name and account, when exactly one of its calendars matches
    /// and that one matches no other household calendar. One already read in as a calendar of its own that
    /// doubles another device's is offered too, so linking can repair it. The app shows these for the family to confirm, then
    /// calls `link_local_calendar`.
    pub fn likely_calendar_matches(&self, local: &[LocalCalendar]) -> Result<Vec<CalendarMatch>> {
        if local.len() > MAX_LOCAL_CALENDARS
            || local.iter().any(|l| {
                l.key.is_empty()
                    || l.key.len() > MAX_ID
                    || l.name.len() > MAX_TEXT
                    || l.account.as_ref().is_some_and(|a| a.len() > MAX_TEXT)
            })
        {
            return Err(CoreError::BadLocalCalendar);
        }
        let plain = |s: &str| nfc(s.trim());
        let open: Vec<CalendarInfo> = self
            .calendars()?
            .into_iter()
            .filter(|c| !c.sent_here && c.key.is_none())
            .collect();
        // A calendar of this device's own is free to offer if it isn't read into a household calendar yet, or is
        // read into one this device sends that looks like another device's: a doubling linking will repair.
        let me = load_state(&self.conn)?.device.to_text();
        let mut free = Vec::new();
        for l in local {
            match setting(&self.conn, &format!("{KEY_TO_ID}{}", nfc(&l.key)))?
                .and_then(|s| RowId::parse(&s).ok())
            {
                None => free.push(l),
                Some(mine)
                    if calendar_there(&self.conn, &mine)? && sends(&self.conn, &mine, &me)? =>
                {
                    let (name, account) = name_and_account(&self.conn, &mine)?;
                    if look_alike_sent_elsewhere(
                        &self.conn,
                        name.as_deref().unwrap_or_default(),
                        account.as_deref(),
                        &me,
                    )?
                    .is_some()
                    {
                        free.push(l);
                    }
                }
                Some(_) => {}
            }
        }
        let same = |c: &CalendarInfo, l: &LocalCalendar| {
            c.name.as_deref().map(plain) == Some(plain(&l.name))
                && c.account.as_deref().map(plain) == l.account.as_deref().map(plain)
        };
        let mut out = Vec::new();
        for c in &open {
            let mine: Vec<&&LocalCalendar> = free.iter().filter(|l| same(c, l)).collect();
            if let [l] = mine.as_slice() {
                if open.iter().filter(|o| same(o, l)).count() == 1 {
                    let key = nfc(&l.key);
                    out.push(CalendarMatch {
                        calendar: c.id.clone(),
                        restore_from: restoration_sender(&self.conn, &me, &c.id, &key)?,
                        key,
                    });
                }
            }
        }
        Ok(out)
    }

    /// Records, on this device only, that its own calendar `key` is the household calendar `calendar`, which
    /// another device sends. If this device already reads `key` into a calendar of its own that looks the same
    /// (same name and account: the same shared calendar doubled), that doubling is repaired: its events are
    /// matched to `calendar`'s (by link, then the calendar's own id, then exact title and start), what matches
    /// is merged onto `calendar`'s events with who it's for, its kind and note and the to-dos timed from it, all
    /// its events are marked gone from it, and it is marked gone. Events Homefellow adds on this device to that calendar are then written to this
    /// device's copy with their link, and the sending device meets them by it. Linking again moves the link.
    /// Refused for a calendar that isn't there (`UnknownCalendar`), one this device sends (`CalendarSentHere`:
    /// its own reading already says which it is), or a key this device reads into a calendar it sends
    /// (`LocalCalendarTaken`).
    pub fn link_local_calendar(&mut self, calendar: &RowId, key: &str) -> Result<()> {
        let key = check_key(key)?;
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        let me = load_state(&tx)?.device.to_text();
        if !calendar_there(&tx, calendar)? {
            return Err(CoreError::UnknownCalendar {
                calendar: calendar.to_text(),
            });
        }
        if sends(&tx, calendar, &me)? {
            return Err(CoreError::CalendarSentHere {
                calendar: calendar.to_text(),
            });
        }
        if let Some(doubled) = setting(&tx, &format!("{KEY_TO_ID}{key}"))?
            .and_then(|s| RowId::parse(&s).ok())
            .filter(|y| y != calendar)
        {
            if calendar_there(&tx, &doubled)?
                && sends(&tx, &doubled, &me)?
                && looks_alike(&tx, &doubled, calendar)?
            {
                merge_into(&tx, &doubled, calendar, now)?;
            }
        }
        key_free_for(&tx, calendar, &key, &me)?;
        map_key(&tx, calendar, &key)?;
        tx.commit()?;
        Ok(())
    }

    /// Forgets which of this device's own calendars is `calendar`, for one this device doesn't send.
    pub fn unlink_local_calendar(&mut self, calendar: &RowId) -> Result<()> {
        let tx = crate::save::EntryWrite::begin(self)?;
        let me = load_state(&tx)?.device.to_text();
        if sends(&tx, calendar, &me)? {
            return Err(CoreError::CalendarSentHere {
                calendar: calendar.to_text(),
            });
        }
        let id = calendar.to_text();
        if let Some(key) = setting(&tx, &format!("{ID_TO_KEY}{id}"))? {
            tx.execute(
                r#"DELETE FROM "setting" WHERE "name" = ?1 OR "name" = ?2"#,
                params![format!("{KEY_TO_ID}{key}"), format!("{ID_TO_KEY}{id}")],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Takes over sending `calendar`, read from this device's own calendar `key`: sets its `sent_by` to this
    /// device (the only value a device may set it to), reporting what this device shows it as, in one entry by
    /// `who`. For when the device that sent it was removed, or the family says so. Its next reading matches
    /// events by their link, then by the calendar's own id as the earlier sender recorded it, then by an exact
    /// match of title and start; and marks gone only what its own finished reading shows is absent. Saying so
    /// again on the device that sends it changes nothing.
    pub fn take_over_calendar(
        &mut self,
        who: Who,
        calendar: &RowId,
        key: &str,
        opts: &SaveOptions,
    ) -> Result<Saved> {
        self.take_over_calendar_from(who, calendar, key, None, opts)
    }

    /// A replacement device passes the sender the match offered during recovery.
    /// An explicit "Keep it up to date from here" uses the ordinary takeover.
    pub fn take_over_calendar_from(
        &mut self,
        who: Who,
        calendar: &RowId,
        key: &str,
        restore_from: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Saved> {
        opts.check()?;
        let key = check_key(key)?;
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        if let Some(saved) = repeated_save(&tx, opts)? {
            return Ok(saved);
        }
        let me = load_state(&tx)?.device.to_text();
        if !calendar_there(&tx, calendar)? {
            return Err(CoreError::UnknownCalendar {
                calendar: calendar.to_text(),
            });
        }
        if restore_from.is_some()
            && restoration_sender(&tx, &me, calendar, &key)?.as_deref() != restore_from
        {
            return crate::edits::refuse(crate::edits::Refusal::RecordChanged);
        }
        key_free_for(&tx, calendar, &key, &me)?;
        let already = sends(&tx, calendar, &me)?;
        map_key(&tx, calendar, &key)?;
        let (entry, ids) = if already {
            (None, Vec::new())
        } else {
            // The calendar's reported setting, unless this device has its own for the key: taking over never
            // makes a busy-only or off calendar "everything".
            let reported = opt_text(value_of(&tx, "calendar", calendar, "shown_as")?)
                .as_deref()
                .map(ShownAs::stored);
            let shown = match (stored_shown(&tx, &key)?, reported) {
                (Some(mine), Some(theirs)) => mine.stricter(theirs),
                (Some(mine), None) => mine,
                (None, theirs) => theirs.unwrap_or(ShownAs::Everything),
            };
            set_setting(&tx, &format!("{SHOWN}{key}"), shown.word())?;
            // What every event of it shows now, while the earlier sender's entries still count.
            let before = crate::calendar::lines_on(&tx, calendar)?;
            let occurrences = crate::calendar::occurrences_on(&tx, calendar)?;
            let writes = vec![Write::set(
                "calendar",
                calendar.clone(),
                [("sent_by", Value::text(&me))],
            )];
            let id = calendar.to_text();
            // What this device read of it before, if it once sent it, is stale: its first reading starts afresh.
            tx.execute(
                r#"DELETE FROM "calendar_read" WHERE "calendar" = ?1"#,
                [&id],
            )?;
            tx.execute(
                r#"DELETE FROM "setting" WHERE "name" = ?1"#,
                [format!("{}{id}", crate::calendar::PASS)],
            )?;
            let saved = save_in(&tx, &who, Kind::Edit, writes, None, now)?;
            // Then its shown-as, once it sends it: only the sender's report counts, so the earlier sender's,
            // even if the same, no longer does.
            save_in(
                &tx,
                &who,
                Kind::Edit,
                vec![Write::set(
                    "calendar",
                    calendar.clone(),
                    [("shown_as", Value::text(shown.word()))],
                )],
                None,
                now,
            )?;
            if shown != ShownAs::Off {
                crate::calendar::restate(&tx, calendar, before, shown == ShownAs::BusyOnly, now)?;
                crate::calendar::restate_occurrences(
                    &tx,
                    calendar,
                    occurrences,
                    shown == ShownAs::BusyOnly,
                    now,
                )?;
            }
            saved
        };
        record_extras(&tx, opts, entry.as_ref().map(|e| &e.id), &ids)?;
        tx.commit()?;
        Ok(Saved {
            entry,
            ids,
            repeated: false,
        })
    }

    /// What one of this device's own calendars is shown as: its setting, else everything.
    pub fn shown_as(&self, key: &str) -> Result<ShownAs> {
        shown_as_of(&self.conn, &check_key(key)?)
    }

    /// Sets who a household calendar belongs to (or `None` for shared across the family).
    pub fn set_calendar_whose(
        &mut self,
        who: Who,
        calendar: &RowId,
        whose: Option<&RowId>,
        opts: &SaveOptions,
    ) -> Result<Saved> {
        if !calendar_there(&self.conn, calendar)? {
            return Err(CoreError::UnknownCalendar {
                calendar: calendar.to_text(),
            });
        }
        let value = whose.map_or(Value::Null, |e| Value::text(&e.to_text()));
        self.save_with(
            who,
            Kind::Edit,
            vec![Write::set("calendar", calendar.clone(), [("whose", value)])],
            opts,
        )
    }

    /// Sets what one of this device's own calendars is shown as (kept on this device), and, if it's a
    /// household calendar this device sends, reports it in the calendar's `shown_as` in an entry by `who`.
    /// Busy only stops titles and places being sent from the next reading on, and doesn't take back those
    /// already sent; off sends nothing and marks nothing gone. Returns the report's save, if one was made.
    pub fn set_shown_as(&mut self, who: Who, key: &str, shown: ShownAs) -> Result<Option<Saved>> {
        self.set_shown_as_with(who, key, shown, &SaveOptions::default())
    }

    /// The command form. Record the token even before the calendar's first reading,
    /// so a late retry cannot undo a more recent privacy choice.
    pub fn set_shown_as_with(
        &mut self,
        who: Who,
        key: &str,
        shown: ShownAs,
        opts: &SaveOptions,
    ) -> Result<Option<Saved>> {
        opts.check()?;
        let key = check_key(key)?;
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        if let Some(saved) = repeated_save(&tx, opts)? {
            return Ok(Some(saved));
        }
        set_setting(&tx, &format!("{SHOWN}{key}"), shown.word())?;
        let me = load_state(&tx)?.device.to_text();
        let mut saved = None;
        if let Some(calendar) =
            setting(&tx, &format!("{KEY_TO_ID}{key}"))?.and_then(|s| RowId::parse(&s).ok())
        {
            if calendar_there(&tx, &calendar)? && sends(&tx, &calendar, &me)? {
                let (entry, ids) = save_in(
                    &tx,
                    &who,
                    Kind::Edit,
                    vec![Write::set(
                        "calendar",
                        calendar,
                        [("shown_as", Value::text(shown.word()))],
                    )],
                    None,
                    now,
                )?;
                saved = Some(Saved {
                    entry,
                    ids,
                    repeated: false,
                });
            }
        }
        let entry = saved.as_ref().and_then(|s| s.entry.as_ref()).map(|e| &e.id);
        let ids = saved.as_ref().map_or(&[][..], |s| s.ids.as_slice());
        record_extras(&tx, opts, entry, ids)?;
        tx.commit()?;
        Ok(saved)
    }
}

impl Store {
    /// For each calendar this device read as its sender and another device now sends (it lost a take-over, or
    /// was taken over from): the events it made as that calendar's sender that no other device has made or
    /// taken on (they're on no calendar now) are marked gone from it, so they aren't shown twice when the
    /// sender reads them. What it read of the calendar is forgotten. Returns the entries made.
    pub fn withdraw_lost_calendars(&mut self) -> Result<Vec<homefellow_protocol::EntryId>> {
        use crate::calendar::{save_chunks, text_value};
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        let me = load_state(&tx)?.device.to_text();
        let read: Vec<String> = tx
            .prepare(r#"SELECT DISTINCT "calendar" FROM "calendar_read" ORDER BY "calendar""#)?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut entries = Vec::new();
        for c in read {
            let Ok(cal) = RowId::parse(&c) else { continue };
            let sender = opt_text(value_of(&tx, "calendar", &cal, "sent_by")?);
            if sender.is_none() || sender.as_deref() == Some(me.as_str()) {
                continue;
            }
            let actor = format!("calendar:{c}");
            let made: Vec<String> = tx
                .prepare(
                    r#"SELECT DISTINCT c."row" FROM "change" c JOIN "log" l ON l."id" = c."log" JOIN "entry_state" s ON s."log" = c."log"
                       WHERE c."table" = 'event' AND c."column" = 'gone' AND c."value" = 'false' AND l."device" = ?1 AND l."kind" = 'calendar'
                         AND l."actor" = ?2 AND s."state" = 'kept' AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")
                       ORDER BY c."row""#,
                )?
                .query_map(params![me, actor], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let mut writes = Vec::new();
            for row in made {
                let Ok(event) = RowId::parse(&row) else {
                    continue;
                };
                let others: bool = tx.query_row(
                    r#"SELECT EXISTS (SELECT 1 FROM "change" c JOIN "log" l ON l."id" = c."log" JOIN "entry_state" s ON s."log" = c."log"
                       WHERE c."table" = 'event' AND c."row" = ?1 AND c."column" = 'gone' AND c."value" = 'false' AND l."device" != ?2 AND s."state" = 'kept')"#,
                    params![row, me],
                    |r| r.get(0),
                )?;
                let on = text_value(value_of(&tx, "event", &event, "calendar")?);
                let status = text_value(value_of(&tx, "event", &event, "status")?);
                let there: bool = tx.query_row(
                    r#"SELECT EXISTS (SELECT 1 FROM "event" WHERE "id" = ?1)"#,
                    [&row],
                    |r| r.get(0),
                )?;
                if !others
                    && on.is_none()
                    && there
                    && status.as_deref() != Some("gone_from_its_calendar")
                {
                    writes.push(Write::set(
                        "event",
                        event,
                        [("status", Value::text("gone_from_its_calendar"))],
                    ));
                }
            }
            save_chunks(&tx, &Who::actor(&actor), writes, now, &mut entries)?;
            tx.execute(r#"DELETE FROM "calendar_read" WHERE "calendar" = ?1"#, [&c])?;
            tx.execute(
                r#"DELETE FROM "setting" WHERE "name" = ?1"#,
                [format!("{}{c}", crate::calendar::PASS)],
            )?;
        }
        tx.commit()?;
        Ok(entries)
    }
}

impl Device {
    /// The household's calendars as this device sees them (`Store::calendars`).
    pub fn calendars(&self) -> SyncResult<Vec<CalendarInfo>> {
        Ok(self.store().calendars()?)
    }

    /// Likely matches between household calendars and this device's own (`Store::likely_calendar_matches`).
    pub fn likely_calendar_matches(
        &self,
        local: &[LocalCalendar],
    ) -> SyncResult<Vec<CalendarMatch>> {
        Ok(self.store().likely_calendar_matches(local)?)
    }

    /// Records which of this device's own calendars a household calendar is (`Store::link_local_calendar`).
    pub fn link_local_calendar(&mut self, calendar: &RowId, key: &str) -> SyncResult<()> {
        Ok(self.store_mut().link_local_calendar(calendar, key)?)
    }

    /// Forgets that link (`Store::unlink_local_calendar`).
    pub fn unlink_local_calendar(&mut self, calendar: &RowId) -> SyncResult<()> {
        Ok(self.store_mut().unlink_local_calendar(calendar)?)
    }

    /// Takes over sending a calendar (`Store::take_over_calendar`); then `sync()` and read it.
    pub fn take_over_calendar(
        &mut self,
        who: Who,
        calendar: &RowId,
        key: &str,
        opts: &SaveOptions,
    ) -> SyncResult<Saved> {
        Ok(self
            .store_mut()
            .take_over_calendar(who, calendar, key, opts)?)
    }

    /// Sets who a household calendar belongs to (`Store::set_calendar_whose`).
    pub fn set_calendar_whose(
        &mut self,
        who: Who,
        calendar: &RowId,
        whose: Option<&RowId>,
        opts: &SaveOptions,
    ) -> SyncResult<Saved> {
        Ok(self
            .store_mut()
            .set_calendar_whose(who, calendar, whose, opts)?)
    }

    /// Sets what one of this device's calendars is shown as (`Store::set_shown_as`).
    pub fn set_shown_as(
        &mut self,
        who: Who,
        key: &str,
        shown: ShownAs,
    ) -> SyncResult<Option<Saved>> {
        Ok(self.store_mut().set_shown_as(who, key, shown)?)
    }
}
