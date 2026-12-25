//! Two people who are the same person: one merged into the other (schema.md, "Merging two people").
//!
//! A person who joins or recovers before the household's copy arrives may add themselves by name, and the copy
//! then brings a person of the same name. Merging moves the references listed below to the second person and
//! marks the first gone, in one entry that can be undone.

use crate::chores::earnings::{Evidence, MARKER};
use homefellow_protocol::{
    EntityLeft, FullDate, GroupKind, Kind, RowId, Value, MERGE_EARNINGS_RULES,
};

use crate::edits::{refuse, Done, Refusal};
use crate::home::{row_id_of, text_of, EntityType};
use crate::save::{SaveOptions, Who, Write};
use crate::store::Store;
use crate::Result;

/// Why the merged person is marked gone.
pub const MERGED_WHY: &str = "the same person";

/// The plain columns that point at a person, moved as they are: (table, column).
const POINTERS: &[(&str, &str)] = &[
    ("todo", "who"),
    ("todo_done", "by"),
    ("note", "entity"),
    ("note", "by"),
    ("guided_answer", "by"),
    ("calendar", "whose"),
    ("contacts_household", "person"),
];

impl Store {
    /// Merges the person `from` into the person `into`, who are the same person, in one entry that undo takes
    /// back whole: this device's own `person`, the to-dos they do or are about, ticks they made, the events
    /// they're for, notes about or by them, the providers that look after them, guided answers they gave,
    /// their calendars, address book links, chores and other names all move to `into`. The picture moves
    /// if `into` has none. The old name stays findable as an alias. The merge then marks `from` gone
    /// ("the same person"). Only live rows move, except for past rewards. A grown-up's edit.
    /// Refused unless both are people (`NotA`), there (`NotThere`), and
    /// two (`MergeWithItself`). A tick that needs copying must have a verifiable
    /// origin (`ChoreOriginUnknown`). Saved by `by`, or by `into` when this device's person is `from`, so the person can
    /// undo it as themselves.
    pub fn merge_people(
        &mut self,
        by: &RowId,
        from: &RowId,
        into: &RowId,
        opts: &SaveOptions,
    ) -> Result<Done> {
        // Keep the set of live links stable until the save, including when a second
        // local editor is changing a contact's person.
        if self.conn.is_autocommit() {
            return crate::edit_group(self, |s| s.merge_people(by, from, into, opts));
        }
        match self.role()? {
            crate::limits::Role::Child | crate::limits::Role::Node => {
                return refuse(Refusal::ChildsDevice)
            }
            crate::limits::Role::Shared => return refuse(Refusal::NotOnAScreen),
            crate::limits::Role::GrownUp => {}
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(into.clone(), &saved));
        }
        self.need_entity(from, Some(EntityType::Person))?;
        self.need_entity(into, Some(EntityType::Person))?;
        if from == into {
            return refuse(Refusal::MergeWithItself);
        }
        let mut writes = Vec::new();
        let ids = |s: &Store, sql: &str, args: &[Value]| -> Result<Vec<RowId>> {
            Ok(s.query_rows(sql, args)?
                .iter()
                .filter_map(|r| r.first().and_then(row_id_of))
                .collect())
        };
        let from_v = Value::from(from);
        let into_v = Value::from(into);

        for (table, column) in POINTERS {
            let sql = format!(
                r#"SELECT "id" FROM "{table}" WHERE "{column}" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#
            );
            for id in ids(self, &sql, std::slice::from_ref(&from_v))? {
                writes.push(Write::set(table, id, [(*column, into_v.clone())]));
            }
        }

        // Rows whose ids are made from the person: the first's go, the second's are added (or brought back).
        for (table, parent) in [("todo_about", "todo"), ("event_for", "event")] {
            let sql = format!(
                r#"SELECT "{parent}" FROM "{table}" WHERE "entity" = ?1 AND "gone" IS NOT 1 ORDER BY "{parent}""#
            );
            for p in ids(self, &sql, std::slice::from_ref(&from_v))? {
                let (old, new) = match table {
                    "todo_about" => (RowId::todo_about(&p, from), RowId::todo_about(&p, into)),
                    _ => (RowId::event_for(&p, from), RowId::event_for(&p, into)),
                };
                writes.push(Write::gone(table, old));
                if !self.live(table, &new)? {
                    writes.push(Write::add_with_id(
                        table,
                        new,
                        [(parent, Value::from(&p)), ("entity", into_v.clone())],
                    ));
                }
            }
        }

        // Other names, and the first's own name when it differs from the second's.
        let (from_name, _) = self.entity_name_gone(from)?.unwrap_or_default();
        let (into_name, _) = self.entity_name_gone(into)?.unwrap_or_default();
        let mut names: Vec<String> = Vec::new();
        let rows = self.query_rows(r#"SELECT "id", "name" FROM "entity_name" WHERE "entity" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#, std::slice::from_ref(&from_v))?;
        for r in rows {
            let (Some(id), Some(name)) =
                (r.first().and_then(row_id_of), r.get(1).and_then(text_of))
            else {
                continue;
            };
            writes.push(Write::gone("entity_name", id));
            names.push(name);
        }
        if !from_name.trim().is_empty()
            && from_name.trim().to_lowercase() != into_name.trim().to_lowercase()
        {
            names.push(from_name.trim().to_owned());
        }
        let mut added = std::collections::BTreeSet::new();
        for name in names {
            let id = RowId::entity_name(into, &name);
            if !self.live("entity_name", &id)? && added.insert(id.clone()) {
                writes.push(Write::add_with_id(
                    "entity_name",
                    id,
                    [("entity", into_v.clone()), ("name", Value::text(&name))],
                ));
            }
        }

        // Providers that look after the first: the same job for the second is one row, not two.
        let rows = self.query_rows(r#"SELECT "id", "provider", "for" FROM "uses" WHERE "entity" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#, std::slice::from_ref(&from_v))?;
        for r in rows {
            let (Some(id), Some(provider), Some(job)) = (
                r.first().and_then(row_id_of),
                r.get(1).and_then(row_id_of),
                r.get(2).and_then(text_of),
            ) else {
                continue;
            };
            if self.find_use(Some(into), &provider, &job)?.is_some() {
                writes.push(Write::gone("uses", id));
            } else {
                writes.push(Write::set("uses", id, [("entity", into_v.clone())]));
            }
        }

        // Chores: re-home rewards (including gone ones so past `chores_given` resets follow), `chores_for`, and
        // `chores_done` (deduplicating made-from ids cleanly).
        let into_has_reward = !self
            .query_rows(
                r#"SELECT 1 FROM "chores_reward" WHERE "child" = ?1 AND "gone" IS NOT 1 LIMIT 1"#,
                std::slice::from_ref(&into_v),
            )?
            .is_empty();
        let reward_rows = self.query_rows(
            r#"SELECT "id", "gone" FROM "chores_reward" WHERE "child" = ?1 ORDER BY "id""#,
            std::slice::from_ref(&from_v),
        )?;
        for r in reward_rows {
            let Some(id) = r.first().and_then(row_id_of) else {
                continue;
            };
            let gone = matches!(r.get(1), Some(Value::Number(1) | Value::Bool(true)));
            if !gone && into_has_reward {
                writes.push(Write::set(
                    "chores_reward",
                    id,
                    [("child", into_v.clone()), ("gone", Value::Bool(true))],
                ));
            } else {
                writes.push(Write::set("chores_reward", id, [("child", into_v.clone())]));
            }
        }
        for chore in ids(
            self,
            r#"SELECT "chore" FROM "chores_for" WHERE "child" = ?1 AND "gone" IS NOT 1 ORDER BY "chore""#,
            std::slice::from_ref(&from_v),
        )? {
            let old = crate::schema::made_from("chores_for", &[&chore.to_text(), &from.to_text()]);
            let new = crate::schema::made_from("chores_for", &[&chore.to_text(), &into.to_text()]);
            writes.push(Write::gone("chores_for", old));
            if !self.live("chores_for", &new)? {
                writes.push(Write::add_with_id(
                    "chores_for",
                    new,
                    [("chore", Value::from(&chore)), ("child", into_v.clone())],
                ));
            }
        }
        let done_rows = self.query_rows(
            r#"SELECT "chore", "on", "stars", "id" FROM "chores_done" WHERE "child" = ?1 AND "gone" IS NOT 1 ORDER BY "chore", "on""#,
            std::slice::from_ref(&from_v),
        )?;
        let gated = !done_rows.is_empty() && self.rules_version()? >= MERGE_EARNINGS_RULES;
        let mut evidence = Evidence::default();
        for r in done_rows {
            let (Some(chore), Some(on)) =
                (r.first().and_then(row_id_of), r.get(1).and_then(text_of))
            else {
                return refuse(Refusal::ChoreOriginUnknown);
            };
            let old =
                crate::schema::made_from("chores_done", &[&chore.to_text(), &from.to_text(), &on]);
            let new =
                crate::schema::made_from("chores_done", &[&chore.to_text(), &into.to_text(), &on]);
            if r.get(3).and_then(row_id_of).as_ref() != Some(&old) {
                return refuse(Refusal::ChoreOriginUnknown);
            }
            writes.push(Write::gone("chores_done", old));
            // A collision earns nothing new. No origin is needed to keep
            // the survivor's existing tick, even for an old source copy.
            if self.live("chores_done", &new)? {
                continue;
            }
            let Some(Value::Number(stars)) = r.get(2) else {
                return refuse(Refusal::ChoreOriginUnknown);
            };
            let mut values = vec![
                ("chore", Value::from(&chore)),
                ("child", into_v.clone()),
                ("on", Value::text(&on)),
                ("stars", Value::Number(*stars)),
            ];
            if gated {
                let Ok(date) = FullDate::parse(&on) else {
                    return refuse(Refusal::ChoreOriginUnknown);
                };
                values.push((
                    MARKER,
                    evidence.binding(self, from, into, &chore, date, *stars)?,
                ));
            }
            writes.push(Write::add_with_id("chores_done", new, values));
        }

        // The picture, if the second has none.
        let picture = |s: &Store, id: &RowId| -> Result<Option<String>> {
            Ok(s.row("entity", id)?
                .and_then(|r| text_of(r.get("picture")))
                .filter(|p| !p.trim().is_empty()))
        };
        if picture(self, into)?.is_none() {
            if let Some(p) = picture(self, from)? {
                writes.push(Write::set(
                    "entity",
                    into.clone(),
                    [("picture", Value::text(&p))],
                ));
            }
        }

        // This device's own person. Another device's row changes only by that device's entries.
        let me = RowId::from_bytes(*self.device_id()?.as_bytes());
        let mine = self
            .row("device", &me)?
            .and_then(|r| row_id_of(r.get("person")))
            .as_ref()
            == Some(from);
        if mine {
            writes.push(Write::set("device", me, [("person", into_v.clone())]));
        }

        // The first is gone: the same person.
        let left = EntityLeft {
            gone: Some(true),
            gone_on: None,
            gone_why: Some(MERGED_WHY.to_owned()),
        };
        writes.push(Write::set(
            "entity",
            from.clone(),
            [(GroupKind::EntityLeft.column(), left.to_value())],
        ));

        let who = Who::person(if mine { into } else { by }.clone());
        let saved = if gated {
            self.save_needing_with(who, Kind::Edit, writes, MERGE_EARNINGS_RULES, opts)?
        } else {
            self.save_with(who, Kind::Edit, writes, opts)?
        };
        Ok(Done::from_saved(into.clone(), &saved))
    }
}
