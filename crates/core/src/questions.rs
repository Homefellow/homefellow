//! The guided questions (docs/flows.md section 3): a short list of fixed questions that fill in the home with no
//! model. Each says what its answer sets (through the home's typed functions), when it opens (a vet once there's
//! an animal), and when it's settled already (the list is complete, a vet is there). The words are in
//! `questions.txt`, one file the owner can read and change; what each question does is here.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use homefellow_protocol::{Kind, RowId, Value};

use crate::edits::{refuse, short_text, Done, Refusal};
use crate::error::Result;
use crate::home::{row_id_of, EntityType, MAX_PER_SAVE};
use crate::save::{SaveOptions, Write};
use crate::search::search_words;
use crate::store::Store;

/// Who a provider found by a question looks after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whom {
    /// The household as a whole.
    Household,
    /// Each entity of this type that's there.
    Each(EntityType),
    /// Each person whose role is child.
    Children,
}

/// What a question asks for, and what its answer sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    /// "Any pets?": none (the household's list for the type is `none`), or their names (each added, the
    /// list `complete`).
    NoneOrNames {
        /// The entity type.
        entity_type: EntityType,
        /// The household's column saying whether the list is complete.
        list: &'static str,
    },
    /// "Who's Biscuit's vet?": a provider, found or added, doing this job for whom.
    Provider {
        /// Its job, a word of `provider.does`.
        does: &'static str,
        /// Who it does it for.
        whom: Whom,
    },
}

/// One guided question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Question {
    /// Its id, which never changes, and names its words in `questions.txt`.
    pub id: &'static str,
    /// What it asks for and sets.
    pub asks: Asks,
}

/// The questions, in the order they're offered.
pub const QUESTIONS: &[Question] = &[
    Question {
        id: "pets",
        asks: Asks::NoneOrNames {
            entity_type: EntityType::Animal,
            list: "animals_list",
        },
    },
    Question {
        id: "vehicles",
        asks: Asks::NoneOrNames {
            entity_type: EntityType::Vehicle,
            list: "vehicles_list",
        },
    },
    Question {
        id: "vet",
        asks: Asks::Provider {
            does: "vet",
            whom: Whom::Each(EntityType::Animal),
        },
    },
    Question {
        id: "groomer",
        asks: Asks::Provider {
            does: "groomer",
            whom: Whom::Each(EntityType::Animal),
        },
    },
    Question {
        id: "kids_dentist",
        asks: Asks::Provider {
            does: "dentist",
            whom: Whom::Children,
        },
    },
    Question {
        id: "pediatrician",
        asks: Asks::Provider {
            does: "doctor",
            whom: Whom::Children,
        },
    },
    Question {
        id: "school",
        asks: Asks::Provider {
            does: "school",
            whom: Whom::Children,
        },
    },
    Question {
        id: "internet",
        asks: Asks::Provider {
            does: "internet",
            whom: Whom::Household,
        },
    },
    Question {
        id: "landscaping",
        asks: Asks::Provider {
            does: "landscaping",
            whom: Whom::Household,
        },
    },
    Question {
        id: "electricity",
        asks: Asks::Provider {
            does: "electricity",
            whom: Whom::Household,
        },
    },
    Question {
        id: "cleaning",
        asks: Asks::Provider {
            does: "cleaning",
            whom: Whom::Household,
        },
    },
    Question {
        id: "car_insurer",
        asks: Asks::Provider {
            does: "insurer",
            whom: Whom::Each(EntityType::Vehicle),
        },
    },
    Question {
        id: "mechanic",
        asks: Asks::Provider {
            does: "mechanic",
            whom: Whom::Each(EntityType::Vehicle),
        },
    },
];

const WORDS: &str = include_str!("questions.txt");

/// A question's words: `ask`, and `no` and `hint` where it has them.
pub type Words = BTreeMap<String, String>;

/// Every question's words from `questions.txt`, by id.
pub fn words() -> &'static BTreeMap<String, Words> {
    static PARSED: OnceLock<BTreeMap<String, Words>> = OnceLock::new();
    PARSED.get_or_init(|| parse_words(WORDS))
}

fn parse_words(text: &str) -> BTreeMap<String, Words> {
    let mut out: BTreeMap<String, Words> = BTreeMap::new();
    let mut at: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(id) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            at = Some(id.trim().to_owned());
            out.entry(id.trim().to_owned()).or_default();
        } else if let (Some(id), Some((k, v))) = (&at, line.split_once('=')) {
            out.entry(id.clone())
                .or_default()
                .insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    out
}

/// Someone or something a provider question could be for, when the answer must say which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WhomChoice {
    /// The entity.
    pub id: RowId,
    /// Its name.
    pub name: String,
}

/// What the alternative to an affirmative answer means on the current card.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuidedNo {
    /// The household has none.
    None,
    /// The existing list includes everyone.
    CompleteList,
    /// No claim about the household. Put the card away on this device.
    Dismiss,
}

/// A question to put now, with its words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToAsk {
    /// Its id, to answer it by.
    pub id: &'static str,
    /// The question, with the names of those it's about ("Who's Biscuit's vet?").
    pub ask: String,
    /// What the answer is: `none_or_names` or `provider`.
    pub answer: &'static str,
    /// The button for "none": "No pets", "No vet".
    pub no: Option<String>,
    /// A line under the answer box, or its placeholder.
    pub hint: Option<String>,
    /// When several subjects exist, only the ones still missing this provider are offered (`for_whom`).
    pub choices: Vec<WhomChoice>,
    /// Job of a provider to offer, in the vocabulary of provider.does.
    pub job: Option<&'static str>,
    /// All eligible targets including a sole implicit one. Empty for a household provider.
    pub subjects: Vec<WhomChoice>,
    /// What pressing the alternative on this card means.
    pub no_action: GuidedNo,
    /// The targets reviewed in this question, to send back unchanged.
    pub revision: String,
}

/// An answer to a guided question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case", deny_unknown_fields)]
pub enum GuidedAnswer {
    /// "No pets", "We don't have one": said once, for the household.
    None,
    /// No more names to add to the reviewed list.
    CompleteList,
    /// "Don't ask again", without an answer.
    Skip,
    /// Their names.
    Names {
        /// One name each.
        names: Vec<String>,
    },
    /// A provider: one already there, or a name to find or add.
    Provider {
        /// One already there.
        #[serde(default)]
        existing: Option<RowId>,
        /// A name to find among the providers, or to add.
        #[serde(default)]
        name: Option<String>,
        /// Which of the question's choices it's for; empty is all of them, or, for pets when there are several,
        /// none yet (the question then stays, to ask which).
        #[serde(default)]
        for_whom: Vec<RowId>,
    },
}

impl ToAsk {
    fn accepts(&self, answer: &GuidedAnswer) -> bool {
        match answer {
            GuidedAnswer::Provider { for_whom, .. } => {
                (self.choices.is_empty() || !for_whom.is_empty())
                    && for_whom
                        .iter()
                        .all(|id| self.subjects.iter().any(|s| &s.id == id))
            }
            GuidedAnswer::None => self.no_action == GuidedNo::None,
            GuidedAnswer::CompleteList => self.no_action == GuidedNo::CompleteList,
            GuidedAnswer::Names { .. } | GuidedAnswer::Skip => true,
        }
    }
}

/// A name can now identify someone else, especially after Undo. Use the
/// provider in the original link even for a provider that already existed.
fn answer_receipt(q: &Question, answer: &GuidedAnswer, saved: &crate::save::Saved) -> Done {
    let id = match answer {
        GuidedAnswer::Provider { existing, .. } => saved
            .entry
            .as_ref()
            .and_then(|entry| {
                entry
                    .changes
                    .iter()
                    .find_map(|change| match change.line.table() {
                        "uses" if change.line.column().to_text() == "provider" => {
                            row_id_of(&change.value)
                        }
                        "provider" => Some(change.line.row().clone()),
                        _ => None,
                    })
            })
            .or_else(|| existing.clone())
            .unwrap_or(RowId::HOUSEHOLD),
        GuidedAnswer::Names { .. } => saved.ids.first().cloned().unwrap_or(RowId::HOUSEHOLD),
        GuidedAnswer::None | GuidedAnswer::Skip => answer_id(q.id),
        GuidedAnswer::CompleteList => RowId::HOUSEHOLD,
    };
    Done::from_saved(id, saved)
}

/// A question by id.
pub fn question(id: &str) -> Option<&'static Question> {
    QUESTIONS.iter().find(|q| q.id == id)
}

/// The `guided_answer` row of a question: made from the question's id (formats section 2's rule).
pub fn answer_id(question: &str) -> RowId {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"guided_answer");
    h.update([0x1f]);
    h.update(question.as_bytes());
    let digest = h.finalize();
    // 32 hex characters always parse as a row id.
    RowId::parse(&hex::encode(&digest[..16])).unwrap_or(RowId::HOUSEHOLD)
}

impl Store {
    /// The entities of a type that are there and not gone, by id.
    fn live_of_type(&self, t: EntityType) -> Result<Vec<RowId>> {
        let rows = self.query_rows(
            r#"SELECT "id" FROM "entity" WHERE "type" = ?1 AND "gone" IS NOT 1 ORDER BY "id""#,
            &[Value::text(t.as_str())],
        )?;
        Ok(rows
            .iter()
            .filter_map(|r| r.first().and_then(row_id_of))
            .collect())
    }

    fn children(&self) -> Result<Vec<RowId>> {
        let rows = self.query_rows(
            r#"SELECT e."id" FROM "entity" e JOIN "person" p ON p."entity" = e."id" WHERE p."role" = 'child' AND e."gone" IS NOT 1 ORDER BY e."id""#,
            &[],
        )?;
        Ok(rows
            .iter()
            .filter_map(|r| r.first().and_then(row_id_of))
            .collect())
    }

    /// Who a provider question is about; empty means the question doesn't open yet.
    fn whom(&self, whom: Whom) -> Result<Vec<Option<RowId>>> {
        Ok(match whom {
            Whom::Household => vec![None],
            Whom::Each(t) => self.live_of_type(t)?.into_iter().map(Some).collect(),
            Whom::Children => self.children()?.into_iter().map(Some).collect(),
        })
    }

    /// Narrow the question and its implicit answer together. Otherwise answering
    /// for the second child can silently add a new dentist to the first child too.
    fn remaining_subjects(
        &self,
        does: &str,
        whom: Whom,
        candidates: &[Option<RowId>],
    ) -> Result<Vec<Option<RowId>>> {
        let served = self.query_rows(
            r#"SELECT u."entity" FROM "uses" u JOIN "entity" e ON e."id" = u."provider"
               WHERE u."for" = ?1 AND u."gone" IS NOT 1 AND e."gone" IS NOT 1"#,
            &[Value::text(does)],
        )?;
        let served: std::collections::BTreeSet<_> = served
            .iter()
            .map(|r| r.first().and_then(row_id_of))
            .collect();
        // Keep name-only records eligible until their kind is known.
        let ineligible = match (whom, does) {
            (Whom::Each(EntityType::Animal), "groomer") => {
                Some(r#"SELECT "entity" FROM "animal" WHERE "kind" NOT IN ('dog','cat')"#)
            }
            (Whom::Each(EntityType::Vehicle), "mechanic" | "insurer") => {
                Some(r#"SELECT "entity" FROM "vehicle" WHERE "kind" NOT IN ('car','motorcycle')"#)
            }
            _ => None,
        };
        let mut excluded = served;
        if let Some(sql) = ineligible {
            excluded.extend(
                self.query_rows(sql, &[])?
                    .iter()
                    .filter_map(|r| r.first().and_then(row_id_of))
                    .map(Some),
            );
        }
        Ok(candidates
            .iter()
            .filter(|id| !excluded.contains(*id))
            .cloned()
            .collect())
    }

    /// The household's answer to a question kept in `guided_answer` (none, or skipped for good), if it stands.
    pub fn guided_answer(&self, q: &str) -> Result<Option<String>> {
        Ok(self
            .row("guided_answer", &answer_id(q))?
            .filter(|r| !crate::home::is_gone(r))
            .and_then(|r| crate::home::text_of(r.get("answer"))))
    }

    /// Whether a question is settled already: answered "none" or skipped for good; the list it asks about is
    /// known; or a provider does the job for the very ones it asks about (a dentist for a child, not Sam's own).
    pub fn question_settled(&self, q: &Question) -> Result<bool> {
        if self.guided_answer(q.id)?.is_some() {
            return Ok(true);
        }
        Ok(match q.asks {
            Asks::NoneOrNames { list, .. } => {
                let h = self.household()?;
                let state = h.map(|h| match list {
                    "animals_list" => h.animals_list,
                    "vehicles_list" => h.vehicles_list,
                    _ => h.people_list,
                });
                state.is_some_and(|s| s != "unknown")
            }
            Asks::Provider { does, whom } => {
                let candidates = self.whom(whom)?;
                !candidates.is_empty()
                    && self.remaining_subjects(does, whom, &candidates)?.is_empty()
            }
        })
    }

    /// The questions to put now, in order, at most `limit`: open (a vet once there's an animal, the kids' dentist
    /// once there's a child) and not settled.
    pub fn guided_questions(&self, limit: usize) -> Result<Vec<ToAsk>> {
        let mut out = Vec::new();
        for q in QUESTIONS {
            if out.len() >= limit {
                break;
            }
            if let Some(card) = self.question_card(q)? {
                out.push(card);
            }
        }
        Ok(out)
    }

    /// Build one card from the facts the answer would change. The reviewed
    /// version only depends on those facts, so unrelated sync stays harmless.
    fn question_card(&self, q: &Question) -> Result<Option<ToAsk>> {
        use sha2::{Digest, Sha256};
        let words = words().get(q.id).cloned().unwrap_or_default();
        let mut subjects = Vec::new();
        let mut choices = Vec::new();
        let mut list_ids = Vec::new();
        let (answer, job, no_action) = match q.asks {
            Asks::NoneOrNames { entity_type, .. } => {
                if self.question_settled(q)? {
                    return Ok(None);
                }
                list_ids = self.live_of_type(entity_type)?;
                let action = if list_ids.is_empty() {
                    GuidedNo::None
                } else {
                    GuidedNo::CompleteList
                };
                ("none_or_names", None, action)
            }
            Asks::Provider { does, whom } => {
                if self.guided_answer(q.id)?.is_some() {
                    return Ok(None);
                }
                let candidates = self.whom(whom)?;
                let remaining = self.remaining_subjects(does, whom, &candidates)?;
                if remaining.is_empty() {
                    return Ok(None);
                }
                for id in remaining.into_iter().flatten() {
                    let name = self.entity_name(&id)?.unwrap_or_default();
                    subjects.push(WhomChoice { id, name });
                }
                subjects.sort_by_key(|s| s.name.to_lowercase());
                if candidates.len() > 1 {
                    choices.clone_from(&subjects);
                }
                let action = match q.id {
                    "electricity" | "car_insurer" => GuidedNo::Dismiss,
                    _ => GuidedNo::None,
                };
                ("provider", Some(does), action)
            }
        };
        let named: Vec<&str> = subjects
            .iter()
            .map(|s| s.name.as_str())
            .filter(|n| !n.is_empty())
            .collect();
        let ask = words
            .get("ask_more")
            .filter(|_| no_action == GuidedNo::CompleteList)
            .or_else(|| words.get("ask_one").filter(|_| named.len() == 1))
            .or_else(|| words.get("ask"))
            .map_or_else(
                || q.id.to_owned(),
                |a| {
                    let whom = and_list(&named);
                    a.replace("{whose}", &possessive(&whom))
                        .replace("{whom}", &whom)
                },
            );
        let no = if no_action == GuidedNo::CompleteList {
            words.get("no_more")
        } else {
            words.get("no")
        };
        let review = serde_json::to_vec(&(
            q.id,
            job,
            no_action,
            &subjects,
            !choices.is_empty(),
            list_ids,
        ))
        .map_err(homefellow_protocol::Error::from)?;
        Ok(Some(ToAsk {
            id: q.id,
            ask,
            answer,
            no: no.cloned(),
            hint: words.get("hint").cloned(),
            choices,
            job,
            subjects,
            no_action,
            revision: hex::encode(Sha256::digest(review)),
        }))
    }

    /// Answers a guided question: everything the answer sets goes in one entry, undone together.
    pub fn answer_question(
        &mut self,
        by: &RowId,
        id: &str,
        answer: &GuidedAnswer,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.answer_question_at(by, id, answer, None, opts)
    }

    /// A confirmed "name at place" belongs to the same answer and undo as the link.
    pub fn answer_question_at(
        &mut self,
        by: &RowId,
        id: &str,
        answer: &GuidedAnswer,
        place: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        self.answer_reviewed_question(by, id, answer, place, None, opts)
    }

    /// A form can only apply to the subjects it showed. Check the card and
    /// save in the same transaction, including inside a grouped change.
    pub fn answer_reviewed_question(
        &mut self,
        by: &RowId,
        id: &str,
        answer: &GuidedAnswer,
        place: Option<&str>,
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> Result<Done> {
        if self.conn.is_autocommit() {
            return crate::edit_group(self, |s| {
                s.answer_reviewed_question(by, id, answer, place, revision, opts)
            });
        }
        let Some(q) = question(id) else {
            return refuse(Refusal::UnknownQuestion(id.chars().take(64).collect()));
        };
        if place.is_some()
            && !matches!(
                answer,
                GuidedAnswer::Provider {
                    existing: None,
                    name: Some(_),
                    ..
                }
            )
        {
            return refuse(Refusal::NotForThisQuestion);
        }
        if let Some(saved) = self.repeated(opts)? {
            return Ok(answer_receipt(q, answer, &saved));
        }
        if let Some(revision) = revision {
            let Some(card) = self.question_card(q)? else {
                return refuse(Refusal::RecordChanged);
            };
            if card.revision != revision {
                return refuse(Refusal::RecordChanged);
            }
            if !card.accepts(answer) {
                return refuse(Refusal::NotForThisQuestion);
            }
        }
        let doesnt_fit = || {
            refuse(Refusal::AnswerDoesntFit {
                question: q.id.to_owned(),
            })
        };
        let household = |list: &'static str, state: &str| -> Write {
            Write::set("household", RowId::HOUSEHOLD, [(list, Value::text(state))])
        };
        // An answer that is a row elsewhere takes back a "none" or "skipped" said before.
        let clear_answer = |s: &Store| -> Result<Vec<Write>> {
            Ok(if s.guided_answer(q.id)?.is_some() {
                vec![Write::gone("guided_answer", answer_id(q.id))]
            } else {
                Vec::new()
            })
        };
        let (writes, about) = match (q.asks, answer) {
            (Asks::NoneOrNames { list, .. }, GuidedAnswer::CompleteList) if revision.is_some() => {
                return self.save_writes(
                    by,
                    &RowId::HOUSEHOLD,
                    Kind::Edit,
                    vec![household(list, "complete")],
                    opts,
                );
            }
            (asks, GuidedAnswer::None | GuidedAnswer::Skip) => {
                let word = if matches!(answer, GuidedAnswer::None) {
                    "none"
                } else {
                    "skipped"
                };
                if let (Asks::NoneOrNames { entity_type, list }, "none") = (asks, word) {
                    if !self.live_of_type(entity_type)?.is_empty() {
                        return refuse(Refusal::ListNotEmpty { list });
                    }
                }
                let row = answer_id(q.id);
                if self.guided_answer(q.id)?.as_deref() == Some(word) {
                    return Ok(Done::nothing(row));
                }
                let values = [
                    ("question", Value::text(q.id)),
                    ("answer", Value::text(word)),
                    ("by", Value::from(by)),
                    ("at", Value::from(self.now())),
                ];
                let mut writes = vec![Write::add_with_id("guided_answer", row.clone(), values)];
                if let (Asks::NoneOrNames { list, .. }, "none") = (asks, word) {
                    writes.push(household(list, "none"));
                }
                (writes, row)
            }
            (Asks::NoneOrNames { entity_type, list }, GuidedAnswer::Names { names }) => {
                if names.len() > MAX_PER_SAVE {
                    return refuse(Refusal::TooMany {
                        what: "names",
                        max: MAX_PER_SAVE,
                    });
                }
                if names.iter().all(|n| n.trim().is_empty()) {
                    return doesnt_fit();
                }
                let mut writes = clear_answer(self)?;
                let mut first = None;
                let mut seen = Vec::new();
                for n in names.iter().filter(|n| !n.trim().is_empty()) {
                    let name = short_text("name", n)?;
                    let words = search_words(name.as_text().unwrap_or_default());
                    // A name already there, or given twice, is added once.
                    let there = self
                        .find_for_resolution(n, 3)?
                        .into_iter()
                        .any(|f| f.entity_type == entity_type && !f.gone && f.score == 100);
                    if there || seen.contains(&words) {
                        continue;
                    }
                    seen.push(words);
                    let id = RowId::random();
                    first.get_or_insert_with(|| id.clone());
                    writes.push(Write::add_with_id(
                        "entity",
                        id,
                        [("type", Value::text(entity_type.as_str())), ("name", name)],
                    ));
                }
                writes.push(household(list, "complete"));
                (writes, first.unwrap_or(RowId::HOUSEHOLD))
            }
            (
                Asks::Provider { does, whom },
                GuidedAnswer::Provider {
                    existing,
                    name,
                    for_whom,
                },
            ) => {
                let mut writes = clear_answer(self)?;
                let provider = match (existing, name.as_deref().filter(|n| !n.trim().is_empty())) {
                    (Some(p), _) => {
                        self.need_entity(p, Some(EntityType::Provider))?;
                        p.clone()
                    }
                    (None, Some(n)) => {
                        let mut matches = self.find_for_resolution(n, 5)?.into_iter().filter(|f| {
                            f.entity_type == EntityType::Provider && !f.gone && f.score >= 97
                        });
                        let first = matches.next();
                        if matches.next().is_some() {
                            return refuse(Refusal::NotForThisQuestion);
                        }
                        match first {
                            Some(f) => {
                                // A matching name never authorizes overwriting a saved address.
                                if let Some(place) = place {
                                    let address = short_text("address", place)?;
                                    let row = self.row("provider", &f.id)?;
                                    match row.as_ref().map(|r| r.get("address")) {
                                        Some(current)
                                            if !current.is_null() && current != &address =>
                                        {
                                            return refuse(Refusal::NotForThisQuestion);
                                        }
                                        Some(current) if current == &address => {}
                                        _ => writes.push(Write::set(
                                            "provider",
                                            f.id.clone(),
                                            [("address", address)],
                                        )),
                                    }
                                }
                                f.id
                            }
                            None => {
                                let p = RowId::random();
                                writes.push(Write::add_with_id(
                                    "entity",
                                    p.clone(),
                                    [
                                        ("type", Value::text("provider")),
                                        ("name", short_text("name", n)?),
                                    ],
                                ));
                                let mut fields = vec![("does", Value::text(does))];
                                if let Some(place) = place {
                                    fields.push(("address", short_text("address", place)?));
                                }
                                writes.push(Write::set("provider", p.clone(), fields));
                                p
                            }
                        }
                    }
                    (None, None) => return doesnt_fit(),
                };
                let candidates = self.whom(whom)?;
                let targets: Vec<Option<RowId>> = if !for_whom.is_empty() {
                    if for_whom.len() > MAX_PER_SAVE {
                        return refuse(Refusal::TooMany {
                            what: "choices",
                            max: MAX_PER_SAVE,
                        });
                    }
                    if for_whom
                        .iter()
                        .any(|f| !candidates.contains(&Some(f.clone())))
                    {
                        return refuse(Refusal::NotForThisQuestion);
                    }
                    let mut t: Vec<Option<RowId>> = for_whom.iter().cloned().map(Some).collect();
                    t.sort();
                    t.dedup();
                    t
                } else if candidates.is_empty() {
                    // Asked before it opened (no animal yet): the household as a whole.
                    vec![None]
                } else if whom == Whom::Each(EntityType::Animal) && candidates.len() > 1 {
                    // Several pets always need an explicit choice.
                    Vec::new()
                } else {
                    self.remaining_subjects(does, whom, &candidates)?
                        .into_iter()
                        .take(MAX_PER_SAVE)
                        .collect()
                };
                for e in &targets {
                    if self.find_use(e.as_ref(), &provider, does)?.is_some() {
                        continue;
                    }
                    let mut values = vec![
                        ("provider", Value::from(&provider)),
                        ("for", Value::text(does)),
                    ];
                    if let Some(e) = e {
                        values.push(("entity", Value::from(e)));
                    }
                    writes.push(Write::add("uses", values));
                }
                (writes, provider)
            }
            _ => return doesnt_fit(),
        };
        // The household row is made at setup; a question can't make it.
        if self.row("household", &RowId::HOUSEHOLD)?.is_none()
            && writes
                .iter()
                .any(|w| matches!(w, Write::Set { table, .. } if table == "household"))
        {
            return refuse(Refusal::NotThere {
                table: "household",
                id: "household".into(),
            });
        }
        self.save_writes(by, &about, Kind::Add, writes, opts)
    }
}

/// Names as a person says them mid-sentence: "Biscuit", "Eli and Nora", "Eli, Nora and Sam", "the Honda" (a
/// leading "The" in lower case).
fn and_list(names: &[&str]) -> String {
    let names: Vec<String> = names
        .iter()
        .map(|n| {
            let n = n.trim();
            n.strip_prefix("The ")
                .map_or_else(|| n.to_owned(), |rest| format!("the {rest}"))
        })
        .collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Owning: "Biscuit's", "Eli and Nora's", "Pepper and Bubbles'" (a name ending in s takes only the apostrophe).
fn possessive(name: &str) -> String {
    if name.to_lowercase().ends_with('s') {
        format!("{name}'")
    } else {
        format!("{name}'s")
    }
}

/// A question's words, for a screen that wants them by id.
pub fn words_for(id: &str) -> Option<&'static Words> {
    words().get(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_question_has_its_words_and_every_word_block_a_question() {
        let w = words();
        for q in QUESTIONS {
            let words = w
                .get(q.id)
                .unwrap_or_else(|| panic!("no words for {}", q.id));
            assert!(
                words.get("ask").is_some_and(|a| a.ends_with('?')),
                "{}",
                q.id
            );
            assert!(words.contains_key("no"), "{} has no \"no\"", q.id);
        }
        for id in w.keys() {
            assert!(
                question(id).is_some(),
                "words for {id}, which isn't a question"
            );
        }
        assert!(QUESTIONS.len() >= 12);
        // Every provider question's job is a word of provider.does.
        for q in QUESTIONS {
            if let Asks::Provider { does, .. } = q.asks {
                assert!(
                    crate::labels::choices("provider", "does")
                        .unwrap()
                        .iter()
                        .any(|c| c.id == does),
                    "{does}"
                );
            }
        }
    }

    #[test]
    fn the_words_file_reads_loosely() {
        let w = parse_words("# c\n[a]\nask = A?\n  hint=  h \nstray line\n[b]\n");
        assert_eq!(w["a"]["ask"], "A?");
        assert_eq!(w["a"]["hint"], "h");
        assert!(w["b"].is_empty());
    }
}
