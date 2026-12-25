//! Each person's and animal's colour: theirs everywhere the family looks, on the line beside their events, the
//! ring round their face and their chores. A colour picked is stored on `person` or `animal`; until one is
//! picked, each gets the first colour of the set nobody has picked, in the order they were added, so the same
//! household shows the same colours on every device and someone added later never changes anyone else's.

use std::collections::{BTreeMap, BTreeSet};

use homefellow_protocol::{Clock, EffectiveClock, Kind, Moment, RowId, Value};
use serde::Serialize;

use crate::edits::{refuse, Done, Refusal};
use crate::error::Result;
use crate::save::{SaveOptions, Who, Write};
use crate::schema::COLOURS;
use crate::store::Store;

/// One person's or animal's colour as shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Colour {
    /// Its word: `teal`.
    pub colour: &'static str,
    /// Whether someone picked it, rather than it being given in turn.
    pub picked: bool,
}

/// The word for a stored colour, if it's one this build knows.
fn known(s: &str) -> Option<&'static str> {
    COLOURS.iter().copied().find(|c| *c == s)
}

/// The colour of every person and animal that's there and not gone, read on a connection.
pub(crate) fn colours_of(conn: &rusqlite::Connection) -> Result<BTreeMap<RowId, Colour>> {
    // In the order they were added: the effective clock of the change that made each.
    let mut rows: Vec<(Option<EffectiveClock>, String, Option<String>)> = conn
        .prepare_cached(
            r#"SELECT e."id", coalesce(p."colour", a."colour"), s."clock", s."stamp" FROM "entity" e
               LEFT JOIN "person" p ON p."entity" = e."id" LEFT JOIN "animal" a ON a."entity" = e."id"
               LEFT JOIN "winner" w ON w."table" = 'entity' AND w."row" = e."id" AND w."column" = 'type'
               LEFT JOIN "entry_state" s ON s."log" = w."log"
               WHERE e."type" IN ('person', 'animal') AND e."gone" IS NOT 1"#,
        )?
        .query_map([], |r| {
            let id: String = r.get(0)?;
            let stored: Option<String> = r.get(1)?;
            let clock: Option<String> = r.get(2)?;
            let stamp: Option<i64> = r.get(3)?;
            let eff = clock.as_deref().and_then(|c| Clock::parse(c).ok()).map(|c| c.effective(stamp.and_then(|ms| Moment::from_millis(ms).ok())));
            Ok((eff, id, stored))
        })?
        .collect::<rusqlite::Result<_>>()?;
    rows.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let picked: BTreeSet<&'static str> = rows
        .iter()
        .filter_map(|r| r.2.as_deref().and_then(known))
        .collect();
    let mut pool: Vec<&'static str> = COLOURS
        .iter()
        .copied()
        .filter(|c| !picked.contains(c))
        .collect();
    if pool.is_empty() {
        pool = COLOURS.to_vec();
    }
    let mut free = pool.into_iter().cycle();
    let mut out = BTreeMap::new();
    for (_, id, stored) in rows {
        let Ok(id) = RowId::parse(&id) else { continue };
        let colour = match stored.as_deref().and_then(known) {
            Some(c) => Colour {
                colour: c,
                picked: true,
            },
            // Every colour picked: cycle deterministically through all colours from the start of the set.
            None => Colour {
                colour: free.next().unwrap_or(COLOURS[0]),
                picked: false,
            },
        };
        out.insert(id, colour);
    }
    Ok(out)
}

impl Store {
    /// The colour of every person and animal that's there and not gone.
    pub fn colours(&self) -> Result<BTreeMap<RowId, Colour>> {
        colours_of(&self.conn)
    }

    /// Picks a person's or an animal's colour, or (`None`) goes back to the one given in turn.
    pub fn set_colour(
        &mut self,
        who: &Who,
        entity: &RowId,
        colour: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let t = self.need_entity(entity, None)?;
        let table = match t {
            crate::home::EntityType::Person => "person",
            crate::home::EntityType::Animal => "animal",
            _ => {
                return refuse(Refusal::NotA {
                    id: entity.to_text(),
                    wanted: "person or animal",
                })
            }
        };
        // A word that isn't a colour is refused by the door (`UnknownWord`).
        let value = colour.map_or(Value::Null, Value::text);
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(entity.clone(), &saved));
        }
        let saved = self.save_with(
            who.clone(),
            Kind::Edit,
            vec![Write::set(table, entity.clone(), [("colour", value)])],
            opts,
        )?;
        Ok(Done::from_saved(entity.clone(), &saved))
    }
}
