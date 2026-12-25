//! One household, several ways of finding the same record. Decide membership
//! and prompts from a single visible Home read, without querying another copy
//! or looking at details the reader could not see. Review choices stay local.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::{EntitySummary, HomeLists};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Area {
    Kitchen,
    Systems,
    Vehicles,
    Care,
    Pets,
    Insurance,
    Services,
    Bills,
}

impl Area {
    const ALL: [Self; 8] = [
        Self::Kitchen,
        Self::Systems,
        Self::Vehicles,
        Self::Care,
        Self::Pets,
        Self::Insurance,
        Self::Services,
        Self::Bills,
    ];
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Suggest {
    People,
    Children,
    Animals,
    Grooming,
    Motor,
    Household,
    Coverage,
}

#[derive(Deserialize)]
struct JobRule {
    id: String,
    area: Area,
    suggest: Suggest,
}

#[derive(Deserialize)]
struct Room {
    kind: String,
    area: Area,
    r#match: String,
    bookmark: Area,
}

#[derive(Deserialize)]
struct Rules {
    equipment: BTreeMap<Area, Vec<String>>,
    room: Room,
    filters: Vec<String>,
    vehicles: Vec<String>,
    motor: Vec<String>,
    grooming: Vec<String>,
    providers: Vec<JobRule>,
    coverage: BTreeMap<String, String>,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../assets/lists/household.json"))
        .expect("checked Household catalog")
});

#[derive(Default, Debug, Deserialize)]
struct Focus {
    id: String,
}

#[derive(Default, Debug, Deserialize)]
struct Link {
    job: Option<String>,
    other: Option<String>,
}

#[derive(Default, Debug, Deserialize)]
struct Record {
    id: String,
    kind: Option<String>,
    location: Option<String>,
    provider_focus: Option<Focus>,
    jobs: Option<Vec<Link>>,
}

impl Record {
    fn kind(&self) -> &str {
        self.kind.as_deref().unwrap_or_default()
    }

    fn is_one_of(&self, kinds: &[String]) -> bool {
        self.kind.as_ref().is_some_and(|kind| kinds.contains(kind))
    }
}

impl From<&EntitySummary> for Record {
    fn from(row: &EntitySummary) -> Self {
        Self {
            id: row.id.to_text(),
            kind: row.kind.clone(),
            location: row.location.clone(),
            provider_focus: row
                .provider_focus
                .as_ref()
                .map(|f| Focus { id: f.id.clone() }),
            jobs: Some(
                row.jobs
                    .iter()
                    .map(|j| Link {
                        job: j.job.clone(),
                        other: j.other.as_ref().map(|id| id.to_text()),
                    })
                    .collect(),
            ),
        }
    }
}

/// Just the facts needed for an area. Also accepts an in-memory draft with
/// opaque local IDs. No addresses, free text, phone numbers or policy numbers.
#[derive(Debug, Deserialize)]
pub struct AreaInventory {
    people: Vec<Record>,
    animals: Vec<Record>,
    vehicles: Vec<Record>,
    appliances: Vec<Record>,
    providers: Vec<Record>,
    vehicles_list: String,
}

impl From<&HomeLists> for AreaInventory {
    fn from(lists: &HomeLists) -> Self {
        let records = |rows: &[EntitySummary]| rows.iter().map(Record::from).collect();
        Self {
            people: records(&lists.people),
            animals: records(&lists.animals),
            vehicles: records(&lists.vehicles),
            appliances: records(&lists.appliances),
            providers: records(&lists.providers),
            vehicles_list: lists.vehicles_list.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Prompt {
    Appliance {
        kind: String,
    },
    Vehicle {
        kind: String,
    },
    Coverage {
        kind: String,
    },
    Provider {
        kind: String,
        subject: Option<String>,
    },
}

#[derive(Debug, Default, Serialize)]
struct Panel {
    visible: bool,
    rows: Vec<String>,
    suggestions: Vec<Prompt>,
}

/// Per-area row IDs in display order, unreviewed candidates and links to the
/// filter editor. A bookmark is scoped to its area unless this says otherwise.
#[derive(Debug, Serialize)]
pub struct AreaGuide {
    areas: BTreeMap<Area, Panel>,
    bookmark_areas: BTreeMap<String, Area>,
    filter_units: Vec<String>,
}

impl AreaInventory {
    /// Preserve group order and explicit links. A row with two jobs in a
    /// single area appears there once. Different records can share a name.
    pub fn guide(&self) -> AreaGuide {
        let mut guide = AreaGuide::new();
        let mut links = Providers::default();
        self.place_items(&mut guide);
        self.place_providers(&mut guide, &mut links);
        self.suggest_items(&mut guide);
        self.suggest_providers(&mut guide, links);
        // A live read is unique by row ID. Unsaved copies may contain
        // an item twice while moving it. Preserve the first occurrence.
        for panel in guide.areas.values_mut() {
            let mut seen = BTreeSet::new();
            panel.rows.retain(|id| seen.insert(id.clone()));
        }
        let mut seen = BTreeSet::new();
        guide.filter_units.retain(|id| seen.insert(id.clone()));
        guide
    }

    fn place_items(&self, guide: &mut AreaGuide) {
        let rules = &*RULES;
        for row in &self.vehicles {
            guide.place(Area::Vehicles, row);
        }
        for row in &self.animals {
            guide.place(Area::Pets, row);
        }
        for row in &self.appliances {
            let base = rules
                .equipment
                .iter()
                .find_map(|(a, kinds)| row.is_one_of(kinds).then_some(*a))
                .unwrap_or(Area::Systems);
            guide.place(base, row);
            if row.kind() == rules.room.kind {
                guide
                    .bookmark_areas
                    .insert(row.id.clone(), rules.room.bookmark);
                if base != rules.room.area
                    && row
                        .location
                        .as_ref()
                        .is_some_and(|room| room.trim().eq_ignore_ascii_case(&rules.room.r#match))
                {
                    guide.place(rules.room.area, row);
                }
            }
            if row.is_one_of(&rules.filters) {
                guide.filter_units.push(row.id.clone());
            }
        }
    }

    fn place_providers<'a>(&'a self, guide: &mut AreaGuide, links: &mut Providers<'a>) {
        let rules = &*RULES;
        let job_area = |job: &str| {
            rules
                .providers
                .iter()
                .find(|p| p.id == job)
                .map_or(Area::Services, |p| p.area)
        };
        for row in &self.providers {
            let main = row.kind();
            links.roles.insert(main);
            let mut places = BTreeSet::from([job_area(main)]);
            for link in row.jobs.iter().flatten() {
                let job = link.job.as_deref().unwrap_or(main);
                links.roles.insert(job);
                places.insert(job_area(job));
                if let Some(subject) = &link.other {
                    links.linked.insert((job, subject.as_str()));
                }
            }
            if job_area(main) == Area::Insurance {
                if let Some(focus) = &row.provider_focus {
                    links.policies.insert(focus.id.as_str());
                }
            }
            for area in places {
                guide.place(area, row);
            }
        }
    }

    fn suggest_items(&self, guide: &mut AreaGuide) {
        let rules = &*RULES;
        let equipment: BTreeSet<_> = self.appliances.iter().map(Record::kind).collect();
        for (area, panel) in &mut guide.areas {
            panel.visible = match area {
                Area::Pets => !panel.rows.is_empty(),
                Area::Vehicles => self.vehicles_list != "none" || !panel.rows.is_empty(),
                _ => true,
            };
            if let Some(kinds) = rules.equipment.get(area) {
                for kind in kinds {
                    if !equipment.contains(kind.as_str()) {
                        panel
                            .suggestions
                            .push(Prompt::Appliance { kind: kind.clone() });
                    }
                }
            }
            if *area == Area::Vehicles && self.vehicles_list == "unknown" {
                for kind in &rules.vehicles {
                    if !self.vehicles.iter().any(|row| row.kind() == kind) {
                        panel
                            .suggestions
                            .push(Prompt::Vehicle { kind: kind.clone() });
                    }
                }
            }
        }
    }

    fn suggest_providers(&self, guide: &mut AreaGuide, links: Providers<'_>) {
        let rules = &*RULES;
        let motors: Vec<_> = self
            .vehicles
            .iter()
            .filter(|v| v.is_one_of(&rules.motor))
            .collect();
        for rule in &rules.providers {
            let prompts = &mut guide.areas.get_mut(&rule.area).unwrap().suggestions;
            let job = rule.id.as_str();
            let mut suggest = |row: &Record| {
                if !links.linked.contains(&(job, row.id.as_str())) {
                    prompts.push(Prompt::Provider {
                        kind: job.to_owned(),
                        subject: Some(row.id.clone()),
                    });
                }
            };
            match rule.suggest {
                Suggest::People if !self.people.is_empty() => self.people.iter().for_each(suggest),
                Suggest::Children => self
                    .people
                    .iter()
                    .filter(|p| p.kind() == "child")
                    .for_each(suggest),
                Suggest::Animals => self.animals.iter().for_each(suggest),
                Suggest::Grooming => self
                    .animals
                    .iter()
                    .filter(|p| p.is_one_of(&rules.grooming))
                    .for_each(suggest),
                Suggest::Motor => motors.iter().for_each(|row| suggest(row)),
                Suggest::Household | Suggest::People => {
                    if !links.roles.contains(job) {
                        prompts.push(Prompt::Provider {
                            kind: job.to_owned(),
                            subject: None,
                        });
                    }
                }
                Suggest::Coverage => {
                    for choice in crate::labels::detail_choices("coverage_type").unwrap_or_default()
                    {
                        let kind = choice.id;
                        if kind == "other" || links.policies.contains(kind.as_str()) {
                            continue;
                        }
                        match rules.coverage.get(&kind).map(String::as_str) {
                            Some("motor") if motors.is_empty() => continue,
                            Some("pets") if self.animals.is_empty() => continue,
                            _ => prompts.push(Prompt::Coverage { kind }),
                        }
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct Providers<'a> {
    roles: BTreeSet<&'a str>,
    linked: BTreeSet<(&'a str, &'a str)>,
    policies: BTreeSet<&'a str>,
}

impl AreaGuide {
    fn new() -> Self {
        Self {
            areas: Area::ALL
                .into_iter()
                .map(|area| (area, Panel::default()))
                .collect(),
            bookmark_areas: BTreeMap::new(),
            filter_units: Vec::new(),
        }
    }

    fn place(&mut self, area: Area, row: &Record) {
        self.areas.get_mut(&area).unwrap().rows.push(row.id.clone());
    }
}

#[cfg(test)]
mod tests;
