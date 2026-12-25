//! "Run Ask's speed check", from Settings' For testing: for each model on the device it's given, three fixed questions
//! against a small built-in household (never the family's), once with the settings as shipped and once with thinking
//! off, timed through the same engine and log as any question; then one table of the results in Ask's log. In the
//! background: the app asks how far it has got.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value as Json};

use homefellow_protocol::{EventStart, EventTime, FullDate, RowId};

use super::engine::Asker;
use super::setting::ModelSetting;
use super::telemetry;
use super::{AskError, Progress};
use crate::calendar::NewEvent;
use crate::edits::Field;
use crate::home::{HouseholdChange, NewEntity};
use crate::rounds;
use crate::save::{SaveOptions, Who};
use crate::store::{Store, StoreOptions};

/// The three questions: a calendar look, a page look, and a search by name.
const QUESTIONS: [&str; 3] = [
    "What's on tomorrow?",
    "Who's the dog's vet and what's their number?",
    "When is Mia's dentist appointment?",
];

/// How far the check has got.
#[derive(Debug, Default)]
pub struct SpeedCheck {
    running: AtomicBool,
    done: AtomicU32,
    total: AtomicU32,
}

impl SpeedCheck {
    /// Whether it's running, and how many of its questions are done of how many.
    pub fn state(&self) -> (bool, u32, u32) {
        (
            self.running.load(Ordering::SeqCst),
            self.done.load(Ordering::SeqCst),
            self.total.load(Ordering::SeqCst),
        )
    }
}

/// Shared between the asker and its check's thread.
pub(super) type Shared = Arc<SpeedCheck>;

/// A small household: two grown-ups, two children, a dog and its vet, and a week of events with one note.
fn sample(path: &Path, today: FullDate) -> Result<Store, AskError> {
    let mut s = Store::open(path, StoreOptions::default())?;
    let o = SaveOptions::default();
    let by = RowId::random();
    let change = HouseholdChange {
        name: Field::Set("the Samples".into()),
        time_zone: Field::Set("America/Chicago".into()),
        ..Default::default()
    };
    s.set_household(&by, &change, &o)?;
    let add = |s: &mut Store, v: Json| -> Result<RowId, AskError> {
        let e: NewEntity = serde_json::from_value(v).map_err(|_| AskError::ModelBroken)?;
        Ok(s.add_entity(&by, &e, &o)?.id)
    };
    let ana = add(
        &mut s,
        json!({"name": "Ana", "fields": {"type": "person", "role": "adult"}}),
    )?;
    add(
        &mut s,
        json!({"name": "Ben", "fields": {"type": "person", "role": "adult"}}),
    )?;
    add(
        &mut s,
        json!({"name": "Mia", "fields": {"type": "person", "role": "child"}}),
    )?;
    add(
        &mut s,
        json!({"name": "Leo", "fields": {"type": "person", "role": "child"}}),
    )?;
    let dog = add(
        &mut s,
        json!({"name": "Pepper", "fields": {"type": "animal", "kind": "dog"}}),
    )?;
    let vet = add(
        &mut s,
        json!({"name": "Oakwood Vets", "fields": {"type": "provider", "does": "vet", "phone": "555-0101"}}),
    )?;
    s.add_use(&by, Some(&dog), &vet, "vet", &o)?;
    let day = |n: i64| rounds::add_days(today, n).unwrap_or(today).to_text();
    let mut event = |title: &str, d: i64, from: &str, to: &str| -> Result<RowId, AskError> {
        let time = EventTime {
            starts: EventStart::parse(&format!("{}T{from}", day(d))).ok(),
            ends: EventStart::parse(&format!("{}T{to}", day(d))).ok(),
            all_day: Some(false),
            time_zone: Some("America/Chicago".into()),
            repeats: None,
        };
        Ok(s.add_event(
            Who::person(ana.clone()),
            &NewEvent {
                title: title.into(),
                time,
                place: None,
            },
            &o,
        )?
        .event)
    };
    event("Leo swim practice", 1, "16:00", "17:00")?;
    event("Bins out", 1, "19:00", "19:15")?;
    let dentist = event("Mia dentist cleaning", 3, "15:30", "16:30")?;
    event("Pepper vet checkup", 5, "09:30", "10:00")?;
    s.set_event_note(&ana, &dentist, Some("Bring the insurance card."), &o)?;
    Ok(s)
}

impl Asker {
    /// Starts the speed check in the background, for each model file in `files` (in `models`), with the settings as
    /// shipped and with thinking off. Does nothing if one is running.
    pub fn start_speed_check(
        &self,
        models: &Path,
        files: Vec<String>,
        today: FullDate,
    ) -> Result<(), AskError> {
        let check = self.speed_check();
        if check.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        check.done.store(0, Ordering::SeqCst);
        check.total.store(
            u32::try_from(files.len() * 2 * QUESTIONS.len()).unwrap_or(u32::MAX),
            Ordering::SeqCst,
        );
        let models = models.to_path_buf();
        let log = models.parent().map(Path::to_path_buf);
        std::thread::Builder::new()
            .name("homefellow-ask-speed".into())
            .spawn(move || {
                let rows = run(&check, &models, &files, today);
                if let Some(log) = log {
                    telemetry::append(
                        &log,
                        json!({ "kind": "speed_check", "rows": rows, "table": table(&rows) }),
                    );
                }
                check.running.store(false, Ordering::SeqCst);
            })
            .map_err(|_| AskError::ModelBroken)?;
        Ok(())
    }
}

/// Every model, both ways, every question: a row each.
fn run(check: &SpeedCheck, models: &Path, files: &[String], today: FullDate) -> Vec<Json> {
    let mut rows = Vec::new();
    let folder =
        std::env::temp_dir().join(format!("homefellow-speed-{}", RowId::random().to_text()));
    let _ = std::fs::create_dir_all(&folder);
    for file in files {
        for (way, thinking) in [("as shipped", None), ("thinking off", Some(false))] {
            super::model::set_thinking(thinking);
            let asker = Asker::new();
            let path: PathBuf = folder.join(format!("{}.sqlite", RowId::random().to_text()));
            let mut store = match sample(&path, today) {
                Ok(s) => s,
                Err(e) => {
                    rows.push(json!({ "model": file, "way": way, "error": e.code() }));
                    continue;
                }
            };
            let setting = ModelSetting::OnDevice {
                file: file.clone(),
                thinking: None,
            };
            for q in QUESTIONS {
                rows.push(question(
                    &asker, &mut store, models, &setting, today, file, way, q,
                ));
                check.done.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
    super::model::set_thinking(None);
    let _ = std::fs::remove_dir_all(&folder);
    rows
}

/// One question, timed: to the first word written, and to the end; with the calls' device figures.
#[allow(clippy::too_many_arguments)]
fn question(
    asker: &Asker,
    store: &mut Store,
    models: &Path,
    setting: &ModelSetting,
    today: FullDate,
    file: &str,
    way: &str,
    q: &str,
) -> Json {
    let started = Instant::now();
    let chat = match asker.ask(store, None, q) {
        Ok(c) => c,
        Err(e) => return json!({ "model": file, "way": way, "error": e.code() }),
    };
    let mut first_word: Option<f64> = None;
    let (ending, answered) = loop {
        match asker.step(store, &chat, today, setting, Some(models)) {
            Ok(Progress::Working { partial, .. }) => {
                if first_word.is_none() && !partial.trim().is_empty() {
                    first_word = Some(started.elapsed().as_secs_f64());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(Progress::Done(line)) => {
                let ending = line.ending.map(|e| {
                    serde_json::to_value(e)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default()
                });
                break (ending.unwrap_or_default(), !line.text.trim().is_empty());
            }
            Err(e) => break (format!("error {}", e.code()), false),
        }
    };
    let total = started.elapsed().as_secs_f64();
    let calls = asker.logged_calls(&chat);
    let devices: Vec<&Json> = calls.iter().filter_map(|c| c.device.as_ref()).collect();
    let sum = |k: &str| {
        devices
            .iter()
            .filter_map(|d| d.get(k).and_then(Json::as_f64))
            .sum::<f64>()
    };
    let rate = |n: f64, ms: f64| {
        if ms > 0.0 {
            (n / (ms / 1000.0) * 10.0).round() / 10.0
        } else {
            0.0
        }
    };
    json!({
        "model": file,
        "way": way,
        "question": QUESTIONS.iter().position(|x| *x == q).map_or(0, |i| i + 1),
        "calls": calls.len(),
        "start_s": devices.iter().find_map(|d| d.get("backend_start_ms").and_then(Json::as_f64)).map(|ms| (ms / 100.0).round() / 10.0),
        "load_s": devices.iter().find_map(|d| d.get("load_ms").and_then(Json::as_f64)).map(|ms| (ms / 100.0).round() / 10.0),
        "prompt_tokens": sum("evaluated_tokens"),
        "prompt_per_s": rate(sum("evaluated_tokens"), sum("prompt_ms")),
        "thinking_tokens": sum("thinking_tokens"),
        "visible_tokens": sum("visible_tokens"),
        "generation_per_s": rate(sum("generated_tokens"), sum("generation_ms")),
        "first_word_s": first_word.map(|t| (t * 10.0).round() / 10.0),
        "total_s": (total * 10.0).round() / 10.0,
        "gpu": devices.first().and_then(|d| d.get("gpu").cloned()).unwrap_or(Json::Null),
        "ending": ending,
        "answered": answered,
    })
}

/// The rows as a plain table, a line each, for reading the log by eye.
fn table(rows: &[Json]) -> String {
    let mut out = String::from("model | way | q | calls | start s | load s | prompt tok/s | think tok | gen tok/s | first word s | total s | gpu | ending\n");
    for r in rows {
        let v = |k: &str| {
            r.get(k).map_or_else(String::new, |v| match v {
                Json::String(s) => s.clone(),
                Json::Null => "-".into(),
                other => other.to_string(),
            })
        };
        out.push_str(&format!(
            "{} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}\n",
            v("model"),
            v("way"),
            v("question"),
            v("calls"),
            v("start_s"),
            v("load_s"),
            v("prompt_per_s"),
            v("thinking_tokens"),
            v("generation_per_s"),
            v("first_word_s"),
            v("total_s"),
            v("gpu"),
            v("ending")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_household_answers_the_three_questions_by_its_lookups() {
        let d = tempfile::tempdir().unwrap();
        let today = FullDate::parse("2026-11-24").unwrap();
        let s = sample(&d.path().join("s.sqlite"), today).unwrap();
        let page = s
            .lookup(
                "entity_page",
                &json!({"name": "the dog"}),
                today,
                &crate::occurrences::CalendarEvents(&s),
            )
            .unwrap();
        assert!(
            page.to_text().contains("Oakwood Vets"),
            "{}",
            page.to_text()
        );
        let tomorrow = s
            .lookup(
                "events_between",
                &json!({"from": "tomorrow"}),
                today,
                &crate::occurrences::CalendarEvents(&s),
            )
            .unwrap();
        assert!(tomorrow.to_text().contains("Leo swim practice"));
        let search = s
            .lookup(
                "search",
                &json!({"words": "Mia dentist"}),
                today,
                &crate::occurrences::CalendarEvents(&s),
            )
            .unwrap();
        assert!(search.to_text().contains("Bring the insurance card."));
        let rows = vec![
            json!({"model": "m.gguf", "way": "as shipped", "question": 1, "total_s": 4.2, "gpu": "GPU", "ending": "answered"}),
        ];
        assert!(table(&rows)
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("m.gguf | as shipped | 1 |"));
    }

    /// Compare a new question and a follow-up on the sample household with a real model (`HF_ASK_GGUF`).
    /// Repeat with thinking disabled, capped at 64 and unrestricted,
    /// over several seeds (`HF_ASK_SEEDS=7,8,9`). Record lookup use and answers.
    #[cfg(feature = "local-model")]
    #[test]
    #[ignore = "runs a real model"]
    fn the_owners_two_questions() {
        let path = PathBuf::from(std::env::var("HF_ASK_GGUF").expect("HF_ASK_GGUF"));
        let models = path.parent().unwrap().to_path_buf();
        let setting = ModelSetting::OnDevice {
            file: path.file_name().unwrap().to_string_lossy().into_owned(),
            thinking: None,
        };
        let today = FullDate::parse("2026-11-24").unwrap();
        let seeds: Vec<u32> = std::env::var("HF_ASK_SEEDS")
            .unwrap_or_else(|_| "7,8,9,10,11".into())
            .split(',')
            .filter_map(|s| s.parse().ok())
            .collect();
        // Each way: its name, thinking on or off, and its budget.
        type Way = (&'static str, Option<bool>, Option<Option<usize>>);
        let ways: Vec<Way> = vec![
            ("off", Some(false), None),
            ("64", None, Some(Some(64))),
            ("full", None, Some(None)),
        ];
        let only = std::env::var("HF_ASK_WAYS").ok();
        // HF_ASK_REPEAT_CUT=0: what the model writes with no cut for going round.
        if std::env::var("HF_ASK_REPEAT_CUT").is_ok_and(|v| v == "0") {
            super::super::engine::REPEAT_CUT.store(false, Ordering::Relaxed);
        }
        if std::env::var("HF_ASK_NUDGE").is_ok_and(|v| v == "1") {
            super::super::engine::LOOK_FIRST_NUDGE.store(true, Ordering::Relaxed);
        }
        if let Some(v) = std::env::var("HF_ASK_VISIBLE")
            .ok()
            .and_then(|s| s.parse().ok())
        {
            *super::super::model::device::VISIBLE_LIMIT.lock().unwrap() = Some(v);
        }
        for (way, on, budget) in ways {
            if only
                .as_ref()
                .is_some_and(|o| !o.split(',').any(|w| w == way))
            {
                continue;
            }
            *super::super::model::device::THINKING_OVERRIDE
                .lock()
                .unwrap() = on;
            *super::super::model::device::THINKING_BUDGET_OVERRIDE
                .lock()
                .unwrap() = budget;
            for seed in &seeds {
                super::super::model::device::SEED_OVERRIDE.store(*seed, Ordering::Relaxed);
                let d = tempfile::tempdir().unwrap();
                let mut store = sample(&d.path().join("s.sqlite"), today).unwrap();
                let asker = Asker::new();
                let mut chat: Option<RowId> = None;
                for q in ["how many kids do i have", "what's on tomorrow"] {
                    let id = asker.ask(&mut store, chat.as_ref(), q).unwrap();
                    chat = Some(id.clone());
                    let line = loop {
                        match asker.step(&mut store, &id, today, &setting, Some(&models)) {
                            Ok(Progress::Done(line)) => break line,
                            Ok(_) => std::thread::sleep(Duration::from_millis(20)),
                            Err(e) => panic!("{e:?}"),
                        }
                    };
                    let calls = asker.logged_calls(&id);
                    let visible: Vec<u64> = calls
                        .iter()
                        .filter_map(|c| c.device.as_ref()?.get("visible_tokens")?.as_u64())
                        .collect();
                    println!(
                        "RESULT way={way} seed={seed} q={q:?} lookups={} calls={} visible={visible:?} ending={:?} answer={:?}",
                        line.looked_up.len(),
                        calls.len(),
                        line.ending,
                        line.text.chars().take(300).collect::<String>()
                    );
                }
            }
        }
    }

    /// What a call reads is kept for the next, by hand with a real model (`HF_ASK_GGUF`): the warm-up reads the guidance
    /// and tools, so the first question reads only from its own words on; within a question, a call after a lookup
    /// reads only the lookup's answer and what follows.
    #[cfg(feature = "local-model")]
    #[test]
    #[ignore = "runs a real model"]
    fn a_call_reads_only_what_is_new() {
        let path = PathBuf::from(std::env::var("HF_ASK_GGUF").expect("HF_ASK_GGUF"));
        let models = path.parent().unwrap().to_path_buf();
        let setting = ModelSetting::OnDevice {
            file: path.file_name().unwrap().to_string_lossy().into_owned(),
            thinking: None,
        };
        let today = FullDate::parse("2026-11-24").unwrap();
        let d = tempfile::tempdir().unwrap();
        let mut store = sample(&d.path().join("s.sqlite"), today).unwrap();
        let asker = Asker::new();
        // The warm-up reads the guidance and tools as a question would: the first question starts from its state.
        assert!(asker.warm(&store, today, &setting, Some(&models)).unwrap());
        while asker.is_warming() {
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut reports = Vec::new();
        for q in [QUESTIONS[1], QUESTIONS[2]] {
            let chat = asker.ask(&mut store, None, q).unwrap();
            let line = loop {
                match asker
                    .step(&mut store, &chat, today, &setting, Some(&models))
                    .unwrap()
                {
                    Progress::Done(line) => break line,
                    _ => std::thread::sleep(Duration::from_millis(20)),
                }
            };
            println!("{q} → {}", line.text);
            for c in asker.logged_calls(&chat) {
                let d = c.device.unwrap();
                let n = |k: &str| d[k].as_u64().unwrap();
                println!(
                    "  prompt {} reused {} evaluated {} in {} ms, states kept {} MB",
                    n("prompt_tokens"),
                    n("reused_tokens"),
                    n("evaluated_tokens"),
                    d["prompt_ms"],
                    n("kept_bytes") / 1_000_000
                );
                reports.push((
                    n("prompt_tokens"),
                    n("reused_tokens"),
                    n("evaluated_tokens"),
                ));
            }
        }
        // After the warm-up, every call reads only what's new, the first question's first call included.
        for (prompt, reused, evaluated) in &reports {
            assert!(
                *reused > 1000,
                "the guidance and tools come from a kept state: {reports:?}"
            );
            assert_eq!(reused + evaluated, *prompt, "{reports:?}");
        }
    }

    /// A question asked while a warm-up runs, by hand, as `speed_check_with_real_models`: how long the first call
    /// waits behind the warm-up, beside the same question alone.
    #[cfg(feature = "local-model")]
    #[test]
    #[ignore = "runs real models"]
    fn a_question_during_a_warm_up() {
        let path = PathBuf::from(std::env::var("HF_ASK_GGUF").expect("HF_ASK_GGUF"));
        let models = path.parent().unwrap().to_path_buf();
        let setting = ModelSetting::OnDevice {
            file: path.file_name().unwrap().to_string_lossy().into_owned(),
            thinking: None,
        };
        let today = FullDate::parse("2026-11-24").unwrap();
        let d = tempfile::tempdir().unwrap();
        let mut store = sample(&d.path().join("s.sqlite"), today).unwrap();
        let time = |asker: &Asker, store: &mut Store| {
            let started = Instant::now();
            let chat = asker.ask(store, None, QUESTIONS[1]).unwrap();
            loop {
                match asker
                    .step(store, &chat, today, &setting, Some(&models))
                    .unwrap()
                {
                    Progress::Done(line) => {
                        return (
                            started.elapsed().as_secs_f64(),
                            line.ending,
                            asker
                                .logged_calls(&chat)
                                .iter()
                                .map(|c| c.millis)
                                .collect::<Vec<_>>(),
                        )
                    }
                    _ => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        };
        let asker = Asker::new();
        // Loaded first, so both runs start with the model in place.
        let _ = time(&asker, &mut store);
        println!("alone: {:?}", time(&asker, &mut store));
        for wait in [2, 8] {
            assert!(asker.warm(&store, today, &setting, Some(&models)).unwrap());
            std::thread::sleep(Duration::from_secs(wait));
            println!(
                "asked {wait} s into a warm-up: {:?}",
                time(&asker, &mut store)
            );
        }
        assert!(asker.warm(&store, today, &setting, Some(&models)).unwrap());
        let started = Instant::now();
        while asker.is_warming() {
            std::thread::sleep(Duration::from_millis(100));
        }
        println!(
            "a warm-up alone took {:.1} s",
            started.elapsed().as_secs_f64()
        );
    }

    /// The check with real models on this computer, by hand: `HF_ASK_GGUF=/path/to/model.gguf` (one file, or several
    /// in one folder separated by commas), with `--features local-model`; it prints the table and the log.
    #[cfg(feature = "local-model")]
    #[test]
    #[ignore = "runs real models"]
    fn speed_check_with_real_models() {
        let given = std::env::var("HF_ASK_GGUF").expect("HF_ASK_GGUF");
        let paths: Vec<PathBuf> = given.split(',').map(PathBuf::from).collect();
        let d = tempfile::tempdir().unwrap();
        let models = d.path().join("models");
        std::fs::create_dir_all(&models).unwrap();
        let mut files = Vec::new();
        for p in &paths {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            std::os::unix::fs::symlink(p, models.join(&name)).unwrap();
            files.push(name);
        }
        let asker = Asker::new();
        asker
            .start_speed_check(&models, files, FullDate::parse("2026-11-24").unwrap())
            .unwrap();
        while asker.speed_check_state().0 {
            std::thread::sleep(Duration::from_millis(500));
        }
        let log = std::fs::read_to_string(d.path().join(telemetry::LOG_FILE)).unwrap();
        println!("{log}");
        let last: Json = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        println!("{}", last["table"].as_str().unwrap());
    }
}
