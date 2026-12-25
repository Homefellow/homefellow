//! ADR 010. Read a transfer from its exact add entry, never from the latest
//! value of the marker column. A retick reuses the row but not the entry.
use super::{tick_id, MAX_CHORE_STARS};
use crate::apply::candidates;
use crate::{Result, Store};
use homefellow_protocol::{
    winner, EffectiveClock, EntityLeft, Entry, EntryId, FullDate, GroupKind, Kind, RowId, Value,
    MERGE_EARNINGS_RULES,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const MARKER: &str = "earning_source";
const TABLE: &str = "chores_done";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    source: RowId,
    source_add: EntryId,
    from: RowId,
    into: RowId,
    chore: RowId,
    on: FullDate,
    stars: i64,
}

enum Step {
    Earned(RowId),
    Moved(BTreeMap<RowId, Binding>),
}

// Check the whole edit once, including destinations that no longer win.
// A conflicting second binding must not become valid when a row disappears.
fn read(entry: &Entry) -> Option<Step> {
    let mut adds = BTreeSet::new();
    let mut removals = BTreeSet::new();
    let mut moves = BTreeMap::new();
    let mut sources = BTreeSet::new();
    let mut fields = BTreeMap::<_, BTreeMap<_, _>>::new();
    let mut pair = None;
    for c in &entry.changes {
        if c.line.table() != TABLE {
            continue;
        }
        let row = c.line.row();
        match c.line.column().to_text().as_str() {
            "gone" => match c.value {
                Value::Bool(false) => {
                    adds.insert(row.clone());
                }
                Value::Bool(true) => {
                    removals.insert(row.clone());
                }
                _ => return None,
            },
            MARKER => {
                let b: Binding = serde_json::from_str(c.value.as_text()?).ok()?;
                let people = (b.from.clone(), b.into.clone());
                if b.from == b.into
                    || [&b.from, &b.into, &b.chore]
                        .iter()
                        .any(|id| **id == RowId::HOUSEHOLD)
                    || !(1..=MAX_CHORE_STARS).contains(&b.stars)
                    || b.source != tick_id(&b.chore, &b.from, b.on)
                    || *row != tick_id(&b.chore, &b.into, b.on)
                    || !sources.insert(b.source.clone())
                    || pair.get_or_insert(people.clone()) != &people
                {
                    return None;
                }
                moves.insert(row.clone(), b);
            }
            name => {
                fields
                    .entry(row)
                    .or_default()
                    .insert(name.to_owned(), &c.value);
            }
        }
    }
    if entry.kind == Kind::Done && entry.needs == 1 && moves.is_empty() && adds.len() == 1 {
        return Some(Step::Earned(adds.pop_first()?));
    }
    // An earlier, retired destination can supply fields to the projection.
    // Require the complete tuple in this edit even when those fields agree.
    for (row, b) in &moves {
        let values = fields.get(row)?;
        if *values.get("chore")? != &Value::from(&b.chore)
            || *values.get("child")? != &Value::from(&b.into)
            || *values.get("on")? != &Value::from(b.on)
            || *values.get("stars")? != &Value::Number(b.stars)
            || fields.contains_key(&b.source)
        {
            return None;
        }
    }
    let (from, _) = pair?;
    let left = EntityLeft {
        gone: Some(true),
        gone_why: Some(crate::merge::MERGED_WHY.into()),
        ..Default::default()
    }
    .to_value();
    if entry.kind != Kind::Edit
        || entry.needs != MERGE_EARNINGS_RULES
        || entry.rank != 0
        || entry.by.is_none()
        || !sources.is_subset(&removals)
        || !adds.iter().eq(moves.keys())
        || !entry.changes.iter().any(|c| {
            c.line.table() == "entity"
                && c.line.row() == &from
                && c.line.column().to_text() == GroupKind::EntityLeft.column()
                && c.value == left
        })
    {
        return None;
    }
    Some(Step::Moved(moves))
}

/// Cached only within one SQLite snapshot. Several ticks can move in one edit.
#[derive(Default)]
pub(crate) struct Evidence(BTreeMap<EntryId, Option<Step>>);

impl Evidence {
    /// Every source has a unique winning removal, and each removal can
    /// feed at most one destination in that edit. Following these edges
    /// backwards can never credit the same earning to two live ticks.
    pub(crate) fn origin(
        &mut self,
        store: &Store,
        row: &RowId,
        add: EntryId,
    ) -> Result<Option<EffectiveClock>> {
        let mut current = row.clone();
        let mut expected = add;
        let mut removal = None;
        let mut seen = BTreeSet::new();
        while seen.insert(current.clone()) {
            let key = |column: &str| (TABLE.to_owned(), current.to_text(), column.to_owned());
            let mut history = candidates(&store.conn, &key("gone"))?;
            if let Some(edit) = removal {
                if winner(&history).map(|c| c.entry) != Some(edit) {
                    return Ok(None);
                }
                history.retain(|c| c.entry != edit);
            }
            let Some(mark) = winner(&history).filter(|c| c.entry == expected) else {
                return Ok(None);
            };
            if let std::collections::btree_map::Entry::Vacant(slot) = self.0.entry(expected) {
                slot.insert(store.entry(&expected)?.as_ref().and_then(read));
            }
            match self.0[&expected].as_ref() {
                Some(Step::Earned(id)) if *id == current => {
                    // A sparse retick can inherit the amount from an earlier
                    // add. A later edit cannot enlarge that earning.
                    let amounts = candidates(&store.conn, &key("stars"))?;
                    return Ok(winner(&amounts)
                        .filter(|a| a.clock <= mark.clock)
                        .map(|_| mark.clock));
                }
                Some(Step::Moved(moves)) => {
                    let Some(b) = moves.get(&current) else {
                        return Ok(None);
                    };
                    for (id, child) in [(&current, &b.into), (&b.source, &b.from)] {
                        let Some(tick) = store.row(TABLE, id)? else {
                            return Ok(None);
                        };
                        if tick.get("chore") != &Value::from(&b.chore)
                            || tick.get("child") != &Value::from(child)
                            || tick.get("on") != &Value::from(b.on)
                            || tick.get("stars") != &Value::Number(b.stars)
                        {
                            return Ok(None);
                        }
                    }
                    removal = Some(expected);
                    current = b.source.clone();
                    expected = b.source_add;
                }
                _ => return Ok(None),
            }
        }
        Ok(None)
    }

    /// Capture the exact live add under the writer lock. An unproven
    /// legacy copy remains readable, but cannot become a new earning.
    pub(crate) fn binding(
        &mut self,
        store: &Store,
        from: &RowId,
        into: &RowId,
        chore: &RowId,
        on: FullDate,
        stars: i64,
    ) -> Result<Value> {
        let review = || crate::CoreError::Refused(crate::Refusal::ChoreOriginUnknown);
        let source = tick_id(chore, from, on);
        let source_add = winner(&candidates(
            &store.conn,
            &(TABLE.into(), source.to_text(), "gone".into()),
        )?)
        .ok_or_else(review)?
        .entry;
        if !(1..=MAX_CHORE_STARS).contains(&stars)
            || self.origin(store, &source, source_add)?.is_none()
        {
            return Err(review());
        }
        let marker = Binding {
            source,
            source_add,
            from: from.clone(),
            into: into.clone(),
            chore: chore.clone(),
            on,
            stars,
        };
        let json = serde_json::to_string(&marker).map_err(homefellow_protocol::Error::from)?;
        Ok(Value::text(&json))
    }
}
