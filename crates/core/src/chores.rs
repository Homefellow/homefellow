//! Chores with stars: the children's, an add-on with its own tables (docs/extensions.md). A chore comes back on
//! the days it's set for, earns its stars when ticked, and missing one costs nothing. Stars are always worked out
//! from the ticks, never stored as totals.
//!
//! Each child can save for their own reward, and the family for one together, at once: a star counts towards
//! both. Giving a reward records how many stars it reset, so that count starts again from zero; a child's own
//! count resets when their reward is given, the family's when the family's is.
//!
//! A grown-up's phone sets chores and rewards and gives them. A child's device and a shared device tick; taking a
//! star back, or giving a reward, on a shared device needs a grown-up's code (`family_screen`).

pub(crate) mod earnings;
mod review;
pub use review::ChartChange;

use std::collections::{BTreeMap, BTreeSet};

use homefellow_protocol::{EffectiveClock, EntryId, FullDate, Kind, Moment, RowId, Value};
use serde::{Deserialize, Serialize};

use crate::due::effective;
use crate::edits::{refuse, short_text, Done, Refusal};
use crate::error::Result;
use crate::home::{row_id_of, text_of};
use crate::save::{SaveOptions, Who, Write};
use crate::store::Store;

/// Every day of the week: Monday 1, Tuesday 2, Wednesday 4 … Sunday 64.
pub const EVERY_DAY: i64 = 127;
/// The most stars one chore earns.
pub const MAX_CHORE_STARS: i64 = 3;
/// The most stars a reward can need.
pub const MAX_REWARD_STARS: i64 = 999;
/// The most children one chore is for.
pub const MAX_CHILDREN: usize = 20;

/// A chore to add.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewChore {
    /// What it is: Feed Biscuit.
    pub title: String,
    /// Its picture, which a child who can't read goes by; `star` if none is picked.
    #[serde(default)]
    pub icon: Option<String>,
    /// The days it comes back on: Monday 1 … Sunday 64, added up; 127 every day.
    pub days: i64,
    /// The stars it earns, 1 to 3.
    pub stars: i64,
    /// The children it's for: each ticks their own.
    pub for_whom: Vec<RowId>,
}

/// A change to a chore: each field left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoreChange {
    /// Its new title.
    #[serde(default)]
    pub title: Option<String>,
    /// Its new picture.
    #[serde(default)]
    pub icon: Option<String>,
    /// Its new days.
    #[serde(default)]
    pub days: Option<i64>,
    /// Its new stars.
    #[serde(default)]
    pub stars: Option<i64>,
    /// Exactly these children, when given.
    #[serde(default)]
    pub for_whom: Option<Vec<RowId>>,
}

/// A reward to add: one child's own, or (no child) the family's together.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewReward {
    /// What it is: Movie night.
    pub title: String,
    /// Its picture.
    #[serde(default)]
    pub icon: Option<String>,
    /// The stars that reach it.
    pub stars: i64,
    /// The child whose own reward it is; none for the family's.
    #[serde(default)]
    pub child: Option<RowId>,
}

/// A chore, as the chart and its settings show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chore {
    /// Which title, stars, days and assignments the grown-up opened.
    pub edit_revision: String,
    /// Its id.
    pub id: RowId,
    /// Its title.
    pub title: String,
    /// Its picture.
    pub icon: String,
    /// The days it comes back on.
    pub days: i64,
    /// The stars it earns.
    pub stars: i64,
    /// The children it's for, in the chart's order.
    pub for_whom: Vec<RowId>,
}

/// A tick on a chore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tick {
    /// The `chores_done` row.
    pub id: RowId,
    /// The entry that made it, for a shared device to take back what it did a moment ago.
    pub entry: EntryId,
    /// When, by that device's clock.
    pub at: Moment,
    /// Who ticked it: the child, or a grown-up ticking for them.
    pub by: Option<RowId>,
    /// The shared device's name, when it was ticked on one.
    pub screen: Option<String>,
    /// The device's name, when it wasn't a shared one: Nora's iPad.
    pub device: Option<String>,
    /// The stars it earned.
    pub stars: i64,
}

/// One chore on one day for one child.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChoreToday {
    /// The same revision as in the list of chores.
    pub edit_revision: String,
    /// The chore.
    pub chore: RowId,
    /// Its title.
    pub title: String,
    /// Its picture.
    pub icon: String,
    /// The stars it earns.
    pub stars: i64,
    /// Its days, for saying how often.
    pub days: i64,
    /// The tick, once it's done.
    pub done: Option<Tick>,
}

/// What a child or the family is saving towards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Goal {
    /// Identifies this reward, the reviewed balance and its most recent reset.
    pub edit_revision: String,
    /// The reward.
    pub reward: RowId,
    /// Its title.
    pub title: String,
    /// Its picture.
    pub icon: Option<String>,
    /// The stars that reach it.
    pub stars: i64,
    /// The stars counted towards it now.
    pub have: i64,
    /// Whether they reach it: it waits, reached, until a grown-up marks it given.
    pub reached: bool,
    /// The child whose own reward it is; none for the family's.
    pub child: Option<RowId>,
}

/// One child's chores on a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChildChores {
    /// The child.
    pub child: RowId,
    /// Their name.
    pub name: String,
    /// Their picture.
    pub picture: Option<String>,
    /// Their colour.
    pub colour: Option<&'static str>,
    /// Their own stars: everything ticked since their reward was last given.
    pub stars: i64,
    /// Their chores that day.
    pub chores: Vec<ChoreToday>,
    /// How many are still to do that day.
    pub left: usize,
    /// Their own reward, if they have one.
    pub goal: Option<Goal>,
}

/// The chart for a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChoresDay {
    /// The day.
    pub on: FullDate,
    /// Each child, always in the same order: the eldest first, those whose age isn't known after, by name.
    pub children: Vec<ChildChores>,
    /// The family's reward together, if there is one.
    pub family: Option<Goal>,
    /// Every chore, for setting them.
    pub chores: Vec<Chore>,
}

/// A reward as read: its id, title, picture and the stars that reach it.
type Reward = (RowId, String, Option<String>, i64);

#[derive(Default)]
struct Balance {
    stars: i64,
    last_given: Option<RowId>,
}

impl Balance {
    fn earn(&mut self, stars: i64) {
        self.stars = self.stars.saturating_add(stars);
    }

    fn redeem(&mut self, stars: i64, id: RowId) {
        self.stars = self.stars.saturating_sub(stars).max(0);
        self.last_given = Some(id);
    }
}

/// Whether a chore comes back on a day.
pub fn on_day(days: i64, d: FullDate) -> bool {
    let bit = 1i64 << crate::repeats::weekday_of(d);
    days & bit != 0
}

fn num(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Number(n)) => Some(*n),
        _ => None,
    }
}

fn check_days(days: i64) -> Result<()> {
    if (1..=EVERY_DAY).contains(&days) {
        Ok(())
    } else {
        refuse(Refusal::OutOfRange { field: "days" })
    }
}

fn check_chore_stars(stars: i64) -> Result<()> {
    if (1..=MAX_CHORE_STARS).contains(&stars) {
        Ok(())
    } else {
        refuse(Refusal::OutOfRange { field: "stars" })
    }
}

fn tick_id(chore: &RowId, child: &RowId, on: FullDate) -> RowId {
    crate::schema::made_from(
        "chores_done",
        &[&chore.to_text(), &child.to_text(), &on.to_text()],
    )
}

impl Store {
    /// The children who can have chores: people whose role is child, there, not gone and living here (or not
    /// said), the eldest first.
    pub fn chore_children(&self) -> Result<Vec<(RowId, String, Option<String>)>> {
        let rows = self.query_rows(
            r#"SELECT e."id", e."name", e."picture", p."birthday" FROM "entity" e JOIN "person" p ON p."entity" = e."id"
               WHERE e."type" = 'person' AND e."gone" IS NOT 1 AND p."role" = 'child' AND p."lives_here" IS NOT 0"#,
            &[],
        )?;
        let mut kids: Vec<(Option<FullDate>, String, RowId, Option<String>)> = rows
            .iter()
            .filter_map(|r| {
                let id = r.first().and_then(row_id_of)?;
                let born = r
                    .get(3)
                    .and_then(Value::as_text)
                    .and_then(|s| FullDate::parse(s).ok());
                Some((
                    born,
                    r.get(1).and_then(text_of).unwrap_or_default(),
                    id,
                    r.get(2).and_then(text_of),
                ))
            })
            .collect();
        kids.sort_by(|a, b| match (a.0, b.0) {
            (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.1.cmp(&b.1)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => homefellow_protocol::plain_name(&a.1)
                .cmp(&homefellow_protocol::plain_name(&b.1))
                .then_with(|| a.2.cmp(&b.2)),
        });
        Ok(kids.into_iter().map(|(_, n, id, p)| (id, n, p)).collect())
    }

    /// Every chore that's there, with the children it's for.
    pub fn chores(&self) -> Result<Vec<Chore>> {
        let order: BTreeMap<RowId, usize> = self
            .chore_children()?
            .into_iter()
            .enumerate()
            .map(|(i, (id, _, _))| (id, i))
            .collect();
        let mut for_whom: BTreeMap<RowId, Vec<RowId>> = BTreeMap::new();
        for r in self.query_rows(
            r#"SELECT "chore", "child" FROM "chores_for" WHERE "gone" IS NOT 1"#,
            &[],
        )? {
            if let (Some(c), Some(k)) =
                (r.first().and_then(row_id_of), r.get(1).and_then(row_id_of))
            {
                for_whom.entry(c).or_default().push(k);
            }
        }
        let mut out = Vec::new();
        for r in self.query_rows(r#"SELECT "id", "title", "icon", "days", "stars" FROM "chores_chore" WHERE "gone" IS NOT 1"#, &[])? {
            let Some(id) = r.first().and_then(row_id_of) else { continue };
            let mut kids = for_whom.remove(&id).unwrap_or_default();
            kids.sort_by_key(|k| (order.get(k).copied().unwrap_or(usize::MAX), k.clone()));
            out.push(Chore {
                edit_revision: self.row_revision("chores_chore", &id)?,
                title: r.get(1).and_then(text_of).unwrap_or_default(),
                icon: r.get(2).and_then(text_of).unwrap_or_else(|| "star".into()),
                days: num(r.get(3)).unwrap_or(EVERY_DAY),
                stars: num(r.get(4)).unwrap_or(1),
                for_whom: kids,
                id,
            });
        }
        out.sort_by(|a, b| {
            homefellow_protocol::plain_name(&a.title)
                .cmp(&homefellow_protocol::plain_name(&b.title))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    /// Each child's own stars, and the family's: replayed in effective-clock order with each reward reset clamped
    /// at zero, so concurrent offline resets or stars taken back after a reward never create hidden negative debt.
    pub fn stars(&self) -> Result<(BTreeMap<RowId, i64>, i64)> {
        let (own, family) = self.balances()?;
        Ok((
            own.into_iter().map(|(id, b)| (id, b.stars)).collect(),
            family.stars,
        ))
    }

    fn balances(&self) -> Result<(BTreeMap<RowId, Balance>, Balance)> {
        let _snapshot = self.household_snapshot()?;
        let mut evidence = earnings::Evidence::default();
        enum StarEvent {
            Done { child: RowId, stars: i64 },
            Given { child: Option<RowId>, stars: i64 },
        }
        let mut events: Vec<(Option<EffectiveClock>, u8, RowId, StarEvent)> = Vec::new();
        for r in self.query_rows(
            r#"SELECT d."id", d."child", d."stars", s."clock", s."stamp", s."needs", w."log", proof."log"
               FROM "chores_done" d
               LEFT JOIN "winner" w ON w."table" = 'chores_done' AND w."row" = d."id" AND w."column" = 'gone'
               LEFT JOIN "entry_state" s ON s."log" = w."log"
               LEFT JOIN "change" proof ON proof."log" = w."log" AND proof."table" = w."table"
                    AND proof."row" = d."id" AND proof."column" = ?1
               WHERE d."gone" IS NOT 1"#,
            &[Value::text(earnings::MARKER)],
        )? {
            let (Some(id), Some(child)) = (r.first().and_then(row_id_of), r.get(1).and_then(row_id_of)) else { continue };
            let n = num(r.get(2)).unwrap_or(1).clamp(0, MAX_CHORE_STARS);
            let clock = if num(r.get(5)) == Some(i64::from(homefellow_protocol::MERGE_EARNINGS_RULES)) {
                let Some(add) = r.get(6).and_then(Value::as_text) else { continue };
                let Some(origin) = evidence.origin(self, &id, EntryId::parse(add)?)? else { continue };
                Some(origin)
            } else if r.get(7).is_some_and(|v| !v.is_null()) {
                // Never accept a marker on an ungated add.
                continue;
            } else {
                effective(r.get(3), r.get(4))
            };
            events.push((clock, 0, id, StarEvent::Done { child, stars: n }));
        }
        // Gone rewards too: what giving them reset stays reset.
        for r in self.query_rows(
            r#"SELECT g."id", r."child", g."stars", s."clock", s."stamp" FROM "chores_given" g
               JOIN "chores_reward" r ON r."id" = g."reward"
               LEFT JOIN "winner" w ON w."table" = 'chores_given' AND w."row" = g."id" AND w."column" = 'stars'
               LEFT JOIN "entry_state" s ON s."log" = w."log"
               WHERE g."gone" IS NOT 1"#,
            &[],
        )? {
            let Some(id) = r.first().and_then(row_id_of) else { continue };
            let n = num(r.get(2)).unwrap_or(0).clamp(0, i64::from(u32::MAX));
            let clock = effective(r.get(3), r.get(4));
            events.push((clock, 1, id, StarEvent::Given { child: r.get(1).and_then(row_id_of), stars: n }));
        }
        events.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
        let mut own: BTreeMap<RowId, Balance> = BTreeMap::new();
        let mut family = Balance::default();
        for (_, _, id, ev) in events {
            match ev {
                StarEvent::Done { child, stars } => {
                    own.entry(child).or_default().earn(stars);
                    family.earn(stars);
                }
                StarEvent::Given {
                    child: Some(child),
                    stars,
                } => {
                    own.entry(child).or_default().redeem(stars, id);
                }
                StarEvent::Given { child: None, stars } => {
                    family.redeem(stars, id);
                }
            }
        }
        Ok((own, family))
    }

    /// The rewards being saved for now: each child's own and the family's, the latest added of each.
    fn current_rewards(&self) -> Result<(BTreeMap<RowId, Reward>, Option<Reward>)> {
        let rows = self.query_rows(
            r#"SELECT r."id", r."title", r."icon", r."stars", r."child", s."clock", s."stamp" FROM "chores_reward" r
               LEFT JOIN "winner" w ON w."table" = 'chores_reward' AND w."row" = r."id" AND w."column" = 'title'
               LEFT JOIN "entry_state" s ON s."log" = w."log"
               WHERE r."gone" IS NOT 1"#,
            &[],
        )?;
        let mut items: Vec<(Option<EffectiveClock>, RowId, Option<RowId>, Reward)> = Vec::new();
        for r in rows {
            let Some(id) = r.first().and_then(row_id_of) else {
                continue;
            };
            let clock = effective(r.get(5), r.get(6));
            let reward = (
                id.clone(),
                r.get(1).and_then(text_of).unwrap_or_default(),
                r.get(2).and_then(text_of),
                num(r.get(3)).unwrap_or(1),
            );
            items.push((clock, id, r.get(4).and_then(row_id_of), reward));
        }
        items.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let mut own = BTreeMap::new();
        let mut family = None;
        for (_, _, child, reward) in items {
            match child {
                Some(child) => {
                    own.insert(child, reward);
                }
                None => family = Some(reward),
            }
        }
        Ok((own, family))
    }

    /// The ticks on a day, by chore and child: the latest standing add of each `chores_done` row.
    fn ticks_on(&self, on: FullDate) -> Result<BTreeMap<(RowId, RowId), Tick>> {
        let screens = self.screen_names()?;
        let mut out: BTreeMap<(RowId, RowId), (Option<EffectiveClock>, Tick)> = BTreeMap::new();
        for r in self.query_rows(
            r#"SELECT d."id", d."chore", d."child", d."stars", c."log", l."at", l."by", l."device", s."clock", s."stamp", dv."name"
               FROM "chores_done" d JOIN "change" c ON c."table" = 'chores_done' AND c."row" = d."id" AND c."column" = 'gone' AND c."value" = 'false'
               JOIN "log" l ON l."id" = c."log" JOIN "entry_state" s ON s."log" = c."log"
               LEFT JOIN "device" dv ON dv."id" = l."device"
               WHERE d."on" = ?1 AND d."gone" IS NOT 1 AND s."state" = 'kept' AND s."held" = 0
                 AND NOT EXISTS (SELECT 1 FROM "taken_back" t WHERE t."log" = c."log")"#,
            &[Value::text(&on.to_text())],
        )? {
            let (Some(id), Some(chore), Some(child)) = (r.first().and_then(row_id_of), r.get(1).and_then(row_id_of), r.get(2).and_then(row_id_of)) else { continue };
            let (Some(entry), Some(at), Some(device)) = (r.get(4).and_then(text_of), r.get(5).and_then(text_of), r.get(7).and_then(text_of)) else { continue };
            let (Ok(entry), Ok(at)) = (EntryId::parse(&entry), Moment::parse(&at)) else { continue };
            let clock = effective(r.get(8), r.get(9));
            let screen = screens.get(&device).cloned();
            let tick = Tick {
                id,
                entry,
                at,
                by: r.get(6).and_then(row_id_of),
                device: if screen.is_some() { None } else { r.get(10).and_then(text_of) },
                screen,
                stars: num(r.get(3)).unwrap_or(1),
            };
            match out.get(&(chore.clone(), child.clone())) {
                Some((have, _)) if *have >= clock => {}
                _ => {
                    out.insert((chore, child), (clock, tick));
                }
            }
        }
        Ok(out.into_iter().map(|(k, (_, t))| (k, t)).collect())
    }

    /// A second reward can have exactly the same title and star count as the first.
    /// Only this recipient's resets end their round.
    fn goal(
        &self,
        (reward, title, icon, stars): Reward,
        child: Option<RowId>,
        balance: &Balance,
    ) -> Result<Goal> {
        use sha2::{Digest, Sha256};
        let have = balance.stars;
        let mut revision = Sha256::new();
        revision.update(self.row_revision("chores_reward", &reward)?);
        revision.update(have.to_be_bytes());
        if let Some(given) = &balance.last_given {
            revision.update(given.to_text());
        }
        Ok(Goal {
            edit_revision: hex::encode(revision.finalize()),
            reward,
            title,
            icon,
            stars,
            have,
            child,
            reached: have >= stars,
        })
    }

    /// The chart for a day: each child's chores that day, ticked or not, their stars and what they're saving for,
    /// and the family's reward.
    pub fn chores_on(&self, on: FullDate) -> Result<ChoresDay> {
        let _snapshot = self.household_snapshot()?;
        let chores = self.chores()?;
        let (mut own, family_stars) = self.balances()?;
        let (mut rewards, family) = self.current_rewards()?;
        let ticks = self.ticks_on(on)?;
        let colours = self.colours()?;
        let mut children = Vec::new();
        for (child, name, picture) in self.chore_children()? {
            let today: Vec<ChoreToday> = chores
                .iter()
                .filter(|c| c.for_whom.contains(&child) && on_day(c.days, on))
                .map(|c| ChoreToday {
                    edit_revision: c.edit_revision.clone(),
                    chore: c.id.clone(),
                    title: c.title.clone(),
                    icon: c.icon.clone(),
                    stars: c.stars,
                    days: c.days,
                    done: ticks.get(&(c.id.clone(), child.clone())).cloned(),
                })
                .collect();
            let balance = own.remove(&child).unwrap_or_default();
            let stars = balance.stars;
            let goal = rewards
                .remove(&child)
                .map(|r| self.goal(r, Some(child.clone()), &balance))
                .transpose()?;
            children.push(ChildChores {
                left: today.iter().filter(|c| c.done.is_none()).count(),
                chores: today,
                colour: colours.get(&child).map(|c| c.colour),
                child,
                name,
                picture,
                stars,
                goal,
            });
        }
        let family = family
            .map(|r| self.goal(r, None, &family_stars))
            .transpose()?;
        Ok(ChoresDay {
            on,
            children,
            family,
            chores,
        })
    }

    /// Refuses unless every one is a child who can have chores, and there's at least one.
    fn need_children(&self, kids: &[RowId]) -> Result<()> {
        if kids.is_empty() {
            return refuse(Refusal::Blank { field: "for_whom" });
        }
        if kids.len() > MAX_CHILDREN {
            return refuse(Refusal::TooMany {
                what: "children",
                max: MAX_CHILDREN,
            });
        }
        let children: Vec<RowId> = self
            .chore_children()?
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        for k in kids {
            if !children.contains(k) {
                return refuse(Refusal::NotA {
                    id: k.to_text(),
                    wanted: "child",
                });
            }
        }
        Ok(())
    }

    /// Adds a chore, for one or more children. A grown-up's.
    pub fn add_chore(&mut self, who: &Who, new: &NewChore, opts: &SaveOptions) -> Result<Done> {
        let title = short_text("title", &new.title)?;
        check_days(new.days)?;
        check_chore_stars(new.stars)?;
        let mut seen = BTreeSet::new();
        let kids: Vec<RowId> = new
            .for_whom
            .iter()
            .filter(|k| seen.insert((*k).clone()))
            .cloned()
            .collect();
        self.need_children(&kids)?;
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(
                saved.ids.first().cloned().unwrap_or_else(RowId::random),
                &saved,
            ));
        }
        let id = RowId::random();
        let mut writes = vec![Write::add_with_id(
            "chores_chore",
            id.clone(),
            [
                ("title", title),
                ("icon", Value::text(new.icon.as_deref().unwrap_or("star"))),
                ("days", Value::Number(new.days)),
                ("stars", Value::Number(new.stars)),
            ],
        )];
        for k in &kids {
            writes.push(Write::add(
                "chores_for",
                [("chore", Value::from(&id)), ("child", Value::from(k))],
            ));
        }
        let saved = self.save_with(who.clone(), Kind::Add, writes, opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Changes a chore: its title, picture, days, stars or children. Past ticks keep the stars they earned. A
    /// grown-up's.
    pub fn change_chore(
        &mut self,
        who: &Who,
        id: &RowId,
        change: &ChoreChange,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if !self.live("chores_chore", id)? {
            return refuse(Refusal::NotThere {
                table: "chores_chore",
                id: id.to_text(),
            });
        }
        let mut values = Vec::new();
        if let Some(t) = &change.title {
            values.push(("title", short_text("title", t)?));
        }
        if let Some(i) = &change.icon {
            values.push(("icon", Value::text(i)));
        }
        if let Some(d) = change.days {
            check_days(d)?;
            values.push(("days", Value::Number(d)));
        }
        if let Some(s) = change.stars {
            check_chore_stars(s)?;
            values.push(("stars", Value::Number(s)));
        }
        let mut writes = Vec::new();
        if !values.is_empty() {
            writes.push(Write::set("chores_chore", id.clone(), values));
        }
        if let Some(raw_kids) = &change.for_whom {
            let mut seen = BTreeSet::new();
            let kids: Vec<RowId> = raw_kids
                .iter()
                .filter(|k| seen.insert((*k).clone()))
                .cloned()
                .collect();
            self.need_children(&kids)?;
            let have: Vec<(RowId, RowId)> = self
                .query_rows(r#"SELECT "id", "child" FROM "chores_for" WHERE "chore" = ?1 AND "gone" IS NOT 1"#, &[Value::from(id)])?
                .iter()
                .filter_map(|r| Some((r.first().and_then(row_id_of)?, r.get(1).and_then(row_id_of)?)))
                .collect();
            for (row, child) in &have {
                if !kids.contains(child) {
                    writes.push(Write::gone("chores_for", row.clone()));
                }
            }
            for k in &kids {
                if !have.iter().any(|(_, c)| c == k) {
                    writes.push(Write::add(
                        "chores_for",
                        [("chore", Value::from(id)), ("child", Value::from(k))],
                    ));
                }
            }
        }
        if writes.is_empty() {
            return Ok(Done::nothing(id.clone()));
        }
        let saved = self.save_with(who.clone(), Kind::Edit, writes, opts)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Removes a chore. Its ticks, and the stars they earned, stay. A grown-up's.
    pub fn remove_chore(&mut self, who: &Who, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        if !self.live("chores_chore", id)? {
            return refuse(Refusal::NotThere {
                table: "chores_chore",
                id: id.to_text(),
            });
        }
        let saved = self.save_with(
            who.clone(),
            Kind::Edit,
            vec![Write::gone("chores_chore", id.clone())],
            opts,
        )?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Ticks a child's chore on a day, earning its stars: by the child on their own device or a shared one, or by a
    /// grown-up for them. Ticked already, nothing changes. The id is made from the chore, the child and the day,
    /// so the same tick made on two devices counts once.
    pub fn tick_chore(
        &mut self,
        who: &Who,
        chore: &RowId,
        child: &RowId,
        on: FullDate,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let id = tick_id(chore, child, on);
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(id, &saved));
        }
        let rows = self.query_rows(
            r#"SELECT "stars", "days" FROM "chores_chore" WHERE "id" = ?1 AND "gone" IS NOT 1"#,
            &[Value::from(chore)],
        )?;
        let Some(row) = rows.first() else {
            return refuse(Refusal::NotThere {
                table: "chores_chore",
                id: chore.to_text(),
            });
        };
        let stars = num(row.first()).unwrap_or(1).clamp(1, MAX_CHORE_STARS);
        let days = num(row.get(1)).unwrap_or(EVERY_DAY);
        if !on_day(days, on) {
            return refuse(Refusal::OutOfRange { field: "on" });
        }
        let mine = crate::schema::made_from("chores_for", &[&chore.to_text(), &child.to_text()]);
        if !self.live("chores_for", &mine)? {
            return refuse(Refusal::NotA {
                id: child.to_text(),
                wanted: "child this chore is for",
            });
        }
        if self.live("chores_done", &id)? {
            return self.unchanged(id, opts);
        }
        let writes = vec![Write::add_with_id(
            "chores_done",
            id.clone(),
            [
                ("chore", Value::from(chore)),
                ("child", Value::from(child)),
                ("on", Value::text(&on.to_text())),
                ("stars", Value::Number(stars)),
            ],
        )];
        let saved = self.save_with(who.clone(), Kind::Done, writes, opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Takes a star back: the tick goes, and the stars it earned. A grown-up's (on a shared device, with the code).
    pub fn take_back_star(&mut self, who: &Who, tick: &RowId, opts: &SaveOptions) -> Result<Done> {
        self.take_back_star_through(who, tick, opts, crate::limits::Through::Door)
    }

    pub(crate) fn take_back_star_through(
        &mut self,
        who: &Who,
        tick: &RowId,
        opts: &SaveOptions,
        through: crate::limits::Through,
    ) -> Result<Done> {
        if !self.live("chores_done", tick)? {
            return refuse(Refusal::NotThere {
                table: "chores_done",
                id: tick.to_text(),
            });
        }
        let saved = self.save_through(
            who.clone(),
            Kind::Edit,
            vec![Write::gone("chores_done", tick.clone())],
            opts,
            through,
        )?;
        Ok(Done::from_saved(tick.clone(), &saved))
    }

    /// Adds a reward: a child's own, or the family's together. It takes the place of the one they were saving
    /// for, in the same entry. A grown-up's.
    pub fn add_reward(&mut self, who: &Who, new: &NewReward, opts: &SaveOptions) -> Result<Done> {
        let title = short_text("title", &new.title)?;
        if !(1..=MAX_REWARD_STARS).contains(&new.stars) {
            return refuse(Refusal::OutOfRange { field: "stars" });
        }
        if let Some(c) = &new.child {
            self.need_children(std::slice::from_ref(c))?;
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(
                saved.ids.first().cloned().unwrap_or_else(RowId::random),
                &saved,
            ));
        }
        let id = RowId::random();
        let mut values = vec![("title", title), ("stars", Value::Number(new.stars))];
        if let Some(i) = &new.icon {
            values.push(("icon", Value::text(i)));
        }
        if let Some(c) = &new.child {
            values.push(("child", Value::from(c)));
        }
        let mut writes = vec![Write::add_with_id("chores_reward", id.clone(), values)];
        let (own, family) = self.current_rewards()?;
        let before = match &new.child {
            Some(c) => own.get(c).map(|r| r.0.clone()),
            None => family.map(|r| r.0),
        };
        if let Some(old) = before {
            writes.push(Write::gone("chores_reward", old));
        }
        let saved = self.save_with(who.clone(), Kind::Add, writes, opts)?;
        Ok(Done::from_saved(id, &saved))
    }

    /// Changes a reward's title, picture or stars. A grown-up's.
    pub fn change_reward(
        &mut self,
        who: &Who,
        id: &RowId,
        title: Option<&str>,
        icon: Option<&str>,
        stars: Option<i64>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if !self.live("chores_reward", id)? {
            return refuse(Refusal::NotThere {
                table: "chores_reward",
                id: id.to_text(),
            });
        }
        let mut values = Vec::new();
        if let Some(t) = title {
            values.push(("title", short_text("title", t)?));
        }
        if let Some(i) = icon {
            values.push(("icon", Value::text(i)));
        }
        if let Some(s) = stars {
            if !(1..=MAX_REWARD_STARS).contains(&s) {
                return refuse(Refusal::OutOfRange { field: "stars" });
            }
            values.push(("stars", Value::Number(s)));
        }
        if values.is_empty() {
            return Ok(Done::nothing(id.clone()));
        }
        let saved = self.save_with(
            who.clone(),
            Kind::Edit,
            vec![Write::set("chores_reward", id.clone(), values)],
            opts,
        )?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Stops saving for a reward. A grown-up's.
    pub fn remove_reward(&mut self, who: &Who, id: &RowId, opts: &SaveOptions) -> Result<Done> {
        if !self.live("chores_reward", id)? {
            return refuse(Refusal::NotThere {
                table: "chores_reward",
                id: id.to_text(),
            });
        }
        let saved = self.save_with(
            who.clone(),
            Kind::Edit,
            vec![Write::gone("chores_reward", id.clone())],
            opts,
        )?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// Marks a reward given on a day: its count starts again from zero (the child's own for theirs, the family's
    /// for the family's), and it can be reached again. Each give records its own row; clamping each reset at zero
    /// means concurrent offline gives never create hidden negative debt. A grown-up's (on a shared device, with
    /// the code).
    pub fn give_reward(
        &mut self,
        who: &Who,
        reward: &RowId,
        on: FullDate,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.give_reward_through(who, reward, on, opts, crate::limits::Through::Door)
    }

    pub(crate) fn give_reward_through(
        &mut self,
        who: &Who,
        reward: &RowId,
        on: FullDate,
        opts: &SaveOptions,
        through: crate::limits::Through,
    ) -> Result<Done> {
        if let Some(saved) = self.repeated(opts)? {
            return Ok(Done::from_saved(
                saved.ids.first().cloned().unwrap_or_else(|| reward.clone()),
                &saved,
            ));
        }
        let row = self.query_rows(
            r#"SELECT "child" FROM "chores_reward" WHERE "id" = ?1 AND "gone" IS NOT 1"#,
            &[Value::from(reward)],
        )?;
        let Some(row) = row.first() else {
            return refuse(Refusal::NotThere {
                table: "chores_reward",
                id: reward.to_text(),
            });
        };
        let (own, family) = self.stars()?;
        let count = match row.first().and_then(row_id_of) {
            Some(child) => own.get(&child).copied().unwrap_or(0),
            None => family,
        };
        if count == 0 {
            return self.unchanged(reward.clone(), opts);
        }
        let id = RowId::random();
        let writes = vec![Write::add_with_id(
            "chores_given",
            id.clone(),
            [
                ("reward", Value::from(reward)),
                ("on", Value::text(&on.to_text())),
                ("stars", Value::Number(count)),
            ],
        )];
        let saved = self.save_through(who.clone(), Kind::Edit, writes, opts, through)?;
        Ok(Done::from_saved(id, &saved))
    }
}
