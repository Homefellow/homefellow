//! Shared photo picks: a collection ("2026 holiday card picks", a year's holiday card, what a family screen shows;
//! `photos_collection`), the photos picked into it (`photos_pick`), and who likes each (`photos_vote`). Sam and Jo
//! each drop photos in from their own phones and like the ones they love, and the family picks the winners.
//!
//! **Phones are enough.** Every phone holds every live `file`, and the mailbox's room is shared by the whole
//! household, so a pick's photo is a small proof: at most [`PHOTO_PICK_MAX_BYTES`], and at most
//! [`MAX_PICKS_PER_COLLECTION`] picks in a collection. The original stays on the phone that picked it. A pick is
//! named by its reference (`ref_key`): `file:<id>` for a proof kept as a household file, or `<source>:<id>` for a
//! photo kept elsewhere (`immich:<asset>`, a home hub's library), which may carry a proof of its own. The same
//! photo picked on two phones is one pick, its id made from the collection and the reference.
//!
//! Removing a pick marks it gone, and in the same entry its proof `file` too when nothing else live still shows it
//! ([`file_is_referenced_elsewhere`]: another live pick in a live collection, or an entity's picture), so every
//! phone lets go of the proof (`Device::forget_gone_files`) and one Undo brings both back. Removing a collection
//! does the same for its picks' proofs; its picks and likes stay, as they were. A pick in a gone collection never
//! keeps a file. A pick whose proof another phone let go of at the same time shows no proof (`file` null) until
//! the photo is picked again with its bytes, which keeps the file once more.
//!
//! A person deleted as added by mistake never counts toward a like, even for one saved on a phone that hadn't heard
//! of the deletion yet; someone who left (moved out) still does.
//!
//! A grown-up's phone does everything. A child's adds photos, likes them as themselves, and reads every collection;
//! making, changing and removing collections, and removing a pick, are a grown-up's (`limits`, `ChildsDevice`). A
//! family screen changes nothing, and reads only the collections made for it (`kind` `frame`); any other is
//! `NotOnAScreen`.

use std::collections::{BTreeMap, BTreeSet};

use homefellow_protocol::{plain_name, Date, Kind, RowId, Value};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::edits::{
    field_value, refuse, short_text, text_within, Done, Field, Refusal, MAX_LONG_TEXT,
    MAX_SHORT_TEXT,
};
use crate::error::Result;
use crate::limits::Role;
use crate::save::{SaveOptions, Who, Write};
use crate::schema::made_from;
use crate::store::Store;

/// The largest proof a pick keeps as a household file: 1 MiB, about a 2048-pixel JPEG.
pub const PHOTO_PICK_MAX_BYTES: usize = 1024 * 1024;
/// The most photos picked into one collection that a phone adds.
pub const MAX_PICKS_PER_COLLECTION: usize = 60;
/// The longest reference, in bytes.
pub const MAX_REF_KEY: usize = 256;
/// The longest source word in a reference (`file`, `immich`), in bytes.
pub const MAX_SOURCE: usize = 32;
/// The source of a pick whose photo is a household file: `file:<id>`.
pub const FILE_SOURCE: &str = "file";
/// A collection's kind when none is given.
pub const DEFAULT_KIND: &str = "collection";
/// The kind a family screen shows.
pub const FRAME_KIND: &str = "frame";

/// A reference in its one form, as stored and as a pick's id is made from: `<source>:<id>`, the source a lower-case
/// word (`file`, `immich`) and the id without spaces. A `file:` reference names a household file by its id. `None`
/// for anything else.
pub fn ref_key(key: &str) -> Option<String> {
    let (source, rest) = key.trim().split_once(':')?;
    let source = source.to_ascii_lowercase();
    let word = source.len() <= MAX_SOURCE
        && source.starts_with(|c: char| c.is_ascii_lowercase())
        && source
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !word || rest.is_empty() || rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let rest = if source == FILE_SOURCE {
        RowId::parse(rest).ok()?.to_text()
    } else {
        Value::text(rest).as_text()?.to_owned()
    };
    let out = format!("{source}:{rest}");
    (out.len() <= MAX_REF_KEY).then_some(out)
}

/// The reference of a pick whose photo is this household file.
pub fn file_ref_key(file: &RowId) -> String {
    format!("{FILE_SOURCE}:{}", file.to_text())
}

/// The id of a collection's pick of a photo (reference in its one form).
pub fn pick_id(collection: &RowId, ref_key: &str) -> RowId {
    made_from("photos_pick", &[&collection.to_text(), ref_key])
}

/// The id of a person's vote for a pick.
pub fn vote_id(pick: &RowId, person: &RowId) -> RowId {
    made_from("photos_vote", &[&pick.to_text(), &person.to_text()])
}

/// A collection to make. Only the title is required; blank text is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPhotoCollection {
    /// "2026 holiday card picks".
    pub title: String,
    /// `collection` (the default), `holiday_card` or `frame` (what a family screen shows).
    #[serde(default)]
    pub kind: Option<String>,
    /// The year it's for, four digits.
    #[serde(default)]
    pub year: Option<String>,
    /// A note.
    #[serde(default)]
    pub note: Option<String>,
    /// Where its photos come from when not only the family's phones: a home hub's album.
    #[serde(default)]
    pub external_source: Option<String>,
}

/// The album an editor opened. A note edit can coexist with a new
/// title. Making the photos visible on a screen needs the same selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhotoReview {
    /// The collection the editor opened.
    pub id: RowId,
    /// Values before editing, including unrecognized kinds.
    pub before: NewPhotoCollection,
    /// The reviewed collection and photos, independent of likes.
    pub revision: String,
}

/// A change to a collection. In JSON a missing member keeps, `null` empties and a value sets; the title and kind
/// can't be emptied.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhotoCollectionChange {
    /// Its title.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub title: Field<String>,
    /// Its kind.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub kind: Field<String>,
    /// The year it's for.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub year: Field<String>,
    /// A note.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub note: Field<String>,
    /// Where its photos come from.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub external_source: Field<String>,
    /// Omitted by older clients.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub review: Option<PhotoReview>,
}

/// Which collections to list. Every filter given must hold; one left blank is no filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhotoCollectionsFilter {
    /// Only those of this kind.
    #[serde(default)]
    pub kind: Option<String>,
    /// Only those for this year.
    #[serde(default)]
    pub year: Option<String>,
}

/// A photo to pick into a collection: a household file already kept (`file`), a photo kept elsewhere (`ref_key`,
/// with `file` its proof if it has one), or, through `Device::add_photo_pick_file`, the proof's bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPhotoPick {
    /// Its reference: `immich:<asset>`; `file:<id>` is made from `file` when left out.
    #[serde(default)]
    pub ref_key: Option<String>,
    /// The household file that is its proof.
    #[serde(default)]
    pub file: Option<RowId>,
    /// A caption.
    #[serde(default)]
    pub caption: Option<String>,
    /// When it was taken: a day, a month or a year.
    #[serde(default)]
    pub taken_on: Option<Date>,
    /// The collection selected before fetching files or preparing proofs.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub destination: Option<String>,
}

/// A collection, as listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhotoCollection {
    /// Its id.
    pub id: RowId,
    /// Its title.
    pub title: String,
    /// `collection`, `holiday_card` or `frame` (or a word from a newer app, kept as it is).
    pub kind: String,
    /// The year it's for.
    pub year: Option<String>,
    /// A note.
    pub note: Option<String>,
    /// Where its photos come from, when not only the family's phones.
    pub external_source: Option<String>,
    /// How many photos are picked into it.
    pub pick_count: usize,
    /// How many likes its picks have, all told.
    pub vote_count: usize,
    /// The proof of its most liked pick, for a cover.
    pub cover: Option<RowId>,
    /// The intended album and audience, stable across additions to a batch.
    pub destination: String,
    /// The current details and selection, independent of likes.
    pub revision: String,
}

/// A photo picked into a collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhotoPick {
    /// Its id.
    pub id: RowId,
    /// Its reference: `file:<id>`, `immich:<asset>`.
    pub ref_key: String,
    /// Its reference's source: `file`, `immich`.
    pub source: String,
    /// The household file that is its proof, if it has one.
    pub file: Option<RowId>,
    /// A caption.
    pub caption: Option<String>,
    /// When it was taken.
    pub taken_on: Option<String>,
    /// How many people like it.
    pub votes: usize,
    /// Who likes it, by person.
    pub voters: Vec<RowId>,
    /// Who picked it, from the record.
    pub added_by: Option<RowId>,
    /// When it was picked, from the record.
    pub added_at: Option<String>,
}

/// A collection and its picks, the most liked first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhotoCollectionPage {
    /// The collection.
    pub collection: PhotoCollection,
    /// Its picks: the most liked first, then the first picked.
    pub picks: Vec<PhotoPick>,
}

/// What liking or unliking a pick did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoVoted {
    /// The save; its `id` is the pick.
    pub done: Done,
    /// Whether the person likes it now.
    pub voted: bool,
}

/// A collection's row, gone or not.
struct StoredCollection {
    id: RowId,
    title: Option<String>,
    kind: Option<String>,
    year: Option<String>,
    note: Option<String>,
    external_source: Option<String>,
    gone: bool,
}

/// A pick's row, gone or not.
struct StoredPick {
    id: RowId,
    ref_key: Option<String>,
    file: Option<RowId>,
    caption: Option<String>,
    taken_on: Option<String>,
    added_by: Option<RowId>,
    added_at: Option<String>,
    gone: bool,
}

fn parse_id(s: Option<String>) -> Option<RowId> {
    s.and_then(|s| RowId::parse(&s).ok())
}

fn nonblank(s: Option<String>) -> Option<String> {
    s.filter(|t| !t.trim().is_empty())
}

fn collections(conn: &Connection, id: Option<&RowId>) -> Result<Vec<StoredCollection>> {
    let mut stmt = conn.prepare_cached(
        r#"SELECT "id", "title", "kind", "year", "note", "external_source", "gone" FROM "photos_collection"
           WHERE ?1 IS NULL OR "id" = ?1 ORDER BY "id""#,
    )?;
    let rows = stmt.query_map([id.map(RowId::to_text)], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<i64>>(6)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, title, kind, year, note, external_source, gone) = row?;
        let Ok(id) = RowId::parse(&id) else { continue };
        out.push(StoredCollection {
            id,
            title: nonblank(title),
            kind: nonblank(kind),
            year: nonblank(year),
            note: nonblank(note),
            external_source: nonblank(external_source),
            gone: gone == Some(1),
        });
    }
    Ok(out)
}

/// Picks, gone ones too: a collection's, or one by id, with who picked each and when (the record's entry whose
/// `collection` stands, which never changes after the add).
fn picks(
    conn: &Connection,
    collection: Option<&RowId>,
    id: Option<&RowId>,
) -> Result<Vec<StoredPick>> {
    let mut stmt = conn.prepare_cached(
        r#"SELECT p."id", p."ref_key", p."file", p."caption", p."taken_on", p."gone", l."by", l."at"
           FROM "photos_pick" p
           LEFT JOIN "winner" w ON w."table" = 'photos_pick' AND w."row" = p."id" AND w."column" = 'collection'
           LEFT JOIN "log" l ON l."id" = w."log"
           WHERE (?1 IS NULL OR p."collection" = ?1) AND (?2 IS NULL OR p."id" = ?2)
           ORDER BY p."id""#,
    )?;
    let rows = stmt.query_map(
        [collection.map(RowId::to_text), id.map(RowId::to_text)],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
            ))
        },
    )?;
    let mut out = Vec::new();
    for row in rows {
        let (id, ref_key, file, caption, taken_on, gone, by, at) = row?;
        let Ok(id) = RowId::parse(&id) else { continue };
        out.push(StoredPick {
            id,
            ref_key: nonblank(ref_key),
            file: parse_id(file),
            caption: nonblank(caption),
            taken_on: nonblank(taken_on),
            added_by: parse_id(by),
            added_at: at,
            gone: gone == Some(1),
        });
    }
    Ok(out)
}

/// Each live pick's voters, by pick. A person deleted as added by mistake never counts, even for a like saved on a
/// phone that hadn't heard of the deletion (`deleting::is_deleted`); one who left still does.
fn live_votes(conn: &Connection) -> Result<BTreeMap<RowId, BTreeSet<RowId>>> {
    let mut stmt =
        conn.prepare_cached(r#"SELECT "pick", "person" FROM "photos_vote" WHERE "gone" IS NOT 1"#)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, Option<String>>(1)?,
        ))
    })?;
    let mut out: BTreeMap<RowId, BTreeSet<RowId>> = BTreeMap::new();
    let mut deleted: BTreeMap<RowId, bool> = BTreeMap::new();
    for row in rows {
        let (pick, person) = row?;
        let (Some(pick), Some(person)) = (parse_id(pick), parse_id(person)) else {
            continue;
        };
        let gone = match deleted.get(&person) {
            Some(d) => *d,
            None => {
                let d = crate::deleting::is_deleted(conn, &person)?;
                deleted.insert(person.clone(), d);
                d
            }
        };
        if !gone {
            out.entry(pick).or_default().insert(person);
        }
    }
    Ok(out)
}

/// Whether a household file's row is there and marked gone (one not yet arrived isn't).
fn file_gone(conn: &Connection, file: &RowId) -> Result<bool> {
    Ok(conn
        .query_row(
            r#"SELECT "gone" FROM "file" WHERE "id" = ?1"#,
            [file.to_text()],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten()
        == Some(1))
}

/// Whether a household file is still shown by something live besides the picks in `excluding_picks` and the entity
/// `excluding_entity`: a live pick in a collection that isn't gone (one whose collection hasn't arrived yet counts,
/// so a file is kept when in doubt), or an entity's picture (one that left still shows it on its page; one deleted
/// as added by mistake isn't in `entity` at all). The one rule for when a proof or a picture's `file` may go. The
/// `file` table's only reference column is `photos_pick.file`; `entity.picture` is text that may name a file.
pub(crate) fn file_is_referenced_elsewhere(
    conn: &Connection,
    file: &RowId,
    excluding_picks: &[RowId],
    excluding_entity: Option<&RowId>,
) -> Result<bool> {
    let mut stmt = conn.prepare_cached(
        r#"SELECT p."id" FROM "photos_pick" p LEFT JOIN "photos_collection" c ON c."id" = p."collection"
           WHERE p."file" = ?1 AND p."gone" IS NOT 1 AND c."gone" IS NOT 1"#,
    )?;
    let picks = stmt.query_map([file.to_text()], |r| r.get::<_, String>(0))?;
    for pick in picks {
        if !parse_id(Some(pick?)).is_some_and(|p| excluding_picks.contains(&p)) {
            return Ok(true);
        }
    }
    let pictured: bool = conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "entity" WHERE "picture" = ?1 AND (?2 IS NULL OR "id" != ?2))"#,
        rusqlite::params![file.to_text(), excluding_entity.map(RowId::to_text)],
        |r| r.get(0),
    )?;
    Ok(pictured)
}

/// A collection's live picks, the most liked first, then the first picked, then by id. A proof whose file is
/// gone (let go of at the same time on another phone) is shown as none.
fn live_picks(
    conn: &Connection,
    collection: &RowId,
    votes: &BTreeMap<RowId, BTreeSet<RowId>>,
) -> Result<Vec<PhotoPick>> {
    let mut live = Vec::new();
    for mut p in picks(conn, Some(collection), None)? {
        if p.gone {
            continue;
        }
        if let Some(f) = &p.file {
            if file_gone(conn, f)? {
                p.file = None;
            }
        }
        live.push(p);
    }
    let mut out: Vec<PhotoPick> = live
        .into_iter()
        .filter_map(|p| {
            let key = p.ref_key?;
            let voters: Vec<RowId> = votes
                .get(&p.id)
                .map(|v| v.iter().cloned().collect())
                .unwrap_or_default();
            Some(PhotoPick {
                source: key.split_once(':').map_or("", |(s, _)| s).to_owned(),
                ref_key: key,
                id: p.id,
                file: p.file,
                caption: p.caption,
                taken_on: p.taken_on,
                votes: voters.len(),
                voters,
                added_by: p.added_by,
                added_at: p.added_at,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.votes
            .cmp(&a.votes)
            .then_with(|| a.added_at.cmp(&b.added_at))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(out)
}

fn version(value: impl Serialize) -> Result<String> {
    let data = serde_json::to_vec(&value).map_err(homefellow_protocol::Error::from)?;
    Ok(hex::encode(Sha256::digest(data)))
}

impl StoredCollection {
    fn destination(&self) -> Result<String> {
        version((
            &self.id,
            self.title.as_deref().unwrap_or_default(),
            self.kind.as_deref().unwrap_or(DEFAULT_KIND),
            &self.year,
            &self.external_source,
        ))
    }
}

impl PhotoReview {
    fn check(&self, current: &PhotoCollection, values: &[(&str, Value)]) -> Result<()> {
        let was = &self.before;
        let kind = was.kind.as_deref().unwrap_or(DEFAULT_KIND);
        if current.id != self.id
            || (current.kind == FRAME_KIND) != (kind == FRAME_KIND)
            || self.revision.len() != 64
            || !self
                .revision
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return refuse(Refusal::RecordChanged);
        }
        for (column, next) in values {
            let value = next.as_text();
            let (shown, now) = match *column {
                "title" => (Some(was.title.as_str()), Some(current.title.as_str())),
                "kind" => (Some(kind), Some(current.kind.as_str())),
                "year" => (was.year.as_deref(), current.year.as_deref()),
                "note" => (was.note.as_deref(), current.note.as_deref()),
                "external_source" => (
                    was.external_source.as_deref(),
                    current.external_source.as_deref(),
                ),
                _ => return refuse(Refusal::RecordChanged),
            };
            // Never put photos or an album source the editor didn't see on a screen.
            let sharing = (*column == "kind" && value == Some(FRAME_KIND))
                || (*column == "external_source" && kind == FRAME_KIND);
            if (shown != now && value != now) || (sharing && self.revision != current.revision) {
                return refuse(Refusal::RecordChanged);
            }
        }
        Ok(())
    }
}

fn collection_of(s: StoredCollection, picks: &[PhotoPick]) -> Result<PhotoCollection> {
    let destination = s.destination()?;
    // Sorting by identity keeps a like (and the resulting reordering)
    // from invalidating a review. Don't read any more rows for this.
    let photos: BTreeMap<_, _> = picks
        .iter()
        .map(|p| (&p.id, (&p.file, &p.ref_key, &p.caption, &p.taken_on)))
        .collect();
    let revision = version((&destination, &s.note, photos))?;
    Ok(PhotoCollection {
        destination,
        revision,
        id: s.id,
        title: s.title.unwrap_or_default(),
        kind: s.kind.unwrap_or_else(|| DEFAULT_KIND.to_owned()),
        year: s.year,
        note: s.note,
        external_source: s.external_source,
        pick_count: picks.len(),
        vote_count: picks.iter().map(|p| p.votes).sum(),
        cover: picks.iter().find_map(|p| p.file.clone()),
    })
}

/// Refuses what only a grown-up's phone does: making, changing and removing collections, removing a pick.
fn check_grown_up(conn: &Connection) -> Result<()> {
    match crate::limits::role(conn)? {
        Role::GrownUp => Ok(()),
        Role::Child | Role::Node => refuse(Refusal::ChildsDevice),
        Role::Shared => refuse(Refusal::NotOnAScreen),
    }
}

/// Refuses what only a person's phone does, a grown-up's or a child's: picking a photo, liking one. A home hub
/// serves photos; it never picks them.
fn check_persons(conn: &Connection) -> Result<()> {
    match crate::limits::role(conn)? {
        Role::Shared => refuse(Refusal::NotOnAScreen),
        Role::Node => refuse(Refusal::ChildsDevice),
        Role::GrownUp | Role::Child => Ok(()),
    }
}

/// Optional text for a column: blank is empty.
fn optional(column: &'static str, s: &str, max: usize) -> Result<Value> {
    if s.trim().is_empty() {
        Ok(Value::Null)
    } else {
        text_within(column, s, max)
    }
}

/// A collection's year: blank is none; else four digits, 1900 to 2999 (`OutOfRange`).
fn year_value(s: &str) -> Result<Value> {
    if s.trim().is_empty() {
        return Ok(Value::Null);
    }
    match crate::contacts::card_year(s) {
        Some(y) => Ok(Value::text(&y)),
        None => refuse(Refusal::OutOfRange { field: "year" }),
    }
}

/// A collection's kind, as given (the door refuses a word not in the list with `UnknownWord`).
fn kind_value(s: &str) -> Result<Value> {
    let k = s.trim();
    if k.is_empty() {
        return refuse(Refusal::Blank { field: "kind" });
    }
    Ok(Value::text(k))
}

impl Store {
    /// The collections that aren't gone, the latest year first, then by title. On a family screen, only those made
    /// for it (`frame`).
    pub fn photo_collections(
        &self,
        filter: &PhotoCollectionsFilter,
    ) -> Result<Vec<PhotoCollection>> {
        // The layout can also be running on someone's tablet. As with private
        // lists, restrict the projection without changing the device's role.
        let shared = self.on_family_screen()?;
        let kind = filter
            .kind
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty());
        let year = match filter
            .year
            .as_deref()
            .map(str::trim)
            .filter(|y| !y.is_empty())
        {
            Some(y) => match crate::contacts::card_year(y) {
                Some(y) => Some(y),
                None => return refuse(Refusal::OutOfRange { field: "year" }),
            },
            None => None,
        };
        let votes = live_votes(&self.conn)?;
        let mut out = Vec::new();
        for s in collections(&self.conn, None)? {
            if s.gone || s.title.is_none() {
                continue;
            }
            let k = s.kind.as_deref().unwrap_or(DEFAULT_KIND);
            if (shared && k != FRAME_KIND)
                || kind.is_some_and(|w| w != k)
                || year.as_ref().is_some_and(|y| s.year.as_ref() != Some(y))
            {
                continue;
            }
            let picks = live_picks(&self.conn, &s.id, &votes)?;
            out.push(collection_of(s, &picks)?);
        }
        out.sort_by(|a, b| {
            b.year
                .cmp(&a.year)
                .then_with(|| plain_name(&a.title).cmp(&plain_name(&b.title)))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    /// One collection with its picks, the most liked first. `None` when it isn't there or is gone. On a family
    /// screen, one not made for it (`frame`) is `NotOnAScreen`.
    pub fn photo_collection(&self, id: &RowId) -> Result<Option<PhotoCollectionPage>> {
        let Some(s) = collections(&self.conn, Some(id))?
            .pop()
            .filter(|s| !s.gone && s.title.is_some())
        else {
            return Ok(None);
        };
        if self.on_family_screen()? && s.kind.as_deref().unwrap_or(DEFAULT_KIND) != FRAME_KIND {
            return refuse(Refusal::NotOnAScreen);
        }
        let picks = live_picks(&self.conn, &s.id, &live_votes(&self.conn)?)?;
        Ok(Some(PhotoCollectionPage {
            collection: collection_of(s, &picks)?,
            picks,
        }))
    }

    /// A collection that's there and not gone, or `Refused(NotThere)`.
    fn need_collection(&self, id: &RowId) -> Result<StoredCollection> {
        match collections(&self.conn, Some(id))?.pop() {
            Some(s) if !s.gone => Ok(s),
            _ => refuse(Refusal::NotThere {
                table: "photos_collection",
                id: id.to_text(),
            }),
        }
    }

    /// A household file a pick may show as its proof: there, not gone (`NotThere`), and no larger than a proof may
    /// be (`TooLong`, field `file`) — a person's full-size picture isn't one.
    fn need_proof(&self, file: &RowId) -> Result<()> {
        let size: Option<(Option<i64>, Option<i64>)> = self
            .conn
            .query_row(
                r#"SELECT "size", "gone" FROM "file" WHERE "id" = ?1"#,
                [file.to_text()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match size {
            Some((_, Some(1))) | None => refuse(Refusal::NotThere {
                table: "file",
                id: file.to_text(),
            }),
            Some((Some(n), _)) if usize::try_from(n).is_ok_and(|n| n <= PHOTO_PICK_MAX_BYTES) => {
                Ok(())
            }
            Some(_) => refuse(Refusal::TooLong {
                field: "file",
                max: PHOTO_PICK_MAX_BYTES,
            }),
        }
    }

    /// Makes a collection. A grown-up's.
    pub fn add_photo_collection(
        &mut self,
        by: &RowId,
        new: &NewPhotoCollection,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            let id = saved.ids.first().cloned().unwrap_or_else(RowId::random);
            return Ok(Done::from_saved(id, &saved));
        }
        check_grown_up(&self.conn)?;
        let kind = match new.kind.as_deref().filter(|k| !k.trim().is_empty()) {
            Some(k) => kind_value(k)?,
            None => Value::text(DEFAULT_KIND),
        };
        let mut values = vec![("title", short_text("title", &new.title)?), ("kind", kind)];
        let more = [
            ("year", new.year.as_deref().map(year_value).transpose()?),
            (
                "note",
                new.note
                    .as_deref()
                    .map(|s| optional("note", s, MAX_LONG_TEXT))
                    .transpose()?,
            ),
            (
                "external_source",
                new.external_source
                    .as_deref()
                    .map(|s| optional("external_source", s, MAX_SHORT_TEXT))
                    .transpose()?,
            ),
        ];
        values.extend(
            more.into_iter()
                .filter_map(|(c, v)| v.filter(|v| !v.is_null()).map(|v| (c, v))),
        );
        let id = RowId::random();
        let saved = self.save_with(
            Who::person(by.clone()),
            Kind::Add,
            vec![Write::add_with_id("photos_collection", id.clone(), values)],
            opts,
        )?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Changes a collection. Only what changed is saved; the title and kind can't be emptied. A grown-up's.
    pub fn change_photo_collection(
        &mut self,
        by: &RowId,
        id: &RowId,
        change: &PhotoCollectionChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if change.review.is_some() && self.conn.is_autocommit() {
            return crate::edit_group(self, |s| s.change_photo_collection(by, id, change, opts));
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        check_grown_up(&self.conn)?;
        let album = self.need_collection(id)?;
        let mut values: Vec<(&str, Value)> = Vec::new();
        match &change.title {
            Field::Keep => {}
            Field::Clear => return refuse(Refusal::Blank { field: "title" }),
            Field::Set(s) => values.push(("title", short_text("title", s)?)),
        }
        match &change.kind {
            Field::Keep => {}
            Field::Clear => return refuse(Refusal::Blank { field: "kind" }),
            Field::Set(s) => values.push(("kind", kind_value(s)?)),
        }
        if let Some(v) = field_value(&change.year, |s| year_value(s))? {
            values.push(("year", v));
        }
        if let Some(v) = field_value(&change.note, |s| optional("note", s, MAX_LONG_TEXT))? {
            values.push(("note", v));
        }
        if let Some(v) = field_value(&change.external_source, |s| {
            optional("external_source", s, MAX_SHORT_TEXT)
        })? {
            values.push(("external_source", v));
        }
        if let Some(review) = &change.review {
            let picks = live_picks(&self.conn, id, &BTreeMap::new())?;
            review.check(&collection_of(album, &picks)?, &values)?;
        }
        if values.is_empty() {
            return self.unchanged(id.clone(), opts);
        }
        let saved = self.save_with(
            Who::person(by.clone()),
            Kind::Edit,
            vec![Write::set("photos_collection", id.clone(), values)],
            opts,
        )?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Marks a collection gone, and in the same entry each of its picks' proof files that nothing else live shows
    /// ([`file_is_referenced_elsewhere`]). Its picks and their likes stay, so one Undo brings it all back. A
    /// grown-up's.
    pub fn remove_photo_collection(
        &mut self,
        by: &RowId,
        id: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.remove_photo_collection_if_current(by, id, None, opts)
    }

    /// A removal confirmed for a specific collection and its photos.
    pub fn remove_photo_collection_if_current(
        &mut self,
        by: &RowId,
        id: &RowId,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if revision.is_some() && self.conn.is_autocommit() {
            return crate::edit_group(self, |s| {
                s.remove_photo_collection_if_current(by, id, revision, opts)
            });
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        check_grown_up(&self.conn)?;
        if let Some(seen) = revision {
            let album = self.need_collection(id)?;
            let picks = live_picks(&self.conn, id, &BTreeMap::new())?;
            if collection_of(album, &picks)?.revision != seen {
                return refuse(Refusal::RecordChanged);
            }
        } else if collections(&self.conn, Some(id))?.is_empty() {
            return refuse(Refusal::NotThere {
                table: "photos_collection",
                id: id.to_text(),
            });
        }
        let its = picks(&self.conn, Some(id), None)?;
        let its_ids: Vec<RowId> = its.iter().map(|p| p.id.clone()).collect();
        let files: BTreeSet<RowId> = its.into_iter().filter_map(|p| p.file).collect();
        let mut writes = vec![Write::gone("photos_collection", id.clone())];
        for f in files {
            if self.live("file", &f)?
                && !file_is_referenced_elsewhere(&self.conn, &f, &its_ids, None)?
            {
                writes.push(Write::gone("file", f));
            }
        }
        let saved = self.save_with(Who::person(by.clone()), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// What picking a photo into a collection writes: the pick's id, and its write, or none when it's picked
    /// already. `proof` is a proof's file id and size given as bytes (`Device::add_photo_pick_file`), not yet
    /// kept. Refuses a collection that isn't there, a proof larger than [`PHOTO_PICK_MAX_BYTES`] (`TooLong`), a
    /// collection holding [`MAX_PICKS_PER_COLLECTION`] picks already (`TooMany`), and a reference that isn't one.
    pub(crate) fn plan_photo_pick(
        &self,
        collection: &RowId,
        new: &NewPhotoPick,
        proof: Option<(&RowId, usize)>,
    ) -> Result<(RowId, Option<Write>)> {
        check_persons(&self.conn)?;
        let album = self.need_collection(collection)?;
        if let Some(target) = &new.destination {
            if album.destination()? != *target {
                return refuse(Refusal::RecordChanged);
            }
        }
        let bad = |why: &str| {
            refuse(Refusal::Unreadable {
                why: why.to_owned(),
            })
        };
        let given = new.ref_key.as_deref().filter(|k| !k.trim().is_empty());
        let key = match (given, proof, &new.file) {
            (Some(k), _, _) => match ref_key(k) {
                Some(k) => k,
                None => return bad("ref_key is <source>:<id>, the source a lower-case word"),
            },
            (None, Some((f, _)), _) | (None, None, Some(f)) => file_ref_key(f),
            (None, None, None) => return refuse(Refusal::Blank { field: "file" }),
        };
        let (source, rest) = key.split_once(':').unwrap_or_default();
        let file = match (proof, &new.file) {
            (Some((f, _)), Some(g)) if f != g => {
                return bad("file isn't the photo given");
            }
            (Some((f, size)), _) => {
                if size > PHOTO_PICK_MAX_BYTES {
                    return refuse(Refusal::TooLong {
                        field: "file",
                        max: PHOTO_PICK_MAX_BYTES,
                    });
                }
                Some(f.clone())
            }
            (None, Some(f)) => {
                self.need_proof(f)?;
                Some(f.clone())
            }
            (None, None) if source == FILE_SOURCE => {
                let Ok(f) = RowId::parse(rest) else {
                    return bad("a file: reference names a file by its id");
                };
                self.need_proof(&f)?;
                Some(f)
            }
            (None, None) => None,
        };
        if source == FILE_SOURCE && file.as_ref().map(RowId::to_text).as_deref() != Some(rest) {
            return bad("a file: reference names its own file");
        }
        let caption = new
            .caption
            .as_deref()
            .map(|s| optional("caption", s, MAX_SHORT_TEXT))
            .transpose()?
            .filter(|v| !v.is_null());
        let taken_on = new.taken_on.as_ref().map(Value::from);
        let id = pick_id(collection, &key);
        let existing = picks(&self.conn, None, Some(&id))?.pop();
        if existing.as_ref().is_some_and(|p| !p.gone) {
            // Picked already, here or on another phone: one pick, as it stands.
            return Ok((id, None));
        }
        let live: i64 = self.conn.query_row(
            r#"SELECT COUNT(*) FROM "photos_pick" WHERE "collection" = ?1 AND "gone" IS NOT 1"#,
            [collection.to_text()],
            |r| r.get(0),
        )?;
        if usize::try_from(live).unwrap_or(usize::MAX) >= MAX_PICKS_PER_COLLECTION {
            return refuse(Refusal::TooMany {
                what: "picks",
                max: MAX_PICKS_PER_COLLECTION,
            });
        }
        let write = match existing {
            // Removed before: brought back, with what's given now.
            Some(p) => {
                let mut values: Vec<(&str, Value)> = vec![("gone", false.into())];
                match (file, &p.file) {
                    (Some(f), old) if old.as_ref() != Some(&f) => {
                        values.push(("file", Value::from(&f)));
                    }
                    // Its old proof was let go of when it was taken out, and none is given now: none kept.
                    (None, Some(old)) if file_gone(&self.conn, old)? => {
                        values.push(("file", Value::Null));
                    }
                    _ => {}
                }
                values.extend(caption.map(|v| ("caption", v)));
                values.extend(taken_on.map(|v| ("taken_on", v)));
                Write::set("photos_pick", id.clone(), values)
            }
            None => {
                let mut values = vec![
                    ("collection", Value::from(collection)),
                    ("ref_key", Value::text(&key)),
                ];
                values.extend(file.map(|f| ("file", Value::from(&f))));
                values.extend(caption.map(|v| ("caption", v)));
                values.extend(taken_on.map(|v| ("taken_on", v)));
                Write::add("photos_pick", values)
            }
        };
        Ok((id, Some(write)))
    }

    /// Picks a photo into a collection: a household file already kept (its proof), or a photo kept elsewhere
    /// (`ref_key`, with or without a proof). The same photo picked again, here or on another phone, is the same
    /// pick. A proof's bytes go through `Device::add_photo_pick_file`. A grown-up's or a child's.
    pub fn add_photo_pick(
        &mut self,
        by: &RowId,
        collection: &RowId,
        new: &NewPhotoPick,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            // The pick's id is made from its parts, whether the first save added it or brought it back.
            let key = match (
                new.ref_key.as_deref().filter(|k| !k.trim().is_empty()),
                &new.file,
            ) {
                (Some(k), _) => ref_key(k),
                (None, Some(f)) => Some(file_ref_key(f)),
                (None, None) => None,
            };
            let id = key
                .map(|k| pick_id(collection, &k))
                .or_else(|| saved.ids.first().cloned())
                .unwrap_or_else(RowId::random);
            return Ok(Done::from_saved(id, &saved));
        }
        let (id, write) = self.plan_photo_pick(collection, new, None)?;
        let Some(write) = write else {
            return self.unchanged(id, opts);
        };
        let saved = self.save_with(Who::person(by.clone()), Kind::Add, vec![write], opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Takes a photo out of its collection: the pick is marked gone, and in the same entry its proof file too
    /// unless something else live still shows it ([`file_is_referenced_elsewhere`]: another live pick in a live
    /// collection, or an entity's picture), so every phone lets go of it and one Undo brings both back. A
    /// grown-up's.
    pub fn remove_photo_pick(
        &mut self,
        by: &RowId,
        pick: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(pick.clone(), &saved));
        }
        check_grown_up(&self.conn)?;
        let Some(stored) = picks(&self.conn, None, Some(pick))?.pop() else {
            return refuse(Refusal::NotThere {
                table: "photos_pick",
                id: pick.to_text(),
            });
        };
        let mut writes = vec![Write::gone("photos_pick", pick.clone())];
        if let Some(f) = stored.file {
            if self.live("file", &f)?
                && !file_is_referenced_elsewhere(&self.conn, &f, std::slice::from_ref(pick), None)?
            {
                writes.push(Write::gone("file", f));
            }
        }
        let saved = self.save_with(Who::person(by.clone()), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(pick.clone(), &saved))
    }

    /// Likes a pick as `by`, or stops liking it: `on` says which, or, left out, the other of how it stands. Each
    /// person's like is its own row, so two people liking at once both count. A grown-up's or a child's (as
    /// themselves).
    pub fn toggle_photo_vote(
        &mut self,
        by: &RowId,
        pick: &RowId,
        on: Option<bool>,
        opts: &SaveOptions,
    ) -> Result<PhotoVoted> {
        let id = vote_id(pick, by);
        let standing = |s: &Store| -> Result<Option<bool>> {
            Ok(s.conn
                .query_row(
                    r#"SELECT "gone" FROM "photos_vote" WHERE "id" = ?1"#,
                    [id.to_text()],
                    |r| r.get::<_, Option<i64>>(0),
                )
                .optional()?
                .map(|gone| gone != Some(1)))
        };
        if let Some(saved) = self.repeated(opts)? {
            return Ok(PhotoVoted {
                done: Done::from_saved(pick.clone(), &saved),
                voted: standing(self)?.unwrap_or(false),
            });
        }
        check_persons(&self.conn)?;
        if !picks(&self.conn, None, Some(pick))?.iter().any(|p| !p.gone) {
            return refuse(Refusal::NotThere {
                table: "photos_pick",
                id: pick.to_text(),
            });
        }
        let now = standing(self)?;
        let voted = now.unwrap_or(false);
        let want = on.unwrap_or(!voted);
        if want == voted {
            return Ok(PhotoVoted {
                done: self.unchanged(pick.clone(), opts)?,
                voted,
            });
        }
        let (kind, write) = match (want, now) {
            (true, None) => (
                Kind::Add,
                Write::add(
                    "photos_vote",
                    [("pick", Value::from(pick)), ("person", Value::from(by))],
                ),
            ),
            (true, Some(_)) => (
                Kind::Edit,
                Write::set("photos_vote", id, [("gone", false.into())]),
            ),
            (false, _) => (Kind::Edit, Write::gone("photos_vote", id)),
        };
        let saved = self.save_with(Who::person(by.clone()), kind, vec![write], opts)?;
        Ok(PhotoVoted {
            done: Done::from_saved(pick.clone(), &saved),
            voted: want,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_have_one_form() {
        let f = RowId::from_bytes([0xab; 16]);
        assert_eq!(
            ref_key(&format!(" FILE:{} ", f.to_text())),
            Some(file_ref_key(&f))
        );
        assert_eq!(ref_key("immich:3f2a-91"), Some("immich:3f2a-91".into()));
        assert_eq!(ref_key("Immich:Asset/7"), Some("immich:Asset/7".into()));
        assert_eq!(ref_key("home_hub2:x"), Some("home_hub2:x".into()));
        for bad in [
            "",
            "immich",
            "immich:",
            ":abc",
            "2hub:x",
            "im mich:x",
            "immich:a b",
            "immich:a\u{7}",
            "file:not-an-id",
            "ïmmich:x",
        ] {
            assert_eq!(ref_key(bad), None, "{bad:?}");
        }
        assert_eq!(
            ref_key(&format!("immich:{}", "x".repeat(MAX_REF_KEY))),
            None
        );
        assert_eq!(ref_key(&format!("{}:x", "s".repeat(MAX_SOURCE + 1))), None);
    }

    #[test]
    fn a_pick_and_a_vote_are_made_from_their_parts() {
        let c = RowId::from_bytes([1; 16]);
        let p = pick_id(&c, "immich:7");
        assert_eq!(p, pick_id(&c, "immich:7"));
        assert_ne!(p, pick_id(&c, "immich:8"));
        assert_ne!(p, pick_id(&RowId::from_bytes([2; 16]), "immich:7"));
        let sam = RowId::from_bytes([3; 16]);
        assert_ne!(vote_id(&p, &sam), vote_id(&p, &RowId::from_bytes([4; 16])));
    }
}
