//! Shared lists: things to get or pack, with no dates and no reminders. Each item is its own row, its id made
//! from the list and its words in their plain form, so two people adding at once both keep theirs, and "Milk"
//! added on two phones is one item. Ticked items fold away and come back as one-tap chips. Who added each is
//! worked out from the record, never stored.
//!
//! Anyone can add and tick (a shared device and a child's included); making, renaming and removing lists,
//! and editing or removing items, are a grown-up's (`limits`).

use std::collections::{BTreeMap, BTreeSet};

use homefellow_protocol::{EffectiveClock, Kind, Moment, RowId, Value};
use serde::{Deserialize, Serialize};

use crate::due::effective;
use crate::edits::{refuse, short_text, Done, Refusal};
use crate::error::Result;
use crate::home::{row_id_of, text_of};
use crate::save::{SaveOptions, Who, Write};
use crate::store::Store;

/// A personal list editor submits its entire decision once. New lists
/// require an explicit visibility choice. Edits leave untouched fields
/// alone so an icon change cannot undo another adult's privacy change.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ListForm {
    Create {
        name: String,
        icon: Option<String>,
        private: bool,
    },
    Change {
        list: RowId,
        name: Option<String>,
        icon: Option<String>,
        private: Option<bool>,
    },
}

/// The size of the ranked history retained for the original list reply.
pub const MAX_CHIPS: usize = 12;
/// The short Add again row on a personal device or Family Screen.
const MAX_SUGGESTIONS: usize = 6;
/// The most items one save adds (one per pause in dictation, at most).
pub const MAX_ITEMS_PER_SAVE: usize = 50;
/// The Groceries list's name, as made the first time something is added to it.
pub const GROCERIES: &str = "Groceries";

/// The Groceries list's id: the same on every device, so two phones that make it at once make one list.
pub fn groceries_id() -> RowId {
    crate::schema::made_from("list", &["groceries"])
}

/// Who added an item: a person, or a shared device (which belongs to no one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Adder {
    /// The person, when a person added it.
    pub person: Option<RowId>,
    /// The shared device's name, when it was added on one.
    pub screen: Option<String>,
    /// When, by that device's clock.
    pub at: Moment,
}

/// One item on a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// Its id.
    pub id: RowId,
    /// Its words.
    pub text: String,
    /// Whether it's ticked off.
    pub ticked: bool,
    /// Who added it last.
    pub added: Option<Adder>,
}

/// A list as its page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListView {
    /// Its id.
    pub id: RowId,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Option<String>,
    /// Whether it's the Groceries list, which comes first.
    pub groceries: bool,
    /// Whether it has been made yet: Groceries is offered before anything is added to it.
    pub made: bool,
    /// Whether it's private: never shown on a family screen.
    pub private: bool,
    /// What's still to get, the newest first.
    pub to_get: Vec<Item>,
    /// What's ticked off, the latest ticked first.
    pub ticked: Vec<Item>,
    /// History excluding items still to get. Includes ticked items for original readers.
    pub chips: Vec<String>,
    /// Ready for Add again. Anything visible already has a one-tap action.
    pub suggestions: Vec<String>,
}

/// A list in the list of lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListSummary {
    /// Its id.
    pub id: RowId,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: Option<String>,
    /// Whether it's the Groceries list.
    pub groceries: bool,
    /// Whether it has been made yet.
    pub made: bool,
    /// Whether it's private: never shown on a family screen.
    pub private: bool,
    /// How many things are still to get.
    pub to_get: usize,
    /// The people who added what's still to get, the latest first, at most three.
    pub added_by: Vec<RowId>,
}

/// Ask reads and edits resolve against the same visible lists. A tie belongs to
/// the family to resolve, even if a later tool call omits the name.
pub(crate) fn resolve_list<'a>(
    lists: &'a [ListSummary],
    name: &str,
    unresolved: &mut BTreeSet<RowId>,
) -> std::result::Result<Option<&'a ListSummary>, String> {
    use crate::search::{name_score, search_words};
    use homefellow_protocol::plain_name;
    let plain = plain_name(name);
    let words = search_words(name);
    let mut best = 0;
    let mut matches = Vec::new();
    for list in lists {
        let score = if plain_name(&list.name) == plain {
            100
        } else {
            name_score(&words, &search_words(&list.name))
        };
        if score > best {
            best = score;
            matches.clear();
        }
        if score >= 60 && score == best {
            matches.push(list);
        }
    }
    match matches.as_slice() {
        [] => Ok(None),
        [only] => Ok(Some(*only)),
        _ => {
            unresolved.extend(matches.iter().map(|list| list.id.clone()));
            let choices = matches
                .iter()
                .take(5)
                .map(|list| {
                    let kind = if list.groceries { "built-in" } else { "custom" };
                    format!("{:?} ({kind})", list.name)
                })
                .collect::<Vec<_>>()
                .join(", ");
            Err(format!("Several lists match {name:?}, including {choices}. Choose the intended list in Lists."))
        }
    }
}

/// One standing add of an item, as read from the record.
struct Add {
    row: RowId,
    by: Option<RowId>,
    device: String,
    at: Moment,
    clock: Option<EffectiveClock>,
}

pub(crate) enum ItemChange {
    Tick(bool),
    Remove,
}

fn item_id(list: &RowId, plain: &str) -> RowId {
    crate::schema::made_from("list_item", &[&list.to_text(), plain])
}

impl Store {
    /// Every list, Groceries first (offered even before it's made), then by name.
    pub fn lists(&self) -> Result<Vec<ListSummary>> {
        let mut out = Vec::new();
        let mut groceries = None;
        for r in self.rows("list", false)? {
            let Ok(id) = RowId::parse(&r.id) else {
                continue;
            };
            let view = self.list(&id)?;
            let Some(v) = view else { continue };
            let mut by = Vec::new();
            for i in &v.to_get {
                if let Some(p) = i.added.as_ref().and_then(|a| a.person.clone()) {
                    if !by.contains(&p) && by.len() < 3 {
                        by.push(p);
                    }
                }
            }
            let s = ListSummary {
                id: id.clone(),
                name: v.name,
                icon: v.icon,
                groceries: v.groceries,
                made: true,
                private: v.private,
                to_get: v.to_get.len(),
                added_by: by,
            };
            if s.groceries {
                groceries = Some(s);
            } else {
                out.push(s);
            }
        }
        out.sort_by(|a, b| {
            homefellow_protocol::plain_name(&a.name)
                .cmp(&homefellow_protocol::plain_name(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        let first = groceries.unwrap_or(ListSummary {
            id: groceries_id(),
            name: GROCERIES.into(),
            icon: Some("cart".into()),
            groceries: true,
            made: false,
            private: false,
            to_get: 0,
            added_by: Vec::new(),
        });
        out.insert(0, first);
        Ok(out)
    }

    /// One list, with its items and chips. Groceries is there before it's made, empty. Private lists are hidden
    /// when this device is on a family screen.
    pub fn list(&self, id: &RowId) -> Result<Option<ListView>> {
        let row = self.row("list", id)?.filter(|r| !crate::home::is_gone(r));
        let groceries = *id == groceries_id();
        let (name, icon, made, private) = match &row {
            Some(r) => (
                text_of(r.get("name")).unwrap_or_default(),
                text_of(r.get("icon")),
                true,
                !groceries && matches!(r.get("private"), Value::Bool(true) | Value::Number(1)),
            ),
            None if groceries => (GROCERIES.to_owned(), Some("cart".to_owned()), false, false),
            None => return Ok(None),
        };
        if private && self.hides_private()? {
            return Ok(None);
        }
        let items = self.query_rows(
            r#"SELECT "id", "text", "ticked", "gone" FROM "list_item" WHERE "list" = ?1"#,
            &[Value::from(id)],
        )?;
        let adds = self.item_adds(id)?;
        let screens = self.screen_names()?;
        // When each was last ticked, and how often it has been ticked off (excluding ticks undone via undo_on_screen).
        let mut ticked_at: BTreeMap<RowId, Option<EffectiveClock>> = BTreeMap::new();
        let mut times: BTreeMap<RowId, usize> = BTreeMap::new();
        for r in self.query_rows(
            r#"SELECT c."row", s."clock", s."stamp" FROM "change" c
               JOIN "log" l ON l."id" = c."log"
               JOIN "entry_state" s ON s."log" = c."log"
               JOIN "list_item" i ON i."id" = c."row"
               WHERE c."table" = 'list_item' AND c."column" = 'ticked' AND c."value" = 'true' AND i."list" = ?1
                 AND s."state" = 'kept' AND s."held" = 0 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")
                 AND (l."actor" IS NULL OR l."actor" NOT LIKE 'screen:undo:%')
                 AND NOT EXISTS (
                     SELECT 1 FROM "log" u JOIN "entry_state" us ON us."log" = u."id"
                     WHERE u."actor" = 'screen:undo:' || c."log" AND u."device" = l."device"
                       AND us."state" = 'kept' AND us."held" = 0
                       AND NOT EXISTS (SELECT 1 FROM "taken_back" ut WHERE ut."log" = u."id")
                 )"#,
            &[Value::from(id)],
        )? {
            let Some(item) = r.first().and_then(row_id_of) else { continue };
            let clock = effective(r.get(1), r.get(2));
            *times.entry(item.clone()).or_default() += 1;
            let e = ticked_at.entry(item).or_insert(None);
            if clock > *e {
                *e = clock;
            }
        }
        let mut to_get = Vec::new();
        let mut ticked = Vec::new();
        let mut past = Vec::new();
        for r in items {
            let Some(item) = r.first().and_then(row_id_of) else {
                continue;
            };
            let text = r.get(1).and_then(text_of).unwrap_or_default();
            let is_ticked = matches!(r.get(2), Some(Value::Number(1)));
            let gone = matches!(r.get(3), Some(Value::Number(1)));
            let add = adds.get(&item);
            let added = add.map(|a| Adder {
                person: a.by.clone(),
                screen: screens.get(&a.device).cloned(),
                at: a.at,
            });
            let clock = add.and_then(|a| a.clock);
            let i = Item {
                id: item.clone(),
                text: text.clone(),
                ticked: is_ticked,
                added,
            };
            if !gone && !is_ticked {
                to_get.push((clock, i));
            } else {
                if !gone {
                    ticked.push((ticked_at.get(&item).copied().flatten(), i));
                }
                if let Some(n) = times.get(&item) {
                    past.push((*n, ticked_at.get(&item).copied().flatten(), text));
                }
            }
        }
        to_get.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        ticked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        let on_list: BTreeSet<String> = to_get
            .iter()
            .map(|(_, i)| homefellow_protocol::plain_name(&i.text))
            .collect();
        past.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        let mut seen = on_list;
        let chips: Vec<_> = past
            .into_iter()
            .map(|(_, _, t)| t)
            .filter(|t| seen.insert(homefellow_protocol::plain_name(t)))
            .take(MAX_CHIPS)
            .collect();
        let checked: BTreeSet<_> = ticked
            .iter()
            .map(|(_, i)| homefellow_protocol::plain_name(&i.text))
            .collect();
        let suggestions = chips
            .iter()
            .filter(|t| !checked.contains(&homefellow_protocol::plain_name(t)))
            .take(MAX_SUGGESTIONS)
            .cloned()
            .collect();
        Ok(Some(ListView {
            id: id.clone(),
            name,
            icon,
            groceries,
            made,
            private,
            to_get: to_get.into_iter().map(|(_, i)| i).collect(),
            ticked: ticked.into_iter().map(|(_, i)| i).collect(),
            chips,
            suggestions,
        }))
    }

    /// The latest standing add of each item on a list: who made it, on which device, when.
    fn item_adds(&self, list: &RowId) -> Result<BTreeMap<RowId, Add>> {
        let mut out: BTreeMap<RowId, Add> = BTreeMap::new();
        for r in self.query_rows(
            r#"SELECT c."row", l."by", l."device", l."at", s."clock", s."stamp" FROM "change" c JOIN "log" l ON l."id" = c."log"
               JOIN "entry_state" s ON s."log" = c."log" JOIN "list_item" i ON i."id" = c."row"
               WHERE c."table" = 'list_item' AND c."column" = 'gone' AND c."value" = 'false' AND i."list" = ?1
                 AND s."state" = 'kept' AND s."held" = 0 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")"#,
            &[Value::from(list)],
        )? {
            let Some(row) = r.first().and_then(row_id_of) else { continue };
            let (Some(device), Some(at)) = (r.get(2).and_then(text_of), r.get(3).and_then(text_of)) else { continue };
            let Ok(at) = Moment::parse(&at) else { continue };
            let clock = effective(r.get(4), r.get(5));
            let add = Add { row: row.clone(), by: r.get(1).and_then(row_id_of), device, at, clock };
            match out.get(&row) {
                Some(have) if have.clock >= add.clock => {}
                _ => {
                    out.insert(add.row.clone(), add);
                }
            }
        }
        Ok(out)
    }

    /// The name of each shared device, by its id.
    pub(crate) fn screen_names(&self) -> Result<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        for r in self.query_rows(
            r#"SELECT s."id", coalesce(s."name", d."name") FROM "device_settings" s LEFT JOIN "device" d ON d."id" = s."id"
               WHERE s."shared" = 1 AND s."gone" IS NOT 1"#,
            &[],
        )? {
            if let (Some(id), Some(name)) = (r.first().and_then(text_of), r.get(1).and_then(text_of)) {
                out.insert(id, name);
            }
        }
        Ok(out)
    }

    /// Save name, icon and visibility in one history entry. A sync between
    /// app calls can never expose a private name on a Family Screen.
    pub fn save_list(&mut self, who: &Who, form: &ListForm, opts: &SaveOptions) -> Result<Done> {
        match form {
            ListForm::Create {
                name,
                icon,
                private,
            } => self.add_list_with_items(who, name, icon.as_deref(), *private, &[], opts),
            ListForm::Change {
                list,
                name,
                icon,
                private,
            } => self.edit_list(who, list, name.as_deref(), icon.as_deref(), *private, opts),
        }
    }

    /// Makes a list: a name, and a picture. A grown-up's.
    pub fn add_list(
        &mut self,
        who: &Who,
        name: &str,
        icon: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.add_list_with_items(who, name, icon, false, &[], opts)
    }

    /// The list and its initial contents share a history entry and an idempotency token.
    pub(crate) fn add_list_with_items(
        &mut self,
        who: &Who,
        name: &str,
        icon: Option<&str>,
        private: bool,
        items: &[String],
        opts: &SaveOptions,
    ) -> Result<Done> {
        let mut values = vec![("name", short_text("name", name)?)];
        if let Some(i) = icon {
            values.push(("icon", Value::text(i)));
        }
        if private {
            values.push(("private", Value::Bool(true)));
        }
        let list = RowId::random();
        let mut writes = vec![Write::add_with_id("list", list.clone(), values)];
        if !items.is_empty() {
            self.list_item_writes(&list, items, &mut writes)?;
        }
        let saved = self.save_with(who.clone(), Kind::Add, writes, opts)?;
        let id = saved.ids.first().cloned().unwrap_or(list);
        Ok(Done::from_saved(id, &saved))
    }

    /// Renames a list, or changes its picture. A grown-up's.
    pub fn change_list(
        &mut self,
        who: &Who,
        id: &RowId,
        name: Option<&str>,
        icon: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.edit_list(who, id, name, icon, None, opts)
    }

    pub(crate) fn edit_list(
        &mut self,
        who: &Who,
        id: &RowId,
        name: Option<&str>,
        icon: Option<&str>,
        private: Option<bool>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if private == Some(true) && *id == groceries_id() {
            return refuse(Refusal::NotA {
                id: id.to_text(),
                wanted: "list other than Groceries",
            });
        }
        self.need_list(id)?;
        let mut values = Vec::new();
        if let Some(n) = name {
            values.push(("name", short_text("name", n)?));
        }
        if let Some(i) = icon {
            values.push(("icon", Value::text(i)));
        }
        if let Some(hidden) = private {
            values.push((
                "private",
                if hidden {
                    Value::Bool(true)
                } else {
                    Value::Null
                },
            ));
        }
        if values.is_empty() {
            return self.unchanged(id.clone(), opts);
        }
        let saved = self.save_with(
            who.clone(),
            Kind::Edit,
            vec![Write::set("list", id.clone(), values)],
            opts,
        )?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Removes a list and everything on it. A grown-up's.
    pub fn remove_list(&mut self, who: &Who, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        self.need_list(id)?;
        let mut writes = vec![Write::gone("list", id.clone())];
        for r in self.query_rows(
            r#"SELECT "id" FROM "list_item" WHERE "list" = ?1 AND "gone" IS NOT 1"#,
            &[Value::from(id)],
        )? {
            if let Some(i) = r.first().and_then(row_id_of) {
                writes.push(Write::gone("list_item", i));
            }
        }
        let saved = self.save_with(who.clone(), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    fn need_list(&self, id: &RowId) -> Result<()> {
        if self.live("list", id)? {
            Ok(())
        } else {
            refuse(Refusal::NotThere {
                table: "list",
                id: id.to_text(),
            })
        }
    }

    /// Adds things to a list, each its own item, in one entry: one tap, one typed line, or each pause in
    /// dictation. A thing already to get is left as it is; one ticked off or removed comes back. Adding to
    /// Groceries makes it the first time. The words are kept as said, never read for meaning.
    pub fn add_list_items(
        &mut self,
        who: &Who,
        list: &RowId,
        texts: &[String],
        opts: &SaveOptions,
    ) -> Result<Done> {
        let groceries = *list == groceries_id();
        let made = self.live("list", list)?;
        if !made && !groceries {
            return refuse(Refusal::NotThere {
                table: "list",
                id: list.to_text(),
            });
        }
        if made && self.on_family_screen()? && self.list_is_private(list)? {
            return refuse(Refusal::NotThere {
                table: "list",
                id: list.to_text(),
            });
        }
        if let Some(saved) = self.repeated(opts)? {
            // The first write may be Groceries itself, or the second item
            // if the first was already there. Rebuild the original target
            // from the same list and words without reading today's items.
            let Some(first) = texts.first() else {
                return refuse(Refusal::Blank { field: "text" });
            };
            let first = short_text("text", first)?;
            let plain = homefellow_protocol::plain_name(first.as_text().unwrap_or_default());
            return Ok(Done::from_saved(item_id(list, &plain), &saved));
        }
        let mut writes = Vec::new();
        if !made {
            writes.push(Write::add_with_id(
                "list",
                list.clone(),
                [
                    ("name", Value::text(GROCERIES)),
                    ("icon", Value::text("cart")),
                ],
            ));
        }
        let first = self.list_item_writes(list, texts, &mut writes)?;
        if writes.is_empty() {
            return self.unchanged(first, opts);
        }
        let saved = self.save_with(who.clone(), Kind::Add, writes, opts)?;
        Ok(Done::from_saved(first, &saved))
    }

    fn list_item_writes(
        &self,
        list: &RowId,
        texts: &[String],
        writes: &mut Vec<Write>,
    ) -> Result<RowId> {
        if texts.len() > MAX_ITEMS_PER_SAVE {
            return refuse(Refusal::TooMany {
                what: "items",
                max: MAX_ITEMS_PER_SAVE,
            });
        }
        let mut first = None;
        let mut seen = BTreeSet::new();
        for t in texts {
            let text = short_text("text", t)?;
            let words = text.as_text().unwrap_or_default().to_owned();
            let plain = homefellow_protocol::plain_name(&words);
            let id = item_id(list, &plain);
            if !seen.insert(id.clone()) {
                continue;
            }
            first.get_or_insert(id.clone());
            let now = self.query_rows(
                r#"SELECT "text", "ticked", "gone" FROM "list_item" WHERE "id" = ?1"#,
                &[Value::from(&id)],
            )?;
            let (kept, ticked, gone) = match now.first() {
                Some(r) => (
                    r.first().and_then(text_of),
                    matches!(r.get(1), Some(Value::Number(1))),
                    matches!(r.get(2), Some(Value::Number(1))),
                ),
                None => (None, false, true),
            };
            if !gone && !ticked {
                continue;
            }
            // The words as first written stay: "milk" again doesn't turn "Milk" lower case.
            let words = kept.unwrap_or(words);
            writes.push(Write::add_with_id(
                "list_item",
                id,
                [
                    ("list", Value::from(list)),
                    ("text", Value::text(&words)),
                    ("ticked", Value::Bool(false)),
                ],
            ));
        }
        let Some(first) = first else {
            return refuse(Refusal::Blank { field: "text" });
        };
        Ok(first)
    }

    /// Ticks an item off, or puts it back.
    pub fn tick_list_item(
        &mut self,
        who: &Who,
        item: &RowId,
        ticked: bool,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.change_list_items(
            who,
            std::slice::from_ref(item),
            ItemChange::Tick(ticked),
            opts,
        )
    }

    /// Removes an item. A grown-up's.
    pub fn remove_list_item(
        &mut self,
        who: &Who,
        item: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.change_list_items(who, std::slice::from_ref(item), ItemChange::Remove, opts)
    }

    /// Check the whole selection before writing any item. Undo then restores the whole selection.
    pub(crate) fn change_list_items(
        &mut self,
        who: &Who,
        items: &[RowId],
        change: ItemChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let Some(first) = items.first() else {
            return refuse(Refusal::Blank { field: "items" });
        };
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(first.clone(), &saved));
        }
        if items.len() > MAX_ITEMS_PER_SAVE {
            return refuse(Refusal::TooMany {
                what: "items",
                max: MAX_ITEMS_PER_SAVE,
            });
        }
        let on_screen = self.on_family_screen()?;
        let mut writes = Vec::new();
        for item in items.iter().collect::<BTreeSet<_>>() {
            let (list, _, _) = self.need_item(item)?;
            if on_screen && self.list_is_private(&list)? {
                return refuse(Refusal::NotThere {
                    table: "list_item",
                    id: item.to_text(),
                });
            }
            writes.push(match change {
                ItemChange::Tick(ticked) => {
                    Write::set("list_item", item.clone(), [("ticked", Value::Bool(ticked))])
                }
                ItemChange::Remove => Write::gone("list_item", item.clone()),
            });
        }
        let saved = self.save_with(who.clone(), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(first.clone(), &saved))
    }

    /// Changes an item's words: preserves its `ticked` state, and allows capitalization-only edits. When the plain
    /// form changes, the old item goes and the new one comes, in one entry, since an item is known by its words.
    /// A grown-up's.
    pub fn edit_list_item(
        &mut self,
        who: &Who,
        item: &RowId,
        text: &str,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            let target = saved.ids.first().cloned().unwrap_or_else(|| item.clone());
            return Ok(Done::from_saved(target, &saved));
        }
        let (list, current_text, current_ticked) = self.need_item(item)?;
        let text = short_text("text", text)?;
        let words = text.as_text().unwrap_or_default().to_owned();
        let new = item_id(&list, &homefellow_protocol::plain_name(&words));
        if new == *item {
            if current_text == words {
                return self.unchanged(item.clone(), opts);
            }
            let writes = vec![Write::add_with_id(
                "list_item",
                item.clone(),
                [
                    ("list", Value::from(&list)),
                    ("text", Value::text(&words)),
                    ("ticked", Value::Bool(current_ticked)),
                ],
            )];
            let saved = self.save_with(who.clone(), Kind::Edit, writes, opts)?;
            return Ok(Done::from_saved(item.clone(), &saved));
        }
        let writes = vec![
            Write::gone("list_item", item.clone()),
            Write::add_with_id(
                "list_item",
                new.clone(),
                [
                    ("list", Value::from(&list)),
                    ("text", Value::text(&words)),
                    ("ticked", Value::Bool(current_ticked)),
                ],
            ),
        ];
        let saved = self.save_with(who.clone(), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(new, &saved))
    }

    /// Clears what's ticked off a list; each stays among the chips. A grown-up's.
    pub fn clear_ticked(&mut self, who: &Who, list: &RowId, opts: &SaveOptions) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(list.clone(), &saved));
        }
        if !self.live("list", list)? {
            return refuse(Refusal::NotThere {
                table: "list",
                id: list.to_text(),
            });
        }
        let writes: Vec<Write> = self
            .query_rows(r#"SELECT "id" FROM "list_item" WHERE "list" = ?1 AND "ticked" = 1 AND "gone" IS NOT 1"#, &[Value::from(list)])?
            .iter()
            .filter_map(|r| r.first().and_then(row_id_of))
            .map(|i| Write::gone("list_item", i))
            .collect();
        if writes.is_empty() {
            return self.unchanged(list.clone(), opts);
        }
        let saved = self.save_with(who.clone(), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(list.clone(), &saved))
    }

    fn list_is_private(&self, list: &RowId) -> Result<bool> {
        if *list == groceries_id() {
            return Ok(false);
        }
        let rows = self.query_rows(
            r#"SELECT "private" FROM "list" WHERE "id" = ?1 AND "gone" IS NOT 1"#,
            &[Value::from(list)],
        )?;
        Ok(matches!(
            rows.first().and_then(|r| r.first()),
            Some(Value::Bool(true) | Value::Number(1))
        ))
    }

    /// The list an item is on, its current text, and whether it's ticked, if the item is there and not gone.
    fn need_item(&self, item: &RowId) -> Result<(RowId, String, bool)> {
        let rows = self.query_rows(r#"SELECT "list", "text", "ticked" FROM "list_item" WHERE "id" = ?1 AND "gone" IS NOT 1"#, &[Value::from(item)])?;
        match rows.first().and_then(|r| {
            Some((
                r.first().and_then(row_id_of)?,
                r.get(1).and_then(text_of).unwrap_or_default(),
                matches!(r.get(2), Some(Value::Number(1) | Value::Bool(true))),
            ))
        }) {
            Some(found) => Ok(found),
            None => refuse(Refusal::NotThere {
                table: "list_item",
                id: item.to_text(),
            }),
        }
    }
}
