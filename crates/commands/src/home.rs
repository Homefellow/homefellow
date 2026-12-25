//! The home's commands: the household's row, the people, animals, vehicles, appliances and providers, their
//! details, other names, who looks after what, notes, a page, Home's lists, search, the words of each list,
//! the guided questions and Ask's lookups. Each saving command passes its command id to the core as the save's
//! token. The list, with each command's fields and reply, is in docs/ffi.md.

use homefellow_core::{
    home, labels, lookups, registration::RegistrationPlan, EntityChange, EntityType,
};
use homefellow_protocol::{Date, FullDate, RowId, Value};
use serde_json::{json, Value as Json};

use crate::args::{self, done, to_json, Args};
use crate::catalog::{
    AcknowledgeService, AddEntity, AddUses, AnswerQuestion, DetailFields, DetailsFor, EditEntity,
    EntityPageRequest, GuidedQuestions, MergePeople, PeopleMerged, PlanAppliance, PlanRegistration,
    QuestionLimit, ReadQuestions, RemoveService, RestockSupply, ReviewService, SaveService,
    ServiceReceipt, SetHousehold,
};
use crate::error::{Code, Failure};
use crate::Commands;

/// The most search results asked for at once (the core's own bound).
const MAX_FOUND: i64 = 50;
/// The most guided questions asked for at once.
const MAX_QUESTIONS: i64 = 50;

/// A partial date (`YYYY`, `YYYY-MM`, `--MM-DD` or `YYYY-MM-DD`) that reads back exactly as given.
fn opt_partial_date(a: &Args, name: &str) -> Result<Option<Date>, Failure> {
    let Some(s) = a.opt_text(name)? else {
        return Ok(None);
    };
    Date::parse(&s)
        .ok()
        .filter(|d| d.to_text() == s)
        .map(Some)
        .ok_or_else(|| Failure::arg(format!("{name:?} isn't a date")))
}

impl Commands {
    /// Runs one of the home's commands, or says it isn't one.
    pub(crate) fn home_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "household" => self.household(),
            SetHousehold::NAME => SetHousehold::handle(self, a),
            "set_household_app" => self.set_household_app(a),
            PlanRegistration::NAME => PlanRegistration::handle(self, a),
            PlanAppliance::NAME => PlanAppliance::handle(self, a),
            AddEntity::NAME => AddEntity::handle(self, a),
            "change_entity" => self.change_entity(a),
            EditEntity::NAME => EditEntity::handle(self, a),
            "mark_gone" => self.mark_gone(a),
            "delete_entity" => self.by_id(a, "entity", |s, by, id, o| {
                s.device.store_mut().delete_entity(by, id, o)
            }),
            MergePeople::NAME => MergePeople::handle(self, a),
            "bring_back" => self.by_id(a, "entity", |s, by, id, o| {
                s.device.store_mut().bring_back(by, id, o)
            }),
            "set_detail" => self.set_detail(a),
            "set_free_detail" => self.set_free_detail(a),
            "remove_detail" => self.remove_detail(a),
            "add_other_name" => self.add_other_name(a),
            "remove_other_name" => self.by_id(a, "row", |s, by, id, o| {
                s.device.store_mut().remove_other_name(by, id, o)
            }),
            "other_names" => self.other_names(a),
            "add_use" => self.add_use(a),
            AddUses::NAME => AddUses::handle(self, a),
            "remove_use" => self.by_id(a, "row", |s, by, id, o| {
                s.device.store_mut().remove_use(by, id, o)
            }),
            ReviewService::NAME => ReviewService::handle(self, a),
            AcknowledgeService::NAME => AcknowledgeService::handle(self, a),
            SaveService::NAME => SaveService::handle(self, a),
            RestockSupply::NAME => RestockSupply::handle(self, a),
            RemoveService::NAME => RemoveService::handle(self, a),
            "add_note" => self.add_note(a),
            "change_note" => self.change_note(a),
            "remove_note" => self.remove_note(a),
            "notes" => self.notes(a),
            EntityPageRequest::NAME => EntityPageRequest::handle(self, a),
            "home_lists" => self.home_lists(),
            "find" => self.find(a),
            "choices" => Self::choices(a),
            "detail_choices" => Self::detail_choices(a),
            DetailsFor::NAME => DetailsFor::handle(self, a),
            "label" => a.text("id").map(|id| json!({"label": labels::label(&id)})),
            ReadQuestions::NAME => ReadQuestions::handle(self, a),
            AnswerQuestion::NAME => AnswerQuestion::handle(self, a),
            "lookups" => to_json(&lookups::LOOKUPS).map(|l| json!({"lookups": l})),
            "lookup" => self.lookup(a),
            _ => return None,
        })
    }

    /// A change by this device's person to one row named by a field, with the command's token.
    fn by_id(
        &mut self,
        a: &Args,
        field: &str,
        f: impl FnOnce(
            &mut Commands,
            &RowId,
            &RowId,
            &homefellow_core::SaveOptions,
        ) -> homefellow_core::Result<homefellow_core::Done>,
    ) -> Result<Json, Failure> {
        let id = a.row(field)?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&f(self, &by, &id, &opts)?))
    }

    fn home_lists(&self) -> Result<Json, Failure> {
        let groups = self.device.store().home_lists()?;
        let mut lists = to_json(&groups)?;
        lists["guide"] = to_json(&home::AreaInventory::from(&groups).guide())?;
        Ok(json!({"lists": lists}))
    }

    fn household(&self) -> Result<Json, Failure> {
        let store = self.device.store();
        let mut household = to_json(&store.household()?)?;
        if !household.is_null() {
            let access = store.app_access()?;
            household["app_access"] = to_json(&access.app_access)?;
            household["can_manage_apps"] =
                json!(access.can_manage_apps && self.person_opt()?.is_some());
        }
        Ok(json!({"household": household}))
    }

    fn set_household_app(&mut self, a: &Args) -> Result<Json, Failure> {
        let app = a.text("app")?;
        let enabled = a.required_flag("enabled")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(
            &self
                .device
                .store_mut()
                .set_household_app(&by, &app, enabled, &opts)?,
        ))
    }

    fn change_entity(&mut self, a: &Args) -> Result<Json, Failure> {
        let id = a.row("entity")?;
        let change: EntityChange = a.typed("change")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(
            &self
                .device
                .store_mut()
                .change_entity(&by, &id, &change, &opts)?,
        ))
    }

    fn mark_gone(&mut self, a: &Args) -> Result<Json, Failure> {
        let id = a.row("entity")?;
        let on = opt_partial_date(a, "on")?;
        let why = a.opt_text("why")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&self.device.store_mut().mark_gone(
            &by,
            &id,
            on,
            why.as_deref(),
            &opts,
        )?))
    }

    fn set_detail(&mut self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        let key = a.text("key")?;
        // Typed yes/no details use the same JSON booleans as add_entity.with.details.
        // The store validates the value against this entity's kind and the detail schema.
        let value = match a.raw("value") {
            Some(Json::Bool(answer)) => Value::Bool(*answer),
            raw => args::value("value", raw.unwrap_or(&Json::Null))?,
        };
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(
            &self
                .device
                .store_mut()
                .set_detail(&by, &entity, &key, &value, &opts)?,
        ))
    }

    fn set_free_detail(&mut self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        let (name, value) = (a.text("name")?, a.text("value")?);
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&self.device.store_mut().edit_free_detail(
            &by,
            &entity,
            a.opt_text("previous_name")?.as_deref(),
            &name,
            &value,
            &opts,
        )?))
    }

    fn remove_detail(&mut self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        let key = a.text("key")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(
            &self
                .device
                .store_mut()
                .remove_detail(&by, &entity, &key, &opts)?,
        ))
    }

    fn add_other_name(&mut self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        let name = a.text("name")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(
            &self
                .device
                .store_mut()
                .add_other_name(&by, &entity, &name, &opts)?,
        ))
    }

    fn other_names(&self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        Ok(json!({"names": to_json(&self.device.store().other_names(&entity)?)?}))
    }

    fn add_use(&mut self, a: &Args) -> Result<Json, Failure> {
        // No entity: the household as a whole (the internet, the electricity).
        let entity = a.opt_row("entity")?;
        let provider = a.row("provider")?;
        let job = a.text("job")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&self.device.store_mut().add_use(
            &by,
            entity.as_ref(),
            &provider,
            &job,
            &opts,
        )?))
    }

    fn add_note(&mut self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        let on = a.date("on")?;
        let text = a.text("text")?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&self.device.store_mut().add_note_with_privacy(
            &by,
            &entity,
            on,
            &text,
            a.flag("private", false)?,
            &opts,
        )?))
    }

    fn change_note(&mut self, a: &Args) -> Result<Json, Failure> {
        let note = a.row("note")?;
        let on: Option<FullDate> = a.opt_date("on")?;
        let text = a.opt_text("text")?;
        let (by, opts) = (self.author()?, self.save_options());
        let revision = a.opt_text("revision")?;
        let edit = home::NoteChange {
            revision: revision.as_deref(),
            on,
            text: text.as_deref(),
            private: a.opt_json("private")?,
        };
        Ok(done(
            &self.device.store_mut().edit_note(&by, &note, edit, &opts)?,
        ))
    }

    fn remove_note(&mut self, a: &Args) -> Result<Json, Failure> {
        let version = a.opt_text("revision")?;
        self.by_id(a, "note", |s, by, id, o| match version.as_deref() {
            Some(r) => s.device.store_mut().remove_note_if(by, id, r, o),
            None => s.device.store_mut().remove_note(by, id, o),
        })
    }

    fn notes(&self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        Ok(json!({"notes": to_json(&self.device.store().notes(&entity)?)?}))
    }

    fn find(&self, a: &Args) -> Result<Json, Failure> {
        let query = a.text("query")?;
        let limit = if a.raw("limit").is_some() {
            a.int("limit", 1, MAX_FOUND)?
        } else {
            20
        };
        let found = self.device.store().find(&query, limit as usize)?;
        Ok(json!({"found": to_json(&found)?}))
    }

    fn choices(a: &Args) -> Result<Json, Failure> {
        let (table, column) = (a.text("table")?, a.text("column")?);
        let list = labels::choices(&table, &column).ok_or_else(|| {
            Failure::new(Code::UnknownList, format!("{table}.{column} isn't a list"))
        })?;
        Ok(json!({"choices": to_json(&list)?}))
    }

    fn detail_choices(a: &Args) -> Result<Json, Failure> {
        let entry = a.text("entry")?;
        let list = labels::detail_choices(&entry).ok_or_else(|| {
            Failure::new(
                Code::UnknownList,
                format!("{entry} isn't a detail with a list"),
            )
        })?;
        Ok(json!({"choices": to_json(&list)?}))
    }

    fn lookup(&self, a: &Args) -> Result<Json, Failure> {
        let name = a.text("name")?;
        let today = a.date("today")?;
        let given = a.raw("args").cloned().unwrap_or(Json::Null);
        let answer = self.device.lookup(&name, &given, today)?;
        Ok(json!({"answer": to_json(&answer)?, "text": answer.to_text()}))
    }
}

impl EntityPageRequest {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<home::EntityPage, Failure> {
        session
            .device
            .entity_page(&self.entity, self.today)?
            .ok_or_else(|| {
                Failure::new(
                    Code::RowNotThere,
                    format!("no entity {}", self.entity.to_text()),
                )
            })
    }
}

impl RemoveService {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<ServiceReceipt, Failure> {
        let (by, _) = session.visit_author()?;
        let opts = session.save_options();
        let store = session.device.store_mut();
        let saved = match self.revision.as_deref() {
            Some(version) => store.remove_service_if(&by, &self.service, version, &opts)?,
            None => store.remove_service(&by, &self.service, &opts)?,
        };
        Ok(ServiceReceipt {
            saved,
            edit_revision: None,
        })
    }
}

impl MergePeople {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<PeopleMerged, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        let saved = session
            .device
            .store_mut()
            .merge_people(&by, &self.from, &self.into, &opts)?;
        // Merging my own page moves this device to the surviving person.
        // Only this receipt may be shown after the old UI is torn down.
        // Read the new revision here, before sync or another command can
        // intervene. Losing the optional hint cannot undo a committed save.
        let merged_access = if by == self.from
            && saved.entry.is_some()
            && !saved.repeated
            && session.person_opt().ok().flatten() == Some(self.into)
        {
            session.access_revision().ok().flatten()
        } else {
            None
        };
        Ok(PeopleMerged {
            saved,
            merged_access,
        })
    }
}

impl EditEntity {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .edit_entity(&by, &self.entity, &self.edit, &opts)?)
    }
}

impl PlanRegistration {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<RegistrationPlan, Failure> {
        session.author()?;
        Ok(session
            .device
            .store()
            .plan_registration(self.today, self.expires)?)
    }
}

impl PlanAppliance {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<home::AppliancePlan, Failure> {
        session.author()?;
        Ok(session.device.store().plan_appliance(
            &self.entity,
            &self.with.unwrap_or_default(),
            &self.choices,
        )?)
    }
}

impl AddEntity {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session.device.store_mut().add_entity_with(
            &by,
            &self.entity,
            &self.with.unwrap_or_default(),
            &opts,
        )?)
    }
}

impl AddUses {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        if self.entities.len() > args::MAX_FOR {
            return Err(Failure::arg(format!(
                "\"entities\" holds more than {}",
                args::MAX_FOR
            )));
        }
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session.device.store_mut().add_uses(
            &by,
            &self.provider,
            &self.entities,
            &self.job,
            &opts,
        )?)
    }
}

impl DetailsFor {
    pub(crate) fn execute(self, _: &mut Commands) -> Result<DetailFields, Failure> {
        Ok(DetailFields(home::details_for(
            self.r#type,
            self.kind.as_deref(),
        )))
    }
}

impl Args<'_> {
    pub(crate) fn entity_type(&self, key: &str) -> Result<EntityType, Failure> {
        let word = self.text(key)?;
        EntityType::from_word(&word)
            .ok_or_else(|| Failure::arg(format!("{word:?} isn't a type of entity")))
    }

    pub(crate) fn question_limit(&self, key: &str) -> Result<QuestionLimit, Failure> {
        let value = if self.raw(key).is_some() {
            self.int(key, 1, MAX_QUESTIONS)?
        } else {
            3
        };
        Ok(QuestionLimit(value as usize))
    }
}

impl ReadQuestions {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<GuidedQuestions, Failure> {
        Ok(GuidedQuestions(
            session.device.store().guided_questions(self.limit.0)?,
        ))
    }
}

impl AnswerQuestion {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session.device.store_mut().answer_reviewed_question(
            &by,
            &self.question,
            &self.answer,
            self.place.as_deref(),
            self.revision.as_deref(),
            &opts,
        )?)
    }
}

impl SetHousehold {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session
            .device
            .store_mut()
            .set_household(&by, &self.change, &opts)?)
    }
}

impl SaveService {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<ServiceReceipt, Failure> {
        let (by, _) = session.visit_author()?;
        let opts = session.save_options();
        if self.track_delivery == Some(true)
            && (opts.token.is_none() || self.service.id.is_some() || self.revision.is_some())
        {
            return Err(Failure::arg("A new visit needs its original delivery ID."));
        }
        let (saved, edit_revision) = session.device.store_mut().save_service_with_revision(
            &by,
            &self.entity,
            &self.service,
            self.revision.as_deref(),
            &opts,
        )?;
        Ok(ServiceReceipt {
            saved,
            edit_revision,
        })
    }
}

impl RestockSupply {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<homefellow_core::Done, Failure> {
        let (by, opts) = (session.author()?, session.save_options());
        Ok(session.device.store_mut().restock_supply(
            &by,
            &self.entity,
            &self.detail,
            &self.item,
            &self.list,
            &opts,
        )?)
    }
}
