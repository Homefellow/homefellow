//! The address book as CSV, with nothing beyond the core's own crates: an RFC 4180 reader and writer, a preview
//! that says what an import would do without doing it, the import itself, and exports shaped for card printers.
//!
//! **Reading.** Quoted cells, `""` inside them, commas and line breaks inside quotes, a UTF-8 byte-order mark,
//! CRLF or LF line ends, and a file separated by `;` or tabs instead of commas (the separator the header row uses
//! most). The first row names the columns; common names are recognised (`family`, `envelope`, `name`, `first
//! name` and `last name`, `street`, `address 2`, `zip`, `state/province`, …) and a caller may name any column for
//! any field instead. A cell's text keeps the limits a typed save does (`edits::MAX_SHORT_TEXT`, notes
//! `edits::MAX_LONG_TEXT`); a row that breaks one is shown as invalid and never imported.
//!
//! **Matching, the same on every phone.** A household an import adds gets an id made from the label's plain form
//! and the normalized postal code (`contacts::import_id`), so two phones importing the same file make the same
//! rows and merge with nothing doubled. Importing again matches by that id first; otherwise a live household
//! (added by hand, or added again after the import's was removed) matches when its label's plain form and postal
//! code are the same; otherwise the import's own row, if someone removed it, is shown as `previously_removed` and
//! left alone unless the import says `restore_removed`. An empty cell never empties what's stored; tags and a
//! year's card are only ever added.
//!
//! **Saving in pieces.** An import is one transaction of as many entries as it needs, each of roughly
//! `ENTRY_BUDGET` of changes at most, so every entry fits one bundle (`MAX_BUNDLE_BYTES`, 256 KB) however many
//! households the file holds. A household's writes stay in one entry. Only what changes is written, so importing
//! the same file again records nothing.
//!
//! **Writing.** A cell a spreadsheet would run as a formula (starting `=`, `+`, `-`, `@`, a tab or a carriage
//! return) is written with a `'` in front; reading takes that `'` off again, so the generic export reads back as
//! it was.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use homefellow_protocol::{plain_name, EntryId, FullDate, Kind, Moment, RowId, Value};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::contacts::{
    self, canonical_tag, card_year, card_year_id, import_id, limit, normalized_postal, tag_id,
    Contact, ContactsFilter, Stored, MAX_TAGS,
};
use crate::edits::{refuse, Refusal};
use crate::error::{CoreError, Result};
use crate::limits::Role;
use crate::save::{record_extras, save_in, used_token, SaveOptions, Who, Write};
use crate::store::Store;

/// The largest CSV file taken, in bytes.
pub const MAX_CSV_BYTES: usize = 1024 * 1024;
/// The most rows after the header one file may hold.
pub const MAX_CSV_ROWS: usize = 5000;
/// The most columns a row may have.
pub const MAX_CSV_COLUMNS: usize = 64;
/// Roughly the most change text put in one entry, so every entry fits a bundle (256 KB) with room to spare.
pub const ENTRY_BUDGET: usize = 64 * 1024;
/// What an import's entries name as acting for the person who imported.
pub const IMPORT_ACTOR: &str = "import:contacts_csv";

/// What a cell a spreadsheet would run as a formula starts with.
const FORMULA_STARTS: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

// ----- reading and writing CSV -----

/// The separator a file uses: of `,`, `;` and tab, the one its header row has most of outside quotes (`,` when
/// none or tied).
fn separator(text: &str) -> char {
    let mut counts = [0usize; 3];
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '\n' | '\r' if !quoted => break,
            ',' if !quoted => counts[0] += 1,
            ';' if !quoted => counts[1] += 1,
            '\t' if !quoted => counts[2] += 1,
            _ => {}
        }
    }
    let best = (0..3).max_by_key(|&i| (counts[i], 3 - i)).unwrap_or(0);
    if counts[best] == 0 {
        ','
    } else {
        [',', ';', '\t'][best]
    }
}

/// Reads CSV text (RFC 4180) into rows of cells. Blank lines are skipped. A quote left open is
/// `Refused(Unreadable)`; more than `MAX_CSV_ROWS` rows after the header, or `MAX_CSV_COLUMNS` cells in a row,
/// `Refused(TooMany)`.
pub fn parse(text: &str) -> Result<Vec<Vec<String>>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let sep = separator(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut was_quoted = false;
    let end_cell = |row: &mut Vec<String>, cell: &mut String| -> Result<()> {
        if row.len() >= MAX_CSV_COLUMNS {
            return refuse(Refusal::TooMany {
                what: "columns",
                max: MAX_CSV_COLUMNS,
            });
        }
        row.push(std::mem::take(cell));
        Ok(())
    };
    let end_row = |rows: &mut Vec<Vec<String>>, row: &mut Vec<String>, blank: bool| -> Result<()> {
        let row = std::mem::take(row);
        if blank {
            return Ok(());
        }
        if rows.len() > MAX_CSV_ROWS {
            return refuse(Refusal::TooMany {
                what: "rows",
                max: MAX_CSV_ROWS,
            });
        }
        rows.push(row);
        Ok(())
    };
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            // A quote opens a quoted cell only at its start (spaces before it are dropped); elsewhere it's text.
            '"' if !was_quoted && cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
                was_quoted = true;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                let blank = row.is_empty() && cell.is_empty() && !was_quoted;
                end_cell(&mut row, &mut cell)?;
                end_row(&mut rows, &mut row, blank)?;
                was_quoted = false;
            }
            c if c == sep => {
                end_cell(&mut row, &mut cell)?;
                was_quoted = false;
            }
            c => cell.push(c),
        }
    }
    if quoted {
        return refuse(Refusal::Unreadable {
            why: "a quoted cell isn't closed".into(),
        });
    }
    let blank = row.is_empty() && cell.is_empty() && !was_quoted;
    end_cell(&mut row, &mut cell)?;
    end_row(&mut rows, &mut row, blank)?;
    Ok(rows)
}

/// A cell a spreadsheet won't run as a formula: one starting `=`, `+`, `-`, `@`, a tab or a carriage return
/// gets a `'` in front.
pub fn defused(cell: &str) -> Cow<'_, str> {
    if cell.starts_with(FORMULA_STARTS) {
        Cow::Owned(format!("'{cell}"))
    } else {
        Cow::Borrowed(cell)
    }
}

/// A cell as read back: the `'` `defused` put in front taken off again.
fn undefused(cell: &str) -> &str {
    match cell.strip_prefix('\'') {
        Some(rest) if rest.starts_with(FORMULA_STARTS) => rest,
        _ => cell,
    }
}

/// Writes rows as CSV (RFC 4180): commas between cells, CRLF after each row, a cell quoted when it holds a comma,
/// a quote, a line break, or spaces at either end, every cell defused first.
pub fn write(rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let cell = defused(cell);
            let quote = cell.contains([',', '"', '\r', '\n'])
                || cell.starts_with(' ')
                || cell.ends_with(' ');
            if quote {
                out.push('"');
                out.push_str(&cell.replace('"', "\"\""));
                out.push('"');
            } else {
                out.push_str(&cell);
            }
        }
        out.push_str("\r\n");
    }
    out
}

// ----- which column is which -----

/// What a CSV column can be imported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CsvField {
    /// The name on the envelope.
    Label,
    /// A first name, joined with the last name for the label when there's no label column.
    FirstName,
    /// A last name.
    LastName,
    /// How a card greets them.
    Greeting,
    /// Who's in it.
    Members,
    /// The first address line.
    Street1,
    /// The second address line.
    Street2,
    /// The city or town.
    City,
    /// The state, province or region.
    Region,
    /// The postal or ZIP code.
    PostalCode,
    /// The country.
    Country,
    /// A phone number.
    Phone,
    /// An email address.
    Email,
    /// Notes.
    Notes,
    /// Tags, separated by `;`, `,` or `|`.
    Tags,
    /// When the address was last confirmed, `YYYY-MM-DD`.
    VerifiedOn,
}

impl CsvField {
    /// Every field.
    pub const ALL: [CsvField; 16] = [
        CsvField::Label,
        CsvField::FirstName,
        CsvField::LastName,
        CsvField::Greeting,
        CsvField::Members,
        CsvField::Street1,
        CsvField::Street2,
        CsvField::City,
        CsvField::Region,
        CsvField::PostalCode,
        CsvField::Country,
        CsvField::Phone,
        CsvField::Email,
        CsvField::Notes,
        CsvField::Tags,
        CsvField::VerifiedOn,
    ];

    /// Its word, as a mapping names it: for a household column, the column's name.
    pub fn word(self) -> &'static str {
        match self {
            CsvField::Label => "label",
            CsvField::FirstName => "first_name",
            CsvField::LastName => "last_name",
            CsvField::Greeting => "greeting",
            CsvField::Members => "members",
            CsvField::Street1 => "street1",
            CsvField::Street2 => "street2",
            CsvField::City => "city",
            CsvField::Region => "region",
            CsvField::PostalCode => "postal_code",
            CsvField::Country => "country",
            CsvField::Phone => "phone",
            CsvField::Email => "email",
            CsvField::Notes => "notes",
            CsvField::Tags => "tags",
            CsvField::VerifiedOn => "verified_on",
        }
    }

    /// The field a word names.
    pub fn from_word(word: &str) -> Option<CsvField> {
        CsvField::ALL.into_iter().find(|f| f.word() == word)
    }

    /// The household text column it fills, if it fills one directly.
    fn column(self) -> Option<&'static str> {
        match self {
            CsvField::FirstName | CsvField::LastName | CsvField::Tags | CsvField::VerifiedOn => {
                None
            }
            f => Some(f.word()),
        }
    }
}

/// A header in a form to compare: lower case, each run of anything but letters and digits one space.
fn header_key(header: &str) -> String {
    let lower = header.trim().to_lowercase();
    let mut out = String::with_capacity(lower.len());
    for word in lower.split(|c: char| !c.is_alphanumeric()) {
        if !word.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
        }
    }
    out
}

/// The field a header names, if it's one of the common names for it (`header_key` form).
fn detect(key: &str) -> Option<CsvField> {
    use CsvField::*;
    const EXACT: &[(CsvField, &[&str])] = &[
        (
            Label,
            &[
                "label",
                "family",
                "household",
                "household name",
                "envelope",
                "envelope name",
                "name on envelope",
                "envelope line",
                "name",
                "full name",
                "display name",
                "recipient",
                "recipient name",
                "addressee",
                "mailing name",
                "contact",
                "contact name",
            ],
        ),
        (
            FirstName,
            &[
                "first name",
                "first",
                "firstname",
                "given name",
                "first names",
            ],
        ),
        (
            LastName,
            &["last name", "last", "lastname", "surname", "family name"],
        ),
        (
            Greeting,
            &[
                "greeting",
                "salutation",
                "informal name",
                "dear",
                "greeting name",
            ],
        ),
        (
            Members,
            &[
                "members",
                "household members",
                "family members",
                "people",
                "member names",
            ],
        ),
        (
            Street1,
            &[
                "street",
                "street 1",
                "street1",
                "address",
                "address 1",
                "address1",
                "address line 1",
                "address line1",
                "street address",
                "street address 1",
                "mailing address",
                "addr1",
                "addr 1",
                "line 1",
            ],
        ),
        (
            Street2,
            &[
                "street 2",
                "street2",
                "address 2",
                "address2",
                "address line 2",
                "address line2",
                "street address 2",
                "apt",
                "apt suite",
                "apt unit",
                "apartment",
                "suite",
                "unit",
                "addr2",
                "addr 2",
                "line 2",
            ],
        ),
        (
            City,
            &["city", "town", "city town", "locality", "city or town"],
        ),
        (
            Region,
            &[
                "state",
                "province",
                "region",
                "state province",
                "province state",
                "state region",
                "state code",
            ],
        ),
        (
            PostalCode,
            &[
                "zip",
                "zip code",
                "zipcode",
                "postal",
                "postal code",
                "postcode",
                "post code",
                "zip postal code",
                "postal zip code",
                "zip postal",
            ],
        ),
        (
            Country,
            &["country", "country region", "nation", "country code"],
        ),
        (
            Phone,
            &[
                "phone",
                "phone number",
                "telephone",
                "mobile",
                "cell",
                "tel",
                "mobile phone",
                "home phone",
            ],
        ),
        (
            Email,
            &["email", "e mail", "email address", "e mail address"],
        ),
        (Notes, &["notes", "note", "comments", "comment"]),
        (
            Tags,
            &[
                "tags",
                "tag",
                "groups",
                "group",
                "labels",
                "categories",
                "category",
            ],
        ),
        (
            VerifiedOn,
            &[
                "verified on",
                "verified",
                "address verified",
                "last verified",
                "verified date",
            ],
        ),
    ];
    if let Some((f, _)) = EXACT.iter().find(|(_, names)| names.contains(&key)) {
        return Some(*f);
    }
    // Longer headers, such as an address book's "Address 1 - Postal Code" or "E-mail 1 - Value": by the words
    // in them, leaving out a column that only says which kind (`type`, `label`) or holds the whole address.
    let words: Vec<&str> = key.split(' ').collect();
    let has = |w: &str| words.contains(&w);
    let within = |s: &str| key.contains(s);
    if has("type") || has("label") || has("formatted") {
        return None;
    }
    let addressy = within("address") || within("street");
    Some(if within("zip") || within("postal") || within("postcode") {
        PostalCode
    } else if within("email") || within("e mail") {
        Email
    } else if within("phone") || has("mobile") || has("tel") {
        Phone
    } else if within("city") || has("town") {
        City
    } else if within("state") || within("province") || within("region") {
        Region
    } else if within("country") {
        Country
    } else if addressy && (has("2") || has("apt") || has("suite") || has("unit") || has("extended"))
    {
        Street2
    } else if addressy {
        Street1
    } else if within("greeting") || within("salutation") {
        Greeting
    } else if within("first name") || within("given name") {
        FirstName
    } else if within("last name") || within("surname") {
        LastName
    } else if within("envelope") {
        Label
    } else if within("note") {
        Notes
    } else if has("tags") || has("tag") {
        Tags
    } else {
        return None;
    })
}

/// Which field each column is: a mapping's choices first (a field named with no column, or `null`, isn't
/// imported), then the common names, each field taken by the first column that names it.
fn resolve(
    headers: &[String],
    mapping: Option<&BTreeMap<String, Option<String>>>,
) -> Result<Vec<Option<CsvField>>> {
    let mut out = vec![None; headers.len()];
    let mut taken: BTreeSet<CsvField> = BTreeSet::new();
    let mut fixed: BTreeSet<usize> = BTreeSet::new();
    for (word, header) in mapping.into_iter().flatten() {
        let field = CsvField::from_word(word).ok_or_else(|| {
            CoreError::Refused(Refusal::UnknownField {
                field: word.chars().take(128).collect(),
            })
        })?;
        taken.insert(field);
        let Some(h) = header.as_deref().filter(|h| !h.trim().is_empty()) else {
            continue;
        };
        let column = headers
            .iter()
            .position(|x| x.trim() == h.trim())
            .or_else(|| headers.iter().position(|x| header_key(x) == header_key(h)))
            .ok_or_else(|| {
                CoreError::Refused(Refusal::NotThere {
                    table: "csv_column",
                    id: h.chars().take(128).collect(),
                })
            })?;
        if !fixed.insert(column) {
            return refuse(Refusal::Unreadable {
                why: format!("column {h:?} is named for two fields"),
            });
        }
        out[column] = Some(field);
    }
    for (i, h) in headers.iter().enumerate() {
        if fixed.contains(&i) {
            continue;
        }
        if let Some(f) = detect(&header_key(h)) {
            if taken.insert(f) {
                out[i] = Some(f);
            }
        }
    }
    Ok(out)
}

// ----- what an import would do -----

/// What a CSV import is given: the file, and how to read and take it. `contacts_preview_csv` takes the same and
/// says what `contacts_import_csv` would do with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CsvImport {
    /// The file's text.
    pub csv: String,
    /// Columns named for fields, by field word (`label`, `street1`, `postal_code`, …) to header text; `null` to
    /// leave a field out. Fields not named are found by their common names.
    #[serde(default, alias = "mapping_override")]
    pub mapping: Option<BTreeMap<String, Option<String>>>,
    /// A tag given every household in the file, as well as its own: `holiday_cards`.
    #[serde(default)]
    pub default_tag: Option<String>,
    /// A year whose card list every household in the file is put on.
    #[serde(default)]
    pub year: Option<String>,
    /// Bring back households someone removed, rather than leave them out.
    #[serde(default)]
    pub restore_removed: bool,
    /// The preview the user approved. Omitted by older V1 clients.
    #[serde(
        default,
        deserialize_with = "crate::edits::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub revision: Option<String>,
}

/// What an import does with one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowStatus {
    /// A household not in the address book: added.
    New,
    /// One that's there, with something to change: its columns, a tag, a year's card, or brought back.
    Update,
    /// One that's there with nothing to change.
    Unchanged,
    /// One someone removed: left out unless the import says `restore_removed`.
    PreviouslyRemoved,
    /// A row that can't be imported; `problems` says why.
    Invalid,
}

/// One column of the file, and the field it's read as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CsvColumn {
    /// Its place, from 0.
    pub column: usize,
    /// Its header, as written.
    pub header: String,
    /// The field it's read as, or none.
    pub field: Option<&'static str>,
}

/// One row of the file, and what an import does with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CsvRow {
    /// Its place among the file's rows, the header being 1.
    pub row: usize,
    /// What an import does with it.
    pub status: RowStatus,
    /// The household it adds (the id it will have) or matches. None for an invalid row.
    pub id: Option<RowId>,
    /// Its label.
    pub label: Option<String>,
    /// What it says, by household column, empty cells left out.
    pub fields: BTreeMap<&'static str, String>,
    /// Its tags, the import's own tag among them, canonical.
    pub tags: Vec<String>,
    /// For an update: the columns that change, and `tags`, `card_year` or `restored`.
    pub changes: Vec<&'static str>,
    /// The address lines a card needs that it lacks, of `street1`, `city` and `postal_code`.
    pub missing_address: Vec<&'static str>,
    /// For an invalid row, why: `no_label`, `too_long:<column>`, `bad_date:verified_on`, `bad_tag`,
    /// `too_many_tags`, `duplicate_of_row:<row>`, `ambiguous_household`.
    pub problems: Vec<String>,
}

/// How many rows of each kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CsvCounts {
    /// To add.
    pub new: usize,
    /// To change.
    pub update: usize,
    /// Already as the file says.
    pub unchanged: usize,
    /// Removed before; left out unless restored.
    pub previously_removed: usize,
    /// Not imported.
    pub invalid: usize,
    /// Of the rows not invalid, those missing part of their address.
    pub missing_address: usize,
}

/// What an import of a file would do, found without changing anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CsvPreview {
    /// Changes with the file, choices, matched households or values to replace.
    pub revision: String,
    /// The header row, as written.
    pub headers: Vec<String>,
    /// Each column and the field it's read as.
    pub columns: Vec<CsvColumn>,
    /// Whether some column gives each row its label (a label column, or first and last names). Without one an
    /// import is refused (`Refused(Blank)`, field `label`).
    pub has_label: bool,
    /// How many rows of each kind.
    pub counts: CsvCounts,
    /// Every row after the header.
    pub rows: Vec<CsvRow>,
}

/// What an import did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CsvImported {
    /// The entries it recorded, in order: none when nothing changed. On a repeated token, the first only.
    pub entries: Vec<EntryId>,
    /// Households added.
    pub added: usize,
    /// Households changed (brought back ones among them).
    pub updated: usize,
    /// Households already as the file says.
    pub unchanged: usize,
    /// Households brought back (`restore_removed`).
    pub restored: usize,
    /// Households someone removed, left out.
    pub previously_removed: usize,
    /// Rows not imported.
    pub invalid: usize,
    /// True when the token was used before: nothing more was saved.
    pub repeated: bool,
}

/// A row as read, before it's matched.
struct Read {
    fields: BTreeMap<&'static str, String>,
    label: String,
    tags: Vec<String>,
    verified_on: Option<String>,
    problems: Vec<String>,
}

/// Reads one row's cells by the columns' fields.
fn read_row(cells: &[String], fields: &[Option<CsvField>], default_tag: Option<&String>) -> Read {
    let mut out = Read {
        fields: BTreeMap::new(),
        label: String::new(),
        tags: Vec::new(),
        verified_on: None,
        problems: Vec::new(),
    };
    let (mut first, mut last, mut tags, mut verified) = (None, None, None, None);
    for (i, field) in fields.iter().enumerate() {
        let Some(field) = field else { continue };
        let raw = undefused(cells.get(i).map_or("", String::as_str).trim()).trim();
        let text = Value::text(raw).as_text().unwrap_or_default().to_owned();
        if text.is_empty() {
            continue;
        }
        match field {
            CsvField::FirstName => first = Some(text),
            CsvField::LastName => last = Some(text),
            CsvField::Tags => tags = Some(text),
            CsvField::VerifiedOn => verified = Some(text),
            f => {
                if let Some(column) = f.column() {
                    out.fields.insert(column, text);
                }
            }
        }
    }
    if !out.fields.contains_key("label") {
        let joined = [first, last]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        if !joined.is_empty() {
            out.fields.insert("label", joined);
        }
    }
    out.label = out.fields.get("label").cloned().unwrap_or_default();
    if out.label.is_empty() {
        out.problems.push("no_label".into());
    }
    for (column, text) in &out.fields {
        if text.len() > limit(column) {
            out.problems.push(format!("too_long:{column}"));
        }
    }
    if let Some(v) = verified {
        match FullDate::parse(&v).ok().filter(|d| d.to_text() == v) {
            Some(d) => out.verified_on = Some(d.to_text()),
            None => out.problems.push("bad_date:verified_on".into()),
        }
    }
    let raw_tags = tags.unwrap_or_default();
    let mut bad_tag = false;
    for t in raw_tags
        .split([',', ';', '|'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .chain(default_tag.map(String::as_str))
    {
        match canonical_tag(t) {
            Some(c) if !out.tags.contains(&c) => out.tags.push(c),
            Some(_) => {}
            None => bad_tag = true,
        }
    }
    if bad_tag {
        out.problems.push("bad_tag".into());
    }
    if out.tags.len() > MAX_TAGS {
        out.problems.push("too_many_tags".into());
    }
    out
}

/// A row of `contacts_card_year` as an import sees it.
struct YearRow {
    include: bool,
    gone: bool,
}

fn card_year_rows(conn: &Connection) -> Result<BTreeMap<RowId, YearRow>> {
    let mut stmt = conn.prepare(r#"SELECT "id", "include", "gone" FROM "contacts_card_year""#)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<i64>>(1)?,
            r.get::<_, Option<i64>>(2)?,
        ))
    })?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (id, include, gone) = row?;
        if let Ok(id) = RowId::parse(&id) {
            out.insert(
                id,
                YearRow {
                    include: include == Some(1),
                    gone: gone == Some(1),
                },
            );
        }
    }
    Ok(out)
}

/// A preview can outlive a sync. Remember the exact file and options, then
/// the selected rows and only the old values this import would replace.
/// A note outside the file, another tag or a different card year can change
/// without invalidating the preview. Use the rows already read by the plan.
struct ImportReview(Sha256);

impl ImportReview {
    fn new(import: &CsvImport) -> Result<Self> {
        let mut state = Self(Sha256::new());
        state.add((
            &import.csv,
            &import.mapping,
            &import.default_tag,
            &import.year,
            import.restore_removed,
        ))?;
        Ok(state)
    }

    fn add(&mut self, part: impl Serialize) -> Result<()> {
        let bytes = serde_json::to_vec(&part).map_err(homefellow_protocol::Error::from)?;
        self.0.update((bytes.len() as u64).to_be_bytes());
        self.0.update(bytes);
        Ok(())
    }

    fn revision(self) -> String {
        hex::encode(self.0.finalize())
    }
}

/// What an import would do: the preview, and each household's writes.
struct Plan {
    preview: CsvPreview,
    groups: Vec<Vec<Write>>,
    restored: usize,
}

/// Works out what importing a file would do, reading only.
fn plan(conn: &Connection, import: &CsvImport) -> Result<Plan> {
    if import.csv.len() > MAX_CSV_BYTES {
        return refuse(Refusal::TooLong {
            field: "csv",
            max: MAX_CSV_BYTES,
        });
    }
    let default_tag = match import.default_tag.as_deref() {
        Some(t) => Some(contacts::canonical_tags(&[t.to_owned()])?.remove(0)),
        None => None,
    };
    let year = match import.year.as_deref() {
        Some(y) => {
            Some(card_year(y).map_or_else(|| refuse(Refusal::OutOfRange { field: "year" }), Ok)?)
        }
        None => None,
    };
    let mut rows = parse(&import.csv)?;
    if rows.is_empty() {
        return refuse(Refusal::Blank { field: "csv" });
    }
    let headers: Vec<String> = rows
        .remove(0)
        .into_iter()
        .map(|h| h.trim().to_owned())
        .collect();
    let fields = resolve(&headers, import.mapping.as_ref())?;
    let has = |f: CsvField| fields.contains(&Some(f));
    let has_label = has(CsvField::Label) || has(CsvField::FirstName) || has(CsvField::LastName);
    let columns = headers
        .iter()
        .enumerate()
        .map(|(i, h)| CsvColumn {
            column: i,
            header: h.clone(),
            field: fields[i].map(CsvField::word),
        })
        .collect();

    let stored = contacts::households(conn)?;
    let by_id: BTreeMap<RowId, &Stored> = stored.iter().map(|s| (s.id.clone(), s)).collect();
    let mut review = ImportReview::new(import)?;
    let mut by_key = BTreeMap::new();
    for s in stored.iter().filter(|s| !s.gone) {
        // None means more than one live candidate. Row order cannot decide
        // which mailing address someone meant to update.
        by_key
            .entry(s.key())
            .and_modify(|row| *row = None)
            .or_insert(Some(s));
    }
    let tag_rows = contacts::parts(conn, "contacts_tag", "tag")?;
    let year_rows = card_year_rows(conn)?;

    let mut out_rows = Vec::new();
    let mut counts = CsvCounts::default();
    let mut groups = Vec::new();
    let mut restored = 0;
    let mut seen: BTreeMap<RowId, usize> = BTreeMap::new();
    for (i, cells) in rows.iter().enumerate() {
        let number = i + 2;
        // A row of nothing but empty cells is a blank line in a spreadsheet's export.
        if cells.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let read = read_row(cells, &fields, default_tag.as_ref());
        let missing = contacts::missing_address(|c| read.fields.get(c).cloned());
        let mut row = CsvRow {
            row: number,
            status: RowStatus::Invalid,
            id: None,
            label: (!read.label.is_empty()).then(|| read.label.clone()),
            fields: read.fields.clone(),
            tags: read.tags.clone(),
            changes: Vec::new(),
            missing_address: missing,
            problems: read.problems.clone(),
        };
        if !row.problems.is_empty() {
            counts.invalid += 1;
            out_rows.push(row);
            continue;
        }
        let postal = read.fields.get("postal_code").map_or("", String::as_str);
        let made = import_id(&read.label, postal);
        let key = (plain_name(&read.label), normalized_postal(postal));
        // The row this import made before, if it's live; else a live one by label and postal code (added by hand,
        // or added again after the import's was removed); else the import's own row, removed.
        let made_row = by_id.get(&made).copied();
        let target = match (made_row, by_key.get(&key).copied()) {
            (Some(m), _) if !m.gone => Some(m),
            (_, Some(Some(live))) => Some(live),
            (_, Some(None)) => {
                row.problems.push("ambiguous_household".into());
                counts.invalid += 1;
                out_rows.push(row);
                continue;
            }
            (m, None) => m,
        };
        let id = target.map_or_else(|| made.clone(), |s| s.id.clone());
        if let Some(first) = seen.get(&id) {
            row.problems.push(format!("duplicate_of_row:{first}"));
            counts.invalid += 1;
            out_rows.push(row);
            continue;
        }
        seen.insert(id.clone(), number);
        review.add((number, &id, target.map(|s| s.gone)))?;
        row.id = Some(id.clone());
        let mut writes = Vec::new();
        match target {
            None => {
                let mut values: Vec<(&str, Value)> = read
                    .fields
                    .iter()
                    .map(|(c, t)| (*c, Value::text(t)))
                    .collect();
                if let Some(d) = &read.verified_on {
                    values.push(("verified_on", Value::text(d)));
                }
                writes.push(Write::add_with_id("contacts_household", id.clone(), values));
                row.status = RowStatus::New;
            }
            Some(s) if s.gone && !import.restore_removed => {
                row.status = RowStatus::PreviouslyRemoved;
                counts.previously_removed += 1;
                out_rows.push(row);
                continue;
            }
            Some(s) => {
                let mut values: Vec<(&str, Value)> = Vec::new();
                for (c, t) in &read.fields {
                    if s.text(c) != Some(t.as_str()) {
                        review.add((c, s.text(c)))?;
                        values.push((*c, Value::text(t)));
                        row.changes.push(*c);
                    }
                }
                if let Some(d) = &read.verified_on {
                    if s.verified_on.as_deref() != Some(d.as_str()) {
                        review.add(("verified_on", &s.verified_on))?;
                        values.push(("verified_on", Value::text(d)));
                        row.changes.push("verified_on");
                    }
                }
                if s.gone {
                    values.push(("gone", Value::Bool(false)));
                    row.changes.push("restored");
                    restored += 1;
                }
                if !values.is_empty() {
                    writes.push(Write::set("contacts_household", id.clone(), values));
                }
            }
        }
        let mut tags_change = false;
        for t in &read.tags {
            let tid = tag_id(&id, t);
            let existing = tag_rows.get(&tid);
            review.add((t, existing.map(|p| p.gone)))?;
            match existing {
                Some(p) if !p.gone => {}
                Some(_) => {
                    writes.push(Write::set("contacts_tag", tid, [("gone", false.into())]));
                    tags_change = true;
                }
                None => {
                    writes.push(Write::add(
                        "contacts_tag",
                        [("household", Value::from(&id)), ("tag", Value::text(t))],
                    ));
                    tags_change = true;
                }
            }
        }
        if tags_change && row.status != RowStatus::New {
            row.changes.push("tags");
        }
        if let Some(y) = &year {
            let cid = card_year_id(&id, y);
            let current = year_rows.get(&cid);
            review.add((y, current.map(|r| (r.include, r.gone))))?;
            let write = match current {
                Some(r) => {
                    let mut values: Vec<(&str, Value)> = Vec::new();
                    if !r.include {
                        values.push(("include", Value::Bool(true)));
                    }
                    if r.gone {
                        values.push(("gone", Value::Bool(false)));
                    }
                    (!values.is_empty()).then(|| Write::set("contacts_card_year", cid, values))
                }
                None => Some(Write::add(
                    "contacts_card_year",
                    [
                        ("household", Value::from(&id)),
                        ("year", Value::text(y)),
                        ("include", Value::Bool(true)),
                    ],
                )),
            };
            if let Some(w) = write {
                writes.push(w);
                if row.status != RowStatus::New {
                    row.changes.push("card_year");
                }
            }
        }
        if row.status != RowStatus::New {
            row.status = if writes.is_empty() {
                RowStatus::Unchanged
            } else {
                RowStatus::Update
            };
        }
        match row.status {
            RowStatus::New => counts.new += 1,
            RowStatus::Update => counts.update += 1,
            _ => counts.unchanged += 1,
        }
        if !row.missing_address.is_empty() {
            counts.missing_address += 1;
        }
        if !writes.is_empty() {
            groups.push(writes);
        }
        out_rows.push(row);
    }
    Ok(Plan {
        preview: CsvPreview {
            revision: review.revision(),
            headers,
            columns,
            has_label,
            counts,
            rows: out_rows,
        },
        groups,
        restored,
    })
}

/// Roughly how much change text a write makes, to keep entries small enough for a bundle.
fn write_size(w: &Write) -> usize {
    let values = match w {
        Write::Add { values, .. } | Write::Set { values, .. } => values.as_slice(),
        Write::Gone { .. } => &[],
    };
    values
        .iter()
        .map(|(c, v)| c.len() + v.to_json_text().map_or(0, |t| t.len()) + 120)
        .fold(200, usize::saturating_add)
}

/// Saves each household's writes, as few entries as fit `ENTRY_BUDGET`, a household never split between two,
/// all inside the caller's transaction. An entry that adds a household is of kind `add`, else `edit`.
fn save_chunks(
    conn: &Connection,
    who: &Who,
    groups: Vec<Vec<Write>>,
    now: Moment,
    entries: &mut Vec<EntryId>,
) -> Result<()> {
    let mut chunk: Vec<Write> = Vec::new();
    let mut size = 0usize;
    let mut flush = |chunk: &mut Vec<Write>| -> Result<()> {
        if chunk.is_empty() {
            return Ok(());
        }
        let kind = if chunk.iter().any(|w| matches!(w, Write::Add { .. })) {
            Kind::Add
        } else {
            Kind::Edit
        };
        let (entry, _) = save_in(conn, who, kind, std::mem::take(chunk), None, now)?;
        entries.extend(entry.map(|e| e.id));
        Ok(())
    };
    for group in groups {
        let s = group.iter().map(write_size).fold(0, usize::saturating_add);
        if !chunk.is_empty() && size.saturating_add(s) > ENTRY_BUDGET {
            flush(&mut chunk)?;
            size = 0;
        }
        size = size.saturating_add(s);
        chunk.extend(group);
    }
    flush(&mut chunk)
}

// ----- exporting -----

/// The shape of an exported file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    /// Every column Homefellow keeps, read back by an import as it was written.
    #[default]
    Generic,
    /// Shutterfly's address book upload.
    Shutterfly,
    /// Minted's address book upload.
    Minted,
    /// Avery 5160 labels' mail merge.
    Avery,
}

impl ExportFormat {
    /// The header row.
    pub fn headers(self) -> &'static [&'static str] {
        match self {
            ExportFormat::Generic => &[
                "Label",
                "Greeting",
                "Members",
                "Street 1",
                "Street 2",
                "City",
                "Region",
                "Postal Code",
                "Country",
                "Phone",
                "Email",
                "Notes",
                "Tags",
                "Verified On",
            ],
            ExportFormat::Shutterfly => &[
                "Name",
                "Address Line 1",
                "Address Line 2",
                "City",
                "State",
                "Zip Code",
                "Country",
            ],
            ExportFormat::Minted => &[
                "Name on Envelope",
                "Street Address 1",
                "Street Address 2",
                "City",
                "State/Province",
                "Zip/Postal Code",
                "Country",
                "Email",
            ],
            ExportFormat::Avery => &[
                "Envelope Name",
                "Address 1",
                "Address 2",
                "City",
                "State",
                "Postal Code",
                "Country",
            ],
        }
    }

    /// A household's row.
    fn cells(self, c: &Contact) -> Vec<String> {
        let o = |v: &Option<String>| v.clone().unwrap_or_default();
        let address = [
            c.label.clone(),
            o(&c.street1),
            o(&c.street2),
            o(&c.city),
            o(&c.region),
            o(&c.postal_code),
            o(&c.country),
        ];
        match self {
            ExportFormat::Generic => vec![
                c.label.clone(),
                o(&c.greeting),
                o(&c.members),
                o(&c.street1),
                o(&c.street2),
                o(&c.city),
                o(&c.region),
                o(&c.postal_code),
                o(&c.country),
                o(&c.phone),
                o(&c.email),
                o(&c.notes),
                c.tags.join("; "),
                o(&c.verified_on),
            ],
            ExportFormat::Shutterfly | ExportFormat::Avery => address.to_vec(),
            ExportFormat::Minted => {
                let mut v = address.to_vec();
                v.push(o(&c.email));
                v
            }
        }
    }
}

/// What to export.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CsvExport {
    /// The file's shape: `generic` (the default), `shutterfly`, `minted` or `avery`.
    #[serde(default)]
    pub format: ExportFormat,
    /// Only households with this tag.
    #[serde(default)]
    pub tag: Option<String>,
    /// Only households on this year's card list.
    #[serde(default)]
    pub year: Option<String>,
    /// Leave out households missing a street, city or postal code.
    #[serde(default)]
    pub only_complete: bool,
}

/// An exported file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CsvExported {
    /// The file's text.
    pub csv: String,
    /// Its shape.
    pub format: ExportFormat,
    /// The households in it.
    pub rows: usize,
    /// Households left out for missing part of their address (`only_complete`).
    pub left_out: usize,
    /// Households in it that are missing part of their address.
    pub missing_address: usize,
}

impl Store {
    /// What importing a CSV file would do, row by row, changing nothing. Refused on a family screen
    /// (`NotOnAScreen`) and on a child's phone (`ChildsDevice`), whose imports are a grown-up's.
    pub fn contacts_preview_csv(&self, import: &CsvImport) -> Result<CsvPreview> {
        self.refuse_on_screen()?;
        if matches!(self.role()?, Role::Child | Role::Node) {
            return refuse(Refusal::ChildsDevice);
        }
        Ok(plan(&self.conn, import)?.preview)
    }

    /// Imports a CSV file into the address book, as `contacts_preview_csv` says it would, in one transaction of
    /// as many entries as it needs (each fitting a bundle), by `by` with the actor `import:contacts_csv`.
    /// Importing the same file again records nothing. A file with no column for the label is
    /// `Refused(Blank)`. A grown-up's.
    pub fn contacts_import_csv(
        &mut self,
        by: &RowId,
        import: &CsvImport,
        opts: &SaveOptions,
    ) -> Result<CsvImported> {
        opts.check()?;
        let now = self.now();
        let tx = crate::save::EntryWrite::begin(self)?;
        if let Some((log, _)) = used_token(&tx, opts)? {
            return Ok(CsvImported {
                entries: log.into_iter().collect(),
                repeated: true,
                ..CsvImported::default()
            });
        }
        crate::save::check_device_can_save(&tx)?;
        contacts::check_writable(&tx)?;
        let plan = plan(&tx, import)?;
        if import
            .revision
            .as_ref()
            .is_some_and(|seen| *seen != plan.preview.revision)
        {
            return refuse(Refusal::RecordChanged);
        }
        if !plan.preview.has_label {
            return refuse(Refusal::Blank { field: "label" });
        }
        let who = Who {
            by: Some(by.clone()),
            actor: Some(IMPORT_ACTOR.to_owned()),
        };
        let mut entries = Vec::new();
        save_chunks(&tx, &who, plan.groups, now, &mut entries)?;
        record_extras(&tx, opts, entries.first(), &[])?;
        tx.commit()?;
        let c = &plan.preview.counts;
        Ok(CsvImported {
            entries,
            added: c.new,
            updated: c.update,
            unchanged: c.unchanged,
            restored: plan.restored,
            previously_removed: c.previously_removed,
            invalid: c.invalid,
            repeated: false,
        })
    }

    /// The address book as a CSV file in one of the printers' shapes, by label, households that aren't gone only,
    /// filtered by tag and year's card list. Refused on a family screen.
    pub fn contacts_export_csv(&self, export: &CsvExport) -> Result<CsvExported> {
        let list = self.contacts_list(&ContactsFilter {
            tag: export.tag.clone(),
            year: export.year.clone(),
            ..ContactsFilter::default()
        })?;
        let mut rows = vec![export
            .format
            .headers()
            .iter()
            .map(|h| (*h).to_owned())
            .collect::<Vec<_>>()];
        let (mut left_out, mut missing) = (0, 0);
        for c in &list {
            if !c.missing_address.is_empty() {
                if export.only_complete {
                    left_out += 1;
                    continue;
                }
                missing += 1;
            }
            rows.push(export.format.cells(c));
        }
        Ok(CsvExported {
            csv: write(&rows),
            format: export.format,
            rows: rows.len() - 1,
            left_out,
            missing_address: missing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|r| r.iter().map(|c| (*c).to_owned()).collect())
            .collect()
    }

    #[test]
    fn reads_quotes_doubled_quotes_separators_and_line_breaks_inside_quotes() {
        let text = "\u{feff}Name,Address,Notes\r\n\"The Miller Family\",\"12 Oak St, Apt 3\",\"Said \"\"hi\"\"\nat the lake\"\r\n\r\nAunt Sarah,,\n";
        assert_eq!(
            parse(text).unwrap(),
            cells(&[
                &["Name", "Address", "Notes"],
                &[
                    "The Miller Family",
                    "12 Oak St, Apt 3",
                    "Said \"hi\"\nat the lake"
                ],
                &["Aunt Sarah", "", ""],
            ])
        );
    }

    #[test]
    fn reads_lone_carriage_returns_semicolons_and_tabs() {
        assert_eq!(
            parse("a;b\r1;2").unwrap(),
            cells(&[&["a", "b"], &["1", "2"]])
        );
        assert_eq!(
            parse("a\tb\n1\t2, 3").unwrap(),
            cells(&[&["a", "b"], &["1", "2, 3"]])
        );
        // Commas win a tie, and when there's nothing to count.
        assert_eq!(parse("a,b;c").unwrap(), cells(&[&["a", "b;c"]]));
        assert_eq!(parse("solo").unwrap(), cells(&[&["solo"]]));
    }

    #[test]
    fn a_quote_left_open_is_refused() {
        assert!(matches!(
            parse("Name\n\"The Millers"),
            Err(CoreError::Refused(Refusal::Unreadable { .. }))
        ));
    }

    #[test]
    fn a_quoted_empty_cell_is_a_row_and_a_quote_mid_cell_is_text() {
        assert_eq!(parse("\"\"\n").unwrap(), cells(&[&[""]]));
        assert_eq!(parse("a\"b,c").unwrap(), cells(&[&["a\"b", "c"]]));
        assert_eq!(parse("  \"x, y\" ,z").unwrap(), cells(&[&["x, y ", "z"]]));
    }

    #[test]
    fn too_many_rows_or_columns_are_refused() {
        let many_rows = "Name\n".to_owned() + &"x\n".repeat(MAX_CSV_ROWS + 1);
        assert!(matches!(
            parse(&many_rows),
            Err(CoreError::Refused(Refusal::TooMany { what: "rows", .. }))
        ));
        assert!(parse(&("Name\n".to_owned() + &"x\n".repeat(MAX_CSV_ROWS))).is_ok());
        let wide = vec!["c"; MAX_CSV_COLUMNS + 1].join(",");
        assert!(matches!(
            parse(&wide),
            Err(CoreError::Refused(Refusal::TooMany {
                what: "columns",
                ..
            }))
        ));
    }

    #[test]
    fn writing_quotes_what_needs_it_and_defuses_formulas() {
        let out = write(&cells(&[
            &["Label", "Notes"],
            &["The Miller Family", "12 Oak St, Apt 3"],
            &["=HYPERLINK(\"x\")", "+1 555 0100"],
            &["-5", "@home"],
            &["\tTabbed", " padded "],
        ]));
        assert_eq!(
            out,
            "Label,Notes\r\nThe Miller Family,\"12 Oak St, Apt 3\"\r\n\"'=HYPERLINK(\"\"x\"\")\",'+1 555 0100\r\n'-5,'@home\r\n'\tTabbed,\" padded \"\r\n"
        );
        // Read back, every cell is as it was.
        let back: Vec<Vec<String>> = parse(&out)
            .unwrap()
            .into_iter()
            .map(|r| r.iter().map(|c| undefused(c).to_owned()).collect())
            .collect();
        assert_eq!(back[2], ["=HYPERLINK(\"x\")", "+1 555 0100"]);
        assert_eq!(back[3], ["-5", "@home"]);
        assert_eq!(back[4], ["\tTabbed", " padded "]);
    }

    #[test]
    fn common_headers_are_recognised() {
        let f = |h: &str| detect(&header_key(h)).map(CsvField::word);
        for (h, want) in [
            ("Family", "label"),
            ("Household", "label"),
            ("Envelope", "label"),
            ("Name on Envelope", "label"),
            ("Name", "label"),
            ("First Name", "first_name"),
            ("Last Name", "last_name"),
            ("Greeting", "greeting"),
            ("Members", "members"),
            ("Street", "street1"),
            ("Address", "street1"),
            ("Address 1", "street1"),
            ("Address Line 2", "street2"),
            ("Apt", "street2"),
            ("City", "city"),
            ("State", "region"),
            ("State/Province", "region"),
            ("Province", "region"),
            ("ZIP", "postal_code"),
            ("Zip/Postal Code", "postal_code"),
            ("Postal", "postal_code"),
            ("Country", "country"),
            ("Phone", "phone"),
            ("E-mail", "email"),
            ("Notes", "notes"),
            ("Tags", "tags"),
            ("Address 1 - Postal Code", "postal_code"),
            ("Address 1 - Street", "street1"),
            ("Address 1 - Extended Address", "street2"),
            ("E-mail 1 - Value", "email"),
        ] {
            assert_eq!(f(h), Some(want), "{h}");
        }
        assert_eq!(f("Address 1 - Type"), None);
        assert_eq!(f("Birthday"), None);
    }

    #[test]
    fn every_export_reads_back_with_its_columns_recognised() {
        for format in [
            ExportFormat::Generic,
            ExportFormat::Shutterfly,
            ExportFormat::Minted,
            ExportFormat::Avery,
        ] {
            let headers: Vec<String> = format.headers().iter().map(|h| (*h).to_owned()).collect();
            let fields = resolve(&headers, None).unwrap();
            assert!(
                fields.iter().all(Option::is_some),
                "{format:?}: {headers:?} read as {fields:?}"
            );
        }
    }

    #[test]
    fn a_mapping_names_columns_and_leaves_fields_out() {
        let headers: Vec<String> = ["Who", "Name", "Zip"]
            .iter()
            .map(|h| (*h).to_owned())
            .collect();
        let mapping: BTreeMap<String, Option<String>> = [
            ("label".to_owned(), Some("who".to_owned())),
            ("postal_code".to_owned(), None),
        ]
        .into_iter()
        .collect();
        let fields = resolve(&headers, Some(&mapping)).unwrap();
        assert_eq!(fields, [Some(CsvField::Label), None, None]);
        let unknown: BTreeMap<String, Option<String>> =
            [("nickname".to_owned(), Some("Who".to_owned()))]
                .into_iter()
                .collect();
        assert!(matches!(
            resolve(&headers, Some(&unknown)),
            Err(CoreError::Refused(Refusal::UnknownField { .. }))
        ));
        let missing: BTreeMap<String, Option<String>> =
            [("label".to_owned(), Some("Envelope".to_owned()))]
                .into_iter()
                .collect();
        assert!(matches!(
            resolve(&headers, Some(&missing)),
            Err(CoreError::Refused(Refusal::NotThere { .. }))
        ));
    }
}
