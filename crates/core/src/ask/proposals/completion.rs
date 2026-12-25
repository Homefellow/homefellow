//! A task tick and a child's star award can share a title. Resolve the same
//! structured request at review and at save, for the day shown on the card.
use super::{
    field, friendly_date, fuzzy_match_score, matching_entity, parse_loose_date, str_arg,
    unique_match, ActionProposal, ProposalDomain, ProposalStatus,
};
use crate::apps::App;
use crate::edits::{Done, Refusal};
use crate::error::{CoreError, Result};
use crate::home::EntityType;
use crate::save::{SaveOptions, Who};
use crate::store::Store;
use homefellow_protocol::{FullDate, RowId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

type Choice<T> = std::result::Result<T, String>;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Either,
    Todo,
    Chore,
}

#[derive(Serialize, Deserialize)]
struct Request {
    title: String,
    person: Option<String>,
    kind: Kind,
    on: FullDate,
}

enum Target {
    Task(RowId, Option<RowId>),
    Chore(RowId, RowId),
}

impl Request {
    fn parse(args: &Json, title: String, today: FullDate) -> Choice<Self> {
        let chore = str_arg(args, &["repeats"]).is_some_and(|r| r.eq_ignore_ascii_case("chore"));
        let kind = match args.get("kind") {
            None if chore => Kind::Chore,
            None => Kind::Either,
            Some(Json::String(k)) if k.trim().eq_ignore_ascii_case("todo") && !chore => Kind::Todo,
            Some(Json::String(k)) if k.trim().eq_ignore_ascii_case("chore") => Kind::Chore,
            _ => return Err("specify one kind, todo or chore".into()),
        };
        let mut person: Option<String> = None;
        for key in ["who", "done_by", "child", "for"] {
            if args[key].is_null() {
                continue;
            }
            let Some(value) = args[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.contains([',', ';', '\n']))
            else {
                return Err("give one person who completed it".into());
            };
            if person
                .as_ref()
                .is_some_and(|n| !n.eq_ignore_ascii_case(value))
            {
                return Err("give one person who completed it".into());
            }
            person = Some(value.into());
        }
        let on = match str_arg(args, &["on", "date"]) {
            None => today,
            Some(s) => parse_loose_date(&s, today).ok_or("give a valid completion date")?,
        };
        Ok(Self {
            title,
            person,
            kind,
            on,
        })
    }

    fn resolve(&self, store: &Store, id: String) -> Result<Choice<(ActionProposal, Target)>> {
        let person = match &self.person {
            None => None,
            Some(name) => {
                let Some(p) = matching_entity(store, name)?
                    .filter(|p| !p.gone && p.entity_type == EntityType::Person)
                else {
                    return Ok(Err("specify one active person who completed it".into()));
                };
                Some(p)
            }
        };
        let query = &self.title;
        let floor = if self.kind == Kind::Either { 70 } else { 1 };
        let tasks = if self.kind == Kind::Chore {
            vec![]
        } else {
            store
                .todo_facts()?
                .into_values()
                .filter(|t| t.open && !t.about_gone && fuzzy_match_score(query, &t.title) >= floor)
                .collect::<Vec<_>>()
        };
        let day = if self.kind == Kind::Todo || store.app_switched_off(App::Chores.key())? {
            None
        } else {
            Some(store.chores_on(self.on)?)
        };
        let chores = day
            .iter()
            .flat_map(|d| &d.children)
            .filter(|c| person.as_ref().is_none_or(|p| p.id == c.child))
            .flat_map(|c| c.chores.iter().map(move |ch| (c, ch)))
            .filter(|(_, ch)| ch.done.is_none() && fuzzy_match_score(query, &ch.title) >= floor)
            .collect::<Vec<_>>();
        if !tasks.is_empty() && !chores.is_empty() {
            return Ok(Err(
                "both a to-do and a chore match. Ask which one, then supply kind todo or chore"
                    .into(),
            ));
        }
        let (label, title, details, mut payload, target) = if !chores.is_empty() {
            let Some((c, ch)) = unique_match(chores, query, |(_, ch)| &ch.title) else {
                return Ok(Err("specify one chore and child".into()));
            };
            (
                "Tick chore",
                ch.title.clone(),
                vec![
                    field("Child", &c.name),
                    field("Date", friendly_date(self.on)),
                    field("Stars", format!("+{}", ch.stars)),
                ],
                json!({"kind":"chore","chore_id":ch.chore,"child_id":c.child,"child_name":c.name,
                    "title":ch.title,"stars":ch.stars,"edit_revision":ch.edit_revision}),
                Target::Chore(ch.chore.clone(), c.child.clone()),
            )
        } else {
            let Some(td) = unique_match(tasks, query, |t| &t.title) else {
                return Ok(Err(
                    "need one open to-do or unticked chore. Check todos first".into(),
                ));
            };
            let mut details = vec![field("Completed on", friendly_date(self.on))];
            if let Some(p) = &person {
                details.push(field("By", &p.name));
            }
            let done_by = person.map(|p| p.id);
            (
                "Mark done",
                td.title.clone(),
                details,
                json!({"kind":"todo","title":td.title,"todo_id":td.id,
                "done_by_id":done_by,"edit_revision":store.row_revision("todo",&td.id)?}),
                Target::Task(td.id, done_by),
            )
        };
        payload["on"] = json!(self.on);
        payload["completion"] = json!(self);
        Ok(Ok((
            ActionProposal {
                id,
                domain: ProposalDomain::Todo,
                op: "complete".into(),
                is_additive: false,
                confirm_label: label.into(),
                title,
                details,
                payload,
                status: ProposalStatus::Pending,
            },
            target,
        )))
    }
}

pub(super) fn propose(
    store: &Store,
    args: &Json,
    today: FullDate,
    id: String,
    title: String,
) -> Result<Choice<ActionProposal>> {
    let request = match Request::parse(args, title, today) {
        Ok(r) => r,
        Err(message) => return Ok(Err(message)),
    };
    Ok(request.resolve(store, id)?.map(|(card, _)| card))
}

pub(super) fn save(
    store: &mut Store,
    who: &Who,
    card: &ActionProposal,
    opts: &SaveOptions,
) -> Result<Done> {
    let changed = || CoreError::Refused(Refusal::RecordChanged);
    if let Some(saved) = store.repeated(opts)? {
        let id = saved.ids.first().cloned().ok_or_else(changed)?;
        return Ok(Done::from_saved(id, &saved));
    }
    let request: Request =
        serde_json::from_value(card.payload["completion"].clone()).map_err(|_| changed())?;
    let (fresh, target) = request
        .resolve(store, card.id.clone())?
        .map_err(|_| changed())?;
    if fresh.payload != card.payload || fresh.details != card.details {
        return Err(changed());
    }
    match target {
        Target::Task(todo, person) => store.tick(
            who.by.as_ref().ok_or_else(changed)?,
            &todo,
            request.on,
            person.as_ref(),
            opts,
        ),
        Target::Chore(chore, child) => store.tick_chore(who, &chore, &child, request.on, opts),
    }
}
