//! What to notify (docs/flows.md section 7): for this device's person and the next 60 days, the notifications
//! to schedule. A to-do with a date notifies on the morning it starts showing and on the day it's due, to the
//! person doing it, or to every adult if nobody is named. Events keep their own calendar's alerts.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use homefellow_protocol::{FullDate, RowId, WallDateTime};

use crate::due::{DueTodo, Occurrences};
use crate::edits::{refuse, Refusal};
use crate::error::Result;
use crate::home::text_of;
use crate::limits::Role;
use crate::rounds;
use crate::store::Store;
use crate::{Done, SaveOptions};

/// How far ahead notifications are scheduled, in days.
pub const HORIZON_DAYS: i64 = 60;
/// The most notifications scheduled at once: iOS keeps at most 64 for an app, the earliest are kept.
pub const MAX_SCHEDULED: usize = 64;

/// This device's side of notifying: whose device it is and when its mornings are. A setting on the device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotifySettings {
    /// The person whose device this is, if it's someone's.
    pub person: Option<RowId>,
    /// Whether that person is an adult: an adult is told about to-dos nobody is named for.
    pub adult: bool,
    /// The morning hour notifications come at, 0 to 23, in the household's zone.
    pub hour: u32,
    /// The minute, 0 to 59.
    #[serde(default)]
    pub minute: u32,
}

/// Why a notification comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The morning the to-do starts showing.
    StartsShowing,
    /// The day it's due.
    Due,
}

/// One notification to schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notification {
    /// Stable for the same to-do, reason and day, so scheduling again replaces it rather than adding another.
    pub id: String,
    /// The to-do.
    pub todo: RowId,
    /// The standing task and tick history. Only a plan made from the store can supply this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// Whether this round offers Skip.
    pub repeats: bool,
    /// Its title.
    pub title: String,
    /// Why it comes.
    pub why: Why,
    /// The day the to-do is due.
    pub due: FullDate,
    /// When it comes: the time on the wall in `time_zone`.
    pub at: WallDateTime,
    /// The household's zone.
    pub time_zone: String,
}

/// The round a person saw. The due date can change through an appointment
/// or a linked task even when the to-do itself still has the same revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reminder {
    /// The revision returned by the plan.
    pub revision: String,
    /// The effective date, including linked events.
    pub due: FullDate,
    /// The household zone the alarm was scheduled in.
    pub time_zone: String,
}

/// Actions a personal reminder offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderAction {
    /// Complete the task as the person on this device.
    Done,
    /// Skip a repeating round.
    Skip,
}

fn for_person(d: &DueTodo, person: Option<&RowId>, adult: bool) -> bool {
    d.open
        && !d.done
        && !d.about_gone
        && match &d.who {
            Some(who) => Some(who) == person,
            None => adult,
        }
}

/// What to schedule, and which notifications scheduled before to cancel (a to-do done on another device, a
/// date that moved).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotifyPlan {
    /// Every notification to have scheduled, earliest first.
    pub schedule: Vec<Notification>,
    /// Ids scheduled before that are no longer wanted.
    pub cancel: Vec<String>,
}

const PENDING_PLAN: &str = "notification.pending";

/// A native installation in progress. Only its opaque generation is durable.
/// A restarted process must inspect the platform and make a new plan.
pub struct Installation {
    plan: NotifyPlan,
    version: String,
    access: crate::DeviceAccess,
    settings: NotifySettings,
    now: WallDateTime,
}

impl Installation {
    /// The exact requests and cancellations the operating system must accept.
    pub fn plan(&self) -> &NotifyPlan {
        &self.plan
    }

    /// Opaque generation, distinct even when an earlier schedule returns.
    pub fn version(&self) -> &str {
        &self.version
    }
}

/// The plan, from where each to-do stands. `now` is the time on the wall in the household's zone; nothing at or
/// before it is scheduled. `scheduled` are the ids scheduled last time.
pub fn plan<'a>(
    todos: impl IntoIterator<Item = &'a DueTodo>,
    settings: &NotifySettings,
    now: WallDateTime,
    time_zone: &str,
    scheduled: &[String],
) -> Result<NotifyPlan> {
    if settings.hour > 23 || settings.minute > 59 {
        return refuse(Refusal::BadTimeOfDay);
    }
    let today = now.date();
    let last = rounds::add_days(today, HORIZON_DAYS).unwrap_or(today);
    let mut schedule = Vec::new();
    for d in todos {
        let Some(due) = d.due else { continue };
        if !for_person(d, settings.person.as_ref(), settings.adult) {
            continue;
        }
        let mut days = vec![(Why::Due, due)];
        if let Some(s) = d.shows_from.filter(|s| *s < due) {
            days.push((Why::StartsShowing, s));
        }
        for (why, on) in days {
            if on > last {
                continue;
            }
            let Ok(at) = WallDateTime::new(on, settings.hour, settings.minute) else {
                continue;
            };
            if at.to_text() <= now.to_text() {
                continue;
            }
            let tag = match why {
                Why::Due => "due",
                Why::StartsShowing => "shows",
            };
            schedule.push(Notification {
                id: format!("todo-{}-{tag}-{}", d.id, on),
                todo: d.id.clone(),
                revision: None,
                repeats: d.repeats,
                title: d.title.clone(),
                why,
                due,
                at,
                time_zone: time_zone.to_owned(),
            });
        }
    }
    schedule.sort_by(|a, b| (a.at.to_text(), &a.id).cmp(&(b.at.to_text(), &b.id)));
    schedule.truncate(MAX_SCHEDULED);
    let keep: BTreeSet<&str> = schedule.iter().map(|n| n.id.as_str()).collect();
    let mut cancel: Vec<String> = scheduled
        .iter()
        .filter(|s| !keep.contains(s.as_str()))
        .cloned()
        .collect();
    cancel.sort();
    cancel.dedup();
    Ok(NotifyPlan { schedule, cancel })
}

impl Store {
    /// The plan for this device, from the household's zone and the notifications it last scheduled (kept in the
    /// local `notification` table). `now` is the time on the wall in the household's zone.
    pub fn notification_plan(
        &self,
        settings: &NotifySettings,
        now: WallDateTime,
        events: &dyn Occurrences,
    ) -> Result<NotifyPlan> {
        // Sync can be writing on another connection. Keep the title, date
        // and revision in one snapshot until the schedule is complete.
        let _snapshot = self.household_snapshot()?;
        let Some(zone) = self.household()?.and_then(|h| h.time_zone) else {
            return refuse(Refusal::BadTimeZone);
        };
        let due = self.due_on(now.date(), events)?;
        let scheduled: Vec<String> = self
            .query_rows(r#"SELECT "id" FROM "notification" ORDER BY "id""#, &[])?
            .iter()
            .filter_map(|r| r.first().and_then(text_of))
            .collect();
        let mut plan = plan(due.values(), settings, now, &zone, &scheduled)?;
        for item in &mut plan.schedule {
            item.revision = Some(self.todo_revision(&item.todo)?);
        }
        Ok(plan)
    }

    /// A pending alarm can survive a remote tick, edit, reassignment, or a moved appointment.
    /// Recheck the recipient and the effective round on the household day of the tap.
    pub fn check_reminder(
        &self,
        by: &RowId,
        todo: &RowId,
        today: FullDate,
        reminder: &Reminder,
    ) -> Result<()> {
        let _snapshot = self.household_snapshot()?;
        self.refuse_on_screen()?;
        let role = self.role()?;
        if !matches!(role, Role::GrownUp | Role::Child)
            || self.household()?.and_then(|h| h.time_zone).as_ref() != Some(&reminder.time_zone)
            || self.todo_revision(todo)? != reminder.revision
        {
            return refuse(Refusal::RecordChanged);
        }
        let due = self.due_on(today, &self.calendar_events())?;
        if !due.get(todo).is_some_and(|d| {
            d.due == Some(reminder.due) && for_person(d, Some(by), role == Role::GrownUp)
        }) {
            return refuse(Refusal::RecordChanged);
        }
        Ok(())
    }

    /// Compare and save in one transaction. An uncertain delivery with the
    /// same token still returns the first entry after the task advances.
    pub fn answer_reminder(
        &mut self,
        by: &RowId,
        todo: &RowId,
        on: FullDate,
        reminder: &Reminder,
        action: ReminderAction,
        opts: &SaveOptions,
    ) -> Result<Done> {
        let save = |store: &mut Self| {
            store.refuse_on_screen()?;
            if let Some(saved) = store.repeated(opts)? {
                let id = saved.ids.first().cloned().unwrap_or_else(|| todo.clone());
                return Ok(Done::from_saved(id, &saved));
            }
            store.check_reminder(by, todo, on, reminder)?;
            match action {
                ReminderAction::Done => store.tick(by, todo, on, None, opts),
                ReminderAction::Skip => store.skip(by, todo, on, opts),
            }
        };
        if self.conn.is_autocommit() {
            crate::edit_group(self, save)
        } else {
            save(self)
        }
    }

    /// Reserve a generation for one real installation, across handles.
    /// The generation includes the effective schedule, cancellations and
    /// access context. A preview never reserves an installation.
    pub fn prepare_notifications(
        &mut self,
        settings: NotifySettings,
        now: WallDateTime,
    ) -> Result<Installation> {
        crate::edit_group(self, |store| {
            store.refuse_on_screen()?;
            let access = store.device_access()?;
            if access.unavailable()
                || access.actor().is_none()
                || access.actor() != settings.person.as_ref()
                || !matches!(store.role()?, Role::GrownUp | Role::Child)
                || (store.role()? == Role::GrownUp) != settings.adult
            {
                return refuse(Refusal::RecordChanged);
            }
            let plan = store.notification_plan(&settings, now, &store.calendar_events())?;
            let fields = serde_json::json!([
                RowId::random().to_text(),
                access.revision(),
                settings,
                now,
                plan,
            ]);
            let version = hex::encode(Sha256::digest(fields.to_string().as_bytes()));
            store.local_set(PENDING_PLAN, &version)?;
            Ok(Installation {
                plan,
                version,
                access,
                settings,
                now,
            })
        })
    }

    /// Reject a competing plan, owner change or sync that changed any request.
    /// Recompute at the original wall time so time spent installing is harmless.
    /// The durable generation and recorded schedule change atomically.
    pub fn confirm_notifications(&mut self, offer: &Installation) -> Result<bool> {
        crate::edit_group(self, |store| {
            if store.local_get(PENDING_PLAN)?.as_deref() != Some(offer.version())
                || store.device_access()? != offer.access
                || store.notification_plan(&offer.settings, offer.now, &store.calendar_events())?
                    != offer.plan
            {
                return Ok(false);
            }
            store.notifications_scheduled(&offer.plan)?;
            store.local_remove(PENDING_PLAN)?;
            Ok(true)
        })
    }

    pub(crate) fn notifications_scheduled(&mut self, plan: &NotifyPlan) -> Result<()> {
        let tx = crate::save::EntryWrite::begin(self)?;
        tx.execute(r#"DELETE FROM "notification""#, [])?;
        for n in &plan.schedule {
            tx.execute(
                r#"INSERT OR REPLACE INTO "notification" ("id", "todo", "fires_at") VALUES (?1, ?2, ?3)"#,
                [n.id.clone(), n.todo.to_text(), n.at.to_text()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
