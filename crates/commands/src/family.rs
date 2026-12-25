//! Shared lists, chores with stars, each device's settings (shared, the household's home hub or a person's, its
//! family-screen layout, and what a hub may write), colours and private things. Each saving command passes its command id to the core as the save's token. On a
//! shared device, a change is by no one, or by the person a tap names (`by`). The list, with each command's fields and reply, is in docs/ffi.md.

use homefellow_core::chores::{ChartChange, ChoreChange, NewChore, NewReward};
use homefellow_core::family_screen::{DeviceSettingsChange, NodeSettingsChange};
use homefellow_core::{Done, Field, SaveOptions, Store, Who};
use homefellow_protocol::RowId;
use serde_json::{json, Value as Json};

use crate::args::{done, to_json, Args};
use crate::catalog::{
    AddListItems, ClearTicked, EditListItem, GiveReward, RemoveList, RemoveListItem, SaveList,
    TakeBackStar, TickChore, TickListItem, Undo, UndoOnScreen, Undone,
};
use crate::error::{Code, Failure};
use crate::Commands;

/// The most things one command adds to a list: one per pause in dictation, at most.
const MAX_TEXTS: usize = homefellow_core::family_lists::MAX_ITEMS_PER_SAVE;

impl Undo {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Undone, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        let undo = session
            .device
            .store_mut()
            .undo_with(self.entry, by, &opts)?;
        Ok(Undone {
            entry: undo.id,
            undoes: self.entry,
        })
    }
}

impl UndoOnScreen {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let opts = session.save_options();
        Ok(session
            .device
            .store_mut()
            .undo_on_screen(&self.entry, &opts)?)
    }
}

impl Commands {
    /// Runs one of these commands, or says it isn't one.
    pub(crate) fn family_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "lists" => self
                .device
                .store()
                .lists()
                .map_err(Failure::from)
                .and_then(|l| Ok(json!({"lists": to_json(&l)?}))),
            "list" => self.list(a),
            SaveList::NAME => SaveList::handle(self, a),
            "add_list" => self.add_list(a),
            "change_list" => self.change_list(a),
            RemoveList::NAME => RemoveList::handle(self, a),
            AddListItems::NAME => AddListItems::handle(self, a),
            TickListItem::NAME => TickListItem::handle(self, a),
            RemoveListItem::NAME => RemoveListItem::handle(self, a),
            EditListItem::NAME => EditListItem::handle(self, a),
            ClearTicked::NAME => ClearTicked::handle(self, a),
            "chores" => self.chores(a),
            "add_chore" => self.with_who(a, |s, who, o| {
                Ok(s.device
                    .store_mut()
                    .add_chore(who, &a.typed::<NewChore>("chore")?, o)?)
            }),
            TickChore::NAME => TickChore::handle(self, a),
            TakeBackStar::NAME => TakeBackStar::handle(self, a),
            GiveReward::NAME => GiveReward::handle(self, a),
            "change_chore" | "remove_chore" | "add_reward" | "change_reward" | "remove_reward" => {
                self.chart_change(name, a)
            }
            "device_settings" => self.device_settings(a),
            "set_device_settings" => self.with_who(a, |s, who, o| {
                Ok(s.device.store_mut().set_device_settings(
                    who,
                    &a.row("device")?,
                    &a.typed::<DeviceSettingsChange>("change")?,
                    o,
                )?)
            }),
            "set_node_settings" => self.with_who(a, |s, who, o| {
                Ok(s.device.store_mut().set_node_settings(
                    who,
                    &a.row("device")?,
                    &a.typed::<NodeSettingsChange>("change")?,
                    o,
                )?)
            }),
            "set_screen_calendar" => self.with_who(a, |s, who, o| {
                Ok(s.device.store_mut().set_screen_calendar(
                    who,
                    &a.row("device")?,
                    &a.row("calendar")?,
                    a.opt_text("shown_as")?.as_deref(),
                    o,
                )?)
            }),
            "set_screen_code" => self.with_who(a, |s, who, o| {
                Ok(s.device.store_mut().set_screen_code(
                    who,
                    &a.row("device")?,
                    a.opt_text("code")?.as_deref(),
                    o,
                )?)
            }),
            "check_screen_code" => a.text("code").and_then(|c| {
                Ok(self
                    .device
                    .store_mut()
                    .check_screen_code(&c)
                    .map(|_| json!({"right": true}))?)
            }),
            Undo::NAME => Undo::handle(self, a),
            UndoOnScreen::NAME => UndoOnScreen::handle(self, a),
            "colours" => self.colours(),
            "set_colour" => self.with_who(a, |s, who, o| {
                Ok(s.device.store_mut().set_colour(
                    who,
                    &a.row("entity")?,
                    a.opt_text("colour")?.as_deref(),
                    o,
                )?)
            }),
            "set_private" => self.with_who(a, |s, who, o| {
                Ok(s.device.store_mut().set_private(
                    who,
                    &a.text("table")?,
                    &a.row("row")?,
                    a.required_flag("private")?,
                    o,
                )?)
            }),
            _ => return None,
        })
    }

    /// Runs a typed change by this device's author (on a shared device, `by` or no one) with the command's token.
    fn with_who(
        &mut self,
        a: &Args,
        f: impl FnOnce(
            &mut Commands,
            &homefellow_core::Who,
            &homefellow_core::SaveOptions,
        ) -> Result<homefellow_core::Done, Failure>,
    ) -> Result<Json, Failure> {
        let (who, opts) = (self.who(a)?, self.save_options());
        Ok(done(&f(self, &who, &opts)?))
    }

    /// A device's settings: `device`, or this device's when absent.
    fn device_settings(&self, a: &Args) -> Result<Json, Failure> {
        let store = self.device.store();
        let s = match a.opt_row("device")? {
            Some(d) => store.device_settings(&d)?,
            None => store.this_device_settings()?,
        };
        Ok(json!({"settings": to_json(&s)?}))
    }

    /// One list: `list`, or Groceries when absent.
    fn list(&self, a: &Args) -> Result<Json, Failure> {
        let id = a
            .opt_row("list")?
            .unwrap_or_else(homefellow_core::family_lists::groceries_id);
        match self.device.store().list(&id)? {
            Some(l) => Ok(json!({"list": to_json(&l)?})),
            None => Err(Failure::new(Code::NotThere, "no such list")),
        }
    }

    fn add_list(&mut self, a: &Args) -> Result<Json, Failure> {
        let (name, icon) = (a.text("name")?, a.opt_text("icon")?);
        self.with_who(a, |s, who, o| {
            Ok(s.device
                .store_mut()
                .add_list(who, &name, icon.as_deref(), o)?)
        })
    }

    fn change_list(&mut self, a: &Args) -> Result<Json, Failure> {
        let (list, name, icon) = (a.row("list")?, a.opt_text("name")?, a.opt_text("icon")?);
        self.with_who(a, |s, who, o| {
            Ok(s.device
                .store_mut()
                .change_list(who, &list, name.as_deref(), icon.as_deref(), o)?)
        })
    }

    fn on_list(
        &mut self,
        by: Option<RowId>,
        apply: impl FnOnce(&mut Store, &Who, &SaveOptions) -> homefellow_core::Result<Done>,
    ) -> Result<Done, Failure> {
        let who = self.author_of(|| Ok(by))?;
        let opts = self.save_options();
        Ok(apply(self.device.store_mut(), &who, &opts)?)
    }

    /// The chart for `on`.
    fn chores(&self, a: &Args) -> Result<Json, Failure> {
        Ok(json!({"chores": to_json(&self.device.store().chores_on(a.date("on")?)?)?}))
    }

    fn on_chart(
        &mut self,
        by: Option<homefellow_protocol::RowId>,
        change: ChartChange<'_>,
        code: Option<&str>,
    ) -> Result<homefellow_core::Done, Failure> {
        let who = self.author_of(|| Ok(by))?;
        let opts = self.save_options();
        Ok(self
            .device
            .store_mut()
            .change_chart(&who, change, code, &opts)?)
    }

    fn chart_change(&mut self, name: &str, a: &Args) -> Result<Json, Failure> {
        let revision = a.revision("revision")?;
        let key = revision.as_deref();
        self.with_who(a, |s, who, opts| {
            let mut save =
                |change| Ok(s.device.store_mut().change_chart(who, change, None, opts)?);
            match name {
                "change_chore" => save(ChartChange::EditChore(
                    &a.row("chore")?,
                    key,
                    &a.typed::<ChoreChange>("change")?,
                )),
                "remove_chore" => save(ChartChange::RemoveChore(&a.row("chore")?, key)),
                "add_reward" => {
                    let previous = match a.raw("previous") {
                        None => Field::Keep,
                        Some(Json::Null) => Field::Clear,
                        Some(_) => Field::Set(a.text("previous")?),
                    };
                    save(ChartChange::SetReward(
                        &a.typed::<NewReward>("reward")?,
                        &previous,
                    ))
                }
                "change_reward" => {
                    let stars = match a.raw("stars") {
                        None | Some(Json::Null) => None,
                        Some(_) => {
                            Some(a.int("stars", 1, homefellow_core::chores::MAX_REWARD_STARS)?)
                        }
                    };
                    save(ChartChange::EditReward(
                        &a.row("reward")?,
                        key,
                        a.opt_text("title")?.as_deref(),
                        a.opt_text("icon")?.as_deref(),
                        stars,
                    ))
                }
                "remove_reward" => save(ChartChange::RemoveReward(&a.row("reward")?, key)),
                _ => unreachable!(),
            }
        })
    }

    /// Every person's and animal's colour, and the set to pick from.
    fn colours(&self) -> Result<Json, Failure> {
        let c = self.device.store().colours()?;
        let by: serde_json::Map<String, Json> = c
            .iter()
            .map(|(id, c)| {
                (
                    id.to_text(),
                    json!({"colour": c.colour, "picked": c.picked}),
                )
            })
            .collect();
        Ok(json!({"colours": by, "choices": homefellow_core::schema::COLOURS}))
    }
}

impl SaveList {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        let who = homefellow_core::Who::person(session.author()?);
        let opts = session.save_options();
        Ok(session
            .device
            .store_mut()
            .save_list(&who, &self.form, &opts)?)
    }
}

/// One typed addition, including older V1 callers using a single text.
pub(crate) struct ListAddition {
    list: RowId,
    texts: Vec<String>,
    by: Option<RowId>,
}

impl Args<'_> {
    pub(crate) fn list_addition(&self, _: &str) -> Result<ListAddition, Failure> {
        let list = self
            .opt_row("list")?
            .unwrap_or_else(homefellow_core::family_lists::groceries_id);
        let texts = match (
            self.opt_json::<Vec<String>>("texts")?,
            self.opt_text("text")?,
        ) {
            (Some(t), None) => t,
            (None, Some(t)) => vec![t],
            _ => {
                return Err(Failure::arg(
                    "give \"texts\" (a list) or \"text\", not both",
                ))
            }
        };
        if texts.len() > MAX_TEXTS {
            return Err(Failure::arg(format!("at most {MAX_TEXTS} texts")));
        }
        Ok(ListAddition {
            list,
            texts,
            by: self.opt_row("by")?,
        })
    }

    pub(crate) fn ticked(&self, key: &str) -> Result<bool, Failure> {
        self.flag(key, true)
    }
}

impl AddListItems {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        let ListAddition { list, texts, by } = self.addition;
        session.on_list(by, |store, who, opts| {
            store.add_list_items(who, &list, &texts, opts)
        })
    }
}

impl RemoveList {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        session.on_list(self.by, |store, who, opts| {
            store.remove_list(who, &self.list, opts)
        })
    }
}

impl TickListItem {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        session.on_list(self.by, |store, who, opts| {
            store.tick_list_item(who, &self.item, self.ticked, opts)
        })
    }
}

impl RemoveListItem {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        session.on_list(self.by, |store, who, opts| {
            store.remove_list_item(who, &self.item, opts)
        })
    }
}

impl EditListItem {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        session.on_list(self.by, |store, who, opts| {
            store.edit_list_item(who, &self.item, &self.text, opts)
        })
    }
}

impl ClearTicked {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Done, Failure> {
        session.on_list(self.by, |store, who, opts| {
            store.clear_ticked(who, &self.list, opts)
        })
    }
}

impl TickChore {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        session.on_chart(
            self.by,
            ChartChange::Tick(&self.chore, self.revision.as_deref(), &self.child, self.on),
            None,
        )
    }
}

impl TakeBackStar {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        session.on_chart(
            self.by,
            ChartChange::TakeBack(&self.tick, self.entry.as_ref()),
            self.code.as_deref(),
        )
    }
}

impl GiveReward {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        session.on_chart(
            self.by,
            ChartChange::Give(&self.reward, self.revision.as_deref(), self.on),
            self.code.as_deref(),
        )
    }
}
