//! What Today shows and what the phone schedules: where every to-do stands on a day, Today's list, the agenda
//! for a range, the week around a day, and the notification plan. "Today" and "now" come from the app, in the
//! household's zone: the core reads no clock and has no zone database for these. The list, with each command's
//! fields and reply, is in docs/ffi.md.

use homefellow_core::notify::{Installation, NotifySettings};
use homefellow_core::{due, Agenda, AgendaOptions, Status, TodayBoard};
use homefellow_protocol::WallDateTime;
use serde_json::{json, Value as Json};

use crate::args::{done, to_json, Args};
use crate::catalog::AgendaRequest;
use crate::error::{Code, Failure};
use crate::Commands;

pub(crate) struct PendingPlan {
    offer: Installation,
    // Older callers have no generation field. They may acknowledge only
    // one unambiguous outstanding schedule on their own handle.
    accept_ids_only: bool,
}

impl Commands {
    /// Runs one of Today's commands, or says it isn't one.
    pub(crate) fn today_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "due" => self.due(a),
            "today" => self.today_list(a),
            AgendaRequest::NAME => AgendaRequest::handle(self, a),
            "week_around" => self.week_around(a),
            "today_board" => self.today_board(a),
            "set_today_board" => self.set_today_board(a),
            "notification_plan" => self.notification_plan(a),
            "notifications_scheduled" => self.notifications_scheduled(a),
            _ => return None,
        })
    }

    /// Where every to-do stands on `today`, open or not, in Today's order.
    fn due(&self, a: &Args) -> Result<Json, Failure> {
        let today = a.date("today")?;
        let mut list: Vec<_> = self.device.due_on(today)?.into_values().collect();
        due::sort_due(&mut list);
        Ok(json!({"todos": to_json(&list)?}))
    }

    /// Today's list: showing or overdue, for this device's person (theirs or nobody's), or for everyone with
    /// `everyone`.
    fn today_list(&self, a: &Args) -> Result<Json, Failure> {
        let today = a.date("today")?;
        let list = if a.flag("everyone", false)? {
            self.device.today_for_household(today)?
        } else {
            let me = self.person()?;
            self.device.today_for(&me, today)?
        };
        Ok(json!({"todos": to_json(&list)?}))
    }

    /// The household's week holding `day`, as exact moments.
    fn week_around(&self, a: &Args) -> Result<Json, Failure> {
        let (from, to) = self.device.week_around(a.date("day")?)?;
        Ok(json!({"from": from.to_text(), "to": to.to_text()}))
    }

    /// The resolved Today Bento board for `device`, or this device when absent.
    fn today_board(&self, a: &Args) -> Result<Json, Failure> {
        let store = self.device.store();
        let board = match a.opt_row("device")? {
            Some(d) => store.today_board(&d)?,
            None => store.this_today_board()?,
        };
        Ok(json!({"board": to_json(&board)?}))
    }

    /// Sets or resets the Today Bento board for `device` (default this device): give `board` (a full
    /// layout), `preset` (a starter preset name), or neither to reset back to the household default.
    /// On a shared screen, pass the grown-ups' 4-digit `code`.
    fn set_today_board(&mut self, a: &Args) -> Result<Json, Failure> {
        let device = match a.opt_row("device")? {
            Some(d) => d,
            None => self.device.store().this_device_settings()?.device,
        };
        let board: Option<TodayBoard> = a.opt_json("board")?;
        let preset = a.opt_text("preset")?;
        let code = a.opt_text("code")?;
        if board.is_some() && preset.is_some() {
            return Err(Failure::arg(
                "give \"board\" or \"preset\", not both (omit both to reset)",
            ));
        }
        let (who, opts) = (self.who(a)?, self.save_options());
        let d = self.device.store_mut().set_today_board(
            &who,
            &device,
            board.as_ref(),
            preset.as_deref(),
            code.as_deref(),
            &opts,
        )?;
        Ok(done(&d))
    }

    /// What to schedule from `now` (the time on the wall in the household's zone, `YYYY-MM-DDTHH:MM`) at the
    /// morning `hour` and `minute`, and what to cancel. Kept until `notifications_scheduled` records it.
    fn notification_input(&self, a: &Args) -> Result<(NotifySettings, WallDateTime), Failure> {
        let text = a.text("now")?;
        let now = WallDateTime::parse(&text)
            .ok()
            .filter(|w| w.to_text() == text)
            .ok_or_else(|| Failure::arg("\"now\" isn't YYYY-MM-DDTHH:MM"))?;
        let adult = matches!(
            self.device.status()?,
            Status::Member {
                adult: Some(true),
                ..
            }
        );
        let settings = NotifySettings {
            person: Some(self.person()?),
            adult,
            hour: a.int("hour", 0, 23)? as u32,
            minute: a.int("minute", 0, 59)? as u32,
        };
        Ok((settings, now))
    }

    /// The browser shows a preview. It has no OS installation to acknowledge.
    pub fn notification_preview(&self, a: &Args) -> Result<Json, Failure> {
        let (settings, now) = self.notification_input(a)?;
        Ok(json!({"plan":self.device.notification_plan(&settings, now)?}))
    }

    fn notification_plan(&mut self, a: &Args) -> Result<Json, Failure> {
        let (settings, now) = self.notification_input(a)?;
        let versioned = a.flag("versioned", false)?;
        let offer = self
            .device
            .store_mut()
            .prepare_notifications(settings, now)?;
        let mut plan = to_json(offer.plan())?;
        plan["version"] = json!(offer.version());
        self.last_plan = Some(PendingPlan {
            offer,
            accept_ids_only: !versioned && self.last_plan.is_none(),
        });
        Ok(json!({"plan":plan}))
    }

    fn notifications_scheduled(&mut self, a: &Args) -> Result<Json, Failure> {
        let ids: Vec<String> = a.json("ids")?;
        let changed = || {
            Failure::new(
                Code::PlanChanged,
                "Ask for the current notification plan again.",
            )
        };
        let pending = self.last_plan.as_ref().ok_or_else(changed)?;
        let matches_ids = pending
            .offer
            .plan()
            .schedule
            .iter()
            .map(|n| &n.id)
            .eq(ids.iter());
        match a.raw("plan_version") {
            Some(version) if version.as_str() == Some(pending.offer.version()) => {}
            None if pending.accept_ids_only => {
                // V1 consumed its sole unversioned attempt even on mismatch.
                if !matches_ids {
                    self.last_plan = None;
                    return Err(changed());
                }
            }
            _ => return Err(changed()),
        }
        if !matches_ids
            || !self
                .device
                .store_mut()
                .confirm_notifications(&pending.offer)?
        {
            return Err(changed());
        }
        self.last_plan = None;
        Ok(json!({"recorded": ids.len()}))
    }
}

impl AgendaRequest {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<Agenda, Failure> {
        let opts = AgendaOptions {
            include_cancelled: self.include_cancelled,
            include_gone: self.include_gone,
        };
        let agenda = session.device.agenda(self.from, self.to, &opts)?;
        Ok(if self.for_display {
            agenda.for_display()
        } else {
            agenda
        })
    }
}
