//! The family address book: one row per household or mailing unit (`contacts_household`: "The Miller Family",
//! "Alex & Priya Miller"), never needing a person in Home; its tags (`contacts_tag`, one row per tag, so tags
//! added on two phones at once both stand); and holiday cards year by year (`contacts_card_year`: on that year's
//! list, sent, received). Reading and writing it as CSV is `contacts_csv`.
//!
//! A grown-up's phone reads and changes it; a child's reads it and changes nothing (`limits`, `ChildsDevice`); a
//! family screen neither reads nor changes it, so mailing addresses stay off the wall (`NotOnAScreen`). Every
//! change goes through the one door with the person who made it.

use std::collections::{BTreeMap, BTreeSet};

use homefellow_protocol::{plain_name, FullDate, Kind, RowId, Value};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::edits::{
    field_value, refuse, short_text, text_within, Done, Field, Refusal, MAX_LONG_TEXT,
    MAX_SHORT_TEXT,
};
use crate::error::Result;
use crate::limits::Role;
use crate::save::{SaveOptions, Who, Write};
use crate::schema::made_from;
use crate::store::Store;

/// The longest tag, in bytes of its canonical form.
pub const MAX_TAG: usize = 64;
/// The most tags one household has, or one save sets.
pub const MAX_TAGS: usize = 32;
/// The first year a card can be tracked for.
pub const FIRST_YEAR: u32 = 1900;
/// The last year a card can be tracked for.
pub const LAST_YEAR: u32 = 2999;
/// The address lines a card needs: without them a household is flagged as missing its address.
pub const ADDRESS_NEEDS: [&str; 3] = ["street1", "city", "postal_code"];

/// A household's text columns, in schema order: everything but `person`, `verified_on` and `gone`.
pub(crate) const TEXTS: [&str; 12] = [
    "label",
    "greeting",
    "members",
    "street1",
    "street2",
    "city",
    "region",
    "postal_code",
    "country",
    "phone",
    "email",
    "notes",
];

/// The longest a household's text column may be: notes are long, everything else short.
pub(crate) fn limit(column: &str) -> usize {
    if column == "notes" {
        MAX_LONG_TEXT
    } else {
        MAX_SHORT_TEXT
    }
}

/// A tag in its canonical form: its plain form (trimmed, NFKC, lower case), each run of spaces or of the
/// separators a CSV cell lists tags with (`,`, `;`, `|`) one `_`. `None` when nothing is left or it's longer than
/// `MAX_TAG`. "Holiday cards" and "holiday_cards" are one tag.
pub fn canonical_tag(tag: &str) -> Option<String> {
    let plain = plain_name(tag);
    let mut out = String::with_capacity(plain.len());
    let mut gap = false;
    for ch in plain.chars() {
        if ch.is_whitespace() || matches!(ch, ',' | ';' | '|' | '_') {
            gap = true;
        } else {
            if gap && !out.is_empty() {
                out.push('_');
            }
            gap = false;
            out.push(ch);
        }
    }
    let out = Value::text(&out).as_text()?.to_owned();
    (!out.is_empty() && out.len() <= MAX_TAG).then_some(out)
}

/// A card year as stored: four digits, `FIRST_YEAR` to `LAST_YEAR`. `None` for anything else.
pub fn card_year(year: &str) -> Option<String> {
    let y = year.trim();
    (y.len() == 4
        && y.bytes().all(|b| b.is_ascii_digit())
        && y.parse::<u32>()
            .is_ok_and(|n| (FIRST_YEAR..=LAST_YEAR).contains(&n)))
    .then(|| y.to_owned())
}

/// A postal code as compared and as an imported row's id is made from: its letters and digits, upper case.
/// "60614-1234" and "606141234" are one; "sw1a 1aa" and "SW1A1AA" are one.
pub fn normalized_postal(postal: &str) -> String {
    postal
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect()
}

/// The id a CSV import gives a household it adds: made from the label's plain form and the normalized postal
/// code, so two phones importing the same file make the same rows. A household added by hand has a random id.
pub fn import_id(label: &str, postal: &str) -> RowId {
    made_from(
        "contacts_household",
        &[&plain_name(label), &normalized_postal(postal)],
    )
}

/// The id of a household's tag (canonical form).
pub fn tag_id(household: &RowId, tag: &str) -> RowId {
    made_from("contacts_tag", &[&household.to_text(), tag])
}

/// The id of a household's card year (four digits).
pub fn card_year_id(household: &RowId, year: &str) -> RowId {
    made_from("contacts_card_year", &[&household.to_text(), year])
}

/// A household to add. Only the label is required; blank text is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewContact {
    /// The name on the envelope: "The Miller Family", "Alex & Priya Miller".
    pub label: String,
    /// How a card greets them: "Alex & Priya".
    #[serde(default)]
    pub greeting: Option<String>,
    /// Who's in it, as words: "Alex, Priya, Leo, Maya".
    #[serde(default)]
    pub members: Option<String>,
    /// A person in Home it's for, when there is one: Grandma Rose.
    #[serde(default)]
    pub person: Option<RowId>,
    /// The first address line.
    #[serde(default)]
    pub street1: Option<String>,
    /// The second address line: an apartment, a suite.
    #[serde(default)]
    pub street2: Option<String>,
    /// The city or town.
    #[serde(default)]
    pub city: Option<String>,
    /// The state, province or region.
    #[serde(default)]
    pub region: Option<String>,
    /// The postal or ZIP code.
    #[serde(default)]
    pub postal_code: Option<String>,
    /// The country; none is the household's own.
    #[serde(default)]
    pub country: Option<String>,
    /// A phone number.
    #[serde(default)]
    pub phone: Option<String>,
    /// An email address.
    #[serde(default)]
    pub email: Option<String>,
    /// Notes.
    #[serde(default)]
    pub notes: Option<String>,
    /// When the mailing address was last confirmed.
    #[serde(default)]
    pub verified_on: Option<FullDate>,
    /// Its tags, in the same entry: "holiday_cards", "family".
    #[serde(default)]
    pub tags: Vec<String>,
}

impl NewContact {
    fn text(&self, column: &str) -> Option<&str> {
        match column {
            "label" => Some(self.label.as_str()),
            "greeting" => self.greeting.as_deref(),
            "members" => self.members.as_deref(),
            "street1" => self.street1.as_deref(),
            "street2" => self.street2.as_deref(),
            "city" => self.city.as_deref(),
            "region" => self.region.as_deref(),
            "postal_code" => self.postal_code.as_deref(),
            "country" => self.country.as_deref(),
            "phone" => self.phone.as_deref(),
            "email" => self.email.as_deref(),
            "notes" => self.notes.as_deref(),
            _ => None,
        }
    }
}

/// The row the editor opened and the selection it now shows. Kept inside
/// the strict change object so an older reader refuses the entire action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactReview {
    /// The row the snapshot belongs to.
    pub id: RowId,
    /// Its original details, including the tags that could be deselected.
    pub before: NewContact,
    /// The tags still selected and those added in this editor.
    pub tags: Vec<String>,
}

/// A change to a household. In JSON a missing member keeps, `null` empties and a value sets; the label can't be
/// emptied.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactChange {
    /// The name on the envelope.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub label: Field<String>,
    /// How a card greets them.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub greeting: Field<String>,
    /// Who's in it.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub members: Field<String>,
    /// The person in Home it's for.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub person: Field<RowId>,
    /// The first address line.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub street1: Field<String>,
    /// The second address line.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub street2: Field<String>,
    /// The city or town.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub city: Field<String>,
    /// The state, province or region.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub region: Field<String>,
    /// The postal or ZIP code.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub postal_code: Field<String>,
    /// The country.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub country: Field<String>,
    /// A phone number.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub phone: Field<String>,
    /// An email address.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub email: Field<String>,
    /// Notes.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub notes: Field<String>,
    /// When the mailing address was last confirmed.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub verified_on: Field<FullDate>,
    /// A single reviewed change to the address and tags. Missing on V1 patches.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub review: Option<ContactReview>,
}

impl ContactChange {
    fn text(&self, column: &str) -> &Field<String> {
        match column {
            "label" => &self.label,
            "greeting" => &self.greeting,
            "members" => &self.members,
            "street1" => &self.street1,
            "street2" => &self.street2,
            "city" => &self.city,
            "region" => &self.region,
            "postal_code" => &self.postal_code,
            "country" => &self.country,
            "phone" => &self.phone,
            "email" => &self.email,
            "notes" => &self.notes,
            _ => &Field::Keep,
        }
    }
}

/// A change to one year's card. A missing member keeps, `null` empties and a value sets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardYearChange {
    /// On that year's card list.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub include: Field<bool>,
    /// When ours was sent.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub sent_on: Field<FullDate>,
    /// When theirs arrived.
    #[serde(default, skip_serializing_if = "Field::is_keep")]
    pub received_on: Field<FullDate>,
}

/// Which households to list. Every filter given must hold; one left blank is no filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactsFilter {
    /// Words found in the label, greeting, members, address, phone or email, in their plain form.
    #[serde(default)]
    pub query: Option<String>,
    /// Only those with this tag.
    #[serde(default)]
    pub tag: Option<String>,
    /// Only those on this year's card list; each then carries that year's card.
    #[serde(default)]
    pub year: Option<String>,
    /// Only those missing a street, city or postal code.
    #[serde(default)]
    pub missing_address_only: bool,
    /// Each carries this year's card, if it has one, without filtering.
    #[serde(default)]
    pub include_card_year: Option<String>,
}

/// One year's card for a household.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CardYear {
    /// `2026`.
    pub year: String,
    /// On that year's card list.
    pub include: bool,
    /// When ours was sent; none is not yet.
    pub sent_on: Option<String>,
    /// When theirs arrived; none is not (yet).
    pub received_on: Option<String>,
}

/// A household in the address book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Contact {
    /// Its id.
    pub id: RowId,
    /// The name on the envelope.
    pub label: String,
    /// How a card greets them.
    pub greeting: Option<String>,
    /// Who's in it.
    pub members: Option<String>,
    /// The person in Home it's for.
    pub person: Option<RowId>,
    /// The first address line.
    pub street1: Option<String>,
    /// The second address line.
    pub street2: Option<String>,
    /// The city or town.
    pub city: Option<String>,
    /// The state, province or region.
    pub region: Option<String>,
    /// The postal or ZIP code.
    pub postal_code: Option<String>,
    /// The country; none is the household's own.
    pub country: Option<String>,
    /// A phone number.
    pub phone: Option<String>,
    /// An email address.
    pub email: Option<String>,
    /// Notes.
    pub notes: Option<String>,
    /// When the mailing address was last confirmed.
    pub verified_on: Option<String>,
    /// Its tags, in order.
    pub tags: Vec<String>,
    /// The address lines a card needs that are empty, of `street1`, `city` and `postal_code`.
    pub missing_address: Vec<&'static str>,
    /// In a list asked for a year: that year's card, if it has one.
    pub card_year: Option<CardYear>,
    /// From `contact_get`: every year's card, the latest first. Empty in a list.
    pub card_years: Vec<CardYear>,
}

/// A household's row as stored, gone or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stored {
    pub id: RowId,
    /// Its text columns that aren't empty.
    pub texts: BTreeMap<&'static str, String>,
    pub person: Option<RowId>,
    pub verified_on: Option<String>,
    pub gone: bool,
}

impl ContactReview {
    /// Compare only touched columns, after the usual normalization. If a
    /// second editor chose the same value, it already belongs to that author.
    fn check(&self, current: &Stored, values: &[(&str, Value)]) -> Result<()> {
        if current.id != self.id {
            return refuse(Refusal::RecordChanged);
        }
        for (column, next) in values {
            let agrees =
                |shown: Option<&str>, now: Option<&str>| shown == now || now == next.as_text();
            let matches = match *column {
                "person" => agrees(
                    self.before.person.as_ref().map(RowId::to_text).as_deref(),
                    current.person.as_ref().map(RowId::to_text).as_deref(),
                ),
                "verified_on" => agrees(
                    self.before
                        .verified_on
                        .as_ref()
                        .map(FullDate::to_text)
                        .as_deref(),
                    current.verified_on.as_deref(),
                ),
                _ => agrees(self.before.text(column), current.text(column)),
            };
            if !matches {
                return refuse(Refusal::RecordChanged);
            }
        }
        Ok(())
    }
}

impl Stored {
    pub fn text(&self, column: &str) -> Option<&str> {
        self.texts.get(column).map(String::as_str)
    }

    /// The label's plain form and the normalized postal code, by which an import matches a row added by hand.
    pub fn key(&self) -> (String, String) {
        (
            plain_name(self.text("label").unwrap_or_default()),
            normalized_postal(self.text("postal_code").unwrap_or_default()),
        )
    }
}

/// A tag or card-year row as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub household: RowId,
    pub value: String,
    pub gone: bool,
}

/// The address lines a card needs that these texts lack.
pub(crate) fn missing_address(text: impl Fn(&str) -> Option<String>) -> Vec<&'static str> {
    ADDRESS_NEEDS
        .into_iter()
        .filter(|c| text(c).is_none_or(|t| t.trim().is_empty()))
        .collect()
}

/// Every household's row, gone ones too, in id order.
pub(crate) fn households(conn: &Connection) -> Result<Vec<Stored>> {
    households_where(conn, None)
}

/// One household's row, gone or not.
pub(crate) fn household(conn: &Connection, id: &RowId) -> Result<Option<Stored>> {
    Ok(households_where(conn, Some(id))?.pop())
}

/// Households' rows. A `person` deleted as added by mistake reads as none, a contact of its own, even when the link
/// was saved on a phone that hadn't heard of the deletion (`deleting::is_deleted`). A person who left is still in
/// Home, and still linked.
fn households_where(conn: &Connection, id: Option<&RowId>) -> Result<Vec<Stored>> {
    let columns: Vec<String> = TEXTS.iter().map(|c| format!("\"{c}\"")).collect();
    let sql = format!(
        r#"SELECT "id", "person", "verified_on", "gone", {} FROM "contacts_household" WHERE ?1 IS NULL OR "id" = ?1 ORDER BY "id""#,
        columns.join(", ")
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([id.map(RowId::to_text)], |r| {
        let mut texts = BTreeMap::new();
        for (i, c) in TEXTS.iter().enumerate() {
            if let Some(t) = r.get::<_, Option<String>>(4 + i)? {
                if !t.is_empty() {
                    texts.insert(*c, t);
                }
            }
        }
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<i64>>(3)?,
            texts,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, person, verified_on, gone, texts) = row?;
        let Ok(id) = RowId::parse(&id) else { continue };
        let person = match person.and_then(|p| RowId::parse(&p).ok()) {
            Some(p) if !crate::deleting::is_deleted(conn, &p)? => Some(p),
            _ => None,
        };
        out.push(Stored {
            id,
            texts,
            person,
            verified_on,
            gone: gone == Some(1),
        });
    }
    Ok(out)
}

/// Every row of `contacts_tag` (`tag`) or `contacts_card_year` (`year`), gone ones too, by id.
pub(crate) fn parts(conn: &Connection, table: &str, part: &str) -> Result<BTreeMap<RowId, Part>> {
    let sql = format!(r#"SELECT "id", "household", "{part}", "gone" FROM "{table}""#);
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, Option<i64>>(3)?,
        ))
    })?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (id, household, value, gone) = row?;
        let (Ok(id), Some(Ok(household)), Some(value)) = (
            RowId::parse(&id),
            household.as_deref().map(RowId::parse),
            value,
        ) else {
            continue;
        };
        out.insert(
            id,
            Part {
                household,
                value,
                gone: gone == Some(1),
            },
        );
    }
    Ok(out)
}

/// Each household's live tags, in order.
pub(crate) fn live_tags(conn: &Connection) -> Result<BTreeMap<RowId, BTreeSet<String>>> {
    let mut out: BTreeMap<RowId, BTreeSet<String>> = BTreeMap::new();
    for p in parts(conn, "contacts_tag", "tag")?.into_values() {
        if !p.gone {
            out.entry(p.household).or_default().insert(p.value);
        }
    }
    Ok(out)
}

/// Each household's live card years, by year.
pub(crate) fn live_card_years(
    conn: &Connection,
) -> Result<BTreeMap<RowId, BTreeMap<String, CardYear>>> {
    let sql = r#"SELECT "household", "year", "include", "sent_on", "received_on" FROM "contacts_card_year" WHERE "gone" IS NOT 1"#;
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<i64>>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
        ))
    })?;
    let mut out: BTreeMap<RowId, BTreeMap<String, CardYear>> = BTreeMap::new();
    for row in rows {
        let (household, year, include, sent_on, received_on) = row?;
        let (Some(Ok(household)), Some(year)) = (household.as_deref().map(RowId::parse), year)
        else {
            continue;
        };
        out.entry(household).or_default().insert(
            year.clone(),
            CardYear {
                year,
                include: include == Some(1),
                sent_on,
                received_on,
            },
        );
    }
    Ok(out)
}

/// Refuses a change to the address book on any device but a grown-up's: a child's phone and a home hub read it,
/// a family screen neither reads nor changes it.
pub(crate) fn check_writable(conn: &Connection) -> Result<()> {
    match crate::limits::role(conn)? {
        Role::GrownUp => Ok(()),
        Role::Child | Role::Node => refuse(Refusal::ChildsDevice),
        Role::Shared => refuse(Refusal::NotOnAScreen),
    }
}

/// The canonical tags given, once each, in order; refused if one is blank or too long, or there are too many.
pub(crate) fn canonical_tags(tags: &[String]) -> Result<Vec<String>> {
    let out = distinct_tags(tags)?;
    if out.len() > MAX_TAGS {
        return refuse(Refusal::TooMany {
            what: "tags",
            max: MAX_TAGS,
        });
    }
    Ok(out)
}

// Combining two independent offline additions can leave a household with
// more tags than one editor can set. It must still be possible to remove some.
fn distinct_tags(tags: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let Some(c) = canonical_tag(t) else {
            let blank = t
                .chars()
                .all(|c| c.is_whitespace() || matches!(c, ',' | ';' | '|' | '_'));
            return if blank {
                refuse(Refusal::Blank { field: "tag" })
            } else {
                refuse(Refusal::TooLong {
                    field: "tag",
                    max: MAX_TAG,
                })
            };
        };
        if !out.contains(&c) {
            out.push(c);
        }
    }
    Ok(out)
}

/// Optional text for a column: blank is empty.
fn optional(column: &'static str, s: &str) -> Result<Value> {
    if s.trim().is_empty() {
        Ok(Value::Null)
    } else {
        text_within(column, s, limit(column))
    }
}

fn contact_of(
    s: &Stored,
    tags: Option<&BTreeSet<String>>,
    card_year: Option<CardYear>,
    card_years: Vec<CardYear>,
) -> Contact {
    let text = |c: &str| s.text(c).map(str::to_owned);
    Contact {
        id: s.id.clone(),
        label: text("label").unwrap_or_default(),
        greeting: text("greeting"),
        members: text("members"),
        person: s.person.clone(),
        street1: text("street1"),
        street2: text("street2"),
        city: text("city"),
        region: text("region"),
        postal_code: text("postal_code"),
        country: text("country"),
        phone: text("phone"),
        email: text("email"),
        notes: text("notes"),
        verified_on: s.verified_on.clone(),
        tags: tags
            .map(|t| t.iter().cloned().collect())
            .unwrap_or_default(),
        missing_address: missing_address(text),
        card_year,
        card_years,
    }
}

/// The year a filter names, checked.
fn filter_year(year: &Option<String>) -> Result<Option<String>> {
    year.as_deref()
        .map(|y| card_year(y).map_or_else(|| refuse(Refusal::OutOfRange { field: "year" }), Ok))
        .transpose()
}

impl Store {
    /// The address book's households that aren't gone, by label in its plain form. Refused on a family screen
    /// (`NotOnAScreen`).
    pub fn contacts_list(&self, filter: &ContactsFilter) -> Result<Vec<Contact>> {
        self.refuse_on_screen()?;
        // A filter left blank is no filter.
        let given = |f: &Option<String>| f.clone().filter(|s| !s.trim().is_empty());
        let tag = given(&filter.tag)
            .map(|t| canonical_tags(&[t]).map(|mut v| v.remove(0)))
            .transpose()?;
        let year = filter_year(&given(&filter.year))?;
        let shown_year = match year.clone() {
            Some(y) => Some(y),
            None => filter_year(&given(&filter.include_card_year))?,
        };
        let query = given(&filter.query)
            .as_deref()
            .map(plain_name)
            .filter(|q| !q.is_empty());
        let tags = live_tags(&self.conn)?;
        let years = live_card_years(&self.conn)?;
        let mut out = Vec::new();
        for s in households(&self.conn)? {
            if s.gone || s.text("label").is_none() {
                continue;
            }
            let mine = tags.get(&s.id);
            if let Some(t) = &tag {
                if !mine.is_some_and(|m| m.contains(t)) {
                    continue;
                }
            }
            let card = shown_year
                .as_ref()
                .and_then(|y| years.get(&s.id).and_then(|m| m.get(y)).cloned());
            if year.is_some() && !card.as_ref().is_some_and(|c| c.include) {
                continue;
            }
            if let Some(q) = &query {
                let found = [
                    "label",
                    "greeting",
                    "members",
                    "street1",
                    "street2",
                    "city",
                    "region",
                    "postal_code",
                    "phone",
                    "email",
                ]
                .iter()
                .any(|c| {
                    s.text(c)
                        .is_some_and(|t| plain_name(t).contains(q.as_str()))
                })
                    // A tag matches as written ("book_club") or as said ("book club"); notes and the country don't.
                    || mine.is_some_and(|m| {
                        m.iter().any(|t| {
                            t.contains(q.as_str()) || t.replace('_', " ").contains(q.as_str())
                        })
                    });
                if !found {
                    continue;
                }
            }
            let c = contact_of(&s, mine, card, Vec::new());
            if filter.missing_address_only && c.missing_address.is_empty() {
                continue;
            }
            out.push(c);
        }
        out.sort_by(|a, b| {
            plain_name(&a.label)
                .cmp(&plain_name(&b.label))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    /// One household, with its tags and every year's card, the latest first. `None` when it isn't there or is
    /// gone. Refused on a family screen.
    pub fn contact_get(&self, id: &RowId) -> Result<Option<Contact>> {
        self.refuse_on_screen()?;
        let Some(s) = self.contact_row(id)?.filter(|s| !s.gone) else {
            return Ok(None);
        };
        let tags = live_tags(&self.conn)?;
        let mut years: Vec<CardYear> = live_card_years(&self.conn)?
            .remove(id)
            .map(|m| m.into_values().collect())
            .unwrap_or_default();
        years.reverse();
        Ok(Some(contact_of(&s, tags.get(id), None, years)))
    }

    /// A household's row, gone or not.
    fn contact_row(&self, id: &RowId) -> Result<Option<Stored>> {
        household(&self.conn, id)
    }

    /// A household that's there and not gone, or `Refused(NotThere)`.
    fn need_contact(&self, id: &RowId) -> Result<Stored> {
        match self.contact_row(id)? {
            Some(s) if !s.gone => Ok(s),
            _ => refuse(Refusal::NotThere {
                table: "contacts_household",
                id: id.to_text(),
            }),
        }
    }

    /// A person in Home a household may be linked to: there, a person (`NotThere`, `NotA`).
    fn linked_person(&self, id: &RowId) -> Result<Value> {
        self.need_entity(id, Some(crate::home::EntityType::Person))?;
        Ok(Value::from(id))
    }

    /// Adds a household, with its tags, in one entry. A grown-up's.
    pub fn add_contact(
        &mut self,
        by: &RowId,
        new: &NewContact,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            let id = saved.ids.first().cloned().unwrap_or_else(RowId::random);
            return Ok(Done::from_saved(id, &saved));
        }
        check_writable(&self.conn)?;
        let mut values = vec![("label", short_text("label", &new.label)?)];
        for column in TEXTS.into_iter().skip(1) {
            if let Some(s) = new.text(column) {
                let v = optional(column, s)?;
                if !v.is_null() {
                    values.push((column, v));
                }
            }
        }
        if let Some(p) = &new.person {
            values.push(("person", self.linked_person(p)?));
        }
        if let Some(d) = &new.verified_on {
            values.push(("verified_on", Value::text(&d.to_text())));
        }
        let tags = canonical_tags(&new.tags)?;
        let id = RowId::random();
        let mut writes = vec![Write::add_with_id("contacts_household", id.clone(), values)];
        writes.extend(tags.iter().map(|t| {
            Write::add(
                "contacts_tag",
                [("household", Value::from(&id)), ("tag", Value::text(t))],
            )
        }));
        let saved = self.save_with(Who::person(by.clone()), Kind::Add, writes, opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Changes a household's columns. Only what changed is saved; the label can't be emptied. A grown-up's.
    pub fn change_contact(
        &mut self,
        by: &RowId,
        id: &RowId,
        change: &ContactChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let apply = |store: &mut Self| store.change_contact_with_tags(by, id, change, None, opts);
        if change.review.is_some() && self.conn.is_autocommit() {
            crate::edit_group(self, apply)
        } else {
            apply(self)
        }
    }

    pub(crate) fn change_contact_with_tags(
        &mut self,
        by: &RowId,
        id: &RowId,
        change: &ContactChange,
        tags: Option<&[String]>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        check_writable(&self.conn)?;
        let current = self.need_contact(id)?;
        let mut values: Vec<(&str, Value)> = Vec::new();
        match &change.label {
            Field::Keep => {}
            Field::Clear => return refuse(Refusal::Blank { field: "label" }),
            Field::Set(s) => values.push(("label", short_text("label", s)?)),
        }
        for column in TEXTS.into_iter().skip(1) {
            if let Some(v) = field_value(change.text(column), |s| optional(column, s))? {
                values.push((column, v));
            }
        }
        if let Some(v) = field_value(&change.person, |p| self.linked_person(p))? {
            values.push(("person", v));
        }
        if let Some(v) = field_value(&change.verified_on, |d| Ok(Value::text(&d.to_text())))? {
            values.push(("verified_on", v));
        }
        let mut writes = Vec::new();
        if let Some(review) = &change.review {
            review.check(&current, &values)?;
        }
        if !values.is_empty() {
            writes.push(Write::set("contacts_household", id.clone(), values));
        }
        if let Some(review) = &change.review {
            if review.tags != review.before.tags {
                writes.extend(self.contact_tag_writes(
                    id,
                    &review.tags,
                    Some(&review.before.tags),
                )?);
            }
        } else if let Some(tags) = tags {
            writes.extend(self.contact_tag_writes(id, tags, None)?);
        }
        if writes.is_empty() {
            return self.unchanged(id.clone(), opts);
        }
        let saved = self.save_with(Who::person(by.clone()), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Marks a household gone. Its tags and cards stay, so bringing it back (a CSV import with
    /// `restore_removed`) brings them back too. A grown-up's.
    pub fn remove_contact(&mut self, by: &RowId, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        check_writable(&self.conn)?;
        if self.contact_row(id)?.is_none() {
            return refuse(Refusal::NotThere {
                table: "contacts_household",
                id: id.to_text(),
            });
        }
        let saved = self.save_with(
            Who::person(by.clone()),
            Kind::Edit,
            vec![Write::gone("contacts_household", id.clone())],
            opts,
        )?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Sets a household's tags to exactly these: those it lacks are added (or brought back) and those it has
    /// and isn't given are marked gone, as this device sees them now. Each tag is its own row, so a tag another
    /// phone adds meanwhile stands beside these. A grown-up's.
    pub fn set_contact_tags(
        &mut self,
        by: &RowId,
        id: &RowId,
        tags: &[String],
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.change_contact_with_tags(by, id, &ContactChange::default(), Some(tags), opts)
    }

    fn contact_tag_writes(
        &self,
        id: &RowId,
        tags: &[String],
        before: Option<&[String]>,
    ) -> Result<Vec<Write>> {
        let mut wanted = canonical_tags(tags)?;
        let have: BTreeMap<RowId, Part> = parts(&self.conn, "contacts_tag", "tag")?
            .into_iter()
            .filter(|(_, p)| &p.household == id)
            .collect();
        if let Some(before) = before {
            // Only the chips this editor added or removed. A second phone
            // may have both removed an old tag and added a new one.
            let present: BTreeSet<_> = have
                .values()
                .filter(|p| !p.gone)
                .map(|p| &p.value)
                .collect();
            let seen: BTreeSet<_> = distinct_tags(before)?.into_iter().collect();
            wanted.retain(|t| !seen.contains(t) || present.contains(t));
            for t in present {
                if !seen.contains(t) && !wanted.contains(t) {
                    wanted.push(t.clone());
                }
            }
            if wanted.len() > MAX_TAGS {
                return refuse(Refusal::TooMany {
                    what: "tags",
                    max: MAX_TAGS,
                });
            }
        }
        let mut writes = Vec::new();
        for t in &wanted {
            let tid = tag_id(id, t);
            match have.get(&tid) {
                Some(p) if !p.gone => {}
                Some(_) => writes.push(Write::set("contacts_tag", tid, [("gone", false.into())])),
                None => writes.push(Write::add(
                    "contacts_tag",
                    [("household", Value::from(id)), ("tag", Value::text(t))],
                )),
            }
        }
        for (tid, p) in &have {
            if !p.gone && !wanted.contains(&p.value) {
                writes.push(Write::gone("contacts_tag", tid.clone()));
            }
        }
        Ok(writes)
    }

    /// Says how one year's card stands for a household: on the list, sent, received. Makes the year's row the
    /// first time (its id made from the household and the year, so two phones make one). The year is four
    /// digits, 1900 to 2999 (`Refused(OutOfRange)`). A grown-up's.
    pub fn set_card_year(
        &mut self,
        by: &RowId,
        id: &RowId,
        year: &str,
        change: &CardYearChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        check_writable(&self.conn)?;
        self.need_contact(id)?;
        let Some(year) = card_year(year) else {
            return refuse(Refusal::OutOfRange { field: "year" });
        };
        let cid = card_year_id(id, &year);
        let mut values: Vec<(&str, Value)> = Vec::new();
        if let Some(v) = field_value(&change.include, |b| Ok(Value::Bool(*b)))? {
            values.push(("include", v));
        }
        let date = |d: &FullDate| Ok(Value::text(&d.to_text()));
        if let Some(v) = field_value(&change.sent_on, date)? {
            values.push(("sent_on", v));
        }
        if let Some(v) = field_value(&change.received_on, date)? {
            values.push(("received_on", v));
        }
        let existing = parts(&self.conn, "contacts_card_year", "year")?.remove(&cid);
        let write = match existing {
            Some(p) => {
                if p.gone {
                    values.push(("gone", false.into()));
                }
                if values.is_empty() {
                    return self.unchanged(id.clone(), opts);
                }
                Write::set("contacts_card_year", cid, values)
            }
            None => {
                values.retain(|(_, v)| !v.is_null());
                values.push(("household", Value::from(id)));
                values.push(("year", Value::text(&year)));
                Write::add("contacts_card_year", values)
            }
        };
        let saved = self.save_with(Who::person(by.clone()), Kind::Edit, vec![write], opts)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_have_one_canonical_form() {
        assert_eq!(
            canonical_tag("  Holiday Cards ").as_deref(),
            Some("holiday_cards")
        );
        assert_eq!(
            canonical_tag("holiday_cards").as_deref(),
            Some("holiday_cards")
        );
        assert_eq!(canonical_tag("a, b; c|d").as_deref(), Some("a_b_c_d"));
        assert_eq!(canonical_tag("__x__").as_deref(), Some("x"));
        assert_eq!(canonical_tag("   "), None);
        assert_eq!(canonical_tag(&"x".repeat(MAX_TAG + 1)), None);
        assert_eq!(
            canonical_tag("ＮＥＩＧＨＢＯＲＳ").as_deref(),
            Some("neighbors")
        );
        // The same cases apps/ios/Tests/ContactModelsTests.swift checks the Swift form against: accents stay, and
        // a tag over MAX_TAG bytes is no tag (refused, never cut).
        assert_eq!(
            canonical_tag("Café Friends").as_deref(),
            Some("café_friends")
        );
        assert_eq!(
            canonical_tag("ＢＯＯＫ club;;Ünïon").as_deref(),
            Some("book_club_ünïon")
        );
        assert_eq!(canonical_tag("İstanbul").as_deref(), Some("istanbul"));
        assert_eq!(canonical_tag(&"é".repeat(40)), None);
    }

    #[test]
    fn card_years_are_four_digits_in_range() {
        assert_eq!(card_year("2026").as_deref(), Some("2026"));
        assert_eq!(card_year(" 1900 ").as_deref(), Some("1900"));
        assert_eq!(card_year("2999").as_deref(), Some("2999"));
        for bad in [
            "1899",
            "3000",
            "26",
            "20266",
            "２０２６",
            "+202",
            "abcd",
            "",
        ] {
            assert_eq!(card_year(bad), None, "{bad}");
        }
    }

    #[test]
    fn postal_codes_and_import_ids_ignore_spacing_and_case() {
        assert_eq!(normalized_postal("60614-1234"), "606141234");
        assert_eq!(normalized_postal("sw1a 1aa"), "SW1A1AA");
        assert_eq!(
            import_id("The Miller Family", "60614"),
            import_id("  the miller family ", " 60614 ")
        );
        assert_ne!(
            import_id("The Miller Family", "60614"),
            import_id("The Miller Family", "60615")
        );
    }
}
