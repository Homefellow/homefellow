//! Ask with a scripted model: no real model and no network, except one test that talks to a scripted
//! OpenAI-compatible server on 127.0.0.1 to cover the model at an address. The check against a real local model
//! is in real_check.rs, ignored, and run by hand.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use oi_kit_providers::base::{MessageStream, Provider};
use oi_kit_providers::conversation::message::{Message, MessageContent};
use oi_kit_providers::errors::ProviderError;
use oi_kit_providers::model::ModelConfig;
use rmcp::model::{CallToolRequestParams, ErrorData, Role, Tool};
use serde_json::{json, Value as Json};

use homefellow_protocol::{EventStart, EventTime, FullDate, Length, RowId};

use super::model::Model;
use super::*;
use crate::calendar::NewEvent;
use crate::edits::Field;
use crate::home::{HouseholdChange, NewEntity};
use crate::save::{SaveOptions, Who};
use crate::store::{Store, StoreOptions};
use crate::todos::{NewTodo, Timing};

// ---- the Riveras -------------------------------------------------------------------------------------------

/// The Riveras' home and week, as of Tuesday, November 24, 2026.
pub(super) struct Riveras {
    pub store: Store,
    pub today: FullDate,
    pub biscuit: RowId,
    pub paws: RowId,
}

fn day(s: &str) -> FullDate {
    FullDate::parse(s).unwrap()
}

pub(super) fn riveras(path: &Path) -> Riveras {
    let mut s = Store::open(path, StoreOptions::default()).unwrap();
    let o = SaveOptions::default();
    let by = RowId::random();
    let change = HouseholdChange {
        name: Field::Set("the Riveras".into()),
        time_zone: Field::Set("America/Chicago".into()),
        ..Default::default()
    };
    s.set_household(&by, &change, &o).unwrap();
    let add = |s: &mut Store, v: Json| {
        s.add_entity(&by, &serde_json::from_value::<NewEntity>(v).unwrap(), &o)
            .unwrap()
            .id
    };
    let sam = add(
        &mut s,
        json!({"name": "Sam", "fields": {"type": "person", "role": "adult"}}),
    );
    let jo = add(
        &mut s,
        json!({"name": "Jo", "fields": {"type": "person", "role": "adult"}}),
    );
    let eli = add(
        &mut s,
        json!({"name": "Eli", "fields": {"type": "person", "role": "child", "birthday": "2018-05-09"}}),
    );
    let nora = add(
        &mut s,
        json!({"name": "Nora", "fields": {"type": "person", "role": "child"}}),
    );
    let biscuit = add(
        &mut s,
        json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog", "breed": "Beagle"}}),
    );
    let honda = add(
        &mut s,
        json!({"name": "the Honda", "fields": {"type": "vehicle", "kind": "car", "make": "Honda", "model": "CR-V", "year": 2019, "plate": "8KJX204"}}),
    );
    let paws = add(
        &mut s,
        json!({"name": "Paws & Claws", "fields": {"type": "provider", "does": "vet", "phone": "555-0142"}}),
    );
    let peds = add(
        &mut s,
        json!({"name": "Lakeside Pediatrics", "fields": {"type": "provider", "does": "doctor"}}),
    );
    let fiber = add(
        &mut s,
        json!({"name": "Riverbend Fiber", "fields": {"type": "provider", "does": "internet"}}),
    );
    let furnace = add(
        &mut s,
        json!({"name": "the furnace", "fields": {"type": "appliance", "kind": "furnace", "location": "basement"}}),
    );
    let _ = (&sam, &honda);
    s.add_use(&by, Some(&biscuit), &paws, "vet", &o).unwrap();
    s.add_use(&by, Some(&biscuit), &paws, "groomer", &o)
        .unwrap();
    s.add_use(&by, Some(&eli), &peds, "doctor", &o).unwrap();
    s.add_use(&by, Some(&nora), &peds, "doctor", &o).unwrap();
    s.add_use(&by, None, &fiber, "internet", &o).unwrap();
    s.add_note(
        &jo,
        &biscuit,
        day("2026-10-03"),
        "Groomed. Asked for a shorter cut next time.",
        &o,
    )
    .unwrap();
    s.add_note(
        &sam,
        &furnace,
        day("2026-09-12"),
        "Changed the furnace filter, 16x25x1.",
        &o,
    )
    .unwrap();
    let groom = s
        .add_todo(
            &jo,
            &NewTodo {
                title: "Take Biscuit to the groomer".into(),
                who: Some(jo.clone()),
                about: vec![biscuit.clone()],
                timing: Timing::Repeats {
                    every: Length::parse("P8W").unwrap(),
                    first_due: None,
                },
                last_done: Some(day("2026-10-03")),
                ..Default::default()
            },
            &o,
        )
        .unwrap()
        .id;
    s.add_todo(
        &jo,
        &NewTodo {
            title: "Book Biscuit's grooming".into(),
            about: vec![biscuit.clone()],
            timing: Timing::BeforeTodo {
                todo: groom,
                days_before: 14,
            },
            ..Default::default()
        },
        &o,
    )
    .unwrap();
    s.add_todo(
        &sam,
        &NewTodo {
            title: "Renew the Honda's registration".into(),
            about: vec![honda.clone()],
            timing: Timing::On {
                due: day("2026-12-15"),
            },
            ..Default::default()
        },
        &o,
    )
    .unwrap();
    let event = |s: &mut Store, title: &str, starts: &str, ends: &str| {
        let time = EventTime {
            starts: Some(EventStart::parse(starts).unwrap()),
            ends: Some(EventStart::parse(ends).unwrap()),
            all_day: Some(!starts.contains('T')),
            time_zone: Some("America/Chicago".into()),
            repeats: None,
        };
        s.add_event(
            Who::person(sam.clone()),
            &NewEvent {
                title: title.into(),
                time,
                place: None,
            },
            &o,
        )
        .unwrap()
        .event
    };
    let dentist = event(&mut s, "Dentist", "2026-11-25T09:00", "2026-11-25T10:00");
    s.set_event_for(&sam, &dentist, std::slice::from_ref(&eli), &o)
        .unwrap();
    let soccer = event(&mut s, "Soccer", "2026-11-28T10:00", "2026-11-28T11:00");
    s.set_event_for(&sam, &soccer, &[eli.clone(), nora.clone()], &o)
        .unwrap();
    event(
        &mut s,
        "Thanksgiving at Grandma's",
        "2026-11-26",
        "2026-11-27",
    );
    Riveras {
        store: s,
        today: day("2026-11-24"),
        biscuit,
        paws,
    }
}

// ---- a scripted model --------------------------------------------------------------------------------------

/// What the scripted model does on one call.
#[derive(Clone)]
enum Reply {
    Text(&'static str),
    Calls(Vec<(&'static str, Json)>),
    /// A call whose arguments couldn't be read.
    Malformed(&'static str),
    /// The call fails as an unreachable address does.
    Fail,
    /// Never answers, until stopped.
    Hang,
    /// Words that run to the most an answer may take.
    Length(&'static str),
    /// A lookup asked for under the same id as every time before (a misbehaving server).
    SameIdCall(&'static str, Json),
    /// Words that never stop coming.
    Flood,
    /// An answer that goes round: the same sentences again and again, a few words at a time, never ending.
    Loop,
}

/// One call the scripted model was given.
struct Seen {
    system: String,
    messages: Vec<Message>,
    tools: Vec<String>,
}

impl Seen {
    /// Every lookup answer in the call, as the model read it.
    fn results(&self) -> Vec<String> {
        self.messages
            .iter()
            .flat_map(|m| m.content.iter().filter_map(|c| c.as_tool_response_text()))
            .collect()
    }
}

#[derive(Default)]
struct Script {
    replies: Mutex<VecDeque<Reply>>,
    seen: Mutex<Vec<Seen>>,
}

struct Scripted(Arc<Script>);

#[async_trait]
impl Provider for Scripted {
    fn get_name(&self) -> &str {
        "scripted"
    }
    async fn stream(
        &self,
        _c: &ModelConfig,
        system: &str,
        messages: &[Message],
        tools: &[Tool],
    ) -> Result<MessageStream, ProviderError> {
        let reply = self
            .0
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Reply::Text("out of script"));
        let n = {
            let mut seen = self.0.seen.lock().unwrap();
            seen.push(Seen {
                system: system.into(),
                messages: messages.to_vec(),
                tools: tools.iter().map(|t| t.name.to_string()).collect(),
            });
            seen.len()
        };
        let message = match reply {
            Reply::Text(t) => Message::assistant().with_text(t),
            Reply::Calls(calls) => {
                calls
                    .into_iter()
                    .enumerate()
                    .fold(Message::assistant(), |m, (i, (name, args))| {
                        let args = args.as_object().cloned().unwrap_or_default();
                        m.with_tool_request(
                            format!("call_{n}_{i}"),
                            Ok(CallToolRequestParams::new(name).with_arguments(args)),
                        )
                    })
            }
            Reply::Malformed(name) => Message::assistant().with_tool_request(
                format!("call_{n}"),
                Err(ErrorData::invalid_params(format!("{name}: bad JSON"), None)),
            ),
            Reply::Fail => return Err(ProviderError::NetworkError("connection refused".into())),
            Reply::Hang => {
                std::future::pending::<()>().await;
                unreachable!()
            }
            Reply::Length(t) => {
                let mut m = Message::assistant().with_text(t);
                m.metadata.output_token_limit_reached = true;
                m
            }
            Reply::SameIdCall(name, args) => {
                let args = args.as_object().cloned().unwrap_or_default();
                Message::assistant().with_tool_request(
                    "call_0",
                    Ok(CallToolRequestParams::new(name).with_arguments(args)),
                )
            }
            Reply::Loop => {
                let words: Vec<String> = "You have two children, Mia and Leo. Let me check the calendar for tomorrow again. "
                    .split_inclusive(' ')
                    .map(str::to_owned)
                    .collect();
                let stream = futures::stream::unfold(0usize, move |i| {
                    let w = words[i % words.len()].clone();
                    async move {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                        let mut m = Message::assistant().with_text(w);
                        m.id = Some("loop".into());
                        Some((Ok((Some(m), None)), i + 1))
                    }
                });
                return Ok(Box::pin(stream));
            }
            Reply::Flood => {
                // A chunk every millisecond, for ever, as a model that won't stop streams.
                let stream = futures::stream::unfold((), |()| async {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                    let mut m = Message::assistant().with_text("blah ".repeat(100));
                    m.id = Some("flood".into());
                    Some((Ok((Some(m), None)), ()))
                });
                return Ok(Box::pin(stream));
            }
        };
        Ok(Box::pin(futures::stream::once(async move {
            Ok((Some(message), None))
        })))
    }
}

#[async_trait]
impl Model for Scripted {
    async fn provider(&self) -> Result<Arc<dyn Provider>, AskError> {
        Ok(Arc::new(Scripted(self.0.clone())))
    }
    fn config(&self) -> ModelConfig {
        ModelConfig::new("scripted")
    }
    fn name(&self) -> String {
        "scripted".into()
    }
    fn failure(&self, e: &ProviderError) -> AskError {
        match e {
            ProviderError::NetworkError(_) => AskError::Unreachable,
            _ => AskError::ModelFailed,
        }
    }
}

fn script(replies: Vec<Reply>) -> Arc<Script> {
    Arc::new(Script {
        replies: Mutex::new(replies.into()),
        seen: Mutex::new(Vec::new()),
    })
}

fn model(s: &Arc<Script>) -> impl FnOnce() -> Result<Arc<dyn Model>, AskError> {
    let s = s.clone();
    move || Ok(Arc::new(Scripted(s)) as Arc<dyn Model>)
}

/// Steps until the turn ends, or an error. Bounded, so a loop in the engine fails the test instead of hanging.
fn drive(
    asker: &Asker,
    r: &mut Riveras,
    chat: &RowId,
    s: &Arc<Script>,
) -> Result<ChatLine, AskError> {
    for _ in 0..5000 {
        match asker.step_with(&mut r.store, chat, r.today, model(s))? {
            Progress::Done(line) => return Ok(line),
            Progress::Working { .. } => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    panic!("the turn never ended");
}

fn dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

// ---- the tests ----------------------------------------------------------------------------------------------

#[test]
fn a_question_answered_with_one_lookup() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let s = script(vec![
        Reply::Calls(vec![("last_done", json!({"what": "Biscuit groomer"}))]),
        Reply::Text("October 3. The next grooming is the week of November 28."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "When was Biscuit last groomed?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(
        line.text,
        "October 3. The next grooming is the week of November 28."
    );
    assert_eq!(line.ending, Some(Ending::Answered));
    assert_eq!(line.looked_up.len(), 1);
    assert_eq!(line.looked_up[0].lookup, "last_done");
    assert_eq!(line.looked_up[0].asked.as_deref(), Some("Biscuit groomer"));
    assert!(line.looked_up[0].found);

    let seen = s.seen.lock().unwrap();
    assert_eq!(seen.len(), 2, "one call for the lookup, one for the answer");
    // The lookups and write tools are offered from their descriptions, every one of them.
    let names: Vec<&str> = crate::lookups::LOOKUPS
        .iter()
        .chain(super::WRITE_TOOLS.iter())
        .map(|l| l.name)
        .collect();
    assert_eq!(seen[0].tools, names);
    // The guidance carries today, the zone and the people.
    assert!(
        seen[0].system.contains("Tuesday, November 24, 2026"),
        "{}",
        seen[0].system
    );
    assert!(seen[0].system.contains("America/Chicago"));
    assert!(
        seen[0].system.contains("Sam, Jo, Eli, Nora")
            || ["Sam", "Jo", "Eli", "Nora"]
                .iter()
                .all(|n| seen[0].system.contains(n))
    );
    // The answer the model read is the lookup's own, as plain JSON text.
    let results = seen[1].results();
    assert_eq!(results.len(), 1);
    assert!(results[0].contains("2026-10-03"), "{}", results[0]);
    assert!(
        results[0].starts_with('{'),
        "plain JSON, not a quoted string: {}",
        results[0]
    );
}

#[test]
fn a_question_answered_with_two_lookups() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let s = script(vec![
        Reply::Calls(vec![("entity_page", json!({"name": "the vet"}))]),
        Reply::Calls(vec![
            ("entity_page", json!({"name": "Paws & Claws"})),
            ("whats_on", json!({"when": "this weekend"})),
        ]),
        Reply::Text("Paws & Claws, 555-0142."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "Who's Biscuit's vet?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.text, "Paws & Claws, 555-0142.");
    let lookups: Vec<&str> = line.looked_up.iter().map(|l| l.lookup.as_str()).collect();
    assert_eq!(lookups, ["entity_page", "entity_page", "whats_on"]);
    // A chip opens what it names: the vet's page, and the weekend's days.
    assert_eq!(
        line.looked_up[1].entity.as_deref(),
        Some(r.paws.to_text().as_str())
    );
    assert_eq!(line.looked_up[1].name.as_deref(), Some("Paws & Claws"));
    assert_eq!(
        (
            line.looked_up[2].from.as_deref(),
            line.looked_up[2].to.as_deref()
        ),
        (Some("2026-11-28"), Some("2026-11-29"))
    );
    assert_eq!(s.seen.lock().unwrap().len(), 3);
    assert_eq!(
        s.seen.lock().unwrap()[2].results().len(),
        3,
        "the turn so far goes back with each call"
    );
}

#[test]
fn a_lookup_that_finds_nothing() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    // The model says it isn't there: that is the model's to say, from what its lookups returned.
    let s = script(vec![
        Reply::Calls(vec![("entity_page", json!({"name": "the zebra"}))]),
        Reply::Text("I couldn't find that in your home."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "When is the zebra's checkup?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    // Recorded as the model said it: nothing is added to an answer.
    assert_eq!(line.text, "I couldn't find that in your home.");
    let lookups: Vec<&str> = line.looked_up.iter().map(|l| l.lookup.as_str()).collect();
    assert_eq!(lookups, ["entity_page"]);
    assert!(!line.looked_up[0].found);
    assert_eq!(line.looked_up[0].entity, None);
    assert_eq!(
        s.seen.lock().unwrap().len(),
        2,
        "nothing new found: no call more"
    );
}

#[test]
fn a_lookup_that_does_not_exist_or_arguments_that_do_not_read_are_recovered() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let s = script(vec![
        Reply::Calls(vec![("book_the_groomer", json!({"when": "Friday"}))]),
        Reply::Malformed("last_done"),
        Reply::Calls(vec![("last_done", json!({"what": 42}))]),
        Reply::Text("I can't change things yet. You can do it on Today or Home."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "Book Biscuit's grooming")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.ending, Some(Ending::Answered));
    let seen = s.seen.lock().unwrap();
    assert_eq!(seen.len(), 4);
    // The library answers a lookup that wasn't offered; the core answers arguments it couldn't read.
    assert!(
        seen[1]
            .results()
            .iter()
            .any(|t| t.contains("book_the_groomer")),
        "{:?}",
        seen[1].results()
    );
    assert!(
        seen[2]
            .results()
            .iter()
            .any(|t| t.contains("couldn't be read")),
        "{:?}",
        seen[2].results()
    );
    // Only real lookups are shown as looked at.
    assert!(
        line.looked_up.iter().all(|l| l.lookup == "last_done"),
        "{:?}",
        line.looked_up
    );
}

#[test]
fn a_hard_limit_on_steps_and_lookups() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    // Different lookups each round (the same one again would be answered with a note instead).
    let s = script(
        (0..20)
            .map(|i| {
                Reply::Calls(vec![
                    ("find_entity", json!({"name": format!("Biscuit {i}")})),
                    ("todos", json!({"about": format!("x{i}")})),
                    ("last_done", json!({"what": format!("groom {i}")})),
                ])
            })
            .collect(),
    );
    let asker = Asker::new();
    let chat = asker.ask(&mut r.store, None, "Tell me everything").unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.ending, Some(Ending::GaveUp));
    assert_eq!(line.text, "");
    assert_eq!(s.seen.lock().unwrap().len(), MAX_MODEL_CALLS);
    assert_eq!(line.looked_up.len(), MAX_LOOKUPS);
    // Past the limit the model was told to answer from what it had.
    assert!(s
        .seen
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .results()
        .iter()
        .any(|t| t.contains("all the lookups")));
}

#[test]
fn a_failed_model_call_is_a_typed_error_and_the_turn_can_go_on() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let s = script(vec![
        Reply::Calls(vec![("last_done", json!({"what": "grooming"}))]),
        Reply::Fail,
        Reply::Text("October 3."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "When was Biscuit last groomed?")
        .unwrap();
    let err = drive(&asker, &mut r, &chat, &s).unwrap_err();
    assert!(matches!(err, AskError::Unreachable), "{err:?}");
    assert_eq!(err.code(), "ask_unreachable");
    // Nothing pretending to be an answer was recorded; the question still waits.
    let lines = r.store.chat_lines(&chat).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].speaker, Speaker::Person);
    // Trying again carries on from the lookup it had already run.
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.text, "October 3.");
    assert_eq!(line.looked_up.len(), 1);
    assert_eq!(s.seen.lock().unwrap().len(), 3);
}

#[test]
fn a_model_that_cannot_be_made_is_an_error_before_anything_runs() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "What's on this weekend?")
        .unwrap();
    let missing = ModelSetting::OnDevice {
        file: "Qwen3.5-2B-Q4_K_M.gguf".into(),
        thinking: None,
    };
    assert!(matches!(
        asker.step(&mut r.store, &chat, r.today, &missing, Some(d.path())),
        Err(AskError::NoModel)
    ));
    assert!(matches!(
        asker.step(&mut r.store, &chat, r.today, &missing, None),
        Err(AskError::NoModel)
    ));
    assert!(!asker.is_working(&chat));
}

#[test]
fn a_chat_resumed_after_a_restart() {
    let d = dir();
    let path = d.path().join("h.sqlite");
    let mut r = riveras(&path);
    let s = script(vec![
        Reply::Calls(vec![("whats_on", json!({"when": "this weekend"}))]),
        Reply::Hang,
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "What's on this weekend?")
        .unwrap();
    // The model asks for a lookup, the lookup runs, and the next model call is under way when the app closes.
    for _ in 0..1000 {
        asker
            .step_with(&mut r.store, &chat, r.today, model(&s))
            .unwrap();
        if s.seen.lock().unwrap().len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(s.seen.lock().unwrap().len(), 2);
    drop(asker);
    let today = r.today;
    drop(r);

    // Opened again: nothing is running, the question still waits, and the lookup isn't run again.
    let store = Store::open(&path, StoreOptions::default()).unwrap();
    let mut r = Riveras {
        store,
        today,
        biscuit: RowId::random(),
        paws: RowId::random(),
    };
    let asker = Asker::new();
    assert!(!asker.is_working(&chat));
    assert_eq!(r.store.chat_lines(&chat).unwrap().len(), 1);
    let s2 = script(vec![Reply::Text("Soccer on Saturday at 10:00 am.")]);
    let line = drive(&asker, &mut r, &chat, &s2).unwrap();
    assert_eq!(line.text, "Soccer on Saturday at 10:00 am.");
    assert_eq!(line.looked_up.len(), 1);
    assert_eq!(s2.seen.lock().unwrap().len(), 1);
    assert_eq!(
        s2.seen.lock().unwrap()[0].results().len(),
        1,
        "the saved lookup answer went back to the model"
    );
}

#[test]
fn the_transcript_holds_what_was_looked_at_and_earlier_turns_come_with_the_question() {
    let d = dir();
    let path = d.path().join("h.sqlite");
    let mut r = riveras(&path);
    let s = script(vec![
        Reply::Calls(vec![("entity_page", json!({"name": "Biscuit"}))]),
        Reply::Text("Paws & Claws is Biscuit's vet."),
        Reply::Text("I can't change things yet. You can do it on Today or Home."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "Who's Biscuit's vet?")
        .unwrap();
    drive(&asker, &mut r, &chat, &s).unwrap();
    asker
        .ask(&mut r.store, Some(&chat), "Book him in for Friday")
        .unwrap();
    drive(&asker, &mut r, &chat, &s).unwrap();
    // The second question's call carried the first turn as text with the second question, in one message; the
    // guidance was word for word the same, so a server that keeps what it read reads it once.
    {
        let seen = s.seen.lock().unwrap();
        assert_eq!(seen[2].messages.len(), 1);
        assert_eq!(seen[2].messages[0].role, Role::User);
        let first = seen[2].messages[0].as_concat_text();
        assert!(
            first.contains("Q: Who's Biscuit's vet?\nA: Paws & Claws is Biscuit's vet.")
                && first.ends_with("The question now: Book him in for Friday"),
            "{first}"
        );
        assert_eq!(
            seen[2].system, seen[0].system,
            "the guidance doesn't change within a chat"
        );
    }

    let store = Store::open(&path, StoreOptions::default()).unwrap();
    let lines = store.chat_lines(&chat).unwrap();
    let said: Vec<(Speaker, &str)> = lines.iter().map(|l| (l.speaker, l.text.as_str())).collect();
    assert_eq!(
        said,
        [
            (Speaker::Person, "Who's Biscuit's vet?"),
            (Speaker::Homefellow, "Paws & Claws is Biscuit's vet."),
            (Speaker::Person, "Book him in for Friday"),
            (
                Speaker::Homefellow,
                "I can't change things yet. You can do it on Today or Home."
            ),
        ]
    );
    assert_eq!(lines[1].looked_up.len(), 1);
    assert_eq!(
        lines[1].looked_up[0].entity.as_deref(),
        Some(r.biscuit.to_text().as_str())
    );
    assert!(lines[3].looked_up.is_empty());
    let chats = store.chats().unwrap();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].title, "Who's Biscuit's vet?");
}

#[test]
fn nothing_kept_on_this_device_only_reaches_a_lookup_answer() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let secret = "zz-secret-4242";
    // A chat line, a setting and a cached turn, all on this device only, all naming Biscuit.
    let asker = Asker::new();
    let earlier = asker
        .ask(
            &mut r.store,
            None,
            &format!("Biscuit's microchip is {secret}"),
        )
        .unwrap();
    r.store
        .finish_turn(
            &earlier,
            &format!("Biscuit {secret}"),
            &[],
            Ending::Answered,
        )
        .unwrap();
    r.store
        .local_set("ask.note", &format!("Biscuit {secret}"))
        .unwrap();
    let s = script(vec![
        Reply::Calls(vec![
            ("entity_page", json!({"name": "Biscuit"})),
            ("find_entity", json!({"name": "microchip"})),
            ("last_done", json!({"what": "microchip"})),
        ]),
        Reply::Calls(vec![
            ("todos", json!({"about": "Biscuit"})),
            ("history", json!({"name": "Biscuit", "field": "microchip"})),
            ("events_between", json!({"about": "Biscuit"})),
        ]),
        Reply::Text("done"),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "What's Biscuit's microchip?")
        .unwrap();
    drive(&asker, &mut r, &chat, &s).unwrap();
    let seen = s.seen.lock().unwrap();
    let results = seen[2].results();
    assert_eq!(results.len(), 6);
    for t in results {
        assert!(
            !t.contains(secret),
            "a lookup answer held something kept on this device only: {t}"
        );
    }
}

#[test]
fn stopping_ends_the_turn_and_a_new_question_stops_the_old_one() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let s = script(vec![Reply::Hang, Reply::Hang]);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "What's on this weekend?")
        .unwrap();
    assert!(matches!(
        asker
            .step_with(&mut r.store, &chat, r.today, model(&s))
            .unwrap(),
        Progress::Working { .. }
    ));
    assert!(asker.is_working(&chat));
    let line = asker.stop(&mut r.store, &chat).unwrap().unwrap();
    assert_eq!(line.ending, Some(Ending::Stopped));
    assert!(!asker.is_working(&chat));
    assert!(matches!(
        asker.step_with(&mut r.store, &chat, r.today, model(&s)),
        Err(AskError::NothingAsked)
    ));
    assert!(asker.stop(&mut r.store, &chat).unwrap().is_none());

    asker
        .ask(&mut r.store, Some(&chat), "And next weekend?")
        .unwrap();
    asker
        .step_with(&mut r.store, &chat, r.today, model(&s))
        .unwrap();
    asker
        .ask(&mut r.store, Some(&chat), "Never mind: who's the vet?")
        .unwrap();
    let endings: Vec<Option<Ending>> = r
        .store
        .chat_lines(&chat)
        .unwrap()
        .iter()
        .map(|l| l.ending)
        .collect();
    assert_eq!(
        endings,
        [
            None,
            Some(Ending::Stopped),
            None,
            Some(Ending::Stopped),
            None
        ]
    );
    assert!(!asker.is_working(&chat));
}

#[test]
fn the_new_model_and_thinking_level_survive_a_late_download_or_failed_save() {
    let d = dir();
    let store = &mut riveras(&d.path().join("model.sqlite")).store;
    let file = |thinking| ModelSetting::OnDevice {
        file: "Riveras.gguf".into(),
        thinking,
    };
    let first = ModelSetting::replace(store, Some(None), Some(file(None))).unwrap();
    let chosen = ModelSetting::replace(
        store,
        Some(first.clone()),
        Some(file(Some(Thinking::Short))),
    )
    .unwrap();
    assert!(matches!(
        ModelSetting::replace(store, Some(first), None),
        Err(AskError::Core(crate::CoreError::Refused(
            crate::Refusal::RecordChanged
        )))
    ));
    let bad = ModelSetting::OnDevice {
        file: String::new(),
        thinking: None,
    };
    assert!(ModelSetting::replace(store, Some(chosen.clone()), Some(bad)).is_err());
    assert_eq!(ModelSetting::load(store).unwrap(), chosen);
    assert_eq!(
        ModelSetting::replace(store, Some(chosen), None).unwrap(),
        None
    );
}

#[test]
fn questions_chats_and_settings_are_checked() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    for blank in ["", "   \n "] {
        assert!(matches!(
            asker.ask(&mut r.store, None, blank),
            Err(AskError::BadQuestion)
        ));
    }
    assert!(matches!(
        asker.ask(&mut r.store, None, &"x".repeat(MAX_QUESTION + 1)),
        Err(AskError::QuestionTooLong)
    ));
    let nowhere = RowId::random();
    assert!(matches!(
        asker.ask(&mut r.store, Some(&nowhere), "Hi"),
        Err(AskError::NoSuchChat)
    ));
    assert!(matches!(
        r.store.chat_lines(&nowhere),
        Err(AskError::NoSuchChat)
    ));
    assert!(r.store.chats().unwrap().is_empty());
    // A question in decomposed form is kept composed.
    let chat = asker.ask(&mut r.store, None, "Cafe\u{301}?").unwrap();
    assert_eq!(r.store.chat_lines(&chat).unwrap()[0].text, "Caf\u{e9}?");
    r.store.delete_chat(&chat).unwrap();
    assert!(r.store.chats().unwrap().is_empty());
    assert!(matches!(
        r.store.delete_chat(&chat),
        Err(AskError::NoSuchChat)
    ));

    // Settings: what passes the check comes back identical after being kept and read.
    assert_eq!(ModelSetting::load(&r.store).unwrap(), None);
    let kept = ModelSetting::Address {
        url: " http://192.168.1.10:8080/ ".into(),
        model: " qwen3.5:2b ".into(),
    }
    .save(&mut r.store)
    .unwrap();
    assert_eq!(
        kept,
        ModelSetting::Address {
            url: "http://192.168.1.10:8080/v1".into(),
            model: "qwen3.5:2b".into()
        }
    );
    assert_eq!(ModelSetting::load(&r.store).unwrap(), Some(kept.clone()));
    assert_eq!(kept.clone().checked().unwrap(), kept);
    let file = ModelSetting::OnDevice {
        file: "Qwen3.5-2B-Q4_K_M.gguf".into(),
        thinking: None,
    };
    assert_eq!(file.clone().save(&mut r.store).unwrap(), file);
    // How much a model on the device thinks is the person's choice, kept on this device; none written, none read.
    let short = ModelSetting::OnDevice {
        file: "botpsy-0.8b-q4_k_m-imat.gguf".into(),
        thinking: Some(super::setting::Thinking::Short),
    };
    assert_eq!(short.clone().save(&mut r.store).unwrap(), short);
    assert_eq!(ModelSetting::load(&r.store).unwrap(), Some(short.clone()));
    assert_eq!(serde_json::to_value(&short).unwrap()["thinking"], "short");
    assert!(serde_json::to_value(&file)
        .unwrap()
        .get("thinking")
        .is_none());
    let old: ModelSetting =
        serde_json::from_str(r#"{"kind":"on_device","file":"a.gguf"}"#).unwrap();
    assert_eq!(
        old,
        ModelSetting::OnDevice {
            file: "a.gguf".into(),
            thinking: None
        }
    );
    for bad in [
        ModelSetting::Address {
            url: "ftp://192.0.2.10".into(),
            model: "m".into(),
        },
        ModelSetting::Address {
            url: "http://".into(),
            model: "m".into(),
        },
        ModelSetting::Address {
            url: "http://192.0.2.10 /v1".into(),
            model: "m".into(),
        },
        ModelSetting::Address {
            url: "http://192.0.2.10".into(),
            model: "  ".into(),
        },
    ] {
        assert!(matches!(bad.checked(), Err(AskError::BadAddress)));
    }
    for bad in ["../x.gguf", "a/b.gguf", "model.bin", "", ".gguf"] {
        assert!(
            matches!(
                ModelSetting::OnDevice {
                    file: bad.into(),
                    thinking: None
                }
                .checked(),
                Err(AskError::NoModel)
            ),
            "{bad}"
        );
    }
    ModelSetting::clear(&mut r.store).unwrap();
    assert_eq!(ModelSetting::load(&r.store).unwrap(), None);
    // A damaged setting reads as none.
    r.store
        .local_set("ask.model", "{\"kind\":\"address\"")
        .unwrap();
    assert_eq!(ModelSetting::load(&r.store).unwrap(), None);
}

#[test]
fn a_damaged_cache_starts_the_turn_again_from_its_question() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "Who's Biscuit's vet?")
        .unwrap();
    r.store
        .set_turn_cache(
            &chat,
            "oi-kit 0.1.0-alpha.15",
            &chat::TurnCache {
                conversation: "{not json".into(),
                state: "{}".into(),
            },
        )
        .unwrap();
    let s = script(vec![Reply::Text("Paws & Claws.")]);
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.text, "Paws & Claws.");
    let seen = s.seen.lock().unwrap();
    assert_eq!(seen[0].messages.len(), 1);
    assert_eq!(seen[0].messages[0].as_concat_text(), "Who's Biscuit's vet?");
}

#[test]
fn repeated_lines_under_separate_headings_survive_streaming_and_reload() {
    let d = dir();
    let path = d.path().join("h.sqlite");
    let mut r = riveras(&path);
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "What is on both days?")
        .unwrap();
    let answer = "**Monday**\n- Bring the water bottle, the red swim bag and the change of clothes.\n\n**Tuesday**\n- Bring the water bottle, the red swim bag and the change of clothes.";
    assert!(!super::engine::repeating(answer));
    let s = script(vec![Reply::Text(answer)]);
    assert_eq!(drive(&asker, &mut r, &chat, &s).unwrap().text, answer);
    drop(r);
    let store = Store::open(&path, StoreOptions::default()).unwrap();
    assert_eq!(store.chat_lines(&chat).unwrap()[1].text, answer);
}

#[test]
fn thinking_left_in_an_answer_is_not_shown() {
    use super::engine::spoken;
    assert_eq!(spoken("October 3.\n</think>\n\nOctober 3."), "October 3.");
    assert_eq!(
        spoken("<think>\nlet me see\n</think>\nSoccer on Saturday."),
        "Soccer on Saturday."
    );
    assert_eq!(spoken("Paws & Claws. <think>still"), "Paws & Claws.");
    assert_eq!(spoken("  plain  "), "plain");
    assert_eq!(
        spoken("It's **Lakeside Pediatrics**."),
        "It's **Lakeside Pediatrics**."
    );
}

/// Steps until the turn ends, an error, or `limit` passes.
fn drive_for(
    asker: &Asker,
    r: &mut Riveras,
    chat: &RowId,
    s: &Arc<Script>,
    limit: Duration,
) -> Result<ChatLine, AskError> {
    let started = std::time::Instant::now();
    while started.elapsed() < limit {
        match asker.step_with(&mut r.store, chat, r.today, model(s))? {
            Progress::Done(line) => return Ok(line),
            Progress::Working { partial, .. } => {
                assert!(
                    partial.len() <= MAX_PARTIAL,
                    "the words so far grew to {} bytes",
                    partial.len()
                );
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
    panic!("the turn was still working after {limit:?}");
}

#[test]
fn an_answer_cut_off_at_the_limit_is_asked_again_firmly_then_never_recorded_as_an_answer() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    // Twice at the limit: the turn ends as cut off, with no words recorded as an answer.
    let s = script(vec![
        Reply::Length("Jo's birthday is September 14. Jo's birthday is September 14. Jo's birth"),
        Reply::Length("Jo's birthday is Sept"),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "When is Jo's birthday?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.ending, Some(Ending::CutOff));
    assert_eq!(line.text, "");
    let seen = s.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(!seen[0].system.contains("ran too long"));
    assert!(
        seen[1].system.contains("ran too long"),
        "the second call is told to be brief"
    );
    assert_eq!(
        seen[1].messages.len(),
        1,
        "the cut-off words aren't sent back"
    );
    drop(seen);
    // Once at the limit, then a short answer: that's the answer.
    let s = script(vec![
        Reply::Length("Jo's birthday is Sept"),
        Reply::Text("September 14."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "When is Jo's birthday?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(
        (line.ending, line.text.as_str()),
        (Some(Ending::Answered), "September 14.")
    );
}

#[test]
fn only_the_thinking_channel_is_removed_from_an_answer() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let s = script(vec![Reply::Text(
        "The furnace is in the basement, made by Carrier.\n</think>\nThe furnace is in the basement, made by Carrier.\nThe furnace is in the basement, made by Carrier.\nIts filter is 16x25x1.",
    )]);
    let chat = asker
        .ask(&mut r.store, None, "Where is the furnace?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(
        line.text,
        "The furnace is in the basement, made by Carrier.\nThe furnace is in the basement, made by Carrier.\nIts filter is 16x25x1."
    );
}

#[test]
fn a_server_that_repeats_a_lookups_id_cannot_stall_a_question() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let s = script(vec![
        Reply::SameIdCall(
            "whats_on",
            json!({"when": "this week"})
        );
        20
    ]);
    let chat = asker.ask(&mut r.store, None, "What's on?").unwrap();
    let line = drive_for(&asker, &mut r, &chat, &s, Duration::from_secs(20)).unwrap();
    assert_eq!(line.ending, Some(Ending::GaveUp));
    assert_eq!(
        s.seen.lock().unwrap().len(),
        MAX_MODEL_CALLS,
        "every request was answered under our own id, so each call counted"
    );
    assert_eq!(
        line.looked_up.len(),
        1,
        "the same lookup again is answered with a note, not run again"
    );
}

#[test]
fn a_silent_model_ends_in_a_typed_error_and_a_question_has_a_deadline() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    // A call that says nothing is given up on at its deadline.
    let asker = Asker::with_limits(Limits {
        call: Some(Duration::from_millis(200)),
        turn: Duration::from_secs(60),
    });
    let s = script(vec![Reply::Hang]);
    let chat = asker.ask(&mut r.store, None, "What's on?").unwrap();
    let started = std::time::Instant::now();
    let err = loop {
        match asker.step_with(&mut r.store, &chat, r.today, model(&s)) {
            Ok(Progress::Working { .. }) => std::thread::sleep(Duration::from_millis(5)),
            Ok(Progress::Done(l)) => panic!("ended {l:?}"),
            Err(e) => break e,
        }
        assert!(started.elapsed() < Duration::from_secs(10));
    };
    assert!(matches!(err, AskError::TooSlow), "{err:?}");
    assert!(!asker.is_working(&chat));
    // However long each call may take, the question as a whole ends at its own deadline.
    let asker = Asker::with_limits(Limits {
        call: Some(Duration::from_secs(60)),
        turn: Duration::from_millis(300),
    });
    let s = script(vec![Reply::Hang]);
    let chat = asker.ask(&mut r.store, None, "What's on?").unwrap();
    let line = drive_for(&asker, &mut r, &chat, &s, Duration::from_secs(10)).unwrap();
    assert_eq!(line.ending, Some(Ending::TimedOut));
}

#[test]
fn an_answer_that_goes_round_is_cut_off_asked_again_and_never_shown() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    // Going round, then a plain answer when asked again more firmly: the plain answer stands.
    let s = script(vec![Reply::Loop, Reply::Text("Two: Mia and Leo.")]);
    let chat = asker
        .ask(&mut r.store, None, "how many kids do i have")
        .unwrap();
    let line = drive_for(&asker, &mut r, &chat, &s, Duration::from_secs(30)).unwrap();
    assert_eq!(line.ending, Some(Ending::Answered));
    assert_eq!(line.text, "Two: Mia and Leo.");
    assert!(
        s.seen.lock().unwrap()[1].system.contains("ran too long"),
        "asked again more firmly"
    );
    // Going round twice: the turn ends as cut off, with none of the repeated words shown.
    let s = script(vec![Reply::Loop, Reply::Loop]);
    let chat = asker.ask(&mut r.store, None, "what's on tomorrow").unwrap();
    let t = std::time::Instant::now();
    let line = drive_for(&asker, &mut r, &chat, &s, Duration::from_secs(30)).unwrap();
    assert_eq!(line.ending, Some(Ending::CutOff));
    assert_eq!(line.text, "");
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "cut off as soon as it came round, not at the size cap: {:?}",
        t.elapsed()
    );
}

#[test]
fn going_round_is_exact_repetition_only() {
    use super::engine::repeating;
    let sentence = "You have two children, Mia and Leo, and Biscuit the dog lives here too. ";
    assert!(!repeating(sentence));
    assert!(!repeating(&sentence.repeat(2)));
    assert!(repeating(&sentence.repeat(3)));
    // A week's events, each line alike but for the day: not repetition.
    let week = "- Monday, November 30 at 4:00 pm: Nora swim practice at the pool\n- Monday, December 7 at 4:00 pm: Nora swim practice at the pool\n- Monday, December 14 at 4:00 pm: Nora swim practice at the pool\n";
    assert!(!repeating(week), "a list's lines differ by their dates");
    // A first draft, an empty thought closed, and the answer again: what follows the last `</think>` is the answer.
    assert!(!repeating(&format!("{sentence}</think>\n\n{sentence}")));
    // Blank space said again is nothing.
    assert!(!repeating(&format!("{}{}", "Answer.", " ".repeat(200))));
}

#[test]
fn words_that_never_stop_are_cut_off_and_stop_always_works() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    // Twice flooding: cut off each time, and the turn ends without growing past the cap.
    let s = script(vec![Reply::Flood, Reply::Flood]);
    let chat = asker.ask(&mut r.store, None, "Say everything").unwrap();
    let line = drive_for(&asker, &mut r, &chat, &s, Duration::from_secs(30)).unwrap();
    assert_eq!(line.ending, Some(Ending::CutOff));
    // Stopped mid-flood: at once, with at most the cap kept.
    let s = script(vec![Reply::Flood, Reply::Flood]);
    let chat = asker.ask(&mut r.store, None, "Say everything").unwrap();
    asker
        .step_with(&mut r.store, &chat, r.today, model(&s))
        .unwrap();
    std::thread::sleep(Duration::from_millis(5));
    let t = std::time::Instant::now();
    let line = asker.stop(&mut r.store, &chat).unwrap().unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "stop took {:?}",
        t.elapsed()
    );
    assert_eq!(line.ending, Some(Ending::Stopped));
    assert!(line.text.len() <= MAX_PARTIAL);
}

#[test]
fn many_lookups_at_once_are_held_to_a_few_and_the_context_to_its_budget() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let forty: Vec<(&str, Json)> = (0..40)
        .map(|_| {
            (
                "events_between",
                json!({"from": "2026-01-01", "to": "2026-03-31"}),
            )
        })
        .collect();
    let s = script(vec![
        Reply::Calls(forty.clone()),
        Reply::Calls(forty.clone()),
        Reply::Calls(forty),
        Reply::Text("Done."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Everything this year?")
        .unwrap();
    drive(&asker, &mut r, &chat, &s).unwrap();
    let seen = s.seen.lock().unwrap();
    for (i, call) in seen.iter().enumerate() {
        let requests = call
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .filter(|c| matches!(c, MessageContent::ToolRequest(_)))
            .count();
        assert!(
            requests <= MAX_CALLS_PER_ROUND * 3,
            "call {i} carried {requests} lookups"
        );
        let bytes: usize = call.system.len()
            + call
                .messages
                .iter()
                .map(|m| serde_json::to_string(&m.content).unwrap().len())
                .sum::<usize>();
        assert!(bytes <= 24_000, "call {i} sent {bytes} bytes");
    }
}

#[test]
fn a_test_of_a_model_runs_in_the_background() {
    let asker = Asker::new();
    let (url, _) = serve(vec![Reply::Text("OK")]);
    let setting = ModelSetting::Address {
        url,
        model: "scripted".into(),
    };
    let t = std::time::Instant::now();
    let id = asker.start_test(&setting, None).unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(200),
        "starting a test waited {:?}",
        t.elapsed()
    );
    let took = loop {
        if let Some(took) = asker.test_result(&id).unwrap() {
            break took;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(took < Duration::from_secs(20));
    assert!(
        matches!(asker.test_result(&id), Err(AskError::NoSuchTest)),
        "collected once"
    );
}

#[test]
fn plain_http_only_on_the_home_network() {
    let ok = |u: &str| {
        ModelSetting::Address {
            url: u.into(),
            model: "m".into(),
        }
        .checked()
    };
    for home in [
        "http://192.168.1.20:8080",
        "http://10.0.0.5",
        "http://172.16.4.2:11434",
        "http://100.100.1.2:8080",
        "http://127.0.0.1:11434",
        "http://169.254.10.1",
        "http://studio.local:8080",
        "http://[fe80::1]:8080",
        "http://[fd12::3]",
        "http://localhost:8080",
    ] {
        assert!(ok(home).is_ok(), "{home}");
    }
    for far in [
        "http://203.0.113.5:8080",
        "http://100.128.0.1",
        "http://example.com",
        "http://8.8.8.8",
        "http://[2001:db8::1]",
        "http://172.32.0.1",
    ] {
        assert!(matches!(ok(far), Err(AskError::NotHomeNetwork)), "{far}");
    }
    assert!(
        ok("https://models.example.com/v1").is_ok(),
        "https may be anywhere"
    );
}

#[test]
fn two_chats_at_once_and_a_chat_deleted_while_its_call_runs() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let (sa, sb) = (
        script(vec![Reply::Text("A.")]),
        script(vec![Reply::Text("B.")]),
    );
    let a = asker.ask(&mut r.store, None, "First?").unwrap();
    let b = asker.ask(&mut r.store, None, "Second?").unwrap();
    let (mut la, mut lb) = (None, None);
    for _ in 0..5000 {
        if la.is_none() {
            if let Progress::Done(l) = asker
                .step_with(&mut r.store, &a, r.today, model(&sa))
                .unwrap()
            {
                la = Some(l)
            }
        }
        if lb.is_none() {
            if let Progress::Done(l) = asker
                .step_with(&mut r.store, &b, r.today, model(&sb))
                .unwrap()
            {
                lb = Some(l)
            }
        }
        if la.is_some() && lb.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        (la.unwrap().text, lb.unwrap().text),
        ("A.".to_owned(), "B.".to_owned())
    );
    // Deleted mid-call: the call is stopped first, nothing is left running, and the chat is gone.
    let s = script(vec![Reply::Hang]);
    let c = asker.ask(&mut r.store, None, "Gone?").unwrap();
    asker
        .step_with(&mut r.store, &c, r.today, model(&s))
        .unwrap();
    asker.stop(&mut r.store, &c).unwrap();
    r.store.delete_chat(&c).unwrap();
    assert!(!asker.is_working(&c));
    assert!(matches!(
        asker.step_with(&mut r.store, &c, r.today, model(&s)),
        Err(AskError::NoSuchChat)
    ));
}

#[test]
fn the_same_lookup_asked_for_again_is_answered_with_a_note() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let same = Reply::Calls(vec![("history", json!({"name": "Nora"}))]);
    let s = script(vec![
        same.clone(),
        same.clone(),
        Reply::Calls(vec![("history", json!({"name": "nora "}))]),
        // Fishing with one lookup about one name, a different detail each time: twice, then a note.
        Reply::Calls(vec![(
            "history",
            json!({"name": "Nora", "field": "dentist"}),
        )]),
        Reply::Calls(vec![(
            "history",
            json!({"name": "Nora", "field": "appointment"}),
        )]),
        Reply::Text("Nora's page has her birthday."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "When is Nora's birthday?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(
        line.looked_up.len(),
        2,
        "the same lookup run once, the same name twice; the rest answered with a note"
    );
    let seen = s.seen.lock().unwrap();
    assert!(
        seen[2]
            .results()
            .iter()
            .any(|t| t.contains("same lookup as before")),
        "{:?}",
        seen[2].results()
    );
}

#[test]
fn each_model_call_is_measured() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let s = script(vec![
        Reply::Calls(vec![("entity_page", json!({"name": "Biscuit"}))]),
        Reply::Text("Paws & Claws."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Who's Biscuit's vet?")
        .unwrap();
    drive(&asker, &mut r, &chat, &s).unwrap();
    let stats = asker.call_stats(&chat);
    assert_eq!(stats.len(), 2);
    assert!(stats
        .iter()
        .all(|c| c.prompt_bytes > 500 && c.turn_bytes > 0));
    assert!(
        stats[1].turn_bytes > stats[0].turn_bytes,
        "the lookup's answer went with the second call"
    );
}

// ---- the model at an address, against a scripted server on 127.0.0.1 ---------------------------------------

/// A scripted OpenAI-compatible server: each request gets the next reply, streamed. Keeps every request body.
fn serve(replies: Vec<Reply>) -> (String, Arc<Mutex<Vec<Json>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::from(replies)));
    let kept = bodies.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (bodies, replies) = (kept.clone(), replies.clone());
            std::thread::spawn(move || {
                let mut out = stream.try_clone().unwrap();
                let mut reader = BufReader::new(stream);
                loop {
                    let mut first = String::new();
                    if reader.read_line(&mut first).unwrap_or(0) == 0 {
                        return;
                    }
                    let mut length = 0usize;
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        let line = line.trim_end();
                        if line.is_empty() {
                            break;
                        }
                        if let Some((k, v)) = line.split_once(':') {
                            if k.eq_ignore_ascii_case("content-length") {
                                length = v.trim().parse().unwrap();
                            }
                        }
                    }
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    if !first.contains("/v1/chat/completions") {
                        let _ = write!(out, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                        continue;
                    }
                    bodies
                        .lock()
                        .unwrap()
                        .push(serde_json::from_slice(&body).unwrap_or(Json::Null));
                    let reply = replies
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or(Reply::Text("out of script"));
                    let chunk = |delta: Json, finish: Json| json!({"id": "c", "object": "chat.completion.chunk", "created": 0, "model": "scripted", "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]});
                    let chunks = match reply {
                        Reply::Calls(calls) => {
                            let mut v: Vec<Json> = calls
                                .iter()
                                .enumerate()
                                .map(|(i, (name, args))| chunk(json!({"role": "assistant", "tool_calls": [{"index": i, "id": format!("call_{i}"), "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}), Json::Null))
                                .collect();
                            v.push(chunk(json!({}), json!("tool_calls")));
                            v
                        }
                        Reply::Text(t) => {
                            let (a, b) = t.split_at(t.len() / 2);
                            vec![
                                chunk(json!({"role": "assistant", "content": a}), Json::Null),
                                chunk(json!({"content": b}), Json::Null),
                                chunk(json!({}), json!("stop")),
                            ]
                        }
                        _ => vec![],
                    };
                    let mut sse: String = chunks.iter().map(|c| format!("data: {c}\n\n")).collect();
                    sse.push_str("data: [DONE]\n\n");
                    let _ = write!(out, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{sse}", sse.len());
                }
            });
        }
    });
    (url, bodies)
}

#[test]
fn a_model_at_an_address_answers_through_the_library() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let (url, bodies) = serve(vec![
        Reply::Calls(vec![("last_done", json!({"what": "Biscuit groomer"}))]),
        Reply::Text("October 3."),
        Reply::Text("OK"),
    ]);
    let setting = ModelSetting::Address {
        url,
        model: "scripted".into(),
    };
    let asker = Asker::new();
    let chat = asker
        .ask(&mut r.store, None, "When was Biscuit last groomed?")
        .unwrap();
    let mut line = None;
    for _ in 0..5000 {
        if let Progress::Done(l) = asker
            .step(&mut r.store, &chat, r.today, &setting, None)
            .unwrap()
        {
            line = Some(l);
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let line = line.expect("answered");
    assert_eq!(line.text, "October 3.");
    assert_eq!(line.looked_up[0].lookup, "last_done");
    let bodies = bodies.lock().unwrap().clone();
    assert_eq!(bodies.len(), 2);
    // Thinking off, the lookups as tools, the guidance as the system message, the lookup's answer as a tool message.
    assert_eq!(
        bodies[0]["chat_template_kwargs"]["enable_thinking"],
        json!(false)
    );
    assert_eq!(
        bodies[0]["tools"].as_array().unwrap().len(),
        crate::lookups::LOOKUPS.len() + super::WRITE_TOOLS.len()
    );
    assert!(bodies[0]["messages"][0]["content"]
        .to_string()
        .contains("Homefellow"));
    assert!(bodies[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["role"] == "tool" && m["content"].to_string().contains("2026-10-03")));
    // The Test button's call.
    let id = asker.start_test(&setting, None).unwrap();
    while asker.test_result(&id).unwrap().is_none() {
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_address_where_nothing_answers_is_unreachable() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    // The library retries a failed call three times, backing off for 7 s in all; a test needn't wait for that.
    // Only the library reads this variable, so setting it while other tests run changes nothing of theirs.
    std::env::set_var("GOOSE_PROVIDER_SKIP_BACKOFF", "true");
    // A port that was free a moment ago, closed again.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let setting = ModelSetting::Address {
        url: format!("http://127.0.0.1:{port}"),
        model: "m".into(),
    };
    let asker = Asker::new();
    let id = asker.start_test(&setting, None).unwrap();
    let tested = loop {
        match asker.test_result(&id) {
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            other => break other,
        }
    };
    assert!(matches!(tested, Err(AskError::Unreachable)), "{tested:?}");
    let chat = asker
        .ask(&mut r.store, None, "What's on this weekend?")
        .unwrap();
    let mut outcome = None;
    for _ in 0..5000 {
        match asker.step(&mut r.store, &chat, r.today, &setting, None) {
            Ok(Progress::Working { .. }) => std::thread::sleep(Duration::from_millis(2)),
            other => {
                outcome = Some(other);
                break;
            }
        }
    }
    assert!(
        matches!(outcome, Some(Err(AskError::Unreachable))),
        "{outcome:?}"
    );
}

#[test]
fn warming_up_sends_the_same_guidance_a_question_does_and_asks_for_one_word() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let (url, bodies) = serve(vec![
        Reply::Text("OK"),
        Reply::Text("Yes"),
        Reply::Text("Paws & Claws."),
    ]);
    let setting = ModelSetting::Address {
        url,
        model: "scripted".into(),
    };
    let t = std::time::Instant::now();
    assert!(asker.warm(&r.store, r.today, &setting, None).unwrap());
    assert!(
        t.elapsed() < Duration::from_millis(200),
        "warming up waited {:?}",
        t.elapsed()
    );
    assert!(
        !asker.warm(&r.store, r.today, &setting, None).unwrap(),
        "one at a time"
    );
    while asker.is_warming() {
        std::thread::sleep(Duration::from_millis(5));
    }
    // Then a question: its guidance and lookups are the warm-up's, word for word.
    let chat = asker
        .ask(&mut r.store, None, "Who's Biscuit's vet?")
        .unwrap();
    loop {
        match asker
            .step(&mut r.store, &chat, r.today, &setting, None)
            .unwrap()
        {
            Progress::Done(_) => break,
            Progress::Working { .. } => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    let bodies = bodies.lock().unwrap();
    // Two warm-up calls with different last lines (what Ollama needs to keep the shared part), then the question.
    assert_eq!(bodies.len(), 3);
    let system = |b: &Json| b["messages"][0].clone();
    assert_eq!(system(&bodies[0]), system(&bodies[2]), "the same guidance");
    assert_eq!(system(&bodies[1]), system(&bodies[2]));
    assert_eq!(bodies[0]["tools"], bodies[2]["tools"], "the same lookups");
    assert_ne!(bodies[0]["messages"][1], bodies[1]["messages"][1]);
    assert_eq!(
        bodies[0]["max_tokens"]
            .as_i64()
            .or(bodies[0]["max_completion_tokens"].as_i64()),
        Some(1),
        "{}",
        bodies[0]
    );
    drop(bodies);
    // Stopped when the tab is left; stopping with none running is fine.
    asker.stop_warm();
    asker.stop_warm();
}

#[test]
fn the_guidance_says_who_is_asking_and_what_each_person_is() {
    let d = dir();
    let r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap().remove(0).id;
    let prompt = guidance::prompt(&guidance::Context::read(&r.store, r.today, Some(&sam)).unwrap());
    assert!(prompt.contains("You're talking with Sam."), "{prompt}");
    assert!(prompt.contains("Sam (adult, the one asking)"), "{prompt}");
    // Eli's birthday is recorded (2018-05-09): his age on November 24, 2026, and the day; Nora's isn't: no age.
    assert!(
        prompt.contains("Eli (child, 8, birthday May 9)"),
        "{prompt}"
    );
    assert!(prompt.contains("Nora (child)"), "{prompt}");
    assert!(prompt.contains("Biscuit (dog)"), "{prompt}");
    // Nobody known to be asking: nothing said about it.
    let prompt = guidance::prompt(&guidance::Context::read(&r.store, r.today, None).unwrap());
    assert!(
        !prompt.contains("talking with") && !prompt.contains("the one asking"),
        "{prompt}"
    );
}

#[test]
fn each_lookup_is_reported_as_it_starts_then_as_it_ends() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let s = script(vec![
        Reply::Calls(vec![
            ("entity_page", json!({"name": "Biscuit"})),
            ("whats_on", json!({"when": "this weekend"})),
        ]),
        Reply::Text("Saturday is free."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Can we fit Biscuit's grooming in this weekend?",
        )
        .unwrap();
    // Step until the model has asked: the lookups come first as under way, with nothing found yet.
    let mut seen_running = Vec::new();
    let mut seen_done = Vec::new();
    let line = loop {
        match asker
            .step_with(&mut r.store, &chat, r.today, model(&s))
            .unwrap()
        {
            Progress::Working {
                running, looked_up, ..
            } => {
                if !running.is_empty() {
                    assert!(looked_up.is_empty(), "under way before any has run");
                    seen_running = running;
                } else if !looked_up.is_empty() && seen_done.is_empty() {
                    seen_done = looked_up;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Progress::Done(line) => break line,
        }
    };
    let names: Vec<&str> = seen_running.iter().map(|l| l.lookup.as_str()).collect();
    assert_eq!(names, ["entity_page", "whats_on"]);
    assert!(
        seen_running.iter().all(|l| !l.found && l.ms.is_none()),
        "nothing found while under way"
    );
    assert_eq!(
        seen_running[0].name.as_deref(),
        Some("Biscuit"),
        "the chip can show whose page while it runs"
    );
    assert_eq!(seen_running[1].asked.as_deref(), Some("this weekend"));
    // Then each as it ended: found, with its time, rows and arguments for "Show Ask's working".
    assert_eq!(seen_done.len(), 2);
    assert!(seen_done
        .iter()
        .all(|l| l.found && l.ms.is_some() && l.rows.is_some_and(|n| n > 0)));
    assert_eq!(
        seen_done[1].args.as_deref(),
        Some(r#"{"when":"this weekend"}"#)
    );
    assert_eq!(line.looked_up, seen_done);
}

#[test]
fn the_chat_list_says_who_and_what_each_chat_was_about() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let s = script(vec![
        Reply::Calls(vec![
            ("entity_page", json!({"name": "Biscuit"})),
            ("whats_on", json!({"when": "this weekend"})),
            ("search", json!({"words": "zebra"})),
        ]),
        Reply::Text("Saturday is free."),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Can we fit Biscuit's grooming in this weekend?",
        )
        .unwrap();
    drive(&asker, &mut r, &chat, &s).unwrap();
    let list = r.store.chats().unwrap();
    let c = list.iter().find(|c| c.id == chat.to_text()).unwrap();
    assert_eq!(
        c.about.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["Biscuit"],
        "found things only, each once"
    );
    assert!(c.days, "it looked at days");
    assert_eq!(
        c.questions,
        ["Can we fit Biscuit's grooming in this weekend?"]
    );
}

#[test]
fn write_proposals_confirm_edit_dismiss_and_undo_with_ask_provenance() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let s = script(vec![
        Reply::Calls(vec![
            (
                "list_write",
                json!({"op": "add_items", "list": "Groceries", "items": "Oat milk, Apples"}),
            ),
            (
                "home_write",
                json!({"op": "add_entity", "name": "Whiskers", "entity_type": "animal", "role": "cat"}),
            ),
        ]),
        Reply::Text("Ready to add those items and Whiskers."),
    ]);
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Add oat milk and apples, and our new cat Whiskers",
        )
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.proposals.len(), 2);
    assert_eq!(line.proposals[0].domain, super::ProposalDomain::List);
    assert_eq!(line.proposals[0].confirm_label, "Add 2 items");
    assert_eq!(line.proposals[0].status, super::ProposalStatus::Pending);
    assert_eq!(line.proposals[1].domain, super::ProposalDomain::Home);
    assert_eq!(line.proposals[1].confirm_label, "Add pet");

    // Nothing mutated in SQLite yet!
    let groc = r
        .store
        .list(&crate::family_lists::groceries_id())
        .unwrap()
        .unwrap();
    assert!(groc.to_get.is_empty());
    assert!(r.store.find("Whiskers", 1).unwrap().is_empty());

    // Confirm #1 with an edit from the Edit sheet (adds Bananas too)
    let (applied, done) = r
        .store
        .confirm_ask_proposal(
            &sam,
            &chat,
            &line.id,
            &line.proposals[0].id,
            Some(&json!({"items": ["Oat milk", "Apples", "Bananas"]})),
            day("2026-11-24"),
            &crate::save::SaveOptions::default(),
        )
        .unwrap();
    assert!(matches!(
        applied.status,
        super::ProposalStatus::Applied { auto: false, .. }
    ));
    let entry_id = done.entry.expect("recorded entry");
    let groc = r
        .store
        .list(&crate::family_lists::groceries_id())
        .unwrap()
        .unwrap();
    assert_eq!(groc.to_get.len(), 3);

    // Verify native Undo reverses it cleanly (which proves `by == sam` + `actor == "ask"` worked!)
    let (undone, _) = r
        .store
        .undo_ask_proposal(
            &sam,
            &chat,
            &line.id,
            &line.proposals[0].id,
            &crate::save::SaveOptions::default(),
        )
        .unwrap();
    assert_eq!(undone.status, super::ProposalStatus::Undone);
    let _ = entry_id;
    let groc = r
        .store
        .list(&crate::family_lists::groceries_id())
        .unwrap()
        .unwrap();
    assert!(groc.to_get.is_empty());

    // Dismiss #2 — still not added
    let dismissed = r
        .store
        .dismiss_ask_proposal(&chat, &line.id, &line.proposals[1].id)
        .unwrap();
    assert_eq!(dismissed.status, super::ProposalStatus::Dismissed);
    assert!(r.store.find("Whiskers", 1).unwrap().is_empty());
}

#[test]
fn automatic_additions_never_include_calendar_events_even_with_an_override() {
    use crate::limits::Role;
    use AskChangesMode::{AutoAdd, ConfirmAll};

    for (mode, calendar) in [
        (AutoAdd, None),
        (AutoAdd, Some(ConfirmAll)),
        (ConfirmAll, Some(AutoAdd)),
    ] {
        let mut policy = AskChangesPolicy {
            mode,
            ..Default::default()
        };
        if let Some(choice) = calendar {
            policy.domain_overrides.insert("calendar".into(), choice);
        }
        policy.domain_overrides.insert("list".into(), AutoAdd);
        for role in [Role::GrownUp, Role::Child, Role::Shared, Role::Node] {
            let personal = matches!(role, Role::GrownUp | Role::Child);
            assert!(!policy.allows_auto_apply("calendar", true, role));
            assert!(!policy.allows_auto_apply("list", false, role));
            assert_eq!(policy.allows_auto_apply("list", true, role), personal);
            for name in ["home", "todo", "contact"] {
                assert_eq!(
                    policy.allows_auto_apply(name, true, role),
                    personal && mode == AutoAdd
                );
            }
        }
    }
}

#[test]
fn auto_add_policy_commits_additions_immediately_but_holds_removals_for_confirm() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();

    // Seed a Homefellow-owned event we can ask to remove
    let ev = r
        .store
        .add_event(
            crate::save::Who::person(sam.clone()),
            &crate::calendar::NewEvent {
                title: "Piano lesson".into(),
                time: homefellow_protocol::EventTime {
                    starts: Some(
                        homefellow_protocol::EventStart::parse("2026-11-26T16:00").unwrap(),
                    ),
                    ends: Some(homefellow_protocol::EventStart::parse("2026-11-26T17:00").unwrap()),
                    all_day: Some(false),
                    time_zone: Some("America/Chicago".into()),
                    repeats: None,
                },
                place: None,
            },
            &crate::save::SaveOptions::default(),
        )
        .unwrap();
    let _ = ev;

    // Enable AutoAdd policy
    super::AskChangesPolicy {
        mode: super::AskChangesMode::AutoAdd,
        ..Default::default()
    }
    .save(&mut r.store)
    .unwrap();

    let s = script(vec![
        Reply::Calls(vec![
            (
                "list_write",
                json!({"op": "add_items", "list": "Groceries", "items": "Eggs"}),
            ),
            (
                "calendar_write",
                json!({"op": "remove", "title": "Piano lesson"}),
            ),
        ]),
        Reply::Text("Added Eggs to Groceries. Tap below to remove Piano lesson."),
    ]);
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Add eggs to groceries and cancel piano lesson",
        )
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.proposals.len(), 2);

    // Addition was auto-applied immediately with an undoable entry_id!
    assert!(matches!(
        line.proposals[0].status,
        super::ProposalStatus::Applied { auto: true, .. }
    ));
    let groc = r
        .store
        .list(&crate::family_lists::groceries_id())
        .unwrap()
        .unwrap();
    assert_eq!(groc.to_get.len(), 1);
    assert_eq!(groc.to_get[0].text, "Eggs");

    // Removal stayed Pending (never auto-applied!)
    assert_eq!(line.proposals[1].status, super::ProposalStatus::Pending);
    assert_eq!(line.proposals[1].op, "remove");

    // And the auto-applied addition can be undone directly from the chat card!
    let (undone, _) = r
        .store
        .undo_ask_proposal(
            &sam,
            &chat,
            &line.id,
            &line.proposals[0].id,
            &crate::save::SaveOptions::default(),
        )
        .unwrap();
    assert_eq!(undone.status, super::ProposalStatus::Undone);
    let groc = r
        .store
        .list(&crate::family_lists::groceries_id())
        .unwrap()
        .unwrap();
    assert!(groc.to_get.is_empty());
}

#[test]
fn empty_thinking_only_reply_retries_once() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let asker = Asker::new();
    let s = script(vec![
        Reply::Text("<think>Let me look up the school play date.</think>"),
        Reply::Text("The school play is on Thursday, December 3."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "What day is the school play?")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.ending, Some(Ending::Answered));
    assert_eq!(line.text, "The school play is on Thursday, December 3.");
    assert_eq!(s.seen.lock().unwrap().len(), 2);
}

#[test]
fn task_additions_do_not_drop_a_person_or_truncate_a_due_date() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    for _ in 0..2 {
        household_fixture(
            &mut r,
            "Alex",
            json!({"type":"person","role":"adult"}),
            json!({}),
        );
    }
    let propose = |args: Json| {
        proposals::propose(&r.store, "todo_write", &args, r.today, "p".into()).unwrap()
    };
    for bad in [
        json!({"who":"Morgan"}),
        json!({"who":"Alex"}),
        json!({"who":"Biscuit"}),
        json!({"who":"Sam","assigned":"Jo"}),
        json!({"due":"2026-12-18T25:00"}),
        json!({"due":"2026-12-18 or 2026-12-19"}),
        json!({"due":"2026-02-30"}),
        json!({"due":"today","date":"tomorrow"}),
        json!({"due":123}),
        json!({"who":["Sam","Jo"]}),
    ] {
        let mut args = json!({"op":"add","title":"Pick up Eli"});
        args.as_object_mut()
            .unwrap()
            .extend(bad.as_object().unwrap().clone());
        assert!(propose(args.clone()).is_err(), "{args}");
        args["op"] = json!("update");
        args["title"] = json!("Book Biscuit's grooming");
        args["notes"] = json!("New note");
        assert!(propose(args.clone()).is_err(), "{args}");
    }
    assert!(propose(
        json!({"op":"update","title":"Book Biscuit's grooming","due":"tomorrow","who":"Jo"})
    )
    .is_ok());
    assert!(propose(json!({"op":"add","title":"Pickup","about":"Biscuit, Morgan"})).is_err());
    for due in ["today", "tomorrow", "2026-12-18"] {
        let proposal =
            propose(json!({"op":"add","title":"Check heater","due":due,"who":"Sam"})).unwrap();
        assert!(proposal.payload["who_id"].is_string());
        assert!(proposal.payload["due"].is_string());
    }
    let unassigned = propose(json!({"op":"add","title":"Check heater"})).unwrap();
    assert!(unassigned.payload["who_id"].is_null());
    assert!(unassigned.payload["due"].is_null());
}

#[test]
fn todo_write_add_chore_and_home_write_pet_type_normalize_and_apply() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();

    let s = script(vec![
        Reply::Calls(vec![
            (
                "todo_write",
                json!({"op": "add_chore", "title": "Take out compost", "who": "Nora"}),
            ),
            (
                "home_write",
                json!({"op": "add_entity", "name": "Maple", "entity_type": "dog", "role": "golden retriever puppy"}),
            ),
        ]),
        Reply::Text("Ready to add the chore and Maple below."),
    ]);
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Add a chore for Nora to take out compost and add our golden retriever puppy Maple",
        )
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.proposals.len(), 2);

    // 1. add_chore produces a chore proposal and applies cleanly
    let chore_prop = &line.proposals[0];
    assert_eq!(chore_prop.domain, super::ProposalDomain::Todo);
    assert_eq!(chore_prop.op, "add");
    assert_eq!(chore_prop.payload["kind"], "chore");
    assert_eq!(chore_prop.confirm_label, "Add chore");
    r.store
        .confirm_ask_proposal(
            &sam,
            &chat,
            &line.id,
            &chore_prop.id,
            None,
            day("2026-11-24"),
            &crate::save::SaveOptions::default(),
        )
        .unwrap();
    let chores_day = r.store.chores_on(day("2026-11-24")).unwrap();
    assert!(chores_day
        .children
        .iter()
        .any(|c| c.name == "Nora" && c.chores.iter().any(|ch| ch.title == "Take out compost")));

    // 2. entity_type="dog" + breed phrase normalizes to animal/dog and applies cleanly
    let pet_prop = &line.proposals[1];
    assert_eq!(pet_prop.domain, super::ProposalDomain::Home);
    assert_eq!(pet_prop.op, "add_entity");
    assert_eq!(pet_prop.payload["fields"]["type"], "animal");
    assert_eq!(pet_prop.payload["fields"]["kind"], "dog");
    assert_eq!(
        pet_prop.payload["fields"]["breed"],
        "golden retriever puppy"
    );
    r.store
        .confirm_ask_proposal(
            &sam,
            &chat,
            &line.id,
            &pet_prop.id,
            None,
            day("2026-11-24"),
            &crate::save::SaveOptions::default(),
        )
        .unwrap();
    assert!(!r.store.find("Maple", 1).unwrap().is_empty());
}

#[test]
fn write_guards_dedup_cards_reject_existing_list_normalize_vehicle_appliance_and_check_provider() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();

    let s = script(vec![
        Reply::Calls(vec![
            // 1. Existing list ("Groceries") must be rejected by create_list
            (
                "list_write",
                json!({"op": "create_list", "list": "Groceries", "items": "milk"}),
            ),
            // 2. Two identical calendar.add calls (different formatting, same normalized payload) -> 1 card!
            (
                "calendar_write",
                json!({"op": "add", "title": "Lunch", "starts": "2026-12-01T11:00", "ends": "2026-12-01T11:30"}),
            ),
            (
                "calendar_write",
                json!({"op": "add", "title": "Lunch", "starts": "2026-12-01 11:00", "ends": "2026-12-01 11:30"}),
            ),
        ]),
        Reply::Calls(vec![
            // 3. Symmetric vehicle ("suv") & appliance ("dishwasher") normalization
            (
                "home_write",
                json!({"op": "add_entity", "name": "RAV4", "entity_type": "suv", "make": "Toyota"}),
            ),
            (
                "home_write",
                json!({"op": "add_entity", "name": "Miele", "entity_type": "dishwasher", "make": "Miele"}),
            ),
            // 4. Unlinking a pet (Biscuit) as if it were a provider must be rejected!
            (
                "home_write",
                json!({"op": "unlink_provider", "name": "Biscuit"}),
            ),
        ]),
        Reply::Text("Ready to add Lunch, RAV4, and Miele below."),
    ]);
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let chat = asker.ask(&mut r.store, None, "Add those items").unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();

    // Only 3 valid, non-duplicate proposals: Lunch (deduped), RAV4, Miele.
    assert_eq!(line.proposals.len(), 3, "proposals: {:?}", line.proposals);
    assert_eq!(line.proposals[0].domain, super::ProposalDomain::Calendar);
    assert_eq!(line.proposals[0].title, "Lunch");
    assert_eq!(line.proposals[1].payload["fields"]["type"], "vehicle");
    assert_eq!(line.proposals[1].payload["fields"]["kind"], "car");
    assert_eq!(line.proposals[2].payload["fields"]["type"], "appliance");
    assert_eq!(line.proposals[2].payload["fields"]["kind"], "dishwasher");

    // Verify RAV4 and Miele apply cleanly through Store::add_entity
    for p in &line.proposals[1..] {
        r.store
            .confirm_ask_proposal(
                &sam,
                &chat,
                &line.id,
                &p.id,
                None,
                day("2026-11-24"),
                &crate::save::SaveOptions::default(),
            )
            .unwrap();
    }
    assert!(!r.store.find("RAV4", 1).unwrap().is_empty());
    assert!(!r.store.find("Miele", 1).unwrap().is_empty());
}

#[test]
fn v1_gap_ops_rewards_skip_details_cards_and_shared_screen_tool_pruning() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let o = crate::save::SaveOptions::default();
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let nora = r.store.find("Nora", 1).unwrap()[0].id.clone();
    let furnace = r.store.find("furnace", 1).unwrap()[0].id.clone();

    // Seed a contact, a repeating todo, and a chore tick so skip/stars/rewards/cards all have real state
    let millers = r
        .store
        .add_contact(
            &sam,
            &crate::contacts::NewContact {
                label: "The Millers".into(),
                tags: vec!["holiday_cards".into()],
                ..Default::default()
            },
            &o,
        )
        .unwrap()
        .id;
    let repeating_id = r
        .store
        .add_todo(
            &sam,
            &crate::todos::NewTodo {
                title: "Replace the furnace filter".into(),
                about: vec![furnace.clone()],
                timing: crate::todos::Timing::Repeats {
                    every: homefellow_protocol::Length::parse("P3M").unwrap(),
                    first_due: Some(day("2026-11-24")),
                },
                ..Default::default()
            },
            &o,
        )
        .unwrap()
        .id;
    let chore_id = r
        .store
        .add_chore(
            &crate::save::Who::person(sam.clone()),
            &crate::chores::NewChore {
                title: "Set the table".into(),
                icon: None,
                days: 127,
                stars: 3,
                for_whom: vec![nora.clone()],
            },
            &o,
        )
        .unwrap()
        .id;
    r.store
        .tick_chore(
            &crate::save::Who::person(sam.clone()),
            &chore_id,
            &nora,
            day("2026-11-24"),
            &o,
        )
        .unwrap();

    // Round 1: add_reward (child), set_detail (typed core detail), mark_card (2026 sent)
    // Round 2: skip repeating todo ("Replace the furnace filter"), set_detail (free detail)
    let s = script(vec![
        Reply::Calls(vec![
            (
                "todo_write",
                json!({"op": "add_reward", "title": "Ice cream trip", "who": "Nora", "stars": "10"}),
            ),
            (
                "home_write",
                json!({"op": "set_detail", "name": "furnace", "text": "Filter Size: 20x25x1"}),
            ),
            (
                "contact_write",
                json!({"op": "mark_card", "label": "The Millers", "year": "2026", "card_status": "sent"}),
            ),
        ]),
        Reply::Calls(vec![
            (
                "todo_write",
                json!({"op": "skip", "title": "Replace the furnace filter"}),
            ),
            (
                "home_write",
                json!({"op": "set_detail", "name": "Nora", "text": "Shoe size: 3"}),
            ),
        ]),
        Reply::Text("Ready to apply all five updates below."),
    ]);
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let chat = asker
        .ask(&mut r.store, None, "Apply all five V1 updates")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.proposals.len(), 5, "proposals: {:?}", line.proposals);

    for p in &line.proposals {
        r.store
            .confirm_ask_proposal(&sam, &chat, &line.id, &p.id, None, day("2026-11-24"), &o)
            .unwrap();
    }

    // 1. Verify todos lookup now surfaces Nora's stars (3) and reward goal ("Ice cream trip", 10)
    let todos_ans = r
        .store
        .lookup(
            "todos",
            &json!({"about": "Nora"}),
            day("2026-11-24"),
            &crate::occurrences::CalendarEvents(&r.store),
        )
        .unwrap();
    let stars_arr = todos_ans.result["chore_stars"].as_array().unwrap();
    assert_eq!(stars_arr[0]["child"], "Nora");
    assert_eq!(stars_arr[0]["stars"], 3);
    assert_eq!(stars_arr[0]["goal"], "Ice cream trip");
    assert_eq!(stars_arr[0]["goal_stars"], 10);

    // 1b. Verify the repeating furnace-filter todo was skipped for 2026-11-24
    let facts_after = r.store.todo_facts().unwrap();
    let skipped_todo = facts_after.get(&repeating_id).unwrap();
    assert!(skipped_todo
        .ticks
        .iter()
        .any(|t| t.on == day("2026-11-24") && t.skipped));

    // 2. Verify give_reward works cleanly and resets Nora's star count to 0
    let s2 = script(vec![
        Reply::Calls(vec![(
            "todo_write",
            json!({"op": "give_reward", "title": "Ice cream trip", "who": "Nora"}),
        )]),
        Reply::Text("Ready to mark Nora's reward as given."),
    ]);
    let chat2 = asker
        .ask(&mut r.store, None, "Give Nora her ice cream reward")
        .unwrap();
    let line2 = drive(&asker, &mut r, &chat2, &s2).unwrap();
    assert_eq!(line2.proposals.len(), 1);
    r.store
        .confirm_ask_proposal(
            &sam,
            &chat2,
            &line2.id,
            &line2.proposals[0].id,
            None,
            day("2026-11-24"),
            &o,
        )
        .unwrap();
    assert_eq!(
        r.store.chores_on(day("2026-11-24")).unwrap().children[0].stars,
        0
    );

    // 3. Verify typed core detail (`filter_size`) landed on furnace and free detail on Nora
    let ev = crate::occurrences::CalendarEvents(&r.store);
    let furnace_page = r
        .store
        .entity_page(&furnace, day("2026-11-24"), &ev)
        .unwrap()
        .unwrap();
    assert!(furnace_page
        .typed
        .iter()
        .any(|dt| dt.id == "filter_size" && dt.value.as_text() == Some("20x25x1")));
    let nora_page = r
        .store
        .entity_page(&nora, day("2026-11-24"), &ev)
        .unwrap()
        .unwrap();
    assert!(nora_page
        .free
        .iter()
        .any(|dt| dt.name == "Shoe size" && dt.value.as_text() == Some("3")));

    // 3b. Remove the free detail via home_write(op="remove_detail") and verify it's cleared
    let s3 = script(vec![
        Reply::Calls(vec![(
            "home_write",
            json!({"op": "remove_detail", "name": "Nora", "text": "Shoe size"}),
        )]),
        Reply::Text("Drafted removing Nora's shoe size detail."),
    ]);
    let chat3 = asker
        .ask(&mut r.store, None, "Remove Nora's shoe size detail")
        .unwrap();
    let line3 = drive(&asker, &mut r, &chat3, &s3).unwrap();
    assert_eq!(line3.proposals.len(), 1);
    r.store
        .confirm_ask_proposal(
            &sam,
            &chat3,
            &line3.id,
            &line3.proposals[0].id,
            None,
            day("2026-11-24"),
            &o,
        )
        .unwrap();
    let ev_after = crate::occurrences::CalendarEvents(&r.store);
    let nora_page_after = r
        .store
        .entity_page(&nora, day("2026-11-24"), &ev_after)
        .unwrap()
        .unwrap();
    assert!(nora_page_after.free.iter().all(|dt| dt.name != "Shoe size"));

    // 4. Verify holiday card marked sent in 2026 for The Millers
    let c = r.store.contact_get(&millers).unwrap().unwrap();
    assert!(c
        .card_years
        .iter()
        .any(|cy| cy.year == "2026" && cy.sent_on.as_deref() == Some("2026-11-24")));

    // 5. Verify read_only_tools omits all WRITE_TOOLS and shared/hides_private guidance strips write instructions
    let ro = super::tools::read_only_tools();
    assert_eq!(ro.len(), crate::lookups::LOOKUPS.len());
    assert!(ro.iter().all(|t| !super::proposals::is_write_tool(&t.name)));

    // 5b. Verify update_entity with detail-only text auto-normalizes to set_detail + typed core_key
    let norm = super::proposals::propose(
        &r.store,
        "home_write",
        &json!({"op": "update_entity", "name": "furnace", "text": "filter size: 16x25x4"}),
        day("2026-11-24"),
        "prop_norm".into(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(norm.op, "set_detail");
    assert_eq!(norm.payload["core_key"], "filter_size");
    assert!(!norm.is_additive);
    let card = draft(
        &r,
        "contact_write",
        json!({
            "op":"mark_card", "label":"The Millers", "year":"2026", "card_status":"exclude"
        }),
    );
    assert!(!card.is_additive);
    let first = draft(
        &r,
        "contact_write",
        json!({
            "op":"mark_card", "label":"The Millers", "year":"2027", "card_status":"include"
        }),
    );
    assert!(first.is_additive);

    // 5c. Verify hides_private() marks guidance as shared_screen and omits write tool names/examples
    r.store.hide_private.set(true);
    let ctx = super::guidance::Context::read(&r.store, day("2026-11-24"), None).unwrap();
    assert!(ctx.shared_screen);
    let full_p = super::guidance::prompt_for(&ctx, false);
    let small_p = super::guidance::prompt_for(&ctx, true);
    assert!(full_p.contains("shared Family Screen"));
    assert!(small_p.contains("shared Family Screen"));
    assert!(!full_p.contains("list_write"));
    assert!(!small_p.contains("list_write"));
    r.store.hide_private.set(false);
}

#[test]
fn trace_capture_is_opt_in_and_preserves_thinking_tools_and_shared_screen_pruning() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();

    // 1. Default Asker has trace capture OFF -> take_trace returns None
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s0 = script(vec![Reply::Text("There are two kids.")]);
    let c0 = asker
        .ask(&mut r.store, None, "How many kids do we have?")
        .unwrap();
    let _ = drive(&asker, &mut r, &c0, &s0).unwrap();
    assert!(asker.take_trace(&c0).is_none());

    // 2. Enable opt-in trace capture: verify multi-step read -> write -> inline <think> + final answer
    asker.set_capture_trace(true);
    let s1 = script(vec![
        Reply::Calls(vec![("entity_page", json!({"name": "furnace"}))]),
        Reply::Calls(vec![(
            "home_write",
            json!({"op": "set_detail", "name": "furnace", "text": "Filter size: 16x25x1"}),
        )]),
        Reply::Text("<think>Confirmed the furnace exists and drafted the detail update.</think>\nI've drafted saving the furnace filter size as 16x25x1."),
    ]);
    let c1 = asker
        .ask(
            &mut r.store,
            None,
            "Save the furnace filter size as 16x25x1",
        )
        .unwrap();
    let line1 = drive(&asker, &mut r, &c1, &s1).unwrap();
    assert_eq!(line1.proposals.len(), 1);
    let trace = asker.take_trace(&c1).expect("expected captured trace");
    assert_eq!(trace.ending, "answered");
    assert!(!trace.read_only_device);
    assert_eq!(
        trace.tools.len(),
        crate::lookups::LOOKUPS.len() + super::WRITE_TOOLS.len()
    );
    assert_eq!(trace.tools[0]["type"], "function");
    assert_eq!(trace.messages.len(), 6);
    assert_eq!(trace.messages[0].role, "user");
    assert_eq!(trace.messages[1].role, "assistant");
    assert_eq!(trace.messages[1].tool_calls[0].function.name, "entity_page");
    assert_eq!(trace.messages[2].role, "tool");
    assert_eq!(trace.messages[2].name.as_deref(), Some("entity_page"));
    assert_eq!(
        trace.messages[2].tool_call_id.as_deref(),
        Some(trace.messages[1].tool_calls[0].id.as_str())
    );
    assert_eq!(trace.messages[3].role, "assistant");
    assert_eq!(trace.messages[3].tool_calls[0].function.name, "home_write");
    assert_eq!(trace.messages[4].role, "tool");
    assert_eq!(trace.messages[4].name.as_deref(), Some("home_write"));
    assert!(trace.messages[4]
        .content
        .as_deref()
        .unwrap_or("")
        .contains("draft_ready"));
    assert_eq!(trace.messages[5].role, "assistant");
    assert_eq!(
        trace.messages[5].reasoning_content.as_deref(),
        Some("Confirmed the furnace exists and drafted the detail update.")
    );
    assert_eq!(
        trace.messages[5].content.as_deref(),
        Some("I've drafted saving the furnace filter size as 16x25x1.")
    );
    // Consuming take_trace clears the slot
    assert!(asker.take_trace(&c1).is_none());

    // 3. Shared Family Screen trace captures read-only 8 tools + stripped write guidance
    r.store.hide_private.set(true);
    let s2 = script(vec![Reply::Text(
        "I can't make changes from the shared Family Screen.",
    )]);
    let c2 = asker
        .ask(&mut r.store, None, "Add milk to Groceries")
        .unwrap();
    let _ = drive(&asker, &mut r, &c2, &s2).unwrap();
    let ro_trace = asker.take_trace(&c2).expect("expected shared screen trace");
    assert!(ro_trace.read_only_device);
    assert_eq!(ro_trace.tools.len(), crate::lookups::LOOKUPS.len());
    assert!(ro_trace.system.contains("shared Family Screen"));
    assert!(!ro_trace.system.contains("list_write"));
    r.store.hide_private.set(false);
}

fn draft(r: &Riveras, tool: &str, args: Json) -> ActionProposal {
    proposals::propose(&r.store, tool, &args, r.today, "prop_1".into())
        .unwrap()
        .unwrap()
}

#[test]
fn household_pages_links_and_edits_need_one_identifiable_record() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let first = r.store.find("furnace", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    let mut add = draft(
        &r,
        "home_write",
        json!({
            "op":"add_entity","entity_type":"furnace","name":"the furnace",
            "fields_json":{"location":"attic","serial":"private-serial"}
        }),
    );
    let second = proposals::commit_proposal(&mut r.store, &sam, &mut add, None, r.today, &opts)
        .unwrap()
        .id;
    let q = json!({"name":"furnace"});
    assert!(tools::preview(&r.store, "entity_page", &q).entity.is_none());
    let (answer, chip) = tools::run(&r.store, "entity_page", &q, r.today).unwrap();
    assert!(!chip.found && chip.entity.is_none());
    assert!(answer.contains("basement") && answer.contains("attic"));
    assert!(!answer.contains("private-serial") && !answer.contains("16x25x1"));

    for args in [
        json!({"op":"set_detail","name":"furnace","text":"filter size: 20x25x4"}),
        json!({"op":"update_entity","name":"furnace","model":"A2"}),
        json!({"op":"link_provider","name":"furnace","provider":"Riverbend Fiber"}),
        json!({"op":"link_provider","name":"unknown record","provider":"Riverbend Fiber"}),
        json!({"op":"update_entity","name":"attic furnace","model":"B3","text":"Model: A2"}),
    ] {
        assert!(
            proposals::propose(&r.store, "home_write", &args, r.today, "check".into())
                .unwrap()
                .is_err(),
            "{args}"
        );
    }
    let mut update = draft(
        &r,
        "home_write",
        json!({"op":"set_detail","name":"attic furnace","text":"Model: A2"}),
    );
    assert_eq!(update.payload["fields"]["model"], "A2");
    assert!(!update.is_additive);
    assert_eq!(update.payload["entity_id"], second.to_text());
    proposals::commit_proposal(&mut r.store, &sam, &mut update, None, r.today, &opts).unwrap();
    let (answer, chip) = tools::run(
        &r.store,
        "entity_page",
        &json!({"name":"attic furnace"}),
        r.today,
    )
    .unwrap();
    assert_eq!(chip.entity, Some(second.to_text()));
    assert!(answer.contains("A2"));
    assert!(r
        .store
        .row("appliance", &first)
        .unwrap()
        .unwrap()
        .get("model")
        .is_null());
    let house = draft(
        &r,
        "home_write",
        json!({"op":"link_provider","name":"household","provider":"Riverbend Fiber"}),
    );
    assert!(house.payload["subject_id"].is_null());
}

#[test]
fn oven_installation_correction_replaces_the_estimate_only_on_confirmation() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    let oven = r
        .store
        .add_entity_with(
            &sam,
            &serde_json::from_value(
                json!({"name":"Oven","fields":{"type":"appliance","kind":"oven","make":"Samsung"}}),
            )
            .unwrap(),
            &serde_json::from_value(json!({"details":{"installed_between":"2021/"}})).unwrap(),
            &opts,
        )
        .unwrap()
        .id;
    let lookup = |r: &Riveras| {
        tools::run(&r.store, "entity_page", &json!({"name":"Oven"}), r.today)
            .unwrap()
            .0
    };
    let before = lookup(&r);
    assert!(before.contains("Samsung") && before.contains("2021 or later (estimate)"));
    AskChangesPolicy {
        mode: AskChangesMode::AutoAdd,
        ..Default::default()
    }
    .save(&mut r.store)
    .unwrap();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s = script(vec![
        Reply::Calls(vec![(
            "home_write",
            json!({"op":"set_detail","name":"Oven","text":"install_year: 2022"}),
        )]),
        Reply::Text("Review the installation year."),
    ]);
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Actually, the oven was installed in 2022.",
        )
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    let card = &line.proposals[0];
    assert_eq!(card.status, ProposalStatus::Pending);
    assert_eq!(card.op, "update_entity");
    assert_eq!(card.payload["fields"]["installed"], "2022");
    assert!(card
        .details
        .iter()
        .any(|f| f.label == "Installed" && f.value == "2022"));
    assert_eq!(lookup(&r), before);
    r.store
        .confirm_ask_proposal(&sam, &chat, &line.id, &card.id, None, r.today, &opts)
        .unwrap();
    let after = lookup(&r);
    assert!(
        after.contains("Samsung")
            && after.contains("2022")
            && !after.contains("2021")
            && !after.contains("install_year"),
        "{after}"
    );
    assert_eq!(
        r.store
            .row("appliance", &oven)
            .unwrap()
            .unwrap()
            .get("installed")
            .as_text(),
        Some("2022")
    );
    let row = r.store.row("entity", &oven).unwrap().unwrap();
    assert!(row.detail("installed_between").is_none() && row.detail("free:install_year").is_none());
    assert_eq!(
        r.store
            .who_set("appliance", &oven, "installed")
            .unwrap()
            .unwrap()
            .actor
            .as_deref(),
        Some("ask")
    );
    r.store
        .undo_ask_proposal(&sam, &chat, &line.id, &card.id, &opts)
        .unwrap();
    assert_eq!(lookup(&r), before);
}

#[test]
fn appliance_installation_fields_and_card_labels_are_consistent() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let furnace = r.store.find("furnace", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    for (args, value) in [
        (
            json!({"op":"add_entity","name":"Oven","entity_type":"oven","fields_json":{"install_year":2022}}),
            "2022",
        ),
        (
            json!({"op":"update_entity","name":"furnace","text":"Installed: 2022-06","model":"A2"}),
            "2022-06",
        ),
        (
            json!({"op":"update_entity","name":"furnace","fields_json":{"installed":2022}}),
            "2022",
        ),
        (
            json!({"op":"update_entity","name":"furnace","fields_json":{"installation_date":"2022-06-09"}}),
            "2022-06-09",
        ),
        (
            json!({"op":"set_detail","name":"furnace","key":"Year installed","value":2022}),
            "2022",
        ),
        (
            json!({"op":"update_detail","name":"furnace","text":"installed_between: 2022"}),
            "2022",
        ),
    ] {
        let card = draft(&r, "home_write", args);
        assert_eq!(card.payload["fields"]["installed"], value);
        assert!(card.payload["detail_name"].is_null());
        assert!(card
            .details
            .iter()
            .any(|f| f.label == "Installed" && f.value == value));
        assert!(card.details.iter().all(|f| !f.label.contains('_')));
    }
    for args in [
        json!({"op":"set_detail","name":"furnace","text":"install_year: sometime"}),
        json!({"op":"set_detail","name":"furnace","text":"Installed: --06-09"}),
        json!({"op":"update_entity","name":"furnace","fields_json":{"installed":"2021","install_year":"2022"}}),
        json!({"op":"update_entity","name":"furnace","fields_json":{"installed":"2022"},"text":"installed_between: 2021/"}),
    ] {
        assert!(
            proposals::propose(&r.store, "home_write", &args, r.today, "test".into())
                .unwrap()
                .is_err(),
            "{args}"
        );
    }
    let mut extra = draft(
        &r,
        "home_write",
        json!({"op":"set_detail","name":"furnace","text":"breaker_number: 7"}),
    );
    assert_eq!(extra.details[1].label, "Breaker number");
    assert!(!extra.title.contains('_'));
    proposals::commit_proposal(&mut r.store, &sam, &mut extra, None, r.today, &opts).unwrap();
    let answer = tools::run(&r.store, "entity_page", &json!({"name":"furnace"}), r.today)
        .unwrap()
        .0;
    assert!(answer.contains("Breaker number") && !answer.contains("breaker_number"));
    let mut edit = draft(
        &r,
        "home_write",
        json!({"op":"set_detail","name":"furnace","text":"Breaker number: 9"}),
    );
    assert!(!edit.is_additive);
    proposals::commit_proposal(&mut r.store, &sam, &mut edit, None, r.today, &opts).unwrap();
    let row = r.store.row("entity", &furnace).unwrap().unwrap();
    assert_eq!(
        row.detail("free:breaker_number").unwrap().as_text(),
        Some("9")
    );
    assert!(row.detail("free:Breaker number").is_none());
    let remove = draft(
        &r,
        "home_write",
        json!({"op":"remove_detail","name":"furnace","text":"Breaker number"}),
    );
    assert_eq!(remove.payload["detail_key"], "free:breaker_number");
    r.store
        .set_free_detail(&sam, &furnace, "Panel ID", "A", &opts)
        .unwrap();
    let reverse = draft(
        &r,
        "home_write",
        json!({"op":"set_detail","name":"furnace","text":"panel_id: B"}),
    );
    assert_eq!(reverse.payload["detail_name"], "Panel ID");
    assert!(!reverse.is_additive);
    let other = draft(
        &r,
        "home_write",
        json!({"op":"set_detail","name":"Nora","text":"install_year: 2022"}),
    );
    assert_eq!(other.op, "set_detail");
    assert_eq!(other.details[1].label, "Install year");
}

#[test]
fn auto_add_must_not_overwrite_a_detail() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let nora = r.store.find("Nora", 1).unwrap()[0].id.clone();
    r.store
        .set_free_detail(&sam, &nora, "Shoe size", "3", &SaveOptions::default())
        .unwrap();
    AskChangesPolicy {
        mode: AskChangesMode::AutoAdd,
        ..Default::default()
    }
    .save(&mut r.store)
    .unwrap();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s = script(vec![
        Reply::Calls(vec![
            (
                "home_write",
                json!({"op":"set_detail","name":"Nora","text":"Shoe size: 4"}),
            ),
            (
                "home_write",
                json!({"op":"update_entity","name":"Nora","text":"Coat size: 8"}),
            ),
        ]),
        Reply::Text("Size update."),
    ]);
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Update Nora's shoe size to 4 and add coat size 8",
        )
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    let row = r.store.row("entity", &nora).unwrap().unwrap();
    assert_eq!(row.detail("free:Shoe size").unwrap().as_text(), Some("3"));
    assert_eq!(line.proposals[0].status, ProposalStatus::Pending);
    assert_eq!(row.detail("free:Coat size").unwrap().as_text(), Some("8"));
    assert!(matches!(
        line.proposals[1].status,
        ProposalStatus::Applied { auto: true, .. }
    ));
}

#[test]
fn undo_should_restore_both_removed_items() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let list = crate::family_lists::groceries_id();
    let o = SaveOptions::default();
    r.store
        .add_list_items(
            &Who::person(sam.clone()),
            &list,
            &["Milk".into(), "Eggs".into()],
            &o,
        )
        .unwrap();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s = script(vec![
        Reply::Calls(vec![(
            "list_write",
            json!({"op":"remove_items","list":"Groceries","items":"Milk, Eggs"}),
        )]),
        Reply::Text("Review removal."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Remove milk and eggs")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    let id = &line.proposals[0].id;
    r.store
        .confirm_ask_proposal(&sam, &chat, &line.id, id, None, r.today, &o)
        .unwrap();
    assert!(r.store.list(&list).unwrap().unwrap().to_get.is_empty());
    let (card, _) = r
        .store
        .undo_ask_proposal(&sam, &chat, &line.id, id, &o)
        .unwrap();
    assert_eq!(card.status, ProposalStatus::Undone);
    assert_eq!(r.store.list(&list).unwrap().unwrap().to_get.len(), 2);
}

#[test]
fn notes_only_change_must_be_undoable() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let o = SaveOptions::default();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s = script(vec![
        Reply::Calls(vec![(
            "calendar_write",
            json!({"op":"update","title":"Dentist","notes":"Bring forms"}),
        )]),
        Reply::Text("Review note."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Add Bring forms to Dentist notes")
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    let id = &line.proposals[0].id;
    let (card, _) = r
        .store
        .confirm_ask_proposal(&sam, &chat, &line.id, id, None, r.today, &o)
        .unwrap();
    let id_event = RowId::parse(card.payload["event_id"].as_str().unwrap()).unwrap();
    let event = r.store.row("event", &id_event).unwrap().unwrap();
    assert_eq!(event.get("note").as_text(), Some("Bring forms"));
    r.store
        .undo_ask_proposal(&sam, &chat, &line.id, id, &o)
        .unwrap();
    assert!(r
        .store
        .row("event", &id_event)
        .unwrap()
        .unwrap()
        .get("note")
        .is_null());
}

#[test]
fn calendar_tools_refuse_malformed_or_inconsistent_times_before_review() {
    let d = dir();
    let r = riveras(&d.path().join("h.sqlite"));
    for op in ["add", "update"] {
        for (starts, ends) in [
            ("2026-11-27", "2026-11-27T17:00"),
            ("2026-11-27T10:00", "2026-11-27"),
            ("2026-11-27T09:00", "2026-11-27T08:00"),
            ("2026-11-28", "2026-11-27"),
            ("2026-11-27T25:00", "2026-11-28"),
            ("2026-11-27", "2026-11-28T13:80"),
            ("2026-11-27 08:00 UTC", "2026-11-27 09:00"),
        ] {
            let args = json!({"op":op, "title":"Dentist", "starts":starts, "ends":ends});
            assert!(
                proposals::propose(&r.store, "calendar_write", &args, r.today, "p".into())
                    .unwrap()
                    .is_err(),
                "{args}"
            );
        }
    }
    for args in [
        json!({"op":"add","title":"Grooming","starts":"2026-11-27","ends":false}),
        json!({"op":"add","title":"Grooming","starts":"2026-11-27","all_day":false}),
        json!({"op":"add","title":"Grooming","starts":"2026-11-27T08:00","all_day":true}),
        json!({"op":"add","title":"Grooming","starts":"2026-11-27","all_day":"false"}),
        json!({"op":"update","title":"Dentist","starts":"2026-11-27T14:00","all_day":true}),
        json!({"op":"update","title":"Dentist","ends":"2026-11-25T08:00"}),
        json!({"op":"add","title":"Grooming","starts":"2026-11-27T14:00","ends":"2026-11-27T15:00","end":"2026-11-27T16:00"}),
        json!({"op":"add","title":"Grooming","starts":"2026-11-27","date":"2026-11-28"}),
        json!({"op":"update","title":"Dentist","ends":3}),
        json!({"op":"remove","title":"Dentist","match_date":"2026-11-25T27:00"}),
    ] {
        assert!(
            proposals::propose(&r.store, "calendar_write", &args, r.today, "p".into())
                .unwrap()
                .is_err(),
            "{args}"
        );
    }
    for (starts, expected) in [
        ("2026-11-27", "2026-11-27"),
        ("2026-11-27 10:00", "2026-11-27T10:00"),
        ("tomorrow 10:00", "2026-11-25T10:00"),
        ("this friday", "2026-11-27"),
        ("next friday 10:00", "2026-12-04T10:00"),
        ("2026-11-27T10:00", "2026-11-27T10:00"),
    ] {
        let card = draft(
            &r,
            "calendar_write",
            json!({"op":"add", "title":"Grooming", "starts": starts}),
        );
        assert_eq!(card.payload["starts"], expected);
        let same = draft(
            &r,
            "calendar_write",
            json!({"op":"add", "title":"Grooming", "starts": starts,"start":expected,"ends":null}),
        );
        assert_eq!(same.payload, card.payload);
        let explicit = draft(
            &r,
            "calendar_write",
            json!({"op":"add", "title":"Grooming","starts": starts, "all_day": !expected.contains('T')}),
        );
        assert_eq!(explicit.payload, card.payload);
    }
    let change = draft(
        &r,
        "calendar_write",
        json!({"op":"update","title":"Dentist","match_date":"2026-11-25","starts":"2026-11-26 14:00","all_day":false}),
    );
    assert_eq!(change.payload["ends"], "2026-11-26T15:00");
}

#[test]
fn reviewed_days_keep_the_last_visible_day_across_edits() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    for (end, shown, edit, stored) in [
        ("2026-12-30", "2026-12-30", "2026-12-31", "2027-01-01"),
        ("2026-12-31", "2026-12-30", "2027-01-01", "2027-01-02"),
        ("2027-01-03", "2027-01-02", "2026-12-30", "2026-12-30"),
    ] {
        let mut card = draft(
            &r,
            "calendar_write",
            json!({
                "op":"add","title":"Break","starts":"2026-12-30","ends":end
            }),
        );
        let wire = json!(card);
        assert_eq!(wire["payload"]["ends"], end);
        assert_eq!(wire["edit_fields"][2]["last_day"], shown);
        let bad = [
            json!({"last_day":"2026-12-29"}),
            json!({"last_day":"2026-12-31","ends":"2027-01-01"}),
            json!({"last_day":"2026-12-31T09:00"}),
            json!({"last_day":"9999-12-31"}),
        ];
        for value in bad {
            assert!(proposals::commit_proposal(
                &mut r.store,
                &sam,
                &mut card,
                Some(&value),
                r.today,
                &SaveOptions::default()
            )
            .is_err());
            assert_eq!(json!(card), wire);
        }
        proposals::commit_proposal(
            &mut r.store,
            &sam,
            &mut card,
            Some(&json!({"last_day":edit})),
            r.today,
            &SaveOptions::default(),
        )
        .unwrap();
        assert_eq!(card.payload["ends"], stored);
        assert!(card.payload.get("last_day").is_none());
    }

    // When a person moves only the start, preserve the day the editor
    // still shows, including for each encoding of a one-day event.
    for end in ["2026-12-30", "2026-12-31"] {
        let mut card = draft(
            &r,
            "calendar_write",
            json!({"op":"add","title":"Stay","starts":"2026-12-30","ends":end}),
        );
        let before = json!(card);
        assert!(proposals::commit_proposal(
            &mut r.store,
            &sam,
            &mut card,
            Some(&json!({"starts":"2026-12-31"})),
            r.today,
            &SaveOptions::default(),
        )
        .is_err());
        assert_eq!(json!(card), before);
        proposals::commit_proposal(
            &mut r.store,
            &sam,
            &mut card,
            Some(&json!({"starts":"2026-12-29"})),
            r.today,
            &SaveOptions::default(),
        )
        .unwrap();
        assert_eq!(card.payload["ends"], "2026-12-31");
    }
}

#[test]
fn reviewed_all_day_cards_show_the_last_day_on_the_calendar() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let mut days = draft(
        &r,
        "calendar_write",
        json!({"op":"add","title":"School break","starts":"2026-11-25","ends":"2026-11-27"}),
    );
    assert_eq!(days.details[0].value, "Wednesday, 2026-11-25 (all day)");
    assert_eq!(days.details[1].label, "Ends");
    assert_eq!(days.details[1].value, "Thursday, 2026-11-26");
    let edit = json!({"ends":"2026-11-28"});
    proposals::commit_proposal(
        &mut r.store,
        &sam,
        &mut days,
        Some(&edit),
        r.today,
        &SaveOptions::default(),
    )
    .unwrap();
    assert_eq!(days.details[1].value, "Friday, 2026-11-27");
    assert_eq!(days.payload["ends"], "2026-11-28");
}

#[test]
fn a_pending_all_day_addition_from_an_earlier_chat_shows_the_full_range() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let mut card = draft(
        &r,
        "calendar_write",
        json!({"op":"add","title":"School break","starts":"2026-11-25","ends":"2026-11-28"}),
    );
    // Earlier versions stored only the starting day on the card.
    card.details.truncate(1);
    let payload = card.payload.clone();
    let chat = r.store.new_chat("School break").unwrap();
    r.store
        .finish_turn_full(
            &chat,
            "Review the dates.",
            &[],
            &[card],
            Ending::Answered,
            None,
        )
        .unwrap();
    let lines = r.store.chat_lines(&chat).unwrap();
    let restored = &lines[0].proposals[0];
    assert_eq!(restored.status, ProposalStatus::Pending);
    assert_eq!(restored.payload, payload);
    assert_eq!(restored.details.len(), 2);
    assert_eq!(restored.details[1].value, "Friday, 2026-11-27");
}

#[test]
fn confirming_an_old_calendar_card_cannot_default_an_invalid_end() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let mut card = draft(
        &r,
        "calendar_write",
        json!({"op":"add","title":"Grooming","starts":"2026-11-27T10:00"}),
    );
    card.payload["ends"] = json!("2026-11-27T17:60");
    assert!(proposals::commit_proposal(
        &mut r.store,
        &sam,
        &mut card,
        None,
        r.today,
        &SaveOptions::default()
    )
    .is_err());
    assert_eq!(card.status, ProposalStatus::Pending);
}

#[test]
fn moving_a_weekly_event_must_preserve_recurrence() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let o = SaveOptions::default();
    let event = r
        .store
        .add_event(
            Who::person(sam.clone()),
            &NewEvent {
                title: "Piano".into(),
                time: EventTime {
                    starts: Some(EventStart::parse("2026-11-26T16:00").unwrap()),
                    ends: Some(EventStart::parse("2026-11-26T17:30").unwrap()),
                    all_day: Some(false),
                    time_zone: Some("America/Denver".into()),
                    repeats: Some("FREQ=WEEKLY".into()),
                },
                place: None,
            },
            &o,
        )
        .unwrap()
        .event;
    for args in [
        json!({"op":"remove", "title":"Piano", "match_date":"2026-12-03"}),
        json!({"op":"move", "title":"Piano", "match_date":"2026-12-03", "starts":"2026-12-03T18:00"}),
        json!({"op":"remove", "title":"Piano", "starts":"2026-11-27"}),
        json!({"op":"remove", "title":"Piano", "match_date":"invalid"}),
    ] {
        assert!(
            proposals::propose(&r.store, "calendar_write", &args, r.today, "p".into())
                .unwrap()
                .is_err()
        );
    }
    let remove = draft(&r, "calendar_write", json!({"op":"remove","title":"Piano"}));
    assert_eq!(remove.confirm_label, "Remove entire series");
    assert!(!remove.is_additive);
    let mut p = draft(
        &r,
        "calendar_write",
        json!({
            "op":"update", "title":"Piano", "starts":"2026-11-26T23:00", "notes":"Bring music"
        }),
    );
    assert_eq!(p.confirm_label, "Update entire series");
    let saved = proposals::commit_proposal(&mut r.store, &sam, &mut p, None, r.today, &o).unwrap();
    let row = r.store.row("event", &event).unwrap().unwrap();
    assert_eq!(row.get("repeats").as_text(), Some("FREQ=WEEKLY"));
    assert_eq!(row.get("ends").as_text(), Some("2026-11-27T00:30"));
    assert_eq!(row.get("time_zone").as_text(), Some("America/Denver"));
    assert_eq!(row.get("note").as_text(), Some("Bring music"));
    r.store.undo(saved.entry.unwrap(), sam).unwrap();
    let row = r.store.row("event", &event).unwrap().unwrap();
    assert_eq!(row.get("starts").as_text(), Some("2026-11-26T16:00"));
    assert!(row.get("note").is_null());
}

#[test]
fn stopping_a_live_answer_keeps_undo_for_applied_additions() {
    stop_after_automatic_add(false);
}

#[test]
fn stopping_after_backgrounding_and_reopening_keeps_undo_for_applied_additions() {
    stop_after_automatic_add(true);
}

fn stop_after_automatic_add(restart: bool) {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let list = crate::family_lists::groceries_id();
    AskChangesPolicy {
        mode: AskChangesMode::AutoAdd,
        ..Default::default()
    }
    .save(&mut r.store)
    .unwrap();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s = script(vec![
        Reply::Calls(vec![
            (
                "list_write",
                json!({"op":"add_items","list":"Groceries","items":"Milk"}),
            ),
            ("calendar_write", json!({"op":"remove","title":"Dentist"})),
        ]),
        Reply::Hang,
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Add milk and remove Dentist")
        .unwrap();
    for _ in 0..1000 {
        let progress = asker
            .step_with(&mut r.store, &chat, r.today, model(&s))
            .unwrap();
        assert!(matches!(progress, Progress::Working { .. }));
        if s.seen.lock().unwrap().len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(r.store.list(&list).unwrap().unwrap().to_get.len(), 1);
    let (asker, mut store) = if restart {
        assert_eq!(asker.pause_running(), 1);
        drop(asker);
        drop(r);
        let reopened = Store::open(d.path().join("h.sqlite"), StoreOptions::default()).unwrap();
        (Asker::new(), reopened)
    } else {
        (asker, r.store)
    };

    // Stop drops the pending removal but keeps the saved addition, even with no answer text.
    asker.stop(&mut store, &chat).unwrap().unwrap();
    let lines = store.chat_lines(&chat).unwrap();
    let line = lines.last().unwrap();
    assert_eq!(line.ending, Some(Ending::Stopped));
    assert_eq!(line.proposals.len(), 1);
    assert!(matches!(
        line.proposals[0].status,
        ProposalStatus::Applied { auto: true, .. }
    ));
    store
        .undo_ask_proposal(
            &sam,
            &chat,
            &line.id,
            &line.proposals[0].id,
            &SaveOptions::default(),
        )
        .unwrap();
    assert!(store.list(&list).unwrap().unwrap().to_get.is_empty());
}

#[test]
fn a_stale_item_refuses_the_whole_list_card() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let who = Who::person(sam.clone());
    let o = SaveOptions::default();
    let mut add = draft(
        &r,
        "list_write",
        json!({
            "op":"create_list", "list":"Packing", "items":["Hat", "Coat"]
        }),
    );
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut add, None, r.today, &o).unwrap();
    assert_eq!(r.store.list(&saved.id).unwrap().unwrap().to_get.len(), 2);
    let mut remove = draft(
        &r,
        "list_write",
        json!({
            "op":"remove_items", "list":"Packing", "items":["Hat","Coat"]
        }),
    );
    let coat = RowId::parse(remove.payload["item_ids"][1].as_str().unwrap()).unwrap();
    let removed = r.store.remove_list_item(&who, &coat, &o).unwrap();
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut remove, None, r.today, &o).is_err()
    );
    let left = r.store.list(&saved.id).unwrap().unwrap().to_get;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].text, "Hat");
    r.store.undo(removed.entry.unwrap(), sam.clone()).unwrap();
    r.store.undo(saved.entry.unwrap(), sam).unwrap();
    assert!(!r.store.live("list", &saved.id).unwrap());
    assert!(r.store.rows("list_item", false).unwrap().is_empty());
}

#[test]
fn one_undo_reverts_both_fields_of_a_page_or_contact_card() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let o = SaveOptions::default();
    let mut page = draft(
        &r,
        "home_write",
        json!({
            "op":"update_entity", "name":"Nora", "new_name":"Nora Rivera", "text":"Shoe size: 3"
        }),
    );
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut page, None, r.today, &o).unwrap();
    let nora = r.store.row("entity", &saved.id).unwrap().unwrap();
    assert_eq!(nora.get("name").as_text(), Some("Nora Rivera"));
    assert_eq!(nora.detail("free:Shoe size").unwrap().as_text(), Some("3"));
    r.store.undo(saved.entry.unwrap(), sam.clone()).unwrap();
    let nora = r.store.row("entity", &saved.id).unwrap().unwrap();
    assert_eq!(nora.get("name").as_text(), Some("Nora"));
    assert!(nora.detail("free:Shoe size").is_none());

    let mut new_contact = draft(
        &r,
        "contact_write",
        json!({"op":"add", "label":"The Riveras", "tags":"family"}),
    );
    let added = proposals::commit_proposal(&mut r.store, &sam, &mut new_contact, None, r.today, &o)
        .unwrap();
    let mut edit = draft(
        &r,
        "contact_write",
        json!({
            "op":"update", "label":"The Riveras", "city":"Chicago", "tags":"friends"
        }),
    );
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut edit, None, r.today, &o).unwrap();
    let contact = r.store.contact_get(&added.id).unwrap().unwrap();
    assert_eq!(contact.city.as_deref(), Some("Chicago"));
    assert_eq!(contact.tags, ["friends"]);
    r.store.undo(saved.entry.unwrap(), sam).unwrap();
    let contact = r.store.contact_get(&added.id).unwrap().unwrap();
    assert!(contact.city.is_none());
    assert_eq!(contact.tags, ["family"]);
}

#[test]
fn household_field_aliases_change_one_fact_and_never_echo_protected_numbers() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let commit = |r: &mut Riveras, mut card: ActionProposal| {
        proposals::commit_proposal(
            &mut r.store,
            &sam,
            &mut card,
            None,
            r.today,
            &SaveOptions::default(),
        )
        .unwrap()
        .id
    };
    let oven = draft(
        &r,
        "home_write",
        json!({"op":"add_entity","name":"Kitchen oven","entity_type":"oven","fields_json":{"brand":"Samsung","serial_number":"001-C","model_number":"01.X"}}),
    );
    let id = commit(&mut r, oven);
    for (key, value, column) in [
        ("Brand", "Rivera", "make"),
        ("serialNumber", "007-Y", "serial"),
        ("model number", "00-42", "model"),
    ] {
        let card = draft(
            &r,
            "home_write",
            json!({"op":"set_detail","name":"Kitchen oven","key":key,"value":value}),
        );
        assert_eq!(card.op, "update_entity");
        assert!(!card.is_additive);
        assert_eq!(card.payload["fields"][column], value);
        commit(&mut r, card);
        assert_eq!(
            r.store
                .row("appliance", &id)
                .unwrap()
                .unwrap()
                .get(column)
                .as_text(),
            Some(value)
        );
    }
    assert!(r
        .store
        .row("entity", &id)
        .unwrap()
        .unwrap()
        .details
        .is_empty());
    let add = draft(
        &r,
        "home_write",
        json!({"op":"add_entity","name":"Rivera Cover","entity_type":"provider","role":"insurer","fields_json":{"policy_number":"RIV-12345678","coverage_type":"car_insurance"}}),
    );
    assert!(!add.is_additive);
    assert!(!json!(add.details).to_string().contains("RIV-12345678"));
    assert!(add
        .details
        .iter()
        .any(|field| field.value == "Car insurance"));
    let policy = commit(&mut r, add);
    for alias in ["policy_number", "member_id", "Account number"] {
        let card = draft(
            &r,
            "home_write",
            json!({"op":"set_detail","name":"Rivera Cover","text":format!("{alias}: RIV-87654321")}),
        );
        assert_eq!(card.op, "update_entity");
        assert!(!card.is_additive);
        let shown = json!(card.details).to_string();
        assert!(shown.contains("Replace saved number"));
        assert!(!shown.contains("RIV-87654321") && !shown.contains("RIV-12345678"));
        assert_eq!(card.payload["fields"]["account"], "RIV-87654321");
        if alias == "policy_number" {
            commit(&mut r, card);
        }
    }
    assert_eq!(
        r.store
            .row("provider", &policy)
            .unwrap()
            .unwrap()
            .get("account")
            .as_text(),
        Some("RIV-87654321")
    );
    for tool in ["entity_page", "history"] {
        let answer = tools::run(
            &r.store,
            tool,
            &json!({"name":"Rivera Cover","field":"policy_number"}),
            r.today,
        )
        .unwrap()
        .0;
        assert!(answer.contains("••••4321"), "{answer}");
        assert!(!answer.contains("RIV-87654321") && !answer.contains("RIV-12345678"));
    }
    for args in [
        json!({"op":"update_entity","name":"Rivera Cover","fields_json":{"member_id":"A","policy_number":"B"}}),
        json!({"op":"set_detail","name":"Kitchen oven","text":"member_id: A"}),
        json!({"op":"update_entity","name":"Kitchen oven","fields_json":{"brand":"A","make":"B"}}),
        json!({"op":"set_detail","name":"Kitchen oven","text":"Dryer venting: vented"}),
        json!({"op":"add_entity","name":"Second oven","entity_type":"oven","fields_json":{"dryer_venting":"vented"}}),
    ] {
        assert!(
            proposals::propose(&r.store, "home_write", &args, r.today, "t".into())
                .unwrap()
                .is_err()
        );
    }
}

#[test]
fn practice_names_and_known_subjects_resolve_without_guessing_a_similar_clinic() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    let clinic = |r: &mut Riveras, name: &str, practice: &str, vet: &str| {
        let mut card = draft(
            r,
            "home_write",
            json!({"op":"add_entity","entity_type":"provider","role":"vet","name":name,
            "fields_json":{"practice_name":practice,"preferred_vet":vet,"phone":"555-0189"}}),
        );
        proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &opts)
            .unwrap()
            .id
    };
    let lookup = |r: &Riveras| {
        tools::run(
            &r.store,
            "entity_page",
            &json!({"name":"Juniper Paws"}),
            r.today,
        )
        .unwrap()
        .0
    };
    assert!(!lookup(&r).contains("555-0142"));
    let first = clinic(&mut r, "Dr Rivera", "Juniper Paws", "Dr Eli");
    for name in ["Juniper Paws", "Dr Eli", "Dr Rivera"] {
        assert_eq!(r.store.find(name, 5).unwrap()[0].id, first);
        assert_eq!(r.store.best_entity(name).unwrap().unwrap().id, first);
    }
    assert!(lookup(&r).contains("555-0189"));
    let edit = json!({"op":"set_detail","name":"Juniper Paws","text":"Phone number: 555-0107"});
    let mut change = draft(&r, "home_write", edit.clone());
    assert_eq!(change.payload["entity_id"], json!(first));
    proposals::commit_proposal(&mut r.store, &sam, &mut change, None, r.today, &opts).unwrap();
    assert!(lookup(&r).contains("555-0107"));
    clinic(&mut r, "Dr Jo", "Juniper Paws", "Dr Jo");
    assert!(lookup(&r).contains("choices") && !lookup(&r).contains("555-"));
    assert!(
        proposals::propose(&r.store, "home_write", &edit, r.today, "t".into())
            .unwrap()
            .is_err()
    );
}

#[test]
fn a_typed_edit_uses_the_correct_value_type_and_updates_available_work() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let mut add = draft(
        &r,
        "home_write",
        json!({"op":"add_entity","entity_type":"fridge","name":"Blue fridge","fields_json":{"has_water_filter":true}}),
    );
    let id = proposals::commit_proposal(
        &mut r.store,
        &sam,
        &mut add,
        None,
        r.today,
        &SaveOptions::default(),
    )
    .unwrap()
    .id;
    let mut change = draft(
        &r,
        "home_write",
        json!({"op":"set_detail","name":"Blue fridge","key":"Has a water filter","value":false}),
    );
    assert!(!change.is_additive);
    assert!(change.details.iter().any(|field| field.value == "No"));
    proposals::commit_proposal(
        &mut r.store,
        &sam,
        &mut change,
        None,
        r.today,
        &SaveOptions::default(),
    )
    .unwrap();
    let page = r
        .store
        .entity_page(&id, r.today, &crate::StoredEvents(&r.store))
        .unwrap()
        .unwrap();
    assert!(page
        .typed
        .iter()
        .any(|d| d.id == "has_water_filter" && d.value == homefellow_protocol::Value::Bool(false)));
    assert!(page
        .service
        .unwrap()
        .options
        .iter()
        .all(|o| o.id != "water_filter"));
}

#[test]
fn household_intervals_round_trip_before_and_after_approval_and_undo() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    let mut add = draft(
        &r,
        "home_write",
        json!({
            "op":"add_entity","entity_type":"vehicle","role":"car","name":"Bluebird",
            "fields_json":{"kind":"car","oil_change_interval":"Every 6 months","fuel type":"gasoline"}
        }),
    );
    assert_eq!(add.payload["details"]["oil_change_every"], "P6M");
    assert!(add.details.iter().any(|f| f.value == "Every 6 months"));
    let car = proposals::commit_proposal(&mut r.store, &sam, &mut add, None, r.today, &opts)
        .unwrap()
        .id;
    let lookup = |r: &Riveras| {
        tools::run(
            &r.store,
            "entity_page",
            &json!({"name":"Bluebird"}),
            r.today,
        )
        .unwrap()
        .0
    };
    for (raw, stored, shown) in [
        ("6 months", "P6M", "Every 6 months"),
        ("P90D", "P90D", "Every 90 days"),
        ("every month", "P1M", "Every month"),
        ("Every 2 weeks", "P2W", "Every 2 weeks"),
        ("1 year", "P1Y", "Every year"),
        ("180 days", "P180D", "Every 180 days"),
    ] {
        let mut card = draft(
            &r,
            "home_write",
            json!({"op":"set_detail","name":"Bluebird","text":format!("Oil change every: {raw}")}),
        );
        assert!(!card.is_additive);
        assert_eq!(card.payload["detail_value"], stored);
        assert!(card.details.iter().any(|f| f.value == shown));
        assert!(lookup(&r).contains("Every 6 months"));
        let done = proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &opts)
            .unwrap();
        assert_eq!(
            r.store
                .row("entity", &car)
                .unwrap()
                .unwrap()
                .detail("oil_change_every"),
            Some(&homefellow_protocol::Value::text(stored))
        );
        let answer = lookup(&r);
        assert!(
            answer.contains(shown) && !answer.contains(stored),
            "{answer}"
        );
        if let Some(entry) = done.entry {
            r.store.undo(entry, sam.clone()).unwrap();
        }
    }
    for value in [
        "0 days",
        "10000 days",
        "6",
        "every months",
        "P1Y2M",
        "90 days 2 weeks",
        "5000 miles",
        "6 months or 5000 miles",
    ] {
        for args in [
            json!({"op":"set_detail","name":"Bluebird","text":format!("Oil change interval: {value}")}),
            json!({"op":"update_entity","name":"Bluebird","fields_json":{"oil_change_every":value}}),
            json!({"op":"add_entity","name":"Silver","entity_type":"car","fields_json":{"oil_change_every":value}}),
        ] {
            assert!(
                proposals::propose(&r.store, "home_write", &args, r.today, "bad".into())
                    .unwrap()
                    .is_err(),
                "{args}"
            );
        }
    }
    assert!(lookup(&r).contains("Every 6 months"));
    for args in [
        json!({"op":"set_detail","name":"Bluebird","text":"Inspection due: 2026-02-30"}),
        json!({"op":"set_detail","name":"Bluebird","text":"Kind: unrecognized"}),
        json!({"op":"update_entity","name":"Bluebird","new_name":"Pilot","fields_json":"{invalid"}),
        json!({"op":"add_entity","entity_type":"car","name":"Silver","fields_json":"[]"}),
        json!({"op":"set_detail","name":"Bluebird","text":"Oil grade: 0W-20","fields_json":{"year":2019}}),
        json!({"op":"set_detail","name":"Bluebrd","text":"Oil grade: 0W-20"}),
        json!({"op":"set_detail","name":"Blueb","text":"Oil grade: 0W-20"}),
    ] {
        assert!(
            proposals::propose(&r.store, "home_write", &args, r.today, "bad".into())
                .unwrap()
                .is_err(),
            "{args}"
        );
    }
    assert_eq!(r.store.find("Bluebrd", 1).unwrap()[0].id, car);
    let history = tools::run(
        &r.store,
        "history",
        &json!({"name":"Bluebird","field":"Oil change interval"}),
        r.today,
    )
    .unwrap()
    .0;
    assert!(
        history.contains("Every 6 months") && !history.contains("P6M"),
        "{history}"
    );
    let mut fuel = draft(
        &r,
        "home_write",
        json!({"op":"set_detail","name":"Bluebird","text":"Fuel type: electric"}),
    );
    assert!(!fuel.is_additive);
    assert_eq!(fuel.payload["core_key"], "powertrain");
    proposals::commit_proposal(&mut r.store, &sam, &mut fuel, None, r.today, &opts).unwrap();
    let answer = lookup(&r);
    assert!(
        answer.contains("Electric") && !answer.contains("Fuel type"),
        "{answer}"
    );
}

/// Return the id actually saved by the shared writer. Tests create collisions
/// on purpose so selecting the first search result cannot mask a bad target.
fn household_fixture(r: &mut Riveras, name: &str, fields: Json, details: Json) -> RowId {
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    r.store
        .add_entity_with(
            &sam,
            &serde_json::from_value(json!({"name":name,"fields":fields})).unwrap(),
            &serde_json::from_value(json!({"details":details})).unwrap(),
            &SaveOptions::default(),
        )
        .unwrap()
        .id
}

#[test]
fn after_a_tied_page_only_the_next_user_turn_can_select_a_target() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let car = household_fixture(
        &mut r,
        "Bluebird",
        json!({"type":"vehicle","kind":"car","year":2022}),
        json!({}),
    );
    let ctx = guidance::Context::read(&r.store, r.today, None).unwrap();
    assert!(ctx.things.iter().any(|s| s.contains("2 records")));
    assert!(!ctx.things.iter().any(|s| s.contains("Bluebird")));
    let update = json!({"op":"set_detail","name":"Bluebird","text":"Oil grade: 0W-20"});
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(r.store.find("Sam", 1).unwrap()[0].id.clone()));
    let s = script(vec![
        Reply::Calls(vec![("entity_page", json!({"name":"car"}))]),
        Reply::Calls(vec![("home_write", update.clone())]),
        Reply::Text("Which car?"),
        Reply::Calls(vec![("home_write", update)]),
        Reply::Text("Ready for review."),
    ]);
    let chat = asker
        .ask(&mut r.store, None, "Save the car's oil grade")
        .unwrap();
    let first = drive(&asker, &mut r, &chat, &s).unwrap();
    assert!(first.proposals.is_empty());
    let chat = asker.ask(&mut r.store, Some(&chat), "Bluebird").unwrap();
    let next = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(next.proposals.len(), 1);
    assert_eq!(next.proposals[0].payload["entity_id"], json!(car));
    assert_eq!(next.proposals[0].status, ProposalStatus::Pending);
}

#[test]
fn search_and_find_guard_even_unshown_choices_but_allow_other_changes() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let mut ids = Vec::new();
    for room in ["Basement", "Deck", "Garage", "Kitchen", "Shed", "Upstairs"] {
        ids.push(household_fixture(
            &mut r,
            &format!("{room} fridge"),
            json!({"type":"appliance", "kind":"fridge", "location":room}),
            json!({}),
        ));
    }
    for (tool, args) in [
        ("find_entity", json!({"name":"fridge"})),
        ("search", json!({"words":"fridge"})),
        ("entity_page", json!({"name":"fridge"})),
    ] {
        let mut unresolved = std::collections::BTreeSet::new();
        let (answer, _) =
            tools::run_for_turn(&r.store, tool, &args, r.today, &mut unresolved).unwrap();
        let value = serde_json::from_str::<Json>(&answer).unwrap();
        assert_eq!(value["truncated"], true, "{tool}: {answer}");
        assert!(!answer.contains("Upstairs") && !answer.contains(&ids[0].to_text()));
        assert!(ids.iter().all(|id| unresolved.contains(id)));
        let note = |name: &str| {
            draft(
                &r,
                "home_write",
                json!({"op":"add_note", "name": name, "text":"Check on Friday"}),
            )
        };
        assert!(note("Upstairs fridge").unresolved_page(&unresolved));
        assert!(!note("Biscuit").unresolved_page(&unresolved));
    }
}

#[test]
fn auto_add_holds_an_exact_guess_among_similar_items_for_review() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let car = household_fixture(
        &mut r,
        "Bluebird",
        json!({"type":"vehicle","kind":"car","year":2022}),
        json!({}),
    );
    AskChangesPolicy {
        mode: AskChangesMode::AutoAdd,
        ..Default::default()
    }
    .save(&mut r.store)
    .unwrap();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(r.store.find("Sam", 1).unwrap()[0].id.clone()));
    let s = script(vec![
        Reply::Calls(vec![
            (
                "home_write",
                json!({"op":"set_detail","name":"Bluebird","text":"Oil grade: 0W-20"}),
            ),
            (
                "home_write",
                json!({"op":"add_note","name":"Bluebird","text":"Spare key in drawer"}),
            ),
        ]),
        Reply::Text("Ready for review."),
    ]);
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "Save the car's oil grade and a note about the key",
        )
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.proposals.len(), 2);
    for card in line.proposals {
        assert!(card.is_additive && card.title.contains("2022"));
        assert_eq!(card.status, ProposalStatus::Pending);
    }
    assert!(r
        .store
        .row("entity", &car)
        .unwrap()
        .unwrap()
        .detail("oil_grade")
        .is_none());
    assert!(r.store.notes(&car).unwrap().is_empty());
}

mod providers;

#[test]
fn a_provider_link_must_identify_one_pending_provider() {
    let d = dir();
    let r = riveras(&d.path().join("h.sqlite"));
    let provider = |name: &str| {
        draft(
            &r,
            "home_write",
            json!({
                "op":"add_entity", "entity_type":"provider", "name":name, "role":"mechanic"
            }),
        )
    };
    let mut pending = vec![provider("Cedar Ridge North"), provider("Cedar Ridge South")];
    let link = |name: &str, pending: &[ActionProposal]| {
        proposals::propose_with_pending(
            &r.store,
            "home_write",
            &json!({
                "op":"link_provider", "name":"household", "provider":name, "role":"mechanic"
            }),
            r.today,
            "test".into(),
            pending,
        )
        .unwrap()
    };
    assert!(link("Cedar Ridge", &pending).is_err());
    assert_eq!(
        link("cedar ridge south", &pending).unwrap().payload["provider_name"],
        "Cedar Ridge South"
    );
    pending.push(provider("Cedar Ridge South"));
    assert!(link("Cedar Ridge South", &pending).is_err());
}

#[test]
fn generic_household_words_never_pick_the_default_name_or_the_only_renewal() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let car = household_fixture(
        &mut r,
        "The car",
        json!({"type":"vehicle","kind":"car","make":"Honda","model":"Pilot","year":2022,"vin":"never-show-vin"}),
        json!({}),
    );
    let fridge = |r: &mut Riveras, name: &str, room: &str| {
        household_fixture(
            r,
            name,
            json!({"type":"appliance","kind":"fridge","location":room,"serial":"never-show-serial"}),
            json!({}),
        )
    };
    let kitchen = fridge(&mut r, "The fridge", "Kitchen");
    fridge(&mut r, "Drinks", "Garage");
    for q in ["car", "Honda", "fridge", "refrigerator"] {
        let args = json!({"name": q});
        let (text, chip) = tools::run(&r.store, "entity_page", &args, r.today).unwrap();
        assert!(
            chip.entity.is_none() && text.contains("choices"),
            "{q} {text}"
        );
        assert!(tools::preview(&r.store, "entity_page", &args)
            .entity
            .is_none());
        assert!(!text.contains("never-show"));
        let update = json!({"op":"set_detail","name":q,"text":"Model: 001-A"});
        assert!(
            proposals::propose(&r.store, "home_write", &update, r.today, "test".into())
                .unwrap()
                .is_err(),
            "{q}"
        );
    }
    for (q, id) in [("2022 Pilot", &car), ("Kitchen fridge", &kitchen)] {
        assert_eq!(r.store.household_match(q).unwrap().unwrap().id, *id);
        assert_eq!(r.store.household_edit_target(q).unwrap().unwrap().id, *id);
    }
    let search = |q: &str| {
        let (text, chip) = tools::run(&r.store, "search", &json!({"words":q}), r.today).unwrap();
        assert!(chip.entity.is_none() && !text.contains("never-show"));
        serde_json::from_str::<Json>(&text).unwrap()["result"].clone()
    };
    let page = tools::run(&r.store, "entity_page", &json!({"name": "car"}), r.today)
        .unwrap()
        .0;
    let result = &serde_json::from_str::<Json>(&page).unwrap()["result"];
    let pilot = result["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["name"] == "The car")
        .unwrap();
    let missing = pilot["not_recorded"].as_array().unwrap();
    assert!(missing.contains(&json!(crate::labels::label("registration_expires"))));
    assert!(!missing.contains(&json!("Make")));
    let hits = search("car registration expire");
    assert!(
        hits["choices"].as_array().unwrap().len() >= 2 && hits["clarify"].is_string(),
        "{hits}"
    );
    assert!(hits["choices"].to_string().contains("The car"));
    assert!(!hits["todos"].as_array().unwrap().is_empty(), "{hits}");
    assert!(search("Kitchen fridge").get("choices").is_none());
    let hidden = r
        .store
        .lookup_without_private(
            "search",
            &json!({"words":"fridge"}),
            r.today,
            &crate::StoredEvents(&r.store),
        )
        .unwrap();
    assert!(hidden.result.get("choices").is_none());
    let unit = household_fixture(
        &mut r,
        "The oven",
        json!({"type":"appliance","kind":"oven","make":"GE"}),
        json!({"installed_between":"2021/"}),
    );
    household_fixture(
        &mut r,
        "Upstairs",
        json!({"type":"appliance","kind":"oven"}),
        json!({}),
    );
    assert_eq!(
        r.store
            .household_edit_target("GE oven")
            .unwrap()
            .unwrap()
            .id,
        unit
    );
    let oven = tools::run(&r.store, "entity_page", &json!({"name":"GE oven"}), r.today)
        .unwrap()
        .0;
    let value = serde_json::from_str::<Json>(&oven).unwrap();
    assert!(value["result"].get("not_recorded").is_none());
    assert!(value["result"]["details"].to_string().contains("2021"));
}

#[test]
fn household_provider_lookups_honor_subject_and_coverage_before_offering_a_phone() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let jo = r.store.find("Jo", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    let vet = household_fixture(
        &mut r,
        "Juniper Paws West",
        json!({"type":"provider","does":"vet","phone":"555-0103"}),
        json!({"practitioner_name":"Dr Jo"}),
    );
    let policy = |r: &mut Riveras, coverage: &str, phone: &str| {
        household_fixture(
            r,
            "Family Mutual",
            json!({"type":"provider","does":"insurer","phone":phone,"account":"protected-0001"}),
            json!({"coverage_type":coverage}),
        )
    };
    let health = policy(&mut r, "health_insurance", "555-0143");
    let dental = policy(&mut r, "dental_insurance", "555-0144");
    let link = r
        .store
        .add_use(&sam, Some(&jo), &health, "insurer", &opts)
        .unwrap();
    r.store
        .add_use(&sam, Some(&jo), &dental, "insurer", &opts)
        .unwrap();
    for (query, expected) in [
        ("Jo health insurance", &health),
        ("Jo’s medical insurance", &health),
        ("Family Mutual (Health insurance)", &health),
        ("Jo dental insurance", &dental),
        ("Dr Jo", &vet),
    ] {
        let hits = r.store.find(query, 5).unwrap();
        assert_eq!(&hits[0].id, expected, "{query}");
        if expected != &vet {
            assert!(!hits.iter().any(|h| h.id == vet));
        }
        let args = json!({"name":query});
        let (result, chip) = tools::run(&r.store, "entity_page", &args, r.today).unwrap();
        assert_eq!(chip.entity, Some(expected.to_text()), "{query} {result}");
        assert_eq!(
            tools::preview(&r.store, "entity_page", &args).entity,
            chip.entity
        );
        assert!(!result.contains("protected-0001"));
    }
    assert!(r.store.find("Jo life insurance", 5).unwrap().is_empty());
    let update = |q: &str| json!({"op":"set_detail","name":q,"text":"Phone number: 555-0199"});
    assert!(proposals::propose(
        &r.store,
        "home_write",
        &update("Jo insurance"),
        r.today,
        "ambiguous".into()
    )
    .unwrap()
    .is_err());
    let mut card = draft(&r, "home_write", update("Jo health insurance"));
    assert_eq!(card.payload["entity_id"], json!(health));
    assert!(
        card.title.contains("Jo")
            && card.title.contains("Family Mutual")
            && card.title.contains("Health insurance")
    );
    proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &opts).unwrap();
    for (id, number) in [
        (&health, "555-0199"),
        (&dental, "555-0144"),
        (&vet, "555-0103"),
    ] {
        assert_eq!(
            r.store
                .row("provider", id)
                .unwrap()
                .unwrap()
                .get("phone")
                .as_text(),
            Some(number)
        );
    }
    r.store.remove_use(&sam, &link.id, &opts).unwrap();
    assert!(r.store.find("Jo health insurance", 5).unwrap().is_empty());
    assert!(r
        .store
        .household_match("Jo health insurance")
        .unwrap()
        .is_none());
    assert!(proposals::propose(
        &r.store,
        "home_write",
        &update("Jo health insurance"),
        r.today,
        "missing".into()
    )
    .unwrap()
    .is_err());
}

#[test]
fn household_choices_distinguish_similar_items_without_giving_up_private_fields() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    let lookup = |r: &Riveras, name: &str| {
        tools::run(&r.store, "entity_page", &json!({"name":name}), r.today).unwrap()
    };
    let mut policies = Vec::new();
    for (name, year) in [("Bluebird", 2022), ("Silver", 2018)] {
        let car = household_fixture(
            &mut r,
            name,
            json!({"type":"vehicle","kind":"car","make":"Honda","model":"Pilot","year":year,"vin":"never-show-vin"}),
            json!({}),
        );
        let insurer = household_fixture(
            &mut r,
            "Rivera Mutual",
            json!({"type":"provider","does":"insurer","phone":"555-0101","account":"never-show-account"}),
            json!({"coverage_type":"car_insurance"}),
        );
        r.store
            .add_use(&sam, Some(&car), &insurer, "insurer", &opts)
            .unwrap();
        for query in [
            format!("{year} Honda Pilot"),
            format!("{name} ({year})"),
            format!("Honda Pilot ({year})"),
        ] {
            assert_eq!(lookup(&r, &query).1.entity, Some(car.to_text()), "{query}");
        }
        policies.push(insurer);
    }
    for query in [
        "car insurance",
        "Rivera Mutual (Car insurance)",
        "Pilot insurance",
        "Pilot",
    ] {
        let (result, chip) = lookup(&r, query);
        assert!(
            chip.entity.is_none() && result.contains("choices"),
            "{query} {result}"
        );
        assert!(
            result.contains("Bluebird") && result.contains("Silver"),
            "{result}"
        );
        assert!(
            !result.contains("never-show")
                && !result.contains("555-")
                && !result.contains(&policies[0].to_text())
        );
        if query == "Pilot" {
            assert!(result.contains("2022") && result.contains("2018"));
        }
    }
    for (index, name) in ["Bluebird", "Silver"].iter().enumerate() {
        let label = format!("Rivera Mutual (Car insurance, {name})");
        assert_eq!(lookup(&r, &label).1.entity, Some(policies[index].to_text()));
        assert_eq!(
            r.store.household_edit_target(&label).unwrap().unwrap().id,
            policies[index]
        );
    }
    assert_eq!(
        lookup(&r, "2022 Pilot insurance").1.entity,
        Some(policies[0].to_text())
    );
    assert!(lookup(&r, "2020 Honda Pilot").1.entity.is_none());
    for (patient, doc) in [("Eli", "Dr Vale"), ("Nora", "Dr Sam")] {
        let person = r.store.find(patient, 1).unwrap()[0].id.clone();
        let clinic = household_fixture(
            &mut r,
            "Oak Dental",
            json!({"type":"provider","does":"dentist"}),
            json!({"practitioner_name":doc}),
        );
        r.store
            .add_use(&sam, Some(&person), &clinic, "dentist", &opts)
            .unwrap();
    }
    for (patient, doctor) in [("Eli", "Dr Vale"), ("Nora", "Dr Sam")] {
        let label = format!("Oak Dental ({patient})");
        let (text, chip) = lookup(&r, &label);
        assert!(text.contains(doctor), "{text}");
        assert_eq!(
            chip.entity,
            Some(
                r.store
                    .household_edit_target(&label)
                    .unwrap()
                    .unwrap()
                    .id
                    .to_text()
            )
        );
    }
    let (result, chip) = lookup(&r, "Oak Dental");
    assert!(
        chip.entity.is_none()
            && result.contains("Nora")
            && result.contains("Eli")
            && result.contains("Dr Sam")
            && result.contains("Dr Vale"),
        "{result}"
    );
    for room in ["Kitchen", "Garage"] {
        let fridge = household_fixture(
            &mut r,
            "The fridge",
            json!({"type":"appliance","kind":"fridge","location":room,"make":"LG","serial":"never-show-serial"}),
            json!({}),
        );
        for query in [
            format!("LG fridge ({room})"),
            format!("Fridge ({room})"),
            format!("{room} fridge"),
        ] {
            assert_eq!(
                lookup(&r, &query).1.entity,
                Some(fridge.to_text()),
                "{query}"
            );
        }
    }
    let edit = |name: &str| json!({"op":"set_detail","name":name,"text":"Model: 001-A"});
    for name in ["fridge", "attic fridge", "Fridge (Pantry)"] {
        assert!(proposals::propose(
            &r.store,
            "home_write",
            &edit(name),
            r.today,
            "refuse".into()
        )
        .unwrap()
        .is_err());
    }
    let card = draft(&r, "home_write", edit("LG fridge (Garage)"));
    assert!(card.title.contains("Garage"));
    let washer = household_fixture(
        &mut r,
        "Laundry",
        json!({"type":"appliance","kind":"washer"}),
        json!({}),
    );
    assert_eq!(
        lookup(&r, "washing machine").1.entity,
        Some(washer.to_text())
    );
    // A name with different spacing outranks a model in lookup. Discarding
    // the near name for an edit must not redirect that edit to the model.
    let named = household_fixture(
        &mut r,
        "CityBike",
        json!({"type":"vehicle","kind":"car"}),
        json!({}),
    );
    household_fixture(
        &mut r,
        "Commuter",
        json!({"type":"vehicle","kind":"car","model":"City Bike"}),
        json!({}),
    );
    assert_eq!(lookup(&r, "City Bike").1.entity, Some(named.to_text()));
    assert!(r
        .store
        .household_edit_target("City Bike")
        .unwrap()
        .is_none());
    assert!(r.store.household_edit_target("Bike").unwrap().is_none());
}

#[test]
fn household_card_does_not_overwrite_a_correction_or_accept_another_target() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let oven = household_fixture(
        &mut r,
        "Kitchen oven",
        json!({"type":"appliance","kind":"oven"}),
        json!({}),
    );
    let args =
        json!({"op":"update_entity","name":"Kitchen oven","fields_json":{"installed":"2022"}});
    let mut card = draft(&r, "home_write", args.clone());
    let opts = SaveOptions::default();
    assert!(proposals::commit_proposal(
        &mut r.store,
        &sam,
        &mut card,
        Some(&json!({"entity_id":sam.to_text()})),
        r.today,
        &opts
    )
    .is_err());
    let mut newer = draft(
        &r,
        "home_write",
        json!({"op":"update_entity","name":"Kitchen oven","fields_json":{"installed":"2024"}}),
    );
    proposals::commit_proposal(&mut r.store, &sam, &mut newer, None, r.today, &opts).unwrap();
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &opts).is_err()
    );
    let mut ambiguous = draft(&r, "home_write", args);
    household_fixture(
        &mut r,
        "Kitchen oven",
        json!({"type":"appliance","kind":"oven"}),
        json!({}),
    );
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut ambiguous, None, r.today, &opts)
            .is_err()
    );
    assert_eq!(
        r.store
            .row("appliance", &oven)
            .unwrap()
            .unwrap()
            .get("installed")
            .as_text(),
        Some("2024")
    );
}

#[test]
fn editing_a_note_requires_an_unambiguous_unchanged_original() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let id = household_fixture(
        &mut r,
        "Kitchen oven",
        json!({"type":"appliance","kind":"oven"}),
        json!({}),
    );
    let opts = SaveOptions::default();
    let first = r
        .store
        .add_note(&sam, &id, r.today, "Replaced door", &opts)
        .unwrap();
    let args = json!({"op":"update_note","name":"Kitchen oven","text":"Replaced lamp"});
    let mut single = draft(&r, "home_write", args.clone());
    r.store
        .add_note(&sam, &id, r.today, "Replaced lamp", &opts)
        .unwrap();
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut single, None, r.today, &opts).is_err()
    );
    for needle in [None, Some("Replaced"), Some("missing")] {
        let mut ambiguous = args.clone();
        ambiguous["match_text"] = json!(needle);
        assert!(
            proposals::propose(&r.store, "home_write", &ambiguous, r.today, "test".into())
                .unwrap()
                .is_err()
        );
    }
    let mut precise = args;
    precise["match_text"] = json!("door");
    let mut card = draft(&r, "home_write", precise);
    r.store
        .change_note(&sam, &first.id, None, Some("Replaced door seal"), &opts)
        .unwrap();
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &opts).is_err()
    );
    assert!(r
        .store
        .notes(&id)
        .unwrap()
        .iter()
        .any(|n| n.text == "Replaced door seal"));
}

#[test]
fn edited_household_card_title_is_never_a_stored_field() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let mut card = draft(
        &r,
        "home_write",
        json!({"op":"add_entity","name":"Whiskers","entity_type":"animal","role":"cat"}),
    );
    let opts = SaveOptions::default();
    let wrong = json!({"name":"Pepper","title":"Whiskers"});
    assert!(proposals::commit_proposal(
        &mut r.store,
        &sam,
        &mut card,
        Some(&wrong),
        r.today,
        &opts
    )
    .is_err());
    assert_eq!(card.title, "Whiskers");
    let edits = json!({"name":"Pepper","title":"Pepper"});
    let result =
        proposals::commit_proposal(&mut r.store, &sam, &mut card, Some(&edits), r.today, &opts)
            .unwrap();
    assert_eq!(card.title, "Pepper");
    assert!(card.payload.get("title").is_none());
    assert_eq!(
        r.store.entity_name(&result.id).unwrap().as_deref(),
        Some("Pepper")
    );

    let mut note = draft(
        &r,
        "home_write",
        json!({"op":"add_note","name":"Pepper","text":"First draft"}),
    );
    let edits = json!({"text":"Corrected"});
    proposals::commit_proposal(&mut r.store, &sam, &mut note, Some(&edits), r.today, &opts)
        .unwrap();
    assert!(note
        .details
        .iter()
        .any(|f| f.label == "Note" && f.value == "Corrected"));
    assert_eq!(r.store.notes(&result.id).unwrap()[0].text, "Corrected");
}

#[test]
fn turned_off_apps_reject_new_and_previously_drafted_cards() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    for (app, tool, args) in [
        (
            "lists",
            "list_write",
            json!({"op":"add_items","list":"Groceries","items":"Apricots"}),
        ),
        (
            "contacts",
            "contact_write",
            json!({"op":"add","label":"The Riveras","tags":"family"}),
        ),
        (
            "chores",
            "todo_write",
            json!({"op":"add_chore","title":"Feed Biscuit","who":"Nora"}),
        ),
        (
            "chores",
            "todo_write",
            json!({"op":"add_reward","title":"Family movie","stars":5}),
        ),
    ] {
        let mut pending = draft(&r, tool, args.clone());
        r.store.set_household_app(&sam, app, false, &opts).unwrap();
        assert!(
            proposals::propose(&r.store, tool, &args, r.today, "another".into())
                .unwrap()
                .is_err(),
            "{app}"
        );
        assert!(
            matches!(
                proposals::commit_proposal(&mut r.store, &sam, &mut pending, None, r.today, &opts),
                Err(crate::CoreError::Refused(
                    crate::edits::Refusal::RecordChanged
                ))
            ),
            "{app}"
        );
        r.store.set_household_app(&sam, app, true, &opts).unwrap();
        let mut fresh = draft(&r, tool, args);
        let done = proposals::commit_proposal(&mut r.store, &sam, &mut fresh, None, r.today, &opts)
            .unwrap();
        assert!(done.entry.is_some());
    }
}

#[test]
fn turned_off_app_rows_are_absent_from_direct_and_combined_tools() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let opts = SaveOptions::default();
    for (tool, args) in [
        (
            "list_write",
            json!({"op":"add_items","list":"Groceries","items":"Apricots"}),
        ),
        (
            "contact_write",
            json!({"op":"add","label":"The Riveras","tags":"family"}),
        ),
        (
            "todo_write",
            json!({"op":"add_chore","title":"Feed Biscuit","who":"Nora"}),
        ),
    ] {
        let mut card = draft(&r, tool, args);
        proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &opts).unwrap();
    }
    for enabled in [true, false, true] {
        for app in ["lists", "chores", "contacts"] {
            r.store
                .set_household_app(&sam, app, enabled, &opts)
                .unwrap();
        }
        for (tool, args, fact) in [
            ("lists", json!({"list":"Groceries"}), "Apricots"),
            ("search", json!({"words":"Apricots"}), "Apricots"),
            ("address_book", json!({}), "The Riveras"),
            ("todos", json!({"about":"Nora"}), "Feed Biscuit"),
            ("whats_on", json!({}), "Feed Biscuit"),
        ] {
            let result = r
                .store
                .lookup(tool, &args, r.today, &crate::StoredEvents(&r.store))
                .unwrap()
                .result;
            assert_eq!(
                result.to_string().contains(fact),
                enabled,
                "{tool} {result}"
            );
        }
    }
}

fn grocery_card(r: &mut Riveras) -> (RowId, String, String) {
    let card = draft(
        r,
        "list_write",
        json!({"op":"add_items", "list":"Groceries", "items":"Milk"}),
    );
    let chat = r.store.new_chat("Groceries").unwrap();
    let line = r
        .store
        .finish_turn_full(
            &chat,
            "Check the list.",
            &[],
            &[card],
            Ending::Answered,
            None,
        )
        .unwrap();
    (chat, line.id, line.proposals[0].id.clone())
}

#[test]
fn review_card_keeps_confirmation_and_undo_with_the_household_change() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let (chat, message, id) = grocery_card(&mut r);
    let today = r.today;
    let groceries = |s: &Store| {
        s.list(&crate::family_lists::groceries_id())
            .unwrap()
            .unwrap()
            .to_get
            .len()
    };
    let confirm = |s: &mut Store| {
        s.confirm_ask_proposal(
            &sam,
            &chat,
            &message,
            &id,
            None,
            today,
            &SaveOptions::token("review-one"),
        )
    };
    let undo = |s: &mut Store| {
        s.undo_ask_proposal(&sam, &chat, &message, &id, &SaveOptions::token("undo-one"))
    };
    let interrupt = |s: &Store| {
        s.conn.execute_batch("CREATE TEMP TRIGGER stop_card BEFORE UPDATE OF looked_up ON chat_message BEGIN SELECT RAISE(ABORT, 'interrupted'); END;").unwrap()
    };
    interrupt(&r.store);
    assert!(confirm(&mut r.store).is_err());
    assert_eq!(groceries(&r.store), 0);
    assert_eq!(
        r.store.chat_lines(&chat).unwrap()[0].proposals[0].status,
        ProposalStatus::Pending
    );
    r.store
        .conn
        .execute_batch("DROP TRIGGER stop_card")
        .unwrap();
    let (_, saved) = confirm(&mut r.store).unwrap();
    assert!(saved.entry.is_some());
    assert!(!saved.repeated);
    assert_eq!(groceries(&r.store), 1);
    interrupt(&r.store);
    assert!(undo(&mut r.store).is_err());
    assert_eq!(groceries(&r.store), 1);
    assert!(matches!(
        r.store.chat_lines(&chat).unwrap()[0].proposals[0].status,
        ProposalStatus::Applied { .. }
    ));
    r.store
        .conn
        .execute_batch("DROP TRIGGER stop_card")
        .unwrap();
    undo(&mut r.store).unwrap();
    assert_eq!(groceries(&r.store), 0);
    assert_eq!(
        r.store.chat_lines(&chat).unwrap()[0].proposals[0].status,
        ProposalStatus::Undone
    );
}

#[test]
fn review_card_protects_the_displayed_list_and_rejects_malformed_edits() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let (chat, message, id) = grocery_card(&mut r);
    let opts = SaveOptions::default();
    let packing = r
        .store
        .add_list(&Who::person(sam.clone()), "Packing", None, &opts)
        .unwrap()
        .id;
    for payload in [
        json!({"list_id":packing.to_text()}),
        json!({"items":["Milk",42]}),
        json!({"op":"remove"}),
        json!({"items":[]}),
        json!({"items":null}),
        json!({"items":["  "]}),
        json!([]),
    ] {
        let result = r.store.confirm_ask_proposal(
            &sam,
            &chat,
            &message,
            &id,
            Some(&payload),
            r.today,
            &opts,
        );
        assert!(r.store.list(&packing).unwrap().unwrap().to_get.is_empty());
        assert!(r
            .store
            .list(&crate::family_lists::groceries_id())
            .unwrap()
            .unwrap()
            .to_get
            .is_empty());
        assert!(result.is_err(), "{payload}");
        assert_eq!(
            r.store.chat_lines(&chat).unwrap()[0].proposals[0].status,
            ProposalStatus::Pending
        );
    }
    r.store
        .confirm_ask_proposal(
            &sam,
            &chat,
            &message,
            &id,
            Some(&json!({"items":["Oat milk"]})),
            r.today,
            &opts,
        )
        .unwrap();
    assert_eq!(
        r.store
            .list(&crate::family_lists::groceries_id())
            .unwrap()
            .unwrap()
            .to_get[0]
            .text,
        "Oat milk"
    );
}

#[test]
fn review_card_allows_another_shopper_to_add_but_rechecks_a_rename_or_later_tick() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let who = Who::person(sam.clone());
    let o = SaveOptions::default();
    let id = r.store.add_list(&who, "Packing", None, &o).unwrap().id;
    let add = || json!({"op":"add_items","list":"Packing","items":"Hat"});
    let mut card = draft(&r, "list_write", add());
    let coat = r
        .store
        .add_list_items(&who, &id, &["Coat".into()], &o)
        .unwrap()
        .id;
    let hat = proposals::commit_proposal(&mut r.store, &sam, &mut card, None, r.today, &o)
        .unwrap()
        .id;
    assert_eq!(r.store.list(&id).unwrap().unwrap().to_get.len(), 2);
    r.store.tick_list_item(&who, &coat, true, &o).unwrap();
    let mut clear = draft(
        &r,
        "list_write",
        json!({"op":"clear_ticked","list":"Packing"}),
    );
    assert_eq!(clear.payload["items"], json!(["Coat"]));
    r.store.tick_list_item(&who, &hat, true, &o).unwrap();
    assert!(proposals::commit_proposal(&mut r.store, &sam, &mut clear, None, r.today, &o).is_err());
    assert_eq!(r.store.list(&id).unwrap().unwrap().ticked.len(), 2);
    let mut reviewed = draft(
        &r,
        "list_write",
        json!({"op":"clear_ticked","list":"Packing"}),
    );
    let done =
        proposals::commit_proposal(&mut r.store, &sam, &mut reviewed, None, r.today, &o).unwrap();
    assert!(r.store.list(&id).unwrap().unwrap().ticked.is_empty());
    r.store.undo(done.entry.unwrap(), sam.clone()).unwrap();
    assert_eq!(r.store.list(&id).unwrap().unwrap().ticked.len(), 2);
    let mut more = draft(&r, "list_write", add());
    r.store
        .change_list(&who, &id, Some("School"), None, &o)
        .unwrap();
    assert!(proposals::commit_proposal(&mut r.store, &sam, &mut more, None, r.today, &o).is_err());
    assert!(r.store.list(&id).unwrap().unwrap().to_get.is_empty());
}

#[test]
fn review_card_is_personal_and_leaves_the_other_cards_alone() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let (chat, message, id) = grocery_card(&mut r);
    r.store.hide_private.set(true);
    assert!(r.store.dismiss_ask_proposal(&chat, &message, &id).is_err());
    assert!(r
        .store
        .confirm_ask_proposal(
            &sam,
            &chat,
            &message,
            &id,
            None,
            r.today,
            &SaveOptions::default()
        )
        .is_err());
    r.store.hide_private.set(false);
    let read = |s: &Store| -> Json {
        let raw: String = s
            .conn
            .query_row(
                "SELECT looked_up FROM chat_message WHERE id=?1",
                [&message],
                |row| row.get(0),
            )
            .unwrap();
        serde_json::from_str(&raw).unwrap()
    };
    let mut doc = read(&r.store);
    let other = json!({"id":"other","domain":"future"});
    doc["proposals"][0]["extra"] = json!(7);
    doc["proposals"].as_array_mut().unwrap().push(other.clone());
    r.store
        .conn
        .execute(
            "UPDATE chat_message SET looked_up=?1 WHERE id=?2",
            [&doc.to_string(), &message],
        )
        .unwrap();
    let (card, _) = r
        .store
        .confirm_ask_proposal(
            &sam,
            &chat,
            &message,
            &id,
            Some(&json!({"items":["Milk","Pears"]})),
            r.today,
            &SaveOptions::default(),
        )
        .unwrap();
    assert_eq!(card.confirm_label, "Add 2 items");
    assert_eq!(card.details.last().unwrap().value, "Milk, Pears");
    let saved = read(&r.store);
    assert_eq!(saved["proposals"][0]["extra"], 7);
    assert_eq!(saved["proposals"][1], other);
    assert_eq!(r.store.chat_lines(&chat).unwrap()[0].proposals, vec![card]);
}

#[test]
fn review_card_updates_the_task_the_title_and_one_undo() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let o = SaveOptions::default();
    let mut change = draft(
        &r,
        "todo_write",
        json!({"op":"update","title":"registration","due":"2026-12-10"}),
    );
    let card = serde_json::to_value(&change).unwrap();
    let keys: Vec<_> = card["edit_fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|input| input["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["title", "due", "notes"]);
    for bad in [
        json!({"due":"2026-02-30"}),
        json!({"title":"   "}),
        json!({"due": false}),
        json!({"notes":null}),
        json!({"title":"Registration","new_title":"License"}),
    ] {
        assert!(proposals::commit_proposal(
            &mut r.store,
            &sam,
            &mut change,
            Some(&bad),
            r.today,
            &o
        )
        .is_err());
        assert_eq!(serde_json::to_value(&change).unwrap(), card);
    }
    let update = json!({"title":"Renew registration","due":"2026-12-09","notes":"Bring forms"});
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut change, Some(&update), r.today, &o)
            .unwrap();
    let due = |s: &Store| {
        s.due_on(r.today, &crate::occurrences::CalendarEvents(s))
            .unwrap()[&saved.id]
            .due
    };
    assert_eq!(due(&r.store), Some(day("2026-12-09")));
    let facts = r.store.todo_facts().unwrap();
    assert_eq!(facts[&saved.id].title, change.title);
    assert_eq!(change.title, "Renew registration");
    assert_eq!(facts[&saved.id].note.as_deref(), Some("Bring forms"));
    r.store.undo(saved.entry.unwrap(), sam).unwrap();
    assert_eq!(due(&r.store), Some(day("2026-12-15")));
    assert_eq!(
        r.store.todo_facts().unwrap()[&saved.id].title,
        "Renew the Honda's registration"
    );
}

#[test]
fn review_card_rechecks_a_task_after_a_correction_or_another_match() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let o = SaveOptions::default();
    let args = json!({"op":"remove","title":"registration"});
    let mut remove = draft(&r, "todo_write", args.clone());
    let corrected = json!({"op":"update","title":"registration","notes":"Already mailed"});
    let mut other = draft(&r, "todo_write", corrected);
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut other, None, r.today, &o).unwrap();
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut remove, None, r.today, &o).is_err()
    );
    assert_eq!(
        r.store.todo_facts().unwrap()[&saved.id].note.as_deref(),
        Some("Already mailed")
    );
    let mut fresh = draft(&r, "todo_write", args.clone());
    r.store
        .add_todo(
            &sam,
            &NewTodo {
                title: "Renew the bike registration".into(),
                ..Default::default()
            },
            &o,
        )
        .unwrap();
    assert!(
        proposals::propose(&r.store, "todo_write", &args, r.today, "two".into())
            .unwrap()
            .is_err()
    );
    assert!(proposals::commit_proposal(&mut r.store, &sam, &mut fresh, None, r.today, &o).is_err());
    assert!(r.store.todo_facts().unwrap().contains_key(&saved.id));
}

#[test]
fn review_card_keeps_the_calendar_and_address_book_in_step_with_the_displayed_fields() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    let o = SaveOptions::default();
    let mut event = draft(
        &r,
        "calendar_write",
        json!({"op":"update","title":"Dentist","place":"Main Street"}),
    );
    let mut remove = draft(
        &r,
        "calendar_write",
        json!({"op":"remove","title":"Dentist"}),
    );
    assert_eq!(
        serde_json::to_value(&remove).unwrap()["edit_fields"],
        json!([])
    );
    let invalid = json!({"ends":"2026-11-25T25:00"});
    assert!(proposals::commit_proposal(
        &mut r.store,
        &sam,
        &mut event,
        Some(&invalid),
        r.today,
        &o
    )
    .is_err());
    let edit = json!({"title":"Checkup","place":"Clinic"});
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut event, Some(&edit), r.today, &o)
            .unwrap();
    let row = r.store.row("event", &saved.id).unwrap().unwrap();
    assert_eq!(row.get("title").as_text(), Some("Checkup"));
    assert_eq!(row.get("place").as_text(), Some("Clinic"));
    assert!(
        proposals::commit_proposal(&mut r.store, &sam, &mut remove, None, r.today, &o).is_err()
    );
    r.store.undo(saved.entry.unwrap(), sam.clone()).unwrap();
    assert_eq!(
        r.store
            .row("event", &saved.id)
            .unwrap()
            .unwrap()
            .get("title")
            .as_text(),
        Some("Dentist")
    );
    let mut add = draft(&r, "contact_write", json!({"op":"add","label":"Riveras"}));
    let added =
        proposals::commit_proposal(&mut r.store, &sam, &mut add, None, r.today, &o).unwrap();
    let mut update = draft(
        &r,
        "contact_write",
        json!({"op":"update","label":"Riveras","city":"Chicago"}),
    );
    let mut prior = update.clone();
    let edits = json!({"label":"The Riveras","street1":"100 Garden St"});
    let saved =
        proposals::commit_proposal(&mut r.store, &sam, &mut update, Some(&edits), r.today, &o)
            .unwrap();
    let contact = r.store.contact_get(&added.id).unwrap().unwrap();
    assert_eq!(contact.label, "The Riveras");
    assert_eq!(contact.city.as_deref(), Some("Chicago"));
    assert!(proposals::commit_proposal(&mut r.store, &sam, &mut prior, None, r.today, &o).is_err());
    r.store.undo(saved.entry.unwrap(), sam).unwrap();
    assert_eq!(
        r.store.contact_get(&added.id).unwrap().unwrap().label,
        "Riveras"
    );
}

mod chore_cards;
mod list_targets;

thread_local! {
    static CRASH_BEFORE_CHECKPOINT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn before_automatic_checkpoint() {
    if CRASH_BEFORE_CHECKPOINT.get() {
        std::process::exit(86);
    }
}

#[test]
fn process_loss_before_the_auto_add_checkpoint_keeps_one_card_and_one_undo() {
    const CHILD: &str = "HF_TEST_ASK_CHECKPOINT";
    if std::env::var_os(CHILD).is_some() {
        let mut r = riveras(Path::new("trial.sqlite"));
        let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
        let mut asker = Asker::new();
        asker.set_fixture_actor(Some(sam));
        AskChangesPolicy {
            mode: AskChangesMode::AutoAdd,
            ..Default::default()
        }
        .save(&mut r.store)
        .unwrap();
        let s = script(vec![Reply::Calls(vec![(
            "list_write",
            json!({"op":"add_items","list":"Groceries","items":"Milk"}),
        )])]);
        let chat = asker.ask(&mut r.store, None, "Add milk").unwrap();
        CRASH_BEFORE_CHECKPOINT.set(true);
        drive(&asker, &mut r, &chat, &s).unwrap();
        panic!("missed checkpoint");
    }
    let d = dir();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "ask::tests::process_loss_before_the_auto_add_checkpoint_keeps_one_card_and_one_undo",
        ])
        .env(CHILD, "1")
        .current_dir(d.path())
        .status()
        .unwrap();
    assert_eq!(child.code(), Some(86));
    let path = d.path().join("trial.sqlite");
    let mut store = Store::open(&path, StoreOptions::default()).unwrap();
    let list = crate::family_lists::groceries_id();
    let additions = |store: &Store| store.list(&list).unwrap().unwrap().to_get.len();
    assert_eq!(
        additions(&store),
        0,
        "no household entry may escape its card checkpoint"
    );
    let sam = store.find("Sam", 1).unwrap()[0].id.clone();
    let chat = RowId::parse(&store.chats().unwrap()[0].id).unwrap();
    let mut asker = Asker::new();
    asker.set_fixture_actor(Some(sam.clone()));
    let s = script(vec![Reply::Text("Added.")]);
    let mut finished = false;
    for _ in 0..1000 {
        if let Progress::Done(_) = asker
            .step_with(&mut store, &chat, day("2026-11-24"), model(&s))
            .unwrap()
        {
            finished = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(finished);
    drop(store);
    let mut store = Store::open(&path, StoreOptions::default()).unwrap();
    assert_eq!(additions(&store), 1);
    let lines = store.chat_lines(&chat).unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1].proposals.len(), 1);
    let card = &lines[1].proposals[0];
    let ProposalStatus::Applied {
        auto: true,
        entry_id,
    } = &card.status
    else {
        panic!("no saved card")
    };
    let (author, actor): (String, String) = store
        .conn
        .query_row(
            "SELECT \"by\",actor FROM log WHERE id=?1",
            [entry_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(author, sam.to_text());
    assert_eq!(actor, "ask");
    let undo = |store: &mut Store| {
        store.undo_ask_proposal(&sam, &chat, &lines[1].id, &card.id, &SaveOptions::default())
    };
    undo(&mut store).unwrap();
    assert_eq!(additions(&store), 0);
    assert!(matches!(
        undo(&mut store),
        Err(AskError::ProposalAlreadyHandled)
    ));
}

#[test]
fn a_scripted_turn_distinguishes_work_from_ticks_and_asks_for_names() {
    let d = dir();
    let mut r = riveras(&d.path().join("h.sqlite"));
    let sam = r.store.find("Sam", 1).unwrap()[0].id.clone();
    r.store
        .save_service(
            &sam,
            &r.biscuit,
            &crate::home::ServiceDraft {
                work: vec!["grooming".into()],
                on: Some(homefellow_protocol::Date::parse("2026-11-03").unwrap()),
                note: Some("private visit detail".into()),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    let before = r.store.snapshot().unwrap();
    let s = script(vec![
        Reply::Calls(vec![
            ("entity_page", json!({"name":"Biscuit"})),
            ("last_done", json!({"what":"Biscuit grooming"})),
        ]),
        Reply::Calls(vec![
            ("whats_on", json!({"when":"today","who":"parents"})),
            ("todos", json!({"about":"the parents"})),
        ]),
        Reply::Text("Grooming was recorded on November 3. Who do you mean by the parents?"),
    ]);
    let asker = Asker::new();
    let chat = asker
        .ask(
            &mut r.store,
            None,
            "When did Biscuit go for grooming and what are the parents doing today?",
        )
        .unwrap();
    let line = drive(&asker, &mut r, &chat, &s).unwrap();
    assert_eq!(line.looked_up.len(), 4);
    for item in &line.looked_up[..2] {
        assert!(item.found);
        assert_eq!(item.entity, Some(r.biscuit.to_text()));
    }
    for item in &line.looked_up[2..] {
        assert!(!item.found && item.entity.is_none());
    }
    let seen = s.seen.lock().unwrap();
    let results = seen.last().unwrap().results();
    assert!(results.iter().any(|answer| answer.contains("recorded_work")
        && answer.contains("last_ticked")
        && answer.contains("2026-11-03")));
    assert_eq!(
        results
            .iter()
            .filter(|answer| answer.contains("which people"))
            .count(),
        2
    );
    assert!(!results
        .iter()
        .any(|answer| answer.contains("private visit detail")));
    assert!(r.store.snapshot().unwrap() == before);
}
