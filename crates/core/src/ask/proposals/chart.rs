//! Resolve only structured tool arguments against the chore chart. Resolve
//! them again at confirmation, including the exact child and count at stake.
use super::{
    field, parse_loose_date, split_list_arg, str_arg, unique_match, ActionProposal, ProposalDomain,
    ProposalStatus,
};
use crate::chores::{
    ChildChores, ChoresDay, Goal, NewChore, NewReward, EVERY_DAY, MAX_CHILDREN, MAX_CHORE_STARS,
};
use crate::edits::{Done, Refusal};
use crate::error::{CoreError, Result};
use crate::limits::Role;
use crate::save::{SaveOptions, Who};
use crate::store::Store;
use homefellow_protocol::{FullDate, RowId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

type Choice<T> = std::result::Result<T, String>;

#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Request {
    Assign {
        names: Vec<String>,
        stars: i64,
    },
    Set {
        name: Option<String>,
        stars: i64,
    },
    Give {
        name: Option<String>,
        subject: String,
    },
}

enum Change {
    Assign(NewChore),
    Set(NewReward),
    Give(RowId),
}

fn child<'a>(day: &'a ChoresDay, name: &str) -> Choice<&'a ChildChores> {
    unique_match(&day.children, name, |c| &c.name)
        .ok_or_else(|| format!("need one child called {name:?} on the chore chart"))
}

fn recipient<'a>(day: &'a ChoresDay, name: Option<&str>) -> Choice<Option<&'a ChildChores>> {
    match name {
        None => Ok(None),
        Some(w) if w.eq_ignore_ascii_case("family") || w.eq_ignore_ascii_case("household") => {
            Ok(None)
        }
        Some(w) => child(day, w).map(Some),
    }
}

fn reward<'a>(
    day: &'a ChoresDay,
    name: Option<&str>,
    subject: &str,
) -> Choice<(&'a str, &'a Goal)> {
    let target = recipient(day, name)?;
    let family = day.family.iter().map(|g| ("Family", g));
    let own = day
        .children
        .iter()
        .filter_map(|c| Some((c.name.as_str(), c.goal.as_ref()?)));
    let candidates = family
        .chain(own)
        .filter(|(_, g)| name.is_none() || g.child.as_ref() == target.map(|c| &c.child));
    unique_match(candidates, subject, |(_, g)| &g.title).ok_or_else(|| {
        format!("need one active reward matching {subject:?}; specify the child or family")
    })
}

fn stars(args: &Json, default: i64, limit: i64) -> Choice<i64> {
    if args["stars"].is_null() {
        return Ok(default);
    }
    str_arg(args, &["stars"])
        .and_then(|s| s.parse().ok())
        .filter(|n| (1..=limit).contains(n))
        .ok_or_else(|| format!("give a star count from 1 to {limit}"))
}

impl Request {
    fn from_args(args: &Json, op: &str, title: &str, role: Role) -> Choice<Self> {
        let assigning = matches!(op, "add" | "create" | "add_chore" | "create_chore");
        let mut name = None;
        if !assigning {
            for key in ["who", "for", "child"] {
                if args[key].is_null() {
                    continue;
                }
                let Some(value) = args[key]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.contains([',', ';', '\n']))
                else {
                    return Err("specify one child or family".into());
                };
                if name.as_deref().is_some_and(|n| n != value) {
                    return Err("specify one child or family".into());
                }
                name = Some(value.to_owned());
            }
        }
        if role != Role::GrownUp {
            return Err("only a grown-up can set chores or manage rewards".into());
        }
        match op {
            "add" | "create" | "add_chore" | "create_chore" => {
                let names = ["who", "for", "children", "about"]
                    .into_iter()
                    .find(|key| !args[*key].is_null())
                    .map(|key| match &args[key] {
                        Json::Array(arr)
                            if arr
                                .iter()
                                .any(|n| n.as_str().is_none_or(|s| s.trim().is_empty())) =>
                        {
                            vec![]
                        }
                        _ => split_list_arg(args, &[key]),
                    })
                    .unwrap_or_default();
                if names.is_empty() || names.len() > MAX_CHILDREN {
                    return Err("say which children the chore is for (in who)".into());
                }
                Ok(Self::Assign {
                    names,
                    stars: stars(args, 1, MAX_CHORE_STARS)?,
                })
            }
            "add_reward" | "set_reward" => Ok(Self::Set {
                name,
                stars: stars(args, 10, 100)?,
            }),
            "give_reward" | "redeem_reward" => Ok(Self::Give {
                name,
                subject: title.into(),
            }),
            _ => Err("use add_chore or complete for a chore".into()),
        }
    }

    fn resolve(
        &self,
        day: &ChoresDay,
        title: &str,
        id: String,
    ) -> Choice<(ActionProposal, Change)> {
        let mut details = vec![];
        let mut additive = false;
        let mut headline = title.to_owned();
        let (op, label, mut payload, change) = match self {
            Self::Assign { names, stars } => {
                let mut kids = Vec::new();
                let mut labels = Vec::new();
                for name in names {
                    let c = child(day, name)?;
                    if !kids.contains(&c.child) {
                        kids.push(c.child.clone());
                        labels.push(c.name.as_str());
                    }
                }
                details.push(field("For", labels.join(", ")));
                details.push(field(
                    "Stars",
                    format!("{stars} star{}", if *stars == 1 { "" } else { "s" }),
                ));
                details.push(field("Days", "Every day"));
                additive = true;
                (
                    "add",
                    "Add chore",
                    json!({
                        "kind":"chore", "title":title, "stars":stars, "days":EVERY_DAY,
                        "for_whom":kids, "child_names":labels,
                    }),
                    Change::Assign(NewChore {
                        title: title.into(),
                        stars: *stars,
                        icon: None,
                        days: EVERY_DAY,
                        for_whom: kids,
                    }),
                )
            }
            Self::Set { name, stars } => {
                let child = recipient(day, name.as_deref())?;
                let label = child.map_or("Family", |c| c.name.as_str());
                let previous = match child {
                    Some(c) => c.goal.as_ref(),
                    None => day.family.as_ref(),
                };
                let child_id = child.map(|c| c.child.clone());
                details.push(field("For", label));
                details.push(field("Goal", format!("{stars} stars")));
                if let Some(old) = previous {
                    details.push(field("Replaces", old.title.clone()));
                }
                additive = previous.is_none();
                (
                    "add_reward",
                    "Set reward",
                    json!({
                        "kind":"reward","title":title,"stars":stars,"child_id":child_id,
                        "child_name":child.map(|c| &c.name),"previous":previous.map(|g| (&g.reward, &g.title, g.stars)),
                    }),
                    Change::Set(NewReward {
                        title: title.into(),
                        icon: None,
                        stars: *stars,
                        child: child_id,
                    }),
                )
            }
            Self::Give { name, subject } => {
                let (label, g) = reward(day, name.as_deref(), subject)?;
                headline = g.title.clone();
                details.push(field("For", label));
                details.push(field("Stars", format!("{}/{} stars", g.have, g.stars)));
                details.push(field("Action", "Mark reward given & reset star count"));
                (
                    "give_reward",
                    "Give reward",
                    json!({
                        "kind":"reward","reward_id":g.reward,"title":g.title,"for":label,
                        "child_id":g.child,"stars":g.stars,"have":g.have,"edit_revision":g.edit_revision,
                    }),
                    Change::Give(g.reward.clone()),
                )
            }
        };
        payload["on"] = json!(day.on);
        payload["selection"] = json!(self);
        Ok((
            ActionProposal {
                id,
                domain: ProposalDomain::Todo,
                op: op.into(),
                title: headline,
                details,
                is_additive: additive,
                confirm_label: label.into(),
                status: ProposalStatus::Pending,
                payload,
            },
            change,
        ))
    }
}

pub(super) fn propose(
    store: &Store,
    args: &Json,
    today: FullDate,
    id: String,
    op: &str,
    title: &str,
) -> Result<Choice<ActionProposal>> {
    let on = match str_arg(args, &["on", "date"]) {
        Some(s) => match parse_loose_date(&s, today) {
            Some(on) => on,
            None => return Ok(Err("give a valid day for the chore chart".into())),
        },
        None => today,
    };
    let day = store.chores_on(on)?;
    let request = Request::from_args(args, op, title, store.role()?);
    Ok(request.and_then(|r| r.resolve(&day, title, id).map(|(card, _)| card)))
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
    let on: FullDate = serde_json::from_value(card.payload["on"].clone()).map_err(|_| changed())?;
    let request: Request =
        serde_json::from_value(card.payload["selection"].clone()).map_err(|_| changed())?;
    let (fresh, change) = request
        .resolve(&store.chores_on(on)?, &card.title, card.id.clone())
        .map_err(|_| changed())?;
    if fresh.op != card.op || fresh.payload != card.payload {
        return Err(changed());
    }
    match change {
        Change::Assign(new) => store.add_chore(who, &new, opts),
        Change::Set(new) => store.add_reward(who, &new, opts),
        Change::Give(reward) => store.give_reward(who, &reward, on, opts),
    }
}
