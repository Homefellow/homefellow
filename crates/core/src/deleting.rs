//! Deleting something added by mistake (docs/schema.md, `entity.gone_why`): as a to-do added by mistake is marked
//! gone, an entity is marked gone with the reason `added_by_mistake`, and such an entity isn't there at all: not in
//! the lists, its page, search, Ask's lookups or No longer here, on any phone that knows the rule. In the same entry,
//! what links to it goes: who looks after it (or what it looks after), its other names, notes and service records, its own to-dos
//! (those about it alone), the link from a to-do or an event about it and something else, a person's photo likes
//! and the link from an address-book household (which stays, unlinked), and its photo's file. One entry, so one
//! Undo brings it all back. The log keeps the entry, as it keeps everything.
//!
//! A like or a link saved on a phone that hadn't heard of the deletion yet is left out where it's read
//! (`photos::live_votes`, `contacts::households`, through [`is_deleted`]).

use homefellow_protocol::{EntityLeft, GroupKind, Kind, RowId, Value};

use crate::edits::{refuse, Done, Refusal};
use crate::error::Result;
use crate::home::{row_id_of, EntityType};
use crate::save::{SaveOptions, Write};
use crate::store::Store;

/// The reason that means deleted: added by mistake, not something that left.
pub const ADDED_BY_MISTAKE: &str = "added_by_mistake";

/// Whether an entity was deleted as added by mistake, as this device knows: not in `entity`, and its `left` line
/// says so. One that left (moved out, sold) is still in Home; one whose row just hasn't arrived isn't deleted.
pub(crate) fn is_deleted(conn: &rusqlite::Connection, id: &RowId) -> Result<bool> {
    let there: bool = conn.query_row(
        r#"SELECT EXISTS (SELECT 1 FROM "entity" WHERE "id" = ?1)"#,
        [id.to_text()],
        |r| r.get(0),
    )?;
    Ok(!there && crate::apply::deleted(conn, &id.to_text())?)
}

impl Store {
    /// Deletes an entity added by mistake, and what links to it, in one entry. Refused on a child's phone and a
    /// home hub, and
    /// for a person whose phone is in the household or who is deleting: "Someone moving out" is their way out.
    pub fn delete_entity(&mut self, by: &RowId, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        match self.role()? {
            crate::limits::Role::Child | crate::limits::Role::Node => {
                return refuse(Refusal::ChildsDevice)
            }
            crate::limits::Role::Shared => return refuse(Refusal::NotOnAScreen),
            crate::limits::Role::GrownUp => {}
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id.clone(), &saved));
        }
        let t = self.need_entity(id, None)?;
        if t == EntityType::Person {
            let phones = self.query_rows(
                r#"SELECT 1 FROM "device" WHERE "person" = ?1 AND "removed_at" IS NULL LIMIT 1"#,
                &[Value::from(id)],
            )?;
            if id == by || !phones.is_empty() {
                return refuse(Refusal::PersonCantBeDeleted);
            }
        }
        let left = EntityLeft {
            gone: Some(true),
            gone_on: None,
            gone_why: Some(ADDED_BY_MISTAKE.to_owned()),
        };
        let mut writes = vec![Write::set(
            "entity",
            id.clone(),
            [(GroupKind::EntityLeft.column(), left.to_value())],
        )];
        let ids = |sql: &str| -> Result<Vec<RowId>> {
            Ok(self
                .query_rows(sql, &[Value::from(id)])?
                .iter()
                .filter_map(|r| r.first().and_then(row_id_of))
                .collect())
        };
        for u in ids(
            r#"SELECT "id" FROM "uses" WHERE ("entity" = ?1 OR "provider" = ?1) AND "gone" IS NOT 1"#,
        )? {
            writes.push(Write::gone("uses", u));
        }
        for n in ids(r#"SELECT "id" FROM "entity_name" WHERE "entity" = ?1 AND "gone" IS NOT 1"#)? {
            writes.push(Write::gone("entity_name", n));
        }
        for n in ids(r#"SELECT "id" FROM "note" WHERE "entity" = ?1 AND "gone" IS NOT 1"#)? {
            writes.push(Write::gone("note", n));
        }
        for record in ids(r#"SELECT "id" FROM "service" WHERE "entity" = ?1 AND "gone" IS NOT 1"#)?
        {
            writes.push(Write::gone("service", record));
        }
        for e in ids(r#"SELECT "id" FROM "event_for" WHERE "entity" = ?1 AND "gone" IS NOT 1"#)? {
            writes.push(Write::gone("event_for", e));
        }
        // Chores rows for a deleted person go too, so orphaned ticks never inflate the family goal.
        for g in ids(
            r#"SELECT g."id" FROM "chores_given" g JOIN "chores_reward" r ON r."id" = g."reward" WHERE r."child" = ?1 AND g."gone" IS NOT 1"#,
        )? {
            writes.push(Write::gone("chores_given", g));
        }
        for r in ids(r#"SELECT "id" FROM "chores_reward" WHERE "child" = ?1 AND "gone" IS NOT 1"#)?
        {
            writes.push(Write::gone("chores_reward", r));
        }
        for f in ids(r#"SELECT "id" FROM "chores_for" WHERE "child" = ?1 AND "gone" IS NOT 1"#)? {
            writes.push(Write::gone("chores_for", f));
        }
        for d in ids(r#"SELECT "id" FROM "chores_done" WHERE "child" = ?1 AND "gone" IS NOT 1"#)? {
            writes.push(Write::gone("chores_done", d));
        }
        // A person's photo likes go, so they never count toward a pick's votes.
        for v in ids(r#"SELECT "id" FROM "photos_vote" WHERE "person" = ?1 AND "gone" IS NOT 1"#)? {
            writes.push(Write::gone("photos_vote", v));
        }
        // An address-book household linked to them stays, unlinked: a contact of its own.
        for h in
            ids(r#"SELECT "id" FROM "contacts_household" WHERE "person" = ?1 AND "gone" IS NOT 1"#)?
        {
            writes.push(Write::set(
                "contacts_household",
                h,
                [("person", Value::Null)],
            ));
        }
        // A to-do about it alone is its own and goes; one about something else too keeps that, without the link.
        let abouts = self.query_rows(
            r#"SELECT a."id", a."todo", (SELECT COUNT(*) FROM "todo_about" o WHERE o."todo" = a."todo" AND o."entity" != ?1 AND o."gone" IS NOT 1)
               FROM "todo_about" a JOIN "todo" t ON t."id" = a."todo"
               WHERE a."entity" = ?1 AND a."gone" IS NOT 1 AND t."gone" IS NOT 1"#,
            &[Value::from(id)],
        )?;
        for r in abouts {
            let (Some(about), Some(todo)) =
                (r.first().and_then(row_id_of), r.get(1).and_then(row_id_of))
            else {
                continue;
            };
            if matches!(r.get(2), Some(Value::Number(0))) {
                writes.push(Write::gone("todo", todo));
            } else {
                writes.push(Write::gone("todo_about", about));
            }
        }
        // Its photo's file, unless something else still shows it: another's picture, or a live photo pick in a
        // collection that isn't gone.
        let picture = self.query_rows(
            r#"SELECT "picture" FROM "entity" WHERE "id" = ?1"#,
            &[Value::from(id)],
        )?;
        if let Some(file) = picture.first().and_then(|r| r.first()).and_then(row_id_of) {
            if self.live("file", &file)?
                && !crate::photos::file_is_referenced_elsewhere(&self.conn, &file, &[], Some(id))?
            {
                writes.push(Write::gone("file", file));
            }
        }
        let saved = self.typed_save(by, Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }
}
