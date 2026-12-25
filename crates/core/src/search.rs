//! Finding an entity by name: one search for adding ("Dr Lee" shows the Dr. Lee already there), the screens and
//! Ask. By an entity's name or any other name, in plain form (formats section 2), tolerant of case, accents,
//! punctuation, a missing or extra word and a small slip of the keys; "the dog", "the vet" and "the car" find the
//! only dog, the provider that's someone's vet, the only car. Ranked, with gone entities last.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use homefellow_protocol::{plain_name, RowId, Value};

use crate::error::Result;
use crate::home::{row_id_of, text_of, EntityType};
use crate::schema::{self, ColumnType};
use crate::store::Store;

/// The most results a search returns.
pub const MAX_RESULTS: usize = 50;
/// The longest query looked at, in bytes; the rest is ignored.
const MAX_QUERY: usize = 256;
/// The most words of a query looked at.
const MAX_WORDS: usize = 12;
/// The most entities a search looks through.
const MAX_ENTITIES: i64 = 20_000;

/// Words that say nothing about which one: "the dog" is "dog", and "Paws and Claws" is "Paws & Claws".
const FILLER: &[&str] = &[
    "the", "a", "an", "our", "my", "his", "her", "their", "your", "of", "and",
];
/// Other words for a type: "the pet" is the only animal.
const TYPE_WORDS: &[(&str, EntityType)] = &[
    ("pet", EntityType::Animal),
    ("animal", EntityType::Animal),
    ("vehicle", EntityType::Vehicle),
];

/// One entity a search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// The entity.
    pub id: RowId,
    /// Its name.
    pub name: String,
    /// What matched: its name, another name, its kind/job ("vet"), or a public-facing equipment or provider label.
    pub matched: String,
    /// Its type.
    pub entity_type: EntityType,
    /// Its kind, role or line of work.
    pub kind: Option<String>,
    /// Whether it's gone; gone entities come last.
    pub gone: bool,
    /// How well it matched, out of 100.
    pub score: u32,
}

impl Found {
    /// Keep the actual tied targets for the turn, even when only a few
    /// choices fit in the tool reply.
    pub(crate) fn tied(hits: &[Self]) -> &[Self] {
        let Some(first) = hits.first() else {
            return &[];
        };
        let count = hits.partition_point(|h| h.gone == first.gone && h.score == first.score);
        if count > 1 {
            &hits[..count]
        } else {
            &[]
        }
    }

    /// Results are sorted by active status and relevance. Alphabetical order and row IDs
    /// are useful for browsing, but must never decide which record Ask opens or changes.
    pub(crate) fn unique_best(hits: &[Self]) -> Option<&Self> {
        hits.first().filter(|_| Self::tied(hits).is_empty())
    }
}

/// A query or a name in the form search compares: plain form, accents and punctuation dropped, a possessive's
/// "'s" dropped, filler words dropped, at most twelve words.
pub fn search_words(s: &str) -> Vec<String> {
    let mut cut = s.len().min(MAX_QUERY);
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    let plain = plain_name(&s[..cut]);
    let bare: String = plain.nfd().filter(|c| !is_combining_mark(*c)).collect();
    let mut words = Vec::new();
    let mut all = Vec::new();
    for raw in bare.split(|c: char| c.is_whitespace()) {
        let raw = raw.trim_end_matches(|c: char| !c.is_alphanumeric());
        let raw = raw
            .strip_suffix("'s")
            .or_else(|| raw.strip_suffix("\u{2019}s"))
            .unwrap_or(raw);
        for w in raw.split(|c: char| !c.is_alphanumeric()) {
            if w.is_empty() {
                continue;
            }
            if all.len() < MAX_WORDS {
                all.push(w.to_owned());
            }
            if !FILLER.contains(&w) && words.len() < MAX_WORDS {
                words.push(w.to_owned());
            }
        }
    }
    // A name made only of filler ("An", "My") keeps its words; one with no letters at all (an emoji) is its
    // whole plain form.
    if words.is_empty() {
        words = all;
    }
    if words.is_empty() {
        let whole = bare.trim();
        if !whole.is_empty() {
            words.push(whole.to_owned());
        }
    }
    words
}

/// Split an x only between numbers, so model names like CR-X and X5 stay intact.
fn equipment_words(words: &[String]) -> Vec<&str> {
    let mut result = Vec::new();
    let numeric = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    for (i, word) in words.iter().enumerate() {
        if word == "x"
            && i > 0
            && numeric(&words[i - 1])
            && words.get(i + 1).is_some_and(|s| numeric(s))
        {
            continue;
        }
        if word.contains('x') && word.split('x').all(numeric) {
            result.extend(word.split('x'));
        } else {
            result.push(word.as_str());
        }
    }
    result
}

/// How one query word matches one name word: 0 not at all, else a score out of 10.
fn word_match(q: &str, n: &str) -> u32 {
    if q == n {
        return 10;
    }
    let (ql, nl) = (q.chars().count(), n.chars().count());
    if ql >= 2 && n.starts_with(q) {
        return 8;
    }
    if ql >= 4 && nl >= 4 && one_slip(q, n) {
        return 6;
    }
    0
}

/// Whether two words differ by one letter added, dropped, changed or two swapped. Only short words are compared.
fn one_slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len() > 32 || b.len() > 32 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() && a[i] == b[j] {
        i += 1;
        j += 1;
    }
    if i == a.len() && j == b.len() {
        return true;
    }
    let rest = |x: &[char], y: &[char]| x == y;
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Equal => {
            rest(&a[i + 1..], &b[j + 1..])
                || (i + 1 < a.len()
                    && a[i] == b[j + 1]
                    && a[i + 1] == b[j]
                    && rest(&a[i + 2..], &b[j + 2..]))
        }
        std::cmp::Ordering::Less => rest(&a[i..], &b[j + 1..]),
        std::cmp::Ordering::Greater => rest(&a[i + 1..], &b[j..]),
    }
}

/// How well a query's words match a name's words, out of 100; 0 for no match.
pub fn name_score(q: &[String], n: &[String]) -> u32 {
    if q.is_empty() || n.is_empty() {
        return 0;
    }
    if q == n {
        return 100;
    }
    if q.concat() == n.concat() {
        return 97;
    }
    // Each query word's best match among the name's words, and each name word's among the query's.
    let best =
        |w: &String, among: &[String]| among.iter().map(|o| word_match(w, o)).max().unwrap_or(0);
    let q_scores: Vec<u32> = q.iter().map(|w| best(w, n)).collect();
    let n_hit = n
        .iter()
        .filter(|w| q.iter().any(|o| word_match(o, w) > 0))
        .count();
    let q_hit = q_scores.iter().filter(|s| **s > 0).count();
    let quality = q_scores.iter().sum::<u32>() * 10 / (10 * q.len() as u32).max(1);
    if q_hit == q.len() && n_hit == n.len() {
        // Every word on both sides, some only by a prefix or a slip.
        return 80 + quality.min(10) * 3 / 2;
    }
    if q_hit == q.len() {
        // A word missing from the query: "Lee" for "Dr. Lee".
        let missing = (n.len() - n_hit).min(5) as u32;
        return (60 + quality * 2).saturating_sub(missing * 2).min(90);
    }
    if n_hit == n.len() {
        // An extra word in the query: "Biscuit the beagle".
        let extra = (q.len() - q_hit).min(5) as u32;
        return (55 + quality * 2).saturating_sub(extra * 3).min(85);
    }
    if q_hit > 0 {
        return 20 + (30 * q_hit as u32 / q.len() as u32);
    }
    0
}

/// Ask and the picker use the same Household vocabulary. Automatic matches in
/// guided setup retain the narrower vocabulary used for deduplication.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchMode {
    Browse,
    Ask,
    Edit,
    Resolve,
}

/// Aliases describe a field, never its value. Only the public make and model can also identify
/// the subject of a service link. A room, part number or insurer's type cannot stand for a person.
struct Descriptor {
    label: String,
    aliases: &'static [&'static str],
    subject: bool,
}

impl Descriptor {
    fn plain(label: String) -> Self {
        Self {
            label,
            aliases: &[],
            subject: false,
        }
    }

    fn part(label: &str, value: &str, aliases: &'static [&'static str]) -> Self {
        Self {
            label: format!("{label} · {value}"),
            aliases,
            subject: false,
        }
    }
}

const CABIN_FILTER: &[&str] = &["cabin filter"];
const ENGINE_FILTER: &[&str] = &["engine filter"];

pub(crate) struct KeywordSubjects {
    pub subject: Option<Found>,
    pub rest: Vec<String>,
    pub choices: Vec<Found>,
}

/// Everything search looks through, read once.
struct Candidates {
    /// id → (type, name, gone).
    entities: BTreeMap<RowId, (EntityType, String, bool)>,
    /// id → other names.
    others: BTreeMap<RowId, Vec<String>>,
    /// id → kind, role or line of work.
    kinds: BTreeMap<RowId, String>,
    /// Public equipment and provider descriptors, separate from names.
    descriptors: BTreeMap<RowId, Vec<Descriptor>>,
    /// Exact combinations used by a saved page or a clarification. Never use
    /// fuzzy matching on these (a one-digit difference can select another car).
    qualified: BTreeMap<RowId, Vec<String>>,
    /// (entity or household, provider, job) for each `uses` row that's there.
    uses: Vec<(Option<RowId>, RowId, String)>,
}

impl Candidates {
    /// Prefer the exact subject, including one without a provider. Never
    /// substitute the link belonging to another pet with a similar name.
    fn subjects(&self, owner: &[String], mode: SearchMode) -> BTreeSet<&RowId> {
        let mut exact = BTreeSet::new();
        let mut similar = BTreeSet::new();
        for (id, (ty, name, gone)) in &self.entities {
            if *gone || *ty == EntityType::Provider {
                continue;
            }
            for label in std::iter::once(name).chain(self.others.get(id).into_iter().flatten()) {
                let words = search_words(label);
                if words == owner {
                    exact.insert(id);
                } else if mode == SearchMode::Browse && name_score(owner, &words) >= 80 {
                    similar.insert(id);
                }
            }
            if mode != SearchMode::Resolve
                && (self
                    .descriptors
                    .get(id)
                    .into_iter()
                    .flatten()
                    .any(|d| d.subject && search_words(&d.label) == owner)
                    || self
                        .qualified
                        .get(id)
                        .into_iter()
                        .flatten()
                        .any(|label| search_words(label) == owner))
            {
                exact.insert(id);
            }
        }
        if exact.is_empty() {
            similar
        } else {
            exact
        }
    }
}

/// Other words people use for a kind or a job, by the word stored.
const SYNONYMS: &[(&str, &str)] = &[
    ("pediatrician", "doctor"),
    ("gp", "doctor"),
    ("internet company", "internet"),
    ("internet provider", "internet"),
    ("isp", "internet"),
    ("wifi", "internet"),
    ("landscaper", "landscaping"),
    ("gardener", "landscaping"),
    ("lawn", "landscaping"),
    ("cleaner", "cleaning"),
    ("insurance", "insurer"),
    ("daycare", "childcare"),
    ("nursery", "childcare"),
    ("power company", "electricity"),
    ("electric company", "electricity"),
    ("ac", "air_conditioner"),
    ("a c", "air_conditioner"),
    ("heater", "water_heater"),
    ("bike", "bicycle"),
    ("refrigerator", "fridge"),
    ("stove", "oven"),
    ("range", "oven"),
    ("hvac", "furnace"),
    ("hvac", "heating_and_cooling"),
    ("mechanic", "mechanic"),
    ("garage", "mechanic"),
    ("kitty", "cat"),
    ("puppy", "dog"),
];

/// Exact additional vocabulary for Household and Ask. No stemming of family names, makes, models or codes.
const HOUSEHOLD_WORDS: &[(&str, &[&str])] = &[
    ("vet", &["veterinarian", "vets", "veterinarians"]),
    ("groomer", &["grooming", "groomers"]),
    ("doctor", &["doctors", "physician"]),
    ("dentist", &["dentists"]),
    ("mechanic", &["mechanics", "car repair"]),
    ("insurer", &["policy", "policies"]),
    (
        "washer",
        &["washing machine", "washing machines", "washers"],
    ),
    ("dryer", &["tumble dryer", "dryers"]),
    ("furnace", &["furnaces"]),
    (
        "air_conditioner",
        &["air con", "aircon", "air conditioners", "hvac"],
    ),
    ("fridge", &["refrigerators", "fridges"]),
    ("car", &["cars", "auto"]),
];

/// The words of a list that name a kind or a job, with the column they're from: "air conditioner" → appliance.
fn kind_words(mode: SearchMode) -> Vec<(Vec<String>, EntityType, &'static str)> {
    let mut out = Vec::new();
    for t in [
        EntityType::Animal,
        EntityType::Vehicle,
        EntityType::Appliance,
        EntityType::Provider,
    ] {
        let Some(c) = schema::table(t.as_str()).and_then(|d| d.column(t.kind_column())) else {
            continue;
        };
        if let ColumnType::OneOf(words) = c.ty {
            for w in words.iter().filter(|w| **w != "other") {
                out.push((search_words(&w.replace('_', " ")), t, *w));
                for (other, _) in SYNONYMS.iter().filter(|(_, to)| to == w) {
                    out.push((search_words(other), t, *w));
                }
                if mode != SearchMode::Resolve {
                    if let Some((_, aliases)) = HOUSEHOLD_WORDS.iter().find(|(kind, _)| kind == w) {
                        out.extend(aliases.iter().map(|alias| (search_words(alias), t, *w)));
                    }
                }
            }
        }
    }
    out
}

impl Store {
    fn candidates(&self) -> Result<Candidates> {
        let mut c = Candidates {
            entities: BTreeMap::new(),
            others: BTreeMap::new(),
            kinds: BTreeMap::new(),
            descriptors: BTreeMap::new(),
            qualified: BTreeMap::new(),
            uses: Vec::new(),
        };
        let sql =
            format!(r#"SELECT "id", "type", "name", "gone" FROM "entity" LIMIT {MAX_ENTITIES}"#);
        for r in self.query_rows(&sql, &[])? {
            let (Some(id), Some(t), Some(name)) = (
                r.first().and_then(row_id_of),
                r.get(1)
                    .and_then(|v| v.as_text())
                    .and_then(EntityType::from_word),
                r.get(2).and_then(text_of),
            ) else {
                continue;
            };
            c.entities.insert(
                id,
                (
                    t,
                    name,
                    matches!(r.get(3), Some(Value::Number(1)) | Some(Value::Bool(true))),
                ),
            );
        }
        for r in self.query_rows(
            r#"SELECT "entity", "name" FROM "entity_name" WHERE "gone" IS NOT 1 ORDER BY "id""#,
            &[],
        )? {
            let (Some(e), Some(n)) = (r.first().and_then(row_id_of), r.get(1).and_then(text_of))
            else {
                continue;
            };
            c.others.entry(e).or_default().push(n);
        }
        for t in [
            EntityType::Person,
            EntityType::Animal,
            EntityType::Vehicle,
            EntityType::Appliance,
            EntityType::Provider,
        ] {
            // Only project the fields that a family can look up here. In particular, never
            // index VIN, serial, account, personal notes, or arbitrary custom details.
            let sql = match t {
                EntityType::Vehicle => format!(
                    r#"SELECT v.entity, v.kind, v.make, v.model, CAST(v.year AS TEXT),
                    CASE WHEN v.kind = 'car' THEN json_extract(e.details, '$.cabin_filter_model') END,
                    CASE WHEN v.kind IN ('car','motorcycle') AND json_extract(e.details, '$.powertrain') IS NOT 'electric'
                         THEN json_extract(e.details, '$.engine_filter_model') END
                    FROM vehicle v JOIN entity e ON e.id = v.entity LIMIT {MAX_ENTITIES}"#
                ),
                EntityType::Appliance => format!(
                    r#"SELECT a.entity, a.kind, a.make, a.model, a.location,
                    CASE WHEN a.kind = 'fridge' AND json_extract(e.details, '$.has_water_filter') IS NOT 0
                         THEN json_extract(e.details, '$.water_filter_model')
                         WHEN a.kind IN ('furnace', 'air_conditioner') THEN json_extract(e.details, '$.filter_size') END,
                    CASE WHEN a.kind = 'fridge' AND json_extract(e.details, '$.has_water_filter') IS NOT 0
                         THEN json_extract(e.details, '$.water_filter_location')
                         WHEN a.kind IN ('furnace', 'air_conditioner') THEN json_extract(e.details, '$.filter_location') END
                    FROM appliance a JOIN entity e ON e.id = a.entity LIMIT {MAX_ENTITIES}"#
                ),
                _ => format!(
                    r#"SELECT "entity", "{}" FROM "{}""#,
                    t.kind_column(),
                    t.as_str()
                ),
            };
            for r in self.query_rows(&sql, &[])? {
                let Some(e) = r.first().and_then(row_id_of) else {
                    continue;
                };
                if let Some(k) = r.get(1).and_then(text_of) {
                    c.kinds.insert(e.clone(), k);
                }
                if r.len() >= 4 {
                    let mut terms = r[2..4].iter().filter_map(text_of).collect::<Vec<_>>();
                    if terms.len() == 2 {
                        terms.push(terms.join(" "));
                    }
                    // A page may know only a brand and kind. Keep its Ask
                    // label useful even before the family fills in the room.
                    if t == EntityType::Appliance {
                        if let (Some(make), Some(kind)) =
                            (r.get(2).and_then(text_of), c.kinds.get(&e))
                        {
                            c.qualified
                                .entry(e.clone())
                                .or_default()
                                .push(format!("{make} {}", kind.replace('_', " ")));
                        }
                    }
                    if let (Some((_, name, _)), Some(qualifier)) =
                        (c.entities.get(&e), r.get(4).and_then(text_of))
                    {
                        let labels = c.qualified.entry(e.clone()).or_default();
                        let mut identities = vec![name.clone()];
                        if t == EntityType::Vehicle {
                            identities.extend(terms.iter().cloned());
                        } else if let Some(kind) = c.kinds.get(&e) {
                            let kind = kind.replace('_', " ");
                            if let Some(make) = r.get(2).and_then(text_of) {
                                identities.push(format!("{make} {kind}"));
                            }
                            identities.push(kind);
                        }
                        for identity in identities {
                            labels.push(format!("{identity} {qualifier}"));
                            labels.push(format!("{qualifier} {identity}"));
                        }
                    }
                    let mut terms: Vec<_> = terms
                        .into_iter()
                        .map(|label| Descriptor {
                            label,
                            subject: true,
                            aliases: &[],
                        })
                        .collect();
                    if t == EntityType::Vehicle {
                        for (index, label, aliases) in [
                            (5, "Cabin air filter", CABIN_FILTER),
                            (6, "Engine air filter", ENGINE_FILTER),
                        ] {
                            if let Some(code) = r.get(index).and_then(text_of) {
                                terms.push(Descriptor::part(label, &code, aliases));
                            }
                        }
                    } else {
                        let kind = c.kinds.get(&e).map(String::as_str);
                        let room = r.get(4).and_then(text_of);
                        if let Some(room) = &room {
                            terms.push(Descriptor::plain(room.clone()));
                            if let Some(kind) = kind {
                                terms.push(Descriptor::plain(format!(
                                    "{room} {}",
                                    kind.replace('_', " ")
                                )));
                            }
                        }
                        // The unit and the filter can be in different rooms.
                        let (label, aliases): (&str, &[&str]) = match kind {
                            Some("fridge") => {
                                ("Water filter", &["fridge filter", "refrigerator filter"])
                            }
                            Some("furnace") => ("Air filter", &["hvac filter", "furnace filter"]),
                            _ => (
                                "Air filter",
                                &["hvac filter", "ac filter", "air conditioner filter"],
                            ),
                        };
                        let code = r.get(5).and_then(text_of);
                        let location = r.get(6).and_then(text_of);
                        if let Some(code) = &code {
                            let code_aliases: &[&str] = match kind {
                                Some("furnace") => &[
                                    "hvac filter",
                                    "furnace filter",
                                    "filter size",
                                    "air filter size",
                                ],
                                Some("air_conditioner") => &[
                                    "hvac filter",
                                    "ac filter",
                                    "air conditioner filter",
                                    "filter size",
                                    "air filter size",
                                ],
                                _ => aliases,
                            };
                            terms.push(Descriptor::part(label, code, code_aliases));
                        }
                        if let Some(location) = &location {
                            terms.push(Descriptor::part(label, location, aliases));
                        }
                        if code.is_some() || location.is_some() {
                            for place in room.iter().chain(&location) {
                                terms.push(Descriptor::plain(format!("{place} filter")));
                                terms.push(Descriptor::plain(format!("{place} {label}")));
                            }
                        }
                    }
                    if !terms.is_empty() {
                        c.descriptors.insert(e, terms);
                    }
                }
            }
        }
        for r in self.query_rows(
            r#"SELECT "entity", "provider", "for" FROM "uses" WHERE "gone" IS NOT 1 ORDER BY "entity", "provider", "for""#,
            &[],
        )? {
            if let (Some(p), Some(f)) = (r.get(1).and_then(row_id_of), r.get(2).and_then(text_of)) {
                c.uses.push((r.first().and_then(row_id_of), p, f));
            }
        }
        // A family may enter the practice or the practitioner as the main
        // name. Treat either as a name, including ties between two offices.
        // Keep policy numbers, notes and arbitrary details out of search.
        for row in self.query_rows(
            r#"SELECT p.entity, json_extract(e.details, '$.practice_name'),
                json_extract(e.details, '$.practitioner_name')
                FROM provider p JOIN entity e ON e.id = p.entity
                WHERE p."does" IN ('doctor', 'dentist', 'vet')"#,
            &[],
        )? {
            if let Some(id) = row.first().and_then(row_id_of) {
                c.others
                    .entry(id)
                    .or_default()
                    .extend(row.iter().skip(1).filter_map(text_of));
            }
        }
        for (id, focus) in self.provider_focuses()? {
            let aliases: &[&str] = match focus.id.as_str() {
                "health_insurance" => &["medical insurance"],
                "pediatrician" => &["pediatrics"],
                _ => &[],
            };
            let mut terms = vec![Descriptor {
                label: focus.label,
                aliases,
                subject: false,
            }];
            if focus.id == "car_insurance" {
                terms.push(Descriptor::plain("Auto insurance".into()));
            }
            if focus.id == "home_insurance" {
                terms.push(Descriptor::plain("Homeowners insurance".into()));
            }
            if let Some((_, name, _)) = c.entities.get(&id) {
                for term in &terms {
                    c.qualified
                        .entry(id.clone())
                        .or_default()
                        .push(format!("{name} {}", term.label));
                }
            }
            c.descriptors.insert(id, terms);
        }
        // A saved provider page can identify a namesake by its linked
        // patient or vehicle. Match the whole label using only current links.
        if !self.hides_private()? {
            for (subject, provider, _) in &c.uses {
                let Some((_, who, false)) = subject.as_ref().and_then(|id| c.entities.get(id))
                else {
                    continue;
                };
                let Some((EntityType::Provider, name, false)) = c.entities.get(provider) else {
                    continue;
                };
                let labels = c.qualified.entry(provider.clone()).or_default();
                labels.push(format!("{name} ({who})"));
                if let Some(focus) = c.descriptors.get(provider).and_then(|terms| terms.first()) {
                    labels.push(format!("{name} ({}, {who})", focus.label));
                }
            }
        }
        Ok(c)
    }

    /// Finds entities by name, kind, job, specialty, coverage or equipment detail, best first, gone ones last; at most `limit` (and at most
    /// [`MAX_RESULTS`]). An empty query finds nothing.
    pub fn find(&self, query: &str, limit: usize) -> Result<Vec<Found>> {
        self.find_in(query, limit.min(MAX_RESULTS), SearchMode::Browse)
    }

    pub(crate) fn find_for_ask(&self, query: &str) -> Result<Vec<Found>> {
        self.find_in(query, usize::MAX, SearchMode::Ask)
    }

    /// The same vocabulary as Ask, with no typo or prefix guesses for a write.
    pub(crate) fn household_edit_target(&self, query: &str) -> Result<Option<Found>> {
        let hits = self.find_in(query, 2, SearchMode::Edit)?;
        Ok(Found::unique_best(&hits)
            .filter(|hit| hit.score >= 80)
            .cloned())
    }

    pub(crate) fn find_for_resolution(&self, query: &str, limit: usize) -> Result<Vec<Found>> {
        self.find_in(query, limit.min(MAX_RESULTS), SearchMode::Resolve)
    }

    /// Resolve keyword filters on one snapshot. A calendar hit for one record
    /// cannot decide between two possible Household subjects. Prefer the full
    /// label ("garage fridge") over an ambiguous keyword ("fridge").
    pub(crate) fn keyword_subjects(&self, words: &[String]) -> Result<KeywordSubjects> {
        self.refuse_on_screen()?;
        let candidates = self.candidates()?;
        let rank = |terms: &[String]| Self::rank(&candidates, terms, usize::MAX, SearchMode::Ask);
        let mut matches = rank(words);
        let mut subject = None;
        let mut rest = Vec::new();
        let mut tied = Vec::new();
        for word in words {
            let terms = std::slice::from_ref(word);
            let hits = if words.len() == 1 {
                matches.clone()
            } else {
                rank(terms)
            };
            if !Found::tied(&hits).is_empty() && !hits[0].gone {
                if tied.is_empty() {
                    tied = hits;
                }
                rest.push(word.clone());
                continue;
            }
            // Preserve the calendar's narrower vocabulary and confidence threshold.
            let names = Self::rank(&candidates, terms, 2, SearchMode::Resolve);
            if let Some(hit) = Found::unique_best(&names)
                .filter(|f| f.score >= 90 && f.entity_type != EntityType::Provider || f.score >= 97)
            {
                subject.get_or_insert_with(|| hit.clone());
            } else {
                rest.push(word.clone());
            }
        }
        if matches.is_empty() && subject.is_none() {
            matches = tied;
        }
        if Found::unique_best(&matches).is_some() || matches.first().is_some_and(|h| h.gone) {
            matches.clear();
        }
        if !matches.is_empty() {
            subject = None;
        }
        Ok(KeywordSubjects {
            subject,
            rest,
            choices: matches,
        })
    }

    fn find_in(&self, query: &str, limit: usize, mode: SearchMode) -> Result<Vec<Found>> {
        self.refuse_on_screen()?;
        let q = search_words(query);
        if q.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let c = self.candidates()?;
        let hits = Self::rank(&c, &q, limit, mode);
        if mode == SearchMode::Edit {
            let Some(target) = Found::unique_best(&hits) else {
                return Ok(Vec::new());
            };
            // Removing near matches may promote a different record. Use the
            // same snapshot to ensure Ask would open the proposed target.
            let page = Self::rank(&c, &q, 2, SearchMode::Ask);
            if Found::unique_best(&page).is_none_or(|hit| hit.id != target.id) {
                return Ok(Vec::new());
            }
        }
        Ok(hits)
    }

    fn rank(c: &Candidates, q: &[String], limit: usize, mode: SearchMode) -> Vec<Found> {
        let mut best: BTreeMap<RowId, (u32, String)> = BTreeMap::new();
        let mut offer = |id: &RowId, score: u32, matched: &str| {
            if score == 0 {
                return;
            }
            let e = best.entry(id.clone()).or_insert((0, String::new()));
            if score > e.0 {
                *e = (score, matched.to_owned());
            }
        };
        // In a tool call, dropping an unmatched qualifier (especially a room
        // or year) can silently select the wrong page. Browsing may show near misses.
        let score_name = |name: &str| {
            let words = search_words(name);
            if mode == SearchMode::Edit && words != q {
                return 0;
            }
            let score = name_score(q, &words);
            if mode == SearchMode::Ask
                && score < 97
                && !q.iter().all(|w| {
                    words.iter().any(|n| {
                        w == n || (!w.chars().any(|c| c.is_ascii_digit()) && word_match(w, n) > 0)
                    })
                })
            {
                return 0;
            }
            score
        };
        let household = matches!(mode, SearchMode::Ask | SearchMode::Edit);
        let mut named = false;
        for (id, (_, name, gone)) in &c.entities {
            for label in std::iter::once(name).chain(c.others.get(id).into_iter().flatten()) {
                let score = score_name(label);
                named |= !gone && score == 100;
                offer(id, score, label);
            }
        }
        if mode != SearchMode::Resolve {
            for (id, labels) in &c.qualified {
                if let Some(label) = labels.iter().find(|label| search_words(label) == q) {
                    // An exact saved name on another page must not silently
                    // win over the full, qualified label on the open page.
                    offer(id, if household && named { 100 } else { 98 }, label);
                }
            }
        }
        let wanted = equipment_words(q);
        let mut part_words = wanted.clone();
        let plural = mode != SearchMode::Resolve && part_words.last() == Some(&"filters");
        if plural {
            *part_words.last_mut().unwrap() = "filter";
        }
        let phrase = part_words.join(" ");
        let allow_prefix = mode != SearchMode::Edit && !phrase.bytes().any(|b| b.is_ascii_digit());
        for (id, terms) in &c.descriptors {
            for term in terms {
                if mode != SearchMode::Resolve && term.aliases.contains(&phrase.as_str()) {
                    offer(id, 94, &term.label);
                    continue;
                }
                let tokens = search_words(&term.label);
                let words = equipment_words(&tokens);
                if plural
                    && mode != SearchMode::Edit
                    && !term.subject
                    && words
                        .windows(part_words.len())
                        .any(|part| part == part_words)
                {
                    offer(id, 85, &term.label);
                }
                // Preserve order and repeated dimensions. Never autocorrect a part number.
                if words.windows(wanted.len()).any(|part| {
                    part.iter().zip(&wanted).all(|(s, w)| {
                        w == s
                            || (allow_prefix
                                && w.len() >= 2
                                && !w.bytes().any(|b| b.is_ascii_digit())
                                && s.starts_with(w))
                    })
                }) {
                    let exact_value = mode != SearchMode::Resolve
                        && term.label.split_once(" · ").is_some_and(|(_, value)| {
                            equipment_words(&search_words(value)) == wanted
                        });
                    if mode == SearchMode::Edit && wanted != words && !exact_value {
                        continue;
                    }
                    offer(
                        id,
                        if household && named && term.subject && wanted == words {
                            100
                        } else if wanted == words || exact_value {
                            94
                        } else {
                            85
                        },
                        &term.label,
                    );
                }
            }
        }
        // A generic label can also be a saved name ("The fridge"). In a
        // tool call all matching records must tie, including the one with
        // that name. Keep the picker's ordinary relevance ordering.
        let kinds = kind_words(mode);
        for (words, t, word) in &kinds {
            if *words != q {
                continue;
            }
            let mut ids: BTreeSet<RowId> = c
                .entities
                .iter()
                .filter(|(id, (et, _, gone))| {
                    et == t && !gone && c.kinds.get(*id).map(String::as_str) == Some(*word)
                })
                .map(|(id, _)| id.clone())
                .collect();
            if *t == EntityType::Provider {
                ids.extend(
                    c.uses
                        .iter()
                        .filter(|(subject, _, f)| {
                            f == word
                                && subject
                                    .as_ref()
                                    .is_none_or(|id| c.entities.get(id).is_some_and(|e| !e.2))
                        })
                        .map(|(_, p, _)| p.clone())
                        .filter(|p| c.entities.get(p).is_some_and(|e| !e.2)),
                );
            }
            let score = if household {
                100
            } else if ids.len() == 1 {
                92
            } else {
                70
            };
            for id in &ids {
                offer(id, score, word);
            }
        }
        for (w, t) in TYPE_WORDS {
            if q.len() == 1 && q[0] == *w {
                let ids: Vec<&RowId> = c
                    .entities
                    .iter()
                    .filter(|(_, (et, _, gone))| et == t && !gone)
                    .map(|(id, _)| id)
                    .collect();
                let score = if household {
                    100
                } else if ids.len() == 1 {
                    90
                } else {
                    65
                };
                for id in ids {
                    offer(id, score, w);
                }
            }
        }
        // A subject plus a role or coverage is a relationship, not a
        // partial provider name. In particular a clinician called Jo is
        // irrelevant to Jo's health policy, even if she has no policy yet.
        let mut targeted = false;
        let mut related = BTreeSet::new();
        if q.len() >= 2 {
            for (words, t, word) in &kinds {
                if *t != EntityType::Provider
                    || words.len() >= q.len()
                    || q[q.len() - words.len()..] != words[..]
                {
                    continue;
                }
                let owner = &q[..q.len() - words.len()];
                let mut subjects = c.subjects(owner, mode);
                let mut coverage = None;
                if subjects.is_empty() && *word == "insurer" && mode != SearchMode::Resolve {
                    // Use known coverage names even if no such plan exists yet.
                    let choices =
                        crate::labels::detail_choices("coverage_type").unwrap_or_default();
                    for label in choices
                        .iter()
                        .filter(|v| v.id != "other")
                        .map(|v| v.label.as_str())
                        .chain([
                            "medical insurance",
                            "auto insurance",
                            "homeowners insurance",
                        ])
                    {
                        let terms = search_words(label);
                        if let Some(prefix) =
                            q.strip_suffix(terms.as_slice()).filter(|p| !p.is_empty())
                        {
                            subjects = c.subjects(prefix, mode);
                            coverage = Some(terms);
                            break;
                        }
                    }
                }
                if subjects.is_empty() {
                    continue;
                }
                targeted = true;
                // Two cars with the same model are ambiguous even if only one
                // has a mechanic. Ask which vehicle before returning any number.
                if matches!(mode, SearchMode::Ask | SearchMode::Edit) && subjects.len() > 1 {
                    for id in subjects {
                        related.insert(id);
                        offer(id, 95, &c.entities[id].1);
                    }
                    continue;
                }
                for (subject, provider, job) in &c.uses {
                    let Some(id) = subject else { continue };
                    if job != word
                        || !subjects.contains(id)
                        || c.entities.get(provider).is_none_or(|e| e.2)
                    {
                        continue;
                    }
                    if let Some(required) = &coverage {
                        let fits = c.descriptors.get(provider).into_iter().flatten().any(|d| {
                            search_words(&d.label) == *required
                                || d.aliases.iter().any(|a| search_words(a) == *required)
                        });
                        if !fits {
                            continue;
                        }
                    }
                    let name = &c.entities[id].1;
                    let role = coverage
                        .as_ref()
                        .map_or_else(|| word.replace('_', " "), |v| v.join(" "));
                    related.insert(provider);
                    offer(provider, 95, &format!("{name}'s {role}"));
                }
            }
        }
        if targeted {
            best.retain(|id, (score, _)| related.contains(id) || *score >= 98);
        }
        let mut found: Vec<Found> = best
            .into_iter()
            .filter_map(|(id, (score, matched))| {
                let (t, name, gone) = c.entities.get(&id)?.clone();
                Some(Found {
                    kind: c.kinds.get(&id).cloned(),
                    id,
                    name,
                    matched,
                    entity_type: t,
                    gone,
                    score,
                })
            })
            .collect();
        if mode != SearchMode::Browse {
            found.retain(|hit| hit.entity_type != EntityType::Provider || hit.score >= 60);
        } else if q.len() > 1 && found.iter().any(|hit| !hit.gone && hit.score >= 95) {
            // A precise result for "Oak Dental" shouldn't also offer a
            // one-tap call to Oak Plumbing just because they share "Oak".
            // Keep the broader suggestions when there is no strong hit.
            found.retain(|hit| hit.score >= 70);
        }
        found.sort_by(|a, b| {
            (
                a.gone,
                std::cmp::Reverse(a.score),
                a.name.to_lowercase(),
                &a.id,
            )
                .cmp(&(
                    b.gone,
                    std::cmp::Reverse(b.score),
                    b.name.to_lowercase(),
                    &b.id,
                ))
        });
        found.truncate(limit);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        search_words(s)
    }

    #[test]
    fn words_are_plain_bare_and_without_filler() {
        assert_eq!(w("  Dr. Lee "), vec!["dr", "lee"]);
        assert_eq!(w("José's VET"), vec!["jose", "vet"]);
        assert_eq!(w("The Honda"), vec!["honda"]);
        assert_eq!(w("Paws & Claws"), vec!["paws", "claws"]);
        assert_eq!(w("Biscuit’s"), vec!["biscuit"]);
        assert_eq!(w("the"), vec!["the"]);
        assert_eq!(w("An"), vec!["an"]);
        assert_eq!(w(" 🐟 "), vec!["🐟"]);
        assert!(w("").is_empty());
        assert!(w(&"a b ".repeat(100)).len() <= MAX_WORDS);
        // A query cut inside a character is cut before it.
        let long = "é".repeat(200);
        assert!(!w(&long).is_empty());
    }

    #[test]
    fn slips_and_scores() {
        assert!(one_slip("biscut", "biscuit"));
        assert!(one_slip("bsicuit", "biscuit"));
        assert!(one_slip("biscuit", "biscuits"));
        assert!(one_slip("biscuyt", "biscuit"));
        assert!(!one_slip("bisc", "biscuit"));
        assert!(!one_slip("abcd", "dcba"));
        assert_eq!(name_score(&w("Dr Lee"), &w("Dr. Lee")), 100);
        assert!(name_score(&w("lee"), &w("Dr. Lee")) >= 60);
        assert!(name_score(&w("Biscuit the beagle"), &w("Biscuit")) >= 55);
        assert_eq!(name_score(&w("Jo"), &w("Sam")), 0);
        assert!(name_score(&w("drlee"), &w("Dr Lee")) > name_score(&w("lee"), &w("Dr Lee")));
    }
}
