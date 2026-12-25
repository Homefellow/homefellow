//! A chore can change between reading the board and tapping it. A confirmation
//! can also be left open while another device gives the reward or re-ticks the
//! same row. Compare and save together, with the usual retry receipt.
use super::{ChoreChange, NewReward, Reward};
use crate::apply::line_winner;
use crate::edits::{refuse, Done, Field, Refusal};
use crate::error::Result;
use crate::limits::Through;
use crate::save::{SaveOptions, Who};
use crate::store::Store;
use homefellow_protocol::{EntryId, FullDate, RowId};

/// Changes to an existing chart. Omitted conditions are for older V1 clients.
#[derive(Clone, Copy)]
pub enum ChartChange<'a> {
    /// Edit the assignments, schedule or value of the chore.
    EditChore(&'a RowId, Option<&'a str>, &'a ChoreChange),
    /// Retire the chore, preserving the stars already earned.
    RemoveChore(&'a RowId, Option<&'a str>),
    /// Earn the stars shown for this child and day.
    Tick(&'a RowId, Option<&'a str>, &'a RowId, FullDate),
    /// Take back a particular delivery. Ticking again reuses the same row ID.
    TakeBack(&'a RowId, Option<&'a EntryId>),
    /// Replace the current goal. Clear means the slot must still be empty.
    SetReward(&'a NewReward, &'a Field<String>),
    /// Edit a goal in place.
    EditReward(
        &'a RowId,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        Option<i64>,
    ),
    /// Stop saving for this goal.
    RemoveReward(&'a RowId, Option<&'a str>),
    /// Reset only this goal's count.
    Give(&'a RowId, Option<&'a str>, FullDate),
}

impl Store {
    /// A grown-up's confirmation on a screen still goes through the screen's
    /// normal check. Neither the comparison key nor a named child grants access.
    pub fn change_chart(
        &mut self,
        who: &Who,
        action: ChartChange<'_>,
        code: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        use ChartChange::*;
        if let Some(saved) = self.repeated(opts)? {
            let target = match action {
                EditChore(id, ..)
                | RemoveChore(id, _)
                | TakeBack(id, _)
                | EditReward(id, ..)
                | RemoveReward(id, _) => id.clone(),
                Tick(job, _, child, day) => super::tick_id(job, child, day),
                Give(goal, ..) if saved.entry.is_none() => goal.clone(),
                Give(..) | SetReward(..) => saved
                    .ids
                    .first()
                    .cloned()
                    .ok_or(crate::CoreError::Refused(Refusal::RecordChanged))?,
            };
            return Ok(Done::from_saved(target, &saved));
        }
        let screen = Who::actor("screen");
        let (author, through) = match code {
            Some(code) if matches!(action, Give(..) | TakeBack(..)) => {
                self.check_screen_code(code)?;
                (&screen, Through::ScreenCode)
            }
            Some(_) => return refuse(Refusal::NotOnAScreen),
            None => (who, Through::Door),
        };
        let apply = |store: &mut Self| {
            match action {
                EditChore(id, Some(key), _)
                | RemoveChore(id, Some(key))
                | Tick(id, Some(key), ..) => {
                    if store.row_revision("chores_chore", id)? != key {
                        return refuse(Refusal::RecordChanged);
                    }
                }
                TakeBack(tick, Some(entry)) => {
                    let line = ("chores_done".into(), tick.to_text(), "gone".into());
                    if line_winner(&store.conn, &line)? != Some(entry.to_text()) {
                        return refuse(Refusal::RecordChanged);
                    }
                }
                EditReward(id, Some(key), ..)
                | RemoveReward(id, Some(key))
                | Give(id, Some(key), _) => {
                    let (own, family) = store.current_rewards()?;
                    let active = own
                        .into_iter()
                        .map(|(kid, r)| (Some(kid), r))
                        .chain(family.map(|r| (None, r)))
                        .find(|(_, r)| &r.0 == id);
                    let Some((child, reward)) = active else {
                        return refuse(Refusal::RecordChanged);
                    };
                    store.check_goal(child, reward, key)?;
                }
                SetReward(new, previous) if !previous.is_keep() => {
                    let (mut own, family) = store.current_rewards()?;
                    let active = match &new.child {
                        Some(kid) => own.remove(kid),
                        None => family,
                    };
                    match (previous, active) {
                        (Field::Clear, None) => (),
                        (Field::Set(key), Some(reward)) => {
                            store.check_goal(new.child.clone(), reward, key)?
                        }
                        _ => return refuse(Refusal::RecordChanged),
                    }
                }
                _ => (),
            }
            match action {
                EditChore(id, _, change) => store.change_chore(author, id, change, opts),
                RemoveChore(id, _) => store.remove_chore(author, id, opts),
                Tick(id, revision, child, day) => {
                    if revision.is_some() {
                        store.need_children(std::slice::from_ref(child))?;
                    }
                    store.tick_chore(author, id, child, day, opts)
                }
                TakeBack(tick, _) => store.take_back_star_through(author, tick, opts, through),
                SetReward(new, _) => store.add_reward(author, new, opts),
                EditReward(id, _, title, icon, stars) => {
                    store.change_reward(author, id, title, icon, stars, opts)
                }
                RemoveReward(id, _) => store.remove_reward(author, id, opts),
                Give(id, _, day) => store.give_reward_through(author, id, day, opts, through),
            }
        };
        if self.conn.is_autocommit() {
            crate::edit_group(self, apply)
        } else {
            apply(self)
        }
    }

    fn check_goal(&self, child: Option<RowId>, reward: Reward, key: &str) -> Result<()> {
        let (mut own, family) = self.balances()?;
        let balance = match &child {
            Some(c) => {
                self.need_children(std::slice::from_ref(c))?;
                own.remove(c).unwrap_or_default()
            }
            None => family,
        };
        if self.goal(reward, child, &balance)?.edit_revision != key {
            return refuse(Refusal::RecordChanged);
        }
        Ok(())
    }
}
